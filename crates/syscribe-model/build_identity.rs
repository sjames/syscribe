// The commit a build came from, read from the sources a build without `.git` can still have (GH #629,
// `ADR-SYS-CAPS-001`, `REQ-TRS-CAPS-003`). Shared by `build.rs` (which reads them) and the library (which exposes
// them as `syscribe_model::build_info::sources`, so they are tested like any other code). Plain std only: the build
// script has no dependencies.

/// A known commit and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    /// 40 lower-case hex digits.
    pub sha: String,
    /// Whether tracked files differed from the commit; `None` when the source cannot tell.
    pub dirty: Option<bool>,
    /// `git`, `env`, `cargo-vcs-info` or `archive`.
    pub source: &'static str,
}

/// `text`, trimmed and lower-cased, when it is a full 40-hex commit id.
pub fn full_sha(text: &str) -> Option<String> {
    let t = text.trim().to_ascii_lowercase();
    (t.len() == 40 && t.bytes().all(|b| b.is_ascii_hexdigit())).then_some(t)
}

/// `SYSCRIBE_BUILD_COMMIT` (set by the release workflow from `GITHUB_SHA`).
pub fn from_env(value: &str) -> Option<Ident> {
    Some(Ident { sha: full_sha(value)?, dirty: None, source: "env" })
}

/// `.cargo_vcs_info.json`, as `cargo package` writes it: `{"git": {"sha1": "<sha>", "dirty": true}, …}`; the
/// `dirty` key is absent for a clean tree.
pub fn from_cargo_vcs_info(text: &str) -> Option<Ident> {
    let sha = json_value_after(text, "\"sha1\"")?;
    let sha = full_sha(sha.trim_matches('"'))?;
    let dirty = json_value_after(text, "\"dirty\"").is_some_and(|v| v.starts_with("true"));
    Some(Ident { sha, dirty: Some(dirty), source: "cargo-vcs-info" })
}

/// The `export-subst` file `git archive` expands (`$Format:%H$`); unexpanded in a checkout.
pub fn from_archive(text: &str) -> Option<Ident> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    Some(Ident { sha: full_sha(line)?, dirty: None, source: "archive" })
}

/// `<version>+<sha8>[.dirty]`, or `<version>` when the commit is unknown (SemVer build metadata; `.dirty` because a
/// second `+` is invalid).
pub fn full_version(version: &str, ident: Option<&Ident>) -> String {
    match ident {
        None => version.to_string(),
        Some(i) => format!("{version}+{}{}", &i.sha[..8], if i.dirty == Some(true) { ".dirty" } else { "" }),
    }
}

/// The JSON value text after `key` and its colon (whitespace skipped), for the flat files read here.
fn json_value_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let rest = &text[text.find(key)? + key.len()..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let end = if let Some(stripped) = rest.strip_prefix('"') { stripped.find('"')? + 2 } else { rest.find([',', '}', '\n']).unwrap_or(rest.len()) };
    Some(rest[..end].trim())
}
