//! PlanningItem `evidence: - commit: <sha>` entries, resolved against git (GH #455,
//! `REQ-TRS-PICOMMIT-001`; GH #588, `REQ-TRS-PICOMMIT-002`).
//!
//! A commit entry names the commit that delivered the work. `validate` checks it against the git
//! repository that contains the model (`E728`), counts a resolving one as evidence for `E719`, and
//! — behind `[planning]` — checks that it touches a path the item names (`W320`) and that a done
//! leaf has one (`W321`). `steps`, `context`, `set … evidence.add commit=` and `log --item` share
//! this module.
//!
//! Git is asked as little as possible: every distinct hash of one run is resolved by a single
//! `git cat-file --batch-check` and its subject read by a single `git log --no-walk`, and the
//! changed paths (only when `W320` is on) by one more `git log`. A resolved commit is immutable, so
//! it is also cached for the life of the process (a long-running MCP server or LSP); an unknown or
//! ambiguous hash is asked again next time, since a later commit or fetch can change the answer.
//! When git is missing or the model is not inside a repository, nothing is checked.
//!
//! An entry may name the git repository that holds its commit with `repo: <dir>` (GH #588,
//! `REQ-TRS-PICOMMIT-002`), a directory relative to the repository root `repo:` paths resolve
//! against (`repo_root`, else the detected git root) — a git submodule, or a sibling checkout under
//! a `repo_root` set to the common parent. Lookups are keyed by (repository, hash), one batch per
//! repository. A named repository that does not exist (not checked out — normal in a partial
//! `repo`-tool checkout) is the warning `W334`: the commit cannot be checked, and it counts as
//! evidence like an unchecked one. A `repo:` that exists but is not a directory or not a git
//! repository of its own is an `E728`; neither ever falls back to the enclosing repository.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

/// The shortest abbreviation accepted.
pub const MIN_LEN: usize = 7;
/// A full SHA-1 object name.
pub const MAX_LEN: usize = 40;

/// What one commit hash resolved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// A commit: its full object name and subject line.
    Found { sha: String, subject: String },
    /// No object with this name or prefix.
    Unknown,
    /// The abbreviation matches more than one object.
    Ambiguous,
    /// The name resolves, but to an object that is not a commit (its type).
    NotACommit(String),
}

/// A raw value as written for messages (an unquoted number shows as the number YAML read).
pub fn display_value(raw: &str) -> &str {
    raw.strip_prefix(NUMBER_MARK).unwrap_or(raw)
}

/// Prefix [`commit_value`] puts on a value YAML read as a number, so [`check_shape`] can report it.
const NUMBER_MARK: &str = "\u{0}number:";

/// The `commit:` value of an evidence entry as text, if the entry has one. An unquoted hash made
/// only of digits, or of digits around one `e` (`7666202e104`), is read by YAML as a number and its
/// own characters are lost (leading zeros, the exponent form), so it is never guessed back: it is
/// marked and [`check_shape`] reports it as malformed, asking for quotes.
pub fn commit_value(entry: &serde_yaml::Value) -> Option<String> {
    let v = entry.as_mapping()?.get(serde_yaml::Value::String("commit".into()))?;
    Some(match v {
        serde_yaml::Value::String(s) => s.trim().to_string(),
        serde_yaml::Value::Number(n) => format!("{NUMBER_MARK}{n}"),
        serde_yaml::Value::Null => String::new(),
        other => serde_yaml::to_string(other).unwrap_or_default().trim().to_string(),
    })
}

/// Check the shape of a hash: 7–40 hexadecimal characters. Returns the lower-cased hash, or why
/// it is malformed.
pub fn check_shape(raw: &str) -> Result<String, String> {
    if let Some(n) = raw.strip_prefix(NUMBER_MARK) {
        return Err(format!(
            "YAML read the unquoted value as the number {n}, so the hash itself is lost — quote it (`commit: \"<hash>\"`)"
        ));
    }
    let s = raw.trim();
    if s.is_empty() {
        return Err("it is empty".into());
    }
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("it is not hexadecimal".into());
    }
    if s.len() < MIN_LEN {
        return Err(format!("it has {} characters, fewer than {MIN_LEN}", s.len()));
    }
    if s.len() > MAX_LEN {
        return Err(format!("it has {} characters, more than {MAX_LEN}", s.len()));
    }
    Ok(s.to_ascii_lowercase())
}

/// The git repository a model lives in.
#[derive(Debug, Clone)]
pub struct Repo {
    top: PathBuf,
}

type FoundCache = Mutex<HashMap<(PathBuf, String), (String, String)>>;
type PathCache = Mutex<HashMap<(PathBuf, String), Vec<String>>>;

fn found_cache() -> &'static FoundCache {
    static C: OnceLock<FoundCache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn path_cache() -> &'static PathCache {
    static C: OnceLock<PathCache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn git(top: &Path, args: &[&str], stdin: Option<&str>) -> Option<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(top).args(args).stdout(Stdio::piped()).stderr(Stdio::null());
    cmd.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    let mut child = cmd.spawn().ok()?;
    if let Some(input) = stdin {
        // Written before reading: the input is small (one line per hash).
        let mut pipe = child.stdin.take()?;
        pipe.write_all(input.as_bytes()).ok()?;
    }
    let out = child.wait_with_output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

impl Repo {
    /// The repository containing `dir`, or `None` when git cannot be run or `dir` is in no repository.
    pub fn discover(dir: &Path) -> Option<Repo> {
        let top = git(dir, &["rev-parse", "--show-toplevel"], None)?;
        let top = PathBuf::from(top.trim());
        let top = std::fs::canonicalize(&top).unwrap_or(top);
        Some(Repo { top })
    }

    /// The working-tree root.
    pub fn top(&self) -> &Path {
        &self.top
    }

    /// Resolve every hash in `hashes` (already shape-checked, lower case). One `cat-file` for all
    /// of them and one `log` for the subjects of the commits not yet cached.
    pub fn resolve(&self, hashes: &[String]) -> HashMap<String, Lookup> {
        let mut out: HashMap<String, Lookup> = HashMap::new();
        let mut ask: Vec<&str> = Vec::new();
        {
            let cache = found_cache().lock().unwrap_or_else(|e| e.into_inner());
            for h in hashes {
                if out.contains_key(h) || ask.contains(&h.as_str()) {
                    continue;
                }
                match cache.get(&(self.top.clone(), h.clone())) {
                    Some((sha, subject)) => {
                        out.insert(h.clone(), Lookup::Found { sha: sha.clone(), subject: subject.clone() });
                    }
                    None => ask.push(h),
                }
            }
        }
        if ask.is_empty() {
            return out;
        }
        let input: String = ask.iter().map(|h| format!("{h}\n")).collect();
        let Some(listing) = git(&self.top, &["cat-file", "--batch-check=%(objectname) %(objecttype)"], Some(&input)) else {
            // git failed as a whole: nothing can be said, so nothing is reported.
            return out;
        };
        let mut commits: Vec<(String, String)> = Vec::new(); // (asked, full)
        for (h, line) in ask.iter().zip(listing.lines()) {
            let mut parts = line.split_whitespace();
            let (a, b) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            let lookup = match b {
                "missing" => Lookup::Unknown,
                "ambiguous" => Lookup::Ambiguous,
                "commit" => {
                    commits.push((h.to_string(), a.to_string()));
                    continue;
                }
                "" => Lookup::Unknown,
                other => Lookup::NotACommit(other.to_string()),
            };
            out.insert(h.to_string(), lookup);
        }
        if !commits.is_empty() {
            let mut args: Vec<String> = vec!["log".into(), "--no-walk=unsorted".into(), "--format=%H%x1f%s".into()];
            args.extend(commits.iter().map(|(_, full)| full.clone()));
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let subjects: HashMap<String, String> = git(&self.top, &refs, None)
                .unwrap_or_default()
                .lines()
                .filter_map(|l| l.split_once('\u{1f}').map(|(h, s)| (h.to_string(), s.to_string())))
                .collect();
            let mut cache = found_cache().lock().unwrap_or_else(|e| e.into_inner());
            for (h, full) in commits {
                let subject = subjects.get(&full).cloned().unwrap_or_default();
                cache.insert((self.top.clone(), h.clone()), (full.clone(), subject.clone()));
                out.insert(h, Lookup::Found { sha: full, subject });
            }
        }
        out
    }

    /// The paths each commit (full object names) changed, as absolute paths under [`Self::top`].
    /// A merge is compared with its first parent; a root commit lists every file it added.
    pub fn changed_paths(&self, full: &[String]) -> HashMap<String, Vec<PathBuf>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        let mut ask: Vec<&str> = Vec::new();
        {
            let cache = path_cache().lock().unwrap_or_else(|e| e.into_inner());
            for f in full {
                match cache.get(&(self.top.clone(), f.clone())) {
                    Some(p) => {
                        out.insert(f.clone(), p.clone());
                    }
                    None if !ask.contains(&f.as_str()) => ask.push(f),
                    None => {}
                }
            }
        }
        if !ask.is_empty() {
            let mut args: Vec<&str> = vec!["log", "--no-walk=unsorted", "-m", "--first-parent", "--name-only", "--format=%x1e%H"];
            args.extend(ask.iter().copied());
            if let Some(text) = git(&self.top, &args, None) {
                let mut cache = path_cache().lock().unwrap_or_else(|e| e.into_inner());
                for rec in text.split('\u{1e}').filter(|r| !r.trim().is_empty()) {
                    let mut lines = rec.lines();
                    let Some(sha) = lines.next().map(str::trim) else { continue };
                    let paths: Vec<String> = lines.map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
                    cache.insert((self.top.clone(), sha.to_string()), paths.clone());
                    out.insert(sha.to_string(), paths);
                }
            }
        }
        out.into_iter().map(|(k, v)| (k, v.into_iter().map(|p| self.top.join(p)).collect())).collect()
    }
}

/// The `repo:` value of an evidence entry (GH #588), if the entry has one: `Ok` with the normalised
/// repository directory, or `Err` with why it is malformed.
pub fn repo_field(entry: &serde_yaml::Value) -> Option<Result<String, String>> {
    let v = entry.as_mapping()?.get(serde_yaml::Value::String("repo".into()))?;
    Some(match v {
        serde_yaml::Value::String(s) => check_repo_shape(s),
        serde_yaml::Value::Null => Err("it is empty".into()),
        other => Err(format!("it is not a directory path (got `{}`)", serde_yaml::to_string(other).unwrap_or_default().trim())),
    })
}

/// Check the shape of a `repo:` value: a directory relative to the repository root, without `..`.
/// Returns it normalised (`/` separators, no `./`, no trailing `/`; `.` for the root itself).
pub fn check_repo_shape(raw: &str) -> Result<String, String> {
    let s = raw.trim().replace('\\', "/");
    if s.is_empty() {
        return Err("it is empty".into());
    }
    if s.starts_with('/') || Path::new(&s).is_absolute() || s.as_bytes().get(1) == Some(&b':') {
        return Err("it is an absolute path — write the directory relative to the repository root (`repo_root` in .syscribe.toml, else the model's git work tree)".into());
    }
    let parts: Vec<&str> = s.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if parts.contains(&"..") {
        return Err("it contains `..` — write the directory relative to the repository root; for a sibling repository set `repo_root` in .syscribe.toml to a common parent".into());
    }
    Ok(if parts.is_empty() { ".".into() } else { parts.join("/") })
}

/// Whether git can be run at all (asked once per process).
fn git_available() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| Command::new("git").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()))
}

/// A repository named by `repo:` (GH #588).
#[derive(Debug)]
struct NamedRepo {
    /// `Err` with why it cannot be used (missing, not a directory, not a git repository of its own).
    repo: Result<Repo, RepoError>,
    lookups: HashMap<String, Lookup>,
}

/// Why a repository named by `repo:` cannot be used (GH #588).
#[derive(Debug, Clone)]
enum RepoError {
    /// The directory does not exist: the repository is not checked out (`W334`).
    Missing(String),
    /// It exists but is not a directory or not a git repository of its own (`E728`).
    Unusable(String),
}

/// The commit entries of a set of evidence lists, checked in one batch.
///
/// An entry without `repo:` is resolved against the repository containing the model (as before
/// GH #588); an entry with `repo: <dir>` against the git repository at `<dir>` under the repository
/// root (`repo_root`, else the detected git root), so lookups are keyed by (repository, hash).
#[derive(Debug, Default)]
pub struct CommitCheck {
    /// The model's repository. `None` when git is missing, the model is in no repository, or no entry
    /// without `repo:` was asked about: nothing is checked against it.
    pub repo: Option<Repo>,
    lookups: HashMap<String, Lookup>,
    /// Each normalised `repo:` value asked about. Empty when git is missing.
    named: HashMap<String, NamedRepo>,
}

/// The state of one `commit:` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Malformed(String),
    /// Well formed, but not checked (no git, or no repository).
    Unchecked,
    Resolved(Lookup),
    /// The entry's `repo:` is malformed, or exists but is not a directory or not a git repository of
    /// its own (GH #588): the commit cannot be checked (`E728`). The text says why and names the path.
    RepoProblem(String),
    /// The directory the entry's `repo:` names does not exist — the repository is not checked out
    /// (GH #588, `W334`). The commit cannot be checked; like [`State::Unchecked`] it counts as
    /// evidence. The text names the path.
    RepoMissing(String),
}

impl CommitCheck {
    /// Resolve every well-formed commit value in `entries`: those without `repo:` against the
    /// repository containing `dir`, those with `repo:` against the named repository under the
    /// repository root `dir`'s `.syscribe.toml` gives (`repo_root`, else the git work tree, else `dir`).
    /// `dir` is the model root or a directory inside the model: the nearest `.syscribe.toml` at or
    /// above it (up to the git work tree) is read. Use [`Self::with_base`] when the base is known.
    pub fn new<'a>(dir: Option<&Path>, entries: impl IntoIterator<Item = &'a serde_yaml::Value>) -> Self {
        let entries: Vec<&serde_yaml::Value> = entries.into_iter().collect();
        // The base is only needed (and only looked for) when some entry names a repository.
        let named = entries.iter().any(|e| e.as_mapping().is_some_and(|m| m.contains_key(serde_yaml::Value::String("repo".into()))));
        let base = if named { dir.map(base_for_dir) } else { None };
        Self::with_base(dir, base.as_deref(), entries)
    }

    /// [`Self::new`] with the repository root that `repo:` values are relative to given explicitly
    /// (see [`repo_base`]).
    pub fn with_base<'a>(dir: Option<&Path>, base: Option<&Path>, entries: impl IntoIterator<Item = &'a serde_yaml::Value>) -> Self {
        let mut default: Vec<String> = Vec::new();
        let mut by_repo: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
        for e in entries {
            let Some(h) = commit_value(e).and_then(|v| check_shape(&v).ok()) else { continue };
            match repo_field(e) {
                None => default.push(h),
                Some(Ok(r)) => by_repo.entry(r).or_default().push(h),
                Some(Err(_)) => {}
            }
        }
        if (default.is_empty() && by_repo.is_empty()) || !git_available() {
            return CommitCheck::default();
        }
        let mut out = CommitCheck::default();
        if !default.is_empty() {
            if let Some(repo) = dir.and_then(Repo::discover) {
                out.lookups = repo.resolve(&default);
                out.repo = Some(repo);
            }
        }
        for (rel, hashes) in by_repo {
            let repo = open_named(base, &rel);
            let lookups = repo.as_ref().map(|r| r.resolve(&hashes)).unwrap_or_default();
            out.named.insert(rel, NamedRepo { repo, lookups });
        }
        out
    }

    /// The repository a normalised `repo:` value names, if it was asked about and is usable.
    pub fn named_repo(&self, rel: &str) -> Option<&Repo> {
        self.named.get(rel).and_then(|n| n.repo.as_ref().ok())
    }

    /// The repository an entry's commit is checked against: its `repo:`, else the model's.
    pub fn repo_of(&self, entry: &serde_yaml::Value) -> Option<&Repo> {
        match repo_field(entry) {
            None => self.repo.as_ref(),
            Some(Ok(r)) => self.named_repo(&r),
            Some(Err(_)) => None,
        }
    }

    /// The state of one raw `commit:` value in the model's repository (no `repo:`).
    pub fn state(&self, raw: &str) -> State {
        self.state_in(None, raw)
    }

    /// The state of one raw `commit:` value in the repository `repo` names (`None`: the model's).
    pub fn state_in(&self, repo: Option<&str>, raw: &str) -> State {
        let h = match check_shape(raw) {
            Ok(h) => h,
            Err(why) => return State::Malformed(why),
        };
        let lookups = match repo {
            None => {
                if self.repo.is_none() {
                    return State::Unchecked;
                }
                &self.lookups
            }
            Some(r) => match self.named.get(r) {
                // Not asked (git is missing): unchecked, like the model's repository without git.
                None => return State::Unchecked,
                Some(NamedRepo { repo: Err(RepoError::Unusable(why)), .. }) => return State::RepoProblem(why.clone()),
                Some(NamedRepo { repo: Err(RepoError::Missing(why)), .. }) => return State::RepoMissing(why.clone()),
                Some(n) => &n.lookups,
            },
        };
        // A hash git could not be asked about (git failed mid-run) is left unchecked too.
        lookups.get(&h).cloned().map(State::Resolved).unwrap_or(State::Unchecked)
    }

    /// The state of an evidence entry's `commit:` in its own repository; `None` without `commit:`.
    pub fn entry_state(&self, entry: &serde_yaml::Value) -> Option<State> {
        let raw = commit_value(entry)?;
        Some(match repo_field(entry) {
            None => self.state_in(None, &raw),
            Some(Ok(r)) => match check_shape(&raw) {
                Err(why) => State::Malformed(why),
                Ok(_) => self.state_in(Some(&r), &raw),
            },
            Some(Err(why)) => match check_shape(&raw) {
                Err(w) => State::Malformed(w),
                Ok(_) => State::RepoProblem(format!("`repo:` is malformed: {why}")),
            },
        })
    }

    /// Whether a raw value counts as resolving evidence: it resolves to a commit, or it is well
    /// formed and git could not be asked.
    pub fn resolves(&self, raw: &str) -> bool {
        matches!(self.state(raw), State::Unchecked | State::Resolved(Lookup::Found { .. }))
    }

    /// [`Self::resolves`] for an evidence entry, in its own repository. A commit of a repository that
    /// is not checked out (`W334`) cannot be held against the item, so it counts, like an unchecked one.
    pub fn entry_resolves(&self, entry: &serde_yaml::Value) -> bool {
        matches!(self.entry_state(entry), Some(State::Unchecked | State::RepoMissing(_) | State::Resolved(Lookup::Found { .. })))
    }

    /// The `E728` message for a raw value in the model's repository, or `None` when it is fine (or
    /// cannot be checked).
    pub fn problem(&self, raw: &str) -> Option<String> {
        let top = self.repo.as_ref().map(|r| r.top().display().to_string()).unwrap_or_default();
        message(display_value(raw), None, &top, self.state(raw))
    }

    /// Every `E728` message for an evidence entry: its `commit:` in its own repository, and a
    /// `repo:` on an entry that has no `commit:` (GH #588). A `repo:` that is not checked out is not
    /// among them: see [`Self::entry_repo_missing`] (`W334`).
    pub fn entry_problems(&self, entry: &serde_yaml::Value) -> Vec<String> {
        let Some(raw) = commit_value(entry) else {
            return match entry.as_mapping().and_then(|m| m.get(serde_yaml::Value::String("repo".into()))) {
                Some(v) => vec![format!(
                    "PlanningItem evidence entry has `repo: {}` but no `commit:` — `repo:` names the git repository that holds a commit and means nothing on a `ref:` or `path:` entry (a path into another repository is written `repo:<dir>/<path>`)",
                    serde_yaml::to_string(v).unwrap_or_default().trim()
                )],
                None => Vec::new(),
            };
        };
        let repo = match repo_field(entry) {
            Some(Ok(r)) => Some(r),
            _ => None,
        };
        let top = match &repo {
            None => self.repo.as_ref().map(|r| r.top().display().to_string()).unwrap_or_default(),
            Some(r) => self.named_repo(r).map(|r| r.top().display().to_string()).unwrap_or_default(),
        };
        let Some(state) = self.entry_state(entry) else { return Vec::new() };
        message(display_value(&raw), repo.as_deref(), &top, state).into_iter().collect()
    }

    /// The `W334` message for an evidence entry whose `repo:` names a directory that does not exist —
    /// the repository is not checked out (GH #588) — or `None`.
    pub fn entry_repo_missing(&self, entry: &serde_yaml::Value) -> Option<String> {
        let raw = commit_value(entry)?;
        match self.entry_state(entry)? {
            State::RepoMissing(why) => {
                let repo = match repo_field(entry) {
                    Some(Ok(r)) => r,
                    _ => String::new(),
                };
                Some(format!(
                    "PlanningItem evidence `commit` '{}' (repo: {repo}) is not checked: {why} It counts as evidence until the repository is present; check it out to have the commit verified, or waive the entry with a `rationale:`",
                    display_value(&raw)
                ))
            }
            _ => None,
        }
    }

    /// The commit a raw value resolved to in the model's repository, if any.
    pub fn found(&self, raw: &str) -> Option<(String, String)> {
        match self.state(raw) {
            State::Resolved(Lookup::Found { sha, subject }) => Some((sha, subject)),
            _ => None,
        }
    }

    /// The commit an evidence entry resolved to in its own repository, if any.
    pub fn entry_found(&self, entry: &serde_yaml::Value) -> Option<(String, String)> {
        match self.entry_state(entry)? {
            State::Resolved(Lookup::Found { sha, subject }) => Some((sha, subject)),
            _ => None,
        }
    }
}

/// The repository root `repo:` values are relative to, as [`crate::config::ValidateConfig::classify_source`]
/// reads `repo:` paths: `repo_root` (or the detected git root), else the model root.
pub fn repo_base(config: &crate::config::ValidateConfig) -> Option<PathBuf> {
    config.repo_root.clone().or_else(|| config.model_root.clone())
}

/// The repository root for a directory inside a model: `repo_root` of the nearest `.syscribe.toml`
/// at or above `dir` (not above the git work tree), else the git work tree, else `dir`.
fn base_for_dir(dir: &Path) -> PathBuf {
    let start = crate::config::lenient_canonical(dir);
    let git_top = crate::config::detect_git_root(&start);
    let mut d = start.clone();
    loop {
        if d.join(".syscribe.toml").is_file() {
            return crate::config::ValidateConfig::paths_only(&d).repo_root.unwrap_or(d);
        }
        if git_top.as_deref() == Some(d.as_path()) || !d.pop() {
            break;
        }
    }
    git_top.unwrap_or(start)
}

/// Open the repository a `repo:` value names under `base`: it must exist, be a directory, and be the
/// top of a git work tree of its own — a plain directory inside another repository (or an
/// uninitialised submodule) must not fall back to the enclosing repository.
fn open_named(base: Option<&Path>, rel: &str) -> Result<Repo, RepoError> {
    let base = base.map(crate::config::lenient_canonical).unwrap_or_default();
    let path = if rel == "." { base.clone() } else { crate::config::lenient_canonical(&base.join(rel)) };
    let shown = path.display();
    if !path.exists() {
        return Err(RepoError::Missing(format!(
            "the repository `{rel}` at {shown} does not exist — is it checked out? (`repo:` is relative to the repository root {}).",
            base.display()
        )));
    }
    if !path.is_dir() {
        return Err(RepoError::Unusable(format!("`{rel}` at {shown} is not a directory")));
    }
    match Repo::discover(&path) {
        None => Err(RepoError::Unusable(format!("`{rel}` at {shown} is not a git repository"))),
        Some(repo) if repo.top() != std::fs::canonicalize(&path).unwrap_or(path.clone()) => Err(RepoError::Unusable(format!(
            "`{rel}` at {shown} is not a git repository of its own (not checked out, or a plain directory of the repository at {})",
            repo.top().display()
        ))),
        Some(repo) => Ok(repo),
    }
}

/// The `E728` text for one state; `repo` is the entry's normalised `repo:`, `top` the repository
/// it was checked in.
fn message(shown: &str, repo: Option<&str>, top: &str, state: State) -> Option<String> {
    let at = repo.map(|r| format!(" (repo: {r})")).unwrap_or_default();
    match state {
        State::Malformed(why) => Some(format!(
            "PlanningItem evidence `commit` '{shown}'{at} is malformed: {why} (expected {MIN_LEN}–{MAX_LEN} hexadecimal characters)"
        )),
        // A repository that is not checked out is `W334`, not `E728` (see `entry_repo_missing`).
        State::Unchecked | State::RepoMissing(_) | State::Resolved(Lookup::Found { .. }) => None,
        State::Resolved(Lookup::Unknown) => Some(format!("PlanningItem evidence `commit` '{shown}'{at} is unknown: no commit of the repository at {top} has that name (a typo, or rebased or not fetched?)")),
        State::Resolved(Lookup::Ambiguous) => Some(format!("PlanningItem evidence `commit` '{shown}'{at} is ambiguous: it abbreviates more than one object in the repository at {top} — give more characters")),
        State::Resolved(Lookup::NotACommit(t)) => Some(format!("PlanningItem evidence `commit` '{shown}'{at} names a {t}, not a commit")),
        State::RepoProblem(why) => Some(format!("PlanningItem evidence `commit` '{shown}'{at} cannot be checked: {why}")),
    }
}

/// A JSON description of one commit entry for the read views (`steps`, `context`):
/// `{commit, repo?, sha?, subject?, status, problem?}`, `status` one of `resolved`, `unknown`,
/// `ambiguous`, `not-a-commit`, `malformed`, `unchecked`, `repo-unavailable` (the entry's `repo:` is
/// malformed, not checked out (`W334`) or not a git repository of its own; `problem` says which).
pub fn describe(check: &CommitCheck, raw: &str) -> serde_json::Value {
    describe_state(raw, None, check.state(raw))
}

/// [`describe`] for an evidence entry, in its own repository; `None` without `commit:`.
pub fn describe_entry(check: &CommitCheck, entry: &serde_yaml::Value) -> Option<serde_json::Value> {
    let raw = commit_value(entry)?;
    let repo = entry
        .as_mapping()
        .and_then(|m| m.get(serde_yaml::Value::String("repo".into())))
        .map(|v| v.as_str().map(|s| s.trim().to_string()).unwrap_or_else(|| serde_yaml::to_string(v).unwrap_or_default().trim().to_string()));
    Some(describe_state(&raw, repo.as_deref(), check.entry_state(entry)?))
}

fn describe_state(raw: &str, repo: Option<&str>, state: State) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    m.insert("commit".into(), serde_json::Value::String(raw.to_string()));
    if let Some(r) = repo {
        m.insert("repo".into(), serde_json::Value::String(r.to_string()));
    }
    let status = match state {
        State::Malformed(_) => "malformed",
        State::Unchecked => "unchecked",
        State::Resolved(Lookup::Found { sha, subject }) => {
            m.insert("sha".into(), serde_json::Value::String(sha));
            m.insert("subject".into(), serde_json::Value::String(subject));
            "resolved"
        }
        State::Resolved(Lookup::Unknown) => "unknown",
        State::Resolved(Lookup::Ambiguous) => "ambiguous",
        State::Resolved(Lookup::NotACommit(_)) => "not-a-commit",
        State::RepoProblem(why) | State::RepoMissing(why) => {
            m.insert("problem".into(), serde_json::Value::String(why));
            "repo-unavailable"
        }
    };
    m.insert("status".into(), serde_json::Value::String(status.into()));
    serde_json::Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_is_seven_to_forty_hex() {
        assert_eq!(check_shape("ABCDEF1").unwrap(), "abcdef1");
        assert!(check_shape("abcdef").unwrap_err().contains("fewer than 7"));
        assert!(check_shape(&"a".repeat(41)).unwrap_err().contains("more than 40"));
        assert!(check_shape("abcdefg").unwrap_err().contains("not hexadecimal"));
        assert!(check_shape("").is_err());
    }

    #[test]
    fn a_hash_yaml_read_as_a_number_is_malformed_and_asks_for_quotes() {
        for (yaml, shown) in [("commit: 1234567", "1234567"), ("commit: 7666202e104", "7.666202e110")] {
            let v: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
            let raw = commit_value(&v).unwrap();
            assert_eq!(display_value(&raw), shown, "{yaml}");
            assert!(check_shape(&raw).unwrap_err().contains("quote it"), "{yaml}");
        }
        let v: serde_yaml::Value = serde_yaml::from_str("commit: 0012345").unwrap(); // leading zeros keep it a string
        assert_eq!(check_shape(&commit_value(&v).unwrap()).unwrap(), "0012345");
        let v: serde_yaml::Value = serde_yaml::from_str("ref: TC-1").unwrap();
        assert_eq!(commit_value(&v), None);
    }

    #[test]
    fn repo_shape_is_a_relative_directory_without_dotdot() {
        assert_eq!(check_repo_shape(" ./code/src/ ").unwrap(), "code/src");
        assert_eq!(check_repo_shape(".").unwrap(), ".");
        assert!(check_repo_shape("").unwrap_err().contains("empty"));
        assert!(check_repo_shape("/abs").unwrap_err().contains("absolute"));
        assert!(check_repo_shape("a/../b").unwrap_err().contains(".."));
        let v: serde_yaml::Value = serde_yaml::from_str("commit: abcdef1\nrepo: 12").unwrap();
        assert!(repo_field(&v).unwrap().unwrap_err().contains("not a directory path"));
        let v: serde_yaml::Value = serde_yaml::from_str("commit: abcdef1").unwrap();
        assert!(repo_field(&v).is_none());
    }

    #[test]
    fn without_a_repository_a_well_formed_hash_is_unchecked_and_counts() {
        let c = CommitCheck::default();
        assert_eq!(c.state("abcdef1"), State::Unchecked);
        assert!(c.resolves("abcdef1"));
        assert!(c.problem("abcdef1").is_none());
        assert!(!c.resolves("xyz"));
        assert!(c.problem("xyz").unwrap().contains("malformed"));
    }
}
