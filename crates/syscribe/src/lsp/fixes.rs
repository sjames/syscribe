//! Quick fixes for the common requirement findings (GH #384, `REQ-TRS-LSP-030`..`039`).
//!
//! | Finding | Action |
//! |---|---|
//! | `W001` | "Rephrase with shall": one word or phrase replaced, only when the normative text is one sentence |
//! | `W002`/`W305` | "Create draft TestCase": a new draft `TC-…` file verifying the requirement, scenario from `scaffold-gherkin` |
//! | `W300` | "Add `satisfies:` to …": an architecture element of a compatible `domain` (E313) |
//! | `W005` | "Set `derivedFrom:` …": a candidate parent, with the breakdown ADR the `E310` flow would set |
//! | `E310` | "Create proposed ADR … and set `breakdownAdr:`" (beside the existing per-ADR action) |
//! | unresolved reference | "Change to …" (the CLI's nearest-match suggestion) and "Create <Type> …" |
//! | id pattern | "Change id to …": the nearest valid id, every reference and the file name with it |
//! | status vocabulary | "Set status to …" |
//! | (refactor) | "Create child requirement" (`refactor.extract`) |
//!
//! Every action is a `WorkspaceEdit`; the server writes nothing (ADR-SYS-LSP-002/005). An action that
//! creates or renames a file uses `CreateFile`/`RenameFile` resource operations and is offered only to a
//! client that declares them (`workspace.workspaceEdit.resourceOperations`). Every action is **applied in
//! memory first** over the model as diagnostics see it (unsaved buffers laid over the saved files, and
//! the projection of the selected configuration, GH #383) and offered by its [`Check`]
//! (ADR-SYS-LSP-005): a quick fix only if the finding it answers is gone and no new finding appears; the
//! draft TestCase if nothing new appears (the `W002`/`W305` stays until it is activated); the child
//! refactor always, its title naming what it raises. An Information-level (`I…`) finding is never new:
//! it withholds no action and no title names it (GH #384). A file the action creates may carry the coverage
//! gaps every new element has until it is linked ([`GAPS_OF_A_NEW_ELEMENT`]). A client that resolves
//! `edit` through `codeAction/resolve` gets the candidates at once and each is checked when resolved
//! ([`resolve`]); any other client gets only the checked ones. Ids come from the `next-id` count (live
//! reservations skipped, nothing reserved), skeletons from `syscribe template` rendered as the skeleton
//! completion renders them with every tab stop empty, scenarios from `scaffold-gherkin`, and suggestions
//! from the CLI's nearest-match ranking (`suggest::nearest`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use tower_lsp::lsp_types::*;

use syscribe_model::element::RawElement;
use syscribe_model::projection::Selection;
use syscribe_model::resolver::{is_stable_id_type_name, Resolver, STABLE_ID_KINDS};
use syscribe_model::validator::{validate_with_config, Finding, Severity};

use super::keys::IdContext;
use super::store::LspStore;
use crate::query::type_label;

/// What the client lets an action do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Caps {
    /// `resourceOperations` includes `create`.
    pub create: bool,
    /// `resourceOperations` includes `rename`.
    pub rename: bool,
    /// `codeAction.disabledSupport`.
    pub disabled: bool,
    /// `codeAction.resolveSupport.properties` includes `edit`: the list is sent unverified and each
    /// action is verified, and its edit built, in `codeAction/resolve`.
    pub resolve: bool,
}

/// Warnings a newly created element has until it is linked into the model: an orphan requirement
/// (`W005`), an architecture element with no active test (`W104`), a definition not used yet (`W007`).
/// Allowed on the file an action creates, nowhere else.
pub(super) const GAPS_OF_A_NEW_ELEMENT: &[&str] = &["W005", "W104", "W007"];

/// The element kinds that may satisfy a requirement (the shapes `W300` credits, see the validator's `E313`).
const SATISFIER_TYPES: &[&str] = &[
    "PartDef", "Part", "InterfaceDef", "Interface", "ActionDef", "StateDef", "ConnectionDef", "Connection", "PortDef", "Port", "ItemDef",
    "Item", "AttributeDef", "Attribute", "Allocation", "FlowDef", "Flow",
];

/// At most this many candidates are tried for a "pick one" fix (`W300`, `W005`).
const MAX_CANDIDATES: usize = 3;

enum Change {
    Edit(PathBuf, Vec<TextEdit>),
    Create(PathBuf, String),
    Rename(PathBuf, PathBuf),
}

struct Plan {
    title: String,
    kind: CodeActionKind,
    preferred: bool,
    changes: Vec<Change>,
    /// The code of the finding on this document the action answers (`None` for a refactor).
    answers: Option<&'static str>,
    /// Offered disabled, with this reason (the client declared `disabledSupport`).
    disabled: Option<String>,
    /// How the in-memory check decides whether the action is offered.
    check: Check,
    /// For [`Check::Report`]: what applying it raises, named in the title.
    raises: Vec<String>,
}

/// How the in-memory check of an action decides (ADR-SYS-LSP-005).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    /// The finding it answers goes from the document and no finding is new.
    Strict,
    /// "Create draft TestCase": no finding is new; the `W002`/`W305` it is meant to clear may remain
    /// until the draft is written and activated.
    Draft,
    /// The "Create child requirement" refactor: always offered; the findings it raises are named in
    /// its title.
    Report,
}

impl Plan {
    fn fix(title: String, answers: &'static str, changes: Vec<Change>) -> Plan {
        Plan { title, kind: CodeActionKind::QUICKFIX, preferred: false, changes, answers: Some(answers), disabled: None, check: Check::Strict, raises: Vec::new() }
    }

    /// The title the client shows: for a [`Check::Report`] action, with what it raises.
    fn shown_title(&self) -> String {
        if self.raises.is_empty() {
            self.title.clone()
        } else {
            format!("{}; {}", self.title, self.raises.join("; "))
        }
    }
}

/// A finding applying an action adds.
struct NewFinding {
    code: &'static str,
    file: String,
    severity: Severity,
}

/// An action applied in memory: the findings of the result, the files it renamed (new → old path) and
/// the files it created.
struct Applied {
    after: Vec<Finding>,
    renamed: HashMap<String, String>,
    created: HashSet<String>,
}

/// What applying an action in memory does.
struct Outcome {
    /// The finding it answers is still on the document.
    remains: bool,
    /// The findings it adds (on a created file, the gaps of a new element excepted).
    new: Vec<NewFinding>,
}

/// The model the fixes are computed over.
struct Base<'a> {
    store: &'a LspStore,
    dirty: &'a [(PathBuf, String)],
    elements: Vec<RawElement>,
    resolver: Resolver,
    findings: Vec<Finding>,
    sel: Option<&'a Selection>,
    /// The qualified names of the projected elements, with a configuration selected.
    active: Option<HashSet<String>>,
    caps: Caps,
}

impl<'a> Base<'a> {
    fn new(store: &'a LspStore, dirty: &'a [(PathBuf, String)], sel: Option<&'a Selection>, caps: Caps) -> Base<'a> {
        let mut b = Self::unvalidated(store, dirty, sel, caps);
        // The diagnostics pass validated this overlay already: its findings are memoized (GH #429).
        let rv = store.revalidator();
        b.findings = match sel {
            None => rv.findings(&store.elements, &store.config, dirty).as_ref().clone(),
            Some(sel) => rv.projected_findings(&store.elements, &store.config, dirty, sel).as_ref().clone(),
        };
        b
    }

    /// The model without its findings yet (the caller validates it, possibly alongside other work).
    fn unvalidated(store: &'a LspStore, dirty: &'a [(PathBuf, String)], sel: Option<&'a Selection>, caps: Caps) -> Base<'a> {
        let elements = super::overlay::elements(store, dirty).into_owned();
        let resolver = Resolver::new(&elements);
        let active = sel.map(|s| syscribe_model::projection::project_raw(&elements, s).into_iter().map(|e| e.qualified_name).collect());
        Base { store, dirty, elements, resolver, findings: Vec::new(), sel, active, caps }
    }

    /// The findings of `elements`: of the whole model, or of the selected configuration's projection.
    fn validate(&self, elements: &[RawElement]) -> Vec<Finding> {
        match self.sel {
            None => validate_with_config(elements, &self.store.config).findings,
            Some(sel) => syscribe_model::projection::validate_projected(elements, &self.store.config, sel),
        }
    }

    /// The text of `path` as diagnostics see it: the unsaved buffer, else the file.
    fn text(&self, path: &Path) -> Option<String> {
        if let Some((_, t)) = self.dirty.iter().find(|(p, _)| p == path) {
            return Some(t.clone());
        }
        std::fs::read_to_string(path).ok()
    }

    /// An element a fix may name or edit: part of the selected configuration, and not imported.
    fn candidate(&self, e: &RawElement) -> bool {
        e.imported.is_none() && self.active.as_ref().is_none_or(|a| a.contains(&e.qualified_name))
    }

    fn ty(e: &RawElement) -> &'static str {
        e.frontmatter.element_type.as_ref().map(type_label).unwrap_or("")
    }

    fn of_type<'b>(&'b self, ty: &'b str) -> impl Iterator<Item = &'b RawElement> + 'b {
        self.elements.iter().filter(move |e| Self::ty(e) == ty)
    }

    fn rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.store.model_root).unwrap_or(p).display().to_string()
    }

    fn ids_for(&self, dir: &Path) -> IdContext {
        IdContext::over(&self.elements, &self.store.model_root, &dir.join("_new_.md"))
    }

    /// Apply `plan` in memory over the model as diagnostics see it and validate the result. Needs
    /// only the elements, not [`Base::findings`]. `None` when the edit does not apply to the files as
    /// they are.
    fn apply(&self, plan: &Plan) -> Option<Applied> {
        let mut files: BTreeMap<PathBuf, String> = self.dirty.iter().cloned().collect();
        let mut removed: HashSet<PathBuf> = HashSet::new();
        let mut renamed: HashMap<String, String> = HashMap::new();
        let mut created: HashSet<String> = HashSet::new();
        for c in &plan.changes {
            match c {
                Change::Edit(p, edits) => {
                    let t = files.get(p).cloned().or_else(|| std::fs::read_to_string(p).ok())?;
                    files.insert(p.clone(), super::ple_actions::apply(&t, edits));
                }
                Change::Create(p, t) => {
                    if p.exists() || files.contains_key(p) {
                        return None;
                    }
                    files.insert(p.clone(), t.clone());
                    created.insert(p.display().to_string());
                }
                Change::Rename(a, b) => {
                    if b.exists() || files.contains_key(b) {
                        return None;
                    }
                    let t = files.remove(a).or_else(|| std::fs::read_to_string(a).ok())?;
                    files.insert(b.clone(), t);
                    removed.insert(a.clone());
                    renamed.insert(b.display().to_string(), a.display().to_string());
                }
            }
        }
        let overlay: Vec<(PathBuf, String)> = files.into_iter().collect();
        let mut elements = super::overlay::elements(self.store, &overlay).into_owned();
        elements.retain(|e| !removed.contains(Path::new(&e.file_path)));
        Some(Applied { after: self.validate(&elements), renamed, created })
    }

    /// What `applied` does against [`Base::findings`]: whether the finding `plan` answers remains on
    /// `file`, and which findings are new (Information-level findings never count; on a created file,
    /// the [`GAPS_OF_A_NEW_ELEMENT`] warnings excepted).
    fn outcome(&self, plan: &Plan, applied: &Applied, file: &str) -> Outcome {
        let Applied { after, renamed, created } = applied;
        let file_of = |f: &Finding| renamed.get(&f.file).cloned().unwrap_or_else(|| f.file.clone());
        let remains = plan.answers.is_some_and(|code| after.iter().any(|f| f.code == code && file_of(f) == file));
        let before: HashSet<(&str, &str)> = self.findings.iter().map(|f| (f.code, f.file.as_str())).collect();
        let mut seen: HashSet<(&str, String)> = HashSet::new();
        let new = after
            .iter()
            .filter(|f| {
                let at = file_of(f);
                // An Information-level finding never withholds an action nor is named in a title (GH
                // #384 owner decision): it surfaces a fact, it fails nothing.
                !matches!(f.severity, Severity::Info)
                    && !before.contains(&(f.code, at.as_str()))
                    && !(created.contains(&f.file) && matches!(f.severity, Severity::Warning) && GAPS_OF_A_NEW_ELEMENT.contains(&f.code))
                    && seen.insert((f.code, at))
            })
            .map(|f| NewFinding { code: f.code, file: self.rel(Path::new(&f.file)), severity: f.severity.clone() })
            .collect();
        Outcome { remains, new }
    }

    /// Decide whether `plan` is offered, by its [`Check`]: `Err` with the reason it is not. A
    /// [`Check::Report`] action is always offered and gets what it raises for its title.
    fn judge(&self, plan: &mut Plan, file: &str) -> Result<(), String> {
        if plan.disabled.is_some() {
            return Ok(());
        }
        let applied = self.apply(plan);
        self.judge_applied(plan, applied.as_ref(), file)
    }

    /// [`Base::judge`] with `plan` already applied ([`Base::apply`]).
    fn judge_applied(&self, plan: &mut Plan, applied: Option<&Applied>, file: &str) -> Result<(), String> {
        let Some(applied) = applied else {
            return Err("The edit no longer applies to the files as they are; ask for the actions again.".to_string());
        };
        let out = self.outcome(plan, applied, file);
        let new = || out.new.iter().map(|f| format!("{} on {}", f.code, f.file)).collect::<Vec<_>>().join(", ");
        match plan.check {
            Check::Strict if out.remains => Err(format!(
                "Applied in memory, it leaves {} on this file{}.",
                plan.answers.unwrap_or("its finding"),
                if out.new.is_empty() { String::new() } else { format!(" and raises {}", new()) }
            )),
            Check::Strict | Check::Draft if !out.new.is_empty() => Err(format!("Applied in memory, it raises {}.", new())),
            Check::Strict | Check::Draft => Ok(()),
            Check::Report => {
                plan.raises = describe(&out.new, &self.rel(Path::new(file)));
                Ok(())
            }
        }
    }
}

/// How a title names the findings an action raises: the coverage a new parent owes in words, any
/// other finding by its code and file.
fn describe(new: &[NewFinding], file: &str) -> Vec<String> {
    new.iter()
        .map(|f| {
            let here = f.file == file;
            match f.code {
                "W305" if here => "the parent will need an integration-level test (W305)".to_string(),
                "E312" if here => "the parent may no longer be satisfied directly: move its satisfies: links to the child (E312)".to_string(),
                _ => {
                    let what = if matches!(f.severity, Severity::Error) { "error" } else { "warning" };
                    format!("raises {what} {} on {}", f.code, if here { "the parent".to_string() } else { f.file.clone() })
                }
            }
        })
        .collect()
}

// ── Text helpers ──────────────────────────────────────────────────────────────────────────

fn split_lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

/// The line of the closing `---` of the frontmatter.
fn fm_close(lines: &[&str]) -> Option<usize> {
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return None;
    }
    lines.iter().enumerate().skip(1).find(|(_, l)| l.trim_end() == "---").map(|(i, _)| i)
}

/// The frontmatter line of the top-level `key:`.
fn key_line(lines: &[&str], close: usize, key: &str) -> Option<usize> {
    (1..close).find(|&i| lines[i].strip_prefix(key).is_some_and(|r| r.starts_with(':')))
}

/// The first line after `start` that is not part of its block (an indented or empty line is).
fn block_end(lines: &[&str], close: usize, start: usize) -> usize {
    (start + 1..close).find(|&i| !lines[i].is_empty() && !lines[i].starts_with(char::is_whitespace)).unwrap_or(close)
}

fn insert_at(line: usize, text: &str) -> TextEdit {
    TextEdit { range: Range::new(Position::new(line as u32, 0), Position::new(line as u32, 0)), new_text: format!("{text}\n") }
}

fn span(line: usize, a: usize, b: usize) -> Range {
    Range::new(Position::new(line as u32, a as u32), Position::new(line as u32, b as u32))
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// The value of a `key: value` line without a trailing comment, and its character span.
fn value_span(line: &str, key: &str) -> (String, usize, usize) {
    let after = &line[key.len() + 1..];
    let lead = after.len() - after.trim_start().len();
    let core = after.trim_start();
    let core = match core.find(" #") {
        Some(p) => &core[..p],
        None => core,
    };
    let core = core.trim_end();
    let start = char_len(&line[..key.len() + 1 + lead]);
    (core.to_string(), start, start + char_len(core))
}

/// Edits adding `value` to the list `key:` of a document: a new `key: [value]` line, an entry of an
/// inline or block list, or a scalar turned into a list.
fn add_to_list(text: &str, key: &str, value: &str) -> Option<Vec<TextEdit>> {
    let lines = split_lines(text);
    let close = fm_close(&lines)?;
    let Some(i) = key_line(&lines, close, key) else { return Some(vec![insert_at(close, &format!("{key}: [{value}]"))]) };
    let (v, a, b) = value_span(lines[i], key);
    if v.is_empty() {
        let end = block_end(&lines, close, i);
        let indent = (i + 1..end)
            .find(|&j| lines[j].trim_start().starts_with('-'))
            .map(|j| lines[j][..lines[j].len() - lines[j].trim_start().len()].to_string())
            .unwrap_or_else(|| "  ".to_string());
        // After the last entry, before any trailing blank line of the block.
        let at = (i + 1..end).rev().find(|&j| !lines[j].trim().is_empty()).map(|j| j + 1).unwrap_or(i + 1);
        return Some(vec![insert_at(at, &format!("{indent}- {value}"))]);
    }
    if v.starts_with('[') && v.ends_with(']') {
        let inner = v[1..v.len() - 1].trim();
        let at = b - 1;
        let new_text = if inner.is_empty() { value.to_string() } else { format!(", {value}") };
        return Some(vec![TextEdit { range: span(i, at, at), new_text }]);
    }
    Some(vec![TextEdit { range: span(i, a, b), new_text: format!("[{v}, {value}]") }])
}

/// An edit setting the scalar `key:` of a document to `value`.
fn set_scalar(text: &str, key: &str, value: &str) -> Option<TextEdit> {
    let lines = split_lines(text);
    let close = fm_close(&lines)?;
    match key_line(&lines, close, key) {
        Some(i) => {
            let (_, a, b) = value_span(lines[i], key);
            let a = a.min(b);
            // `key:value` with no space: put one in.
            let new_text = if a == char_len(key) + 1 { format!(" {value}") } else { value.to_string() };
            Some(TextEdit { range: span(i, a, b), new_text })
        }
        None => Some(insert_at(close, &format!("{key}: {value}"))),
    }
}

/// `text` (a whole new document) with the top-level `key:` (and its indented block, and a commented
/// example of it) replaced by `lines`, or `lines` added before the closing `---`.
fn put_key(text: &str, key: &str, new: &[String]) -> String {
    let lines = split_lines(text);
    let Some(close) = fm_close(&lines) else { return text.to_string() };
    let commented = |l: &str| {
        let t = l.trim_start_matches('#').trim_start();
        l.starts_with('#') && t.strip_prefix(key).is_some_and(|r| r.starts_with(':'))
    };
    let mut out: Vec<String> = Vec::new();
    let mut placed = false;
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if i > 0 && i < close && (l.strip_prefix(key).is_some_and(|r| r.starts_with(':')) || commented(l)) {
            let is_comment = commented(l);
            // Skip the key's block: indented lines (or, for a comment, `#   ` continuation lines).
            let mut j = i + 1;
            while j < close && (if is_comment { lines[j].starts_with("#  ") } else { lines[j].starts_with(char::is_whitespace) && !lines[j].trim().is_empty() }) {
                j += 1;
            }
            if !is_comment && !placed {
                out.extend(new.iter().cloned());
                placed = true;
            }
            i = j;
            continue;
        }
        if i == close && !placed {
            out.extend(new.iter().cloned());
            placed = true;
        }
        out.push(l.to_string());
        i += 1;
    }
    out.join("\n")
}

/// A YAML double-quoted scalar.
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The single-quoted segments of a finding message, in order.
fn quoted(msg: &str) -> Vec<&str> {
    msg.split('\'').skip(1).step_by(2).collect()
}

fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// The id prefix of a numeric stable id (`REQ-FX-003` → `REQ-FX`).
fn area_of_id(id: &str) -> Option<&str> {
    let (a, n) = id.rsplit_once('-')?;
    n.bytes().all(|b| b.is_ascii_digit()).then_some(a)
}

/// The id prefix a `prefix` element answering `id` gets: `id`'s category segments after `prefix`
/// (`REQ-TRS-LSP-014`, `TC` → `TC-TRS-LSP`; `STK-SCHED-001` → `TC-SCHED`; `REQ-001` → `TC`).
fn counterpart_area(id: &str, prefix: &str) -> String {
    let segs: Vec<&str> = area_of_id(id).unwrap_or(id).split('-').collect();
    let mut out = vec![prefix];
    out.extend(segs.iter().skip(1));
    out.join("-")
}

/// The directory most of `paths` are in.
fn most_common_dir<'b>(paths: impl Iterator<Item = &'b str>) -> Option<PathBuf> {
    let mut count: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for p in paths {
        if let Some(d) = Path::new(p).parent() {
            *count.entry(d.to_path_buf()).or_default() += 1;
        }
    }
    count.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(d, _)| d)
}

fn dir_of(e: &RawElement) -> PathBuf {
    Path::new(&e.file_path).parent().map(Path::to_path_buf).unwrap_or_default()
}

/// A skeleton of `ty` for the new file `file` (with `syscribe template`'s placeholder id replaced as the
/// skeleton completion replaces it), every tab stop left empty.
fn skeleton_text(base: &Base<'_>, ty: &str, file: &Path) -> Option<String> {
    let ids = IdContext::over(&base.elements, &base.store.model_root, file);
    Some(super::keys::plain(&super::keys::skeleton(&ids, ty, file)?))
}

// ── Shared pieces of several fixes ───────────────────────────────────────────────────────

/// A new proposed ADR named `name`: its id, its file (in the directory holding most ADRs, else `near`)
/// and its text.
fn new_adr(base: &Base<'_>, near: &Path, name: &str) -> Option<(String, PathBuf, String)> {
    let dir = most_common_dir(base.of_type("ADR").map(|e| e.file_path.as_str())).unwrap_or_else(|| near.to_path_buf());
    let ids = base.ids_for(&dir);
    let area = ids.area_of("ADR").unwrap_or_else(|| "ADR".to_string());
    let id = ids.next_in(&area);
    let file = dir.join(format!("{id}.md"));
    let text = skeleton_text(base, "ADR", &file)?;
    let text = put_key(&text, "id", &[format!("id: {id}")]);
    let text = put_key(&text, "name", &[format!("name: {}", quote(name))]);
    let text = put_key(&text, "status", &["status: proposed".to_string()]);
    Some((id, file, text))
}

/// Which ADR a new child of `parent` names as `breakdownAdr:`.
enum AdrChoice {
    /// The one most of `parent`'s children already name, or the model's single accepted ADR.
    Existing(String),
    /// A new proposed ADR (the client can create files).
    New,
}

fn breakdown_adr_for(base: &Base<'_>, parent: &RawElement) -> Option<AdrChoice> {
    let mut used: BTreeMap<String, usize> = BTreeMap::new();
    for c in base.of_type("Requirement") {
        let names_parent = c.frontmatter.derived_from.iter().flatten().any(|d| base.resolver.resolve_ref(&base.elements, d).is_some_and(|t| t.qualified_name == parent.qualified_name));
        if let (true, Some(adr)) = (names_parent, &c.frontmatter.breakdown_adr) {
            *used.entry(adr.clone()).or_default() += 1;
        }
    }
    if let Some((adr, _)) = used.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))) {
        return Some(AdrChoice::Existing(adr));
    }
    let accepted: Vec<&RawElement> = base.of_type("ADR").filter(|a| a.frontmatter.status.as_deref() == Some("accepted") && base.candidate(a)).collect();
    if let [one] = accepted.as_slice() {
        return Some(AdrChoice::Existing(label(one)));
    }
    base.caps.create.then_some(AdrChoice::New)
}

/// `(the ADR to name, its title text, the changes creating it)` for a breakdown of `parent`.
fn resolve_adr(base: &Base<'_>, parent: &RawElement, near: &Path) -> Option<(String, String, Vec<Change>)> {
    match breakdown_adr_for(base, parent)? {
        AdrChoice::Existing(a) => Some((a.clone(), format!("breakdownAdr: {a}"), Vec::new())),
        AdrChoice::New => {
            let (id, file, text) = new_adr(base, near, &format!("Breakdown of {}", label(parent)))?;
            let title = format!("a new proposed ADR {id} ({}) as breakdownAdr", base.rel(&file));
            Some((id, title, vec![Change::Create(file, text)]))
        }
    }
}

// ── W001 ──────────────────────────────────────────────────────────────────────────────────

/// A word of the normative text: its line, its character span and its text.
#[derive(Clone)]
struct Word {
    line: usize,
    a: usize,
    b: usize,
    text: String,
}

fn words_of(lines: &[(usize, &str)]) -> Vec<Word> {
    let mut out = Vec::new();
    for (line, l) in lines {
        let cs: Vec<char> = l.chars().collect();
        let mut i = 0;
        while i < cs.len() {
            if cs[i].is_alphabetic() {
                let a = i;
                while i < cs.len() && (cs[i].is_alphabetic() || cs[i] == '\'') {
                    i += 1;
                }
                out.push(Word { line: *line, a, b: i, text: cs[a..i].iter().collect() });
            } else {
                i += 1;
            }
        }
    }
    out
}

/// The verb of a third person singular present (`responds` → `respond`, `carries` → `carry`).
fn base_form(w: &str) -> String {
    let n = w.len();
    if w.ends_with("ies") && n > 4 {
        format!("{}y", &w[..n - 3])
    } else if ["sses", "shes", "ches", "xes", "zes", "oes"].iter().any(|s| w.ends_with(s)) {
        w[..n - 2].to_string()
    } else {
        w[..n - 1].to_string()
    }
}

/// The replacement that puts "shall" into one sentence: `(first word, last word, new text)`.
fn shall_rewrite(words: &[Word]) -> Option<(usize, usize, String)> {
    let lower: Vec<String> = words.iter().map(|w| w.text.to_lowercase()).collect();
    let phrase = |at: usize, p: &[&str]| p.iter().enumerate().all(|(k, x)| lower.get(at + k).map(String::as_str) == Some(*x)) && (0..p.len()).all(|k| words[at + k].line == words[at].line);
    // 1. A modal or a "needs to" phrase becomes "shall"; 2. "does not" becomes "shall not";
    // 3. "is (not)" / "are (not)" becomes "shall (not) be".
    let rules: &[(&[&str], &str)] = &[
        (&["is", "required", "to"], "shall"),
        (&["are", "required", "to"], "shall"),
        (&["needs", "to"], "shall"),
        (&["need", "to"], "shall"),
        (&["has", "to"], "shall"),
        (&["have", "to"], "shall"),
        (&["must"], "shall"),
        (&["will"], "shall"),
        (&["should"], "shall"),
        (&["does", "not"], "shall not"),
        (&["do", "not"], "shall not"),
        (&["is", "not"], "shall not be"),
        (&["are", "not"], "shall not be"),
        (&["is"], "shall be"),
        (&["are"], "shall be"),
    ];
    for (p, new) in rules {
        if let Some(at) = (0..words.len()).find(|&at| phrase(at, p)) {
            return Some((at, at + p.len() - 1, new.to_string()));
        }
    }
    // 4. "<Determiner> <noun…> <verb>s …": the first word after the subject ending in a third person
    // `s` (no plural before it) becomes "shall <verb>".
    const DET: &[&str] = &["the", "a", "an", "each", "every", "this", "that"];
    if !DET.contains(&lower.first()?.as_str()) {
        return None;
    }
    for k in 2..lower.len().min(6) {
        let w = &lower[k];
        let verb = w.len() > 3 && w.ends_with('s') && !["ss", "us", "is"].iter().any(|s| w.ends_with(s)) && words[k].text.chars().all(|c| c.is_lowercase());
        if verb {
            if lower[1..k].iter().any(|x| x.ends_with('s')) {
                return None;
            }
            return Some((k, k, format!("shall {}", base_form(&words[k].text))));
        }
    }
    None
}

fn w001(base: &Base<'_>, path: &Path, text: &str) -> Option<Plan> {
    let lines = split_lines(text);
    let close = fm_close(&lines)?;
    // The normative text, as `W001` reads it: the body up to its first heading.
    let mut body: Vec<(usize, &str)> = Vec::new();
    for (i, l) in lines.iter().enumerate().skip(close + 1) {
        if (l.starts_with("## ") || l.starts_with("# ")) && !body.is_empty() {
            break;
        }
        body.push((i, *l));
    }
    while body.first().is_some_and(|(_, l)| l.trim().is_empty()) {
        body.remove(0);
    }
    while body.last().is_some_and(|(_, l)| l.trim().is_empty()) {
        body.pop();
    }
    let guideline = || {
        base.caps.disabled.then(|| Plan {
            title: "Rephrase with \"shall\"".to_string(),
            kind: CodeActionKind::QUICKFIX,
            preferred: false,
            changes: Vec::new(),
            answers: Some("W001"),
            check: Check::Strict,
            raises: Vec::new(),
            disabled: Some(
                "State each obligation as \"<subject> shall <verb> …\" (W001). The text is not a single sentence, so the server does not choose where \"shall\" goes."
                    .to_string(),
            ),
        })
    };
    // One sentence: one paragraph, no list, table, fence or comment, one terminator, at the end.
    let joined: String = body.iter().map(|(_, l)| l.trim()).collect::<Vec<_>>().join(" ");
    let structured = body.iter().any(|(_, l)| {
        let t = l.trim_start();
        t.is_empty() || t.starts_with(['-', '*', '|', '>', '<', '#']) || t.starts_with("```") || t.split_once(". ").is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
    });
    let cs: Vec<char> = joined.chars().collect();
    let terminators = (0..cs.len()).filter(|&i| matches!(cs[i], '.' | '!' | '?') && cs.get(i + 1).is_none_or(|c| c.is_whitespace())).count();
    let single = !joined.is_empty() && !structured && terminators == 1 && matches!(cs.last(), Some('.' | '!' | '?'));
    if !single {
        return guideline();
    }
    let words = words_of(&body);
    let Some((first, last, new)) = shall_rewrite(&words) else { return guideline() };
    if words[first].line != words[last].line {
        return guideline();
    }
    let edit = TextEdit { range: span(words[first].line, words[first].a, words[last].b), new_text: new.clone() };
    let after = super::ple_actions::apply(text, std::slice::from_ref(&edit));
    let sentence: String = split_lines(&after)[body[0].0..=body[body.len() - 1].0].iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
    let shown = if char_len(&sentence) > 90 { format!("{}…", sentence.chars().take(89).collect::<String>()) } else { sentence };
    let mut plan = Plan::fix(format!("Rephrase with \"shall\": \"{shown}\""), "W001", vec![Change::Edit(path.to_path_buf(), vec![edit])]);
    plan.preferred = true;
    Some(plan)
}

// ── W002 / W305 ───────────────────────────────────────────────────────────────────────────

/// The `testLevel` of a TestCase for `req`: an integration level (L3–L5) for a parent (`W305`), a leaf
/// level otherwise; `analysis` is a formal proof (L3), `demonstration` and `asilLevel: D` need the
/// hardware (L5).
fn level_for(req: &RawElement, parent: bool) -> &'static str {
    let fm = &req.frontmatter;
    if fm.asil_level.as_deref() == Some("D") || fm.verification_method.as_deref() == Some("demonstration") {
        return "L5";
    }
    match (fm.verification_method.as_deref(), parent) {
        (Some("analysis"), _) => "L3",
        (_, true) => "L4",
        (_, false) => "L1",
    }
}

/// Where a TestCase for `req` goes: beside the TestCases verifying `req`'s sibling requirements, else
/// those of its id prefix, else the model's TestCases, else beside `req`.
fn tc_home(base: &Base<'_>, req: &RawElement, area: &str) -> PathBuf {
    let rdir = dir_of(req);
    let tcs: Vec<&RawElement> = base.of_type("TestCase").collect();
    let near = tcs.iter().filter(|t| {
        t.frontmatter.verifies.iter().flatten().any(|v| base.resolver.resolve_ref(&base.elements, v).is_some_and(|r| dir_of(r) == rdir))
    });
    most_common_dir(near.map(|t| t.file_path.as_str()))
        .or_else(|| most_common_dir(tcs.iter().filter(|t| t.frontmatter.id.as_deref().is_some_and(|i| i.starts_with(&format!("{area}-")))).map(|t| t.file_path.as_str())))
        .or_else(|| most_common_dir(tcs.iter().map(|t| t.file_path.as_str())))
        .unwrap_or(rdir)
}

fn create_test(base: &Base<'_>, req: &RawElement, code: &'static str) -> Option<Plan> {
    let req_id = req.frontmatter.id.as_deref()?;
    let level = level_for(req, code == "W305");
    let area = counterpart_area(req_id, "TC");
    let dir = tc_home(base, req, &area);
    let id = base.ids_for(&dir).next_in(&area);
    let file = dir.join(format!("{id}.md"));
    let req_name = req.frontmatter.name.clone().unwrap_or_else(|| req_id.to_string());
    let text = skeleton_text(base, "TestCase", &file)?;
    let text = put_key(&text, "id", &[format!("id: {id}")]);
    let text = put_key(&text, "name", &[format!("name: {}", quote(&format!("Verify {req_id}: {req_name}")))]);
    // Draft: the scenario is a stub until someone writes it (GH #384 owner decision), so the
    // `W002`/`W305` it answers stays until the test case is activated (`Check::Draft`).
    let text = put_key(&text, "status", &["status: draft".to_string()]);
    let text = put_key(&text, "testLevel", &[format!("testLevel: {level}")]);
    let text = put_key(&text, "verifies", &["verifies:".to_string(), format!("  - {req_id}")]);
    // The scenario skeleton of `scaffold-gherkin`, in place of the template's example block.
    let block = crate::scaffold::gherkin_block(&req_name, &[&format!("{req_id} is met")]);
    let text = match (text.find("```gherkin"), text.find("```gherkin").and_then(|a| text[a + 3..].find("```").map(|b| a + 3 + b + 3))) {
        (Some(a), Some(b)) => format!("{}{}{}", &text[..a], block.trim_end_matches('\n'), &text[b..]),
        _ => format!("{}\n{block}", text.trim_end()),
    };
    let title = format!("Create draft TestCase {id} ({level}) verifying {req_id}: new file {}; activate it when written", base.rel(&file));
    let mut plan = Plan::fix(title, code, vec![Change::Create(file, text)]);
    plan.preferred = true;
    plan.check = Check::Draft;
    Some(plan)
}

// ── W300 ──────────────────────────────────────────────────────────────────────────────────

fn words(s: &str) -> HashSet<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3).map(str::to_lowercase).collect()
}

fn add_satisfies(base: &Base<'_>, req: &RawElement) -> Vec<Plan> {
    let Some(req_id) = req.frontmatter.id.clone() else { return Vec::new() };
    let req_domain = req.frontmatter.req_domain.as_deref().unwrap_or("system");
    // The requirements that share a parent with `req`: an element satisfying one of them is a likely home.
    let parents: HashSet<String> = req.frontmatter.derived_from.iter().flatten().filter_map(|d| base.resolver.resolve_ref(&base.elements, d)).map(|p| p.qualified_name.clone()).collect();
    let siblings: HashSet<String> = base
        .of_type("Requirement")
        .filter(|r| r.qualified_name != req.qualified_name)
        .filter(|r| r.frontmatter.derived_from.iter().flatten().any(|d| base.resolver.resolve_ref(&base.elements, d).is_some_and(|p| parents.contains(&p.qualified_name))))
        .map(|r| r.qualified_name.clone())
        .collect();
    let req_words = words(req.frontmatter.name.as_deref().unwrap_or(""));
    let req_tags: HashSet<&String> = req.frontmatter.tags.iter().flatten().collect();
    let mut scored: Vec<(usize, &RawElement)> = base
        .elements
        .iter()
        .filter(|e| SATISFIER_TYPES.contains(&Base::ty(e)) && base.candidate(e))
        .filter(|e| {
            let d = e.frontmatter.domain.as_deref().unwrap_or("system");
            d == "system" || req_domain == "system" || d == req_domain
        })
        .map(|e| {
            let sat = e.frontmatter.satisfies.iter().flatten().filter_map(|s| base.resolver.resolve_ref(&base.elements, s)).any(|t| siblings.contains(&t.qualified_name));
            let exact = e.frontmatter.domain.as_deref() == Some(req_domain);
            let tags = e.frontmatter.tags.iter().flatten().filter(|t| req_tags.contains(t)).count();
            let name = words(e.frontmatter.name.as_deref().unwrap_or(&e.qualified_name)).intersection(&req_words).count();
            (4 * usize::from(sat) + 2 * usize::from(exact) + tags + name, e)
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.qualified_name.cmp(&b.1.qualified_name)));
    let mut out = Vec::new();
    for (_, e) in scored.into_iter().take(MAX_CANDIDATES) {
        let path = PathBuf::from(&e.file_path);
        let Some(text) = base.text(&path) else { continue };
        let Some(edits) = add_to_list(&text, "satisfies", &req_id) else { continue };
        let domain = e.frontmatter.domain.as_deref().map(|d| format!(", domain {d}")).unwrap_or_default();
        let title = format!("Add `satisfies: {req_id}` to {} ({}{domain}): edits {}", e.qualified_name, Base::ty(e), base.rel(&path));
        out.push(Plan::fix(title, "W300", vec![Change::Edit(path, edits)]));
    }
    out
}

// ── W005 ──────────────────────────────────────────────────────────────────────────────────

fn set_parent(base: &Base<'_>, path: &Path, text: &str, req: &RawElement) -> Vec<Plan> {
    let Some(req_id) = req.frontmatter.id.as_deref() else { return Vec::new() };
    let reqs: Vec<&RawElement> = base.of_type("Requirement").filter(|r| r.frontmatter.id.is_some()).collect();
    let parent_of = |r: &RawElement| -> Vec<String> {
        r.frontmatter.derived_from.iter().flatten().filter_map(|d| base.resolver.resolve_ref(&base.elements, d)).map(|p| p.qualified_name.clone()).collect()
    };
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    for r in &reqs {
        for p in parent_of(r) {
            children.entry(p).or_default().push(r.qualified_name.clone());
        }
    }
    // `req` and everything below it (a parent there would be a cycle), and every requirement some
    // element satisfies (a parent may not be satisfied, `E312`).
    let mut below: HashSet<String> = HashSet::new();
    let mut todo = vec![req.qualified_name.clone()];
    while let Some(q) = todo.pop() {
        if below.insert(q.clone()) {
            todo.extend(children.get(&q).cloned().unwrap_or_default());
        }
    }
    let satisfied: HashSet<String> = base
        .elements
        .iter()
        .flat_map(|e| e.frontmatter.satisfies.iter().flatten())
        .filter_map(|s| base.resolver.resolve_ref(&base.elements, s))
        .map(|t| t.qualified_name.clone())
        .collect();
    let my_segs: Vec<&str> = area_of_id(req_id).unwrap_or(req_id).split('-').collect();
    let my_dir = dir_of(req);
    let mut scored: Vec<(usize, &RawElement)> = reqs
        .iter()
        .filter(|r| !below.contains(&r.qualified_name) && !satisfied.contains(&r.qualified_name) && base.candidate(r))
        .map(|r| {
            let segs: Vec<&str> = r.frontmatter.id.as_deref().and_then(area_of_id).unwrap_or("").split('-').collect();
            let shared = my_segs.iter().zip(&segs).skip(1).take_while(|(a, b)| a == b).count();
            let parent = children.contains_key(&r.qualified_name);
            let same_domain = r.frontmatter.req_domain == req.frontmatter.req_domain;
            (3 * usize::from(dir_of(r) == my_dir) + 2 * shared + 2 * usize::from(parent) + usize::from(same_domain), *r)
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.qualified_name.cmp(&b.1.qualified_name)));
    let mut out = Vec::new();
    for (_, p) in scored.into_iter().take(MAX_CANDIDATES) {
        let pid = label(p);
        let Some(mut edits) = add_to_list(text, "derivedFrom", &pid) else { continue };
        let mut changes = Vec::new();
        let mut title = format!("Set derivedFrom: {pid} ({})", p.frontmatter.name.as_deref().unwrap_or(&p.qualified_name));
        if req.frontmatter.breakdown_adr.is_none() {
            let Some((adr, adr_title, create)) = resolve_adr(base, p, &dir_of(req)) else { continue };
            let lines = split_lines(text);
            let Some(close) = fm_close(&lines) else { continue };
            edits.push(insert_at(close, &format!("breakdownAdr: {adr}")));
            title.push_str(&format!(" and {adr_title}"));
            changes.extend(create);
        }
        changes.insert(0, Change::Edit(path.to_path_buf(), edits));
        out.push(Plan::fix(title, "W005", changes));
    }
    out
}

// ── E310 ──────────────────────────────────────────────────────────────────────────────────

fn create_adr(base: &Base<'_>, path: &Path, text: &str, req: &RawElement) -> Option<Plan> {
    if !base.caps.create {
        return None;
    }
    let parents: Vec<String> = req.frontmatter.derived_from.clone().unwrap_or_default();
    let (id, file, adr_text) = new_adr(base, &dir_of(req), &format!("Breakdown of {}", parents.join(", ")))?;
    let lines = split_lines(text);
    let close = fm_close(&lines)?;
    let title = format!("Create proposed ADR {id} ({}) and set breakdownAdr: {id}", base.rel(&file));
    Some(Plan::fix(title, "E310", vec![Change::Edit(path.to_path_buf(), vec![insert_at(close, &format!("breakdownAdr: {id}"))]), Change::Create(file, adr_text)]))
}

// ── Unresolved references ─────────────────────────────────────────────────────────────────

/// What an unresolved reference of a field must name.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Requirement,
    Adr,
    /// The holder's own type (`supertype:`, `subsets:`, …).
    Same,
    /// The holder's definition (`typedBy:` of a `Part` → `PartDef`).
    Def,
    /// Any element (`allocatedTo:`, `blockedBy:`): suggested, never created.
    Any,
}

const UNRESOLVED: &[(&str, &[&str], Target)] = &[
    ("E102", &["verifies"], Target::Requirement),
    ("E103", &["derivedFrom"], Target::Requirement),
    ("E110", &["supertype"], Target::Same),
    ("E111", &["typedBy"], Target::Def),
    ("E112", &["subsets", "references", "crosses"], Target::Same),
    ("E113", &["redefines"], Target::Same),
    ("E114", &["satisfies"], Target::Requirement),
    ("E311", &["breakdownAdr"], Target::Adr),
    ("E502", &["allocatedFrom"], Target::Any),
    ("E503", &["allocatedTo"], Target::Any),
    ("E714", &["achieves"], Target::Requirement),
    ("E720", &["blockedBy"], Target::Any),
];

/// Where `token` is written under one of `fields`: `(line, start, end)`.
fn locate(text: &str, fields: &[&str], token: &str) -> Option<(usize, usize, usize)> {
    let lines = split_lines(text);
    let close = fm_close(&lines)?;
    for f in fields {
        let Some(i) = key_line(&lines, close, f) else { continue };
        for j in i..block_end(&lines, close, i) {
            let cs: Vec<char> = lines[j].chars().collect();
            let t: Vec<char> = token.chars().collect();
            let from = if j == i { f.len() + 1 } else { 0 };
            for a in from..cs.len() {
                if cs[a..].starts_with(&t) {
                    let b = a + t.len();
                    let before = a == 0 || !super::is_tok_char(cs[a - 1]);
                    let after = b >= cs.len() || !super::is_tok_char(cs[b]);
                    if before && after {
                        return Some((j, a, b));
                    }
                }
            }
        }
    }
    None
}

fn target_type(t: Target, holder: &str) -> Option<String> {
    match t {
        Target::Requirement => Some("Requirement".to_string()),
        Target::Adr => Some("ADR".to_string()),
        Target::Same => Some(holder.to_string()),
        Target::Def if holder.ends_with("Def") => Some(holder.to_string()),
        Target::Def => Some(format!("{holder}Def")),
        Target::Any => None,
    }
}

/// Where a new `ty` element named `x` goes: beside the elements of its id prefix, else the most used
/// directory of its type, else beside the holder; a qualified name gives its own path.
fn home_for(base: &Base<'_>, ty: &str, x: &str, holder: &RawElement) -> Option<PathBuf> {
    if is_stable_id_type_name(ty) {
        if x.contains("::") || x.contains('/') {
            return None;
        }
        let dir = area_of_id(x)
            .and_then(|area| most_common_dir(base.of_type(ty).filter(|e| e.frontmatter.id.as_deref().is_some_and(|i| i.starts_with(&format!("{area}-")))).map(|e| e.file_path.as_str())))
            .or_else(|| most_common_dir(base.of_type(ty).map(|e| e.file_path.as_str())))
            .unwrap_or_else(|| dir_of(holder));
        return Some(dir.join(format!("{x}.md")));
    }
    let segs: Vec<&str> = x.split("::").collect();
    if !segs.iter().all(|s| super::keys::is_basic_name(s)) {
        return None;
    }
    let (last, pkgs) = segs.split_last()?;
    let dir = if pkgs.is_empty() { dir_of(holder) } else { pkgs.iter().fold(base.store.model_root.clone(), |d, s| d.join(s)) };
    Some(dir.join(format!("{last}.md")))
}

fn unresolved(base: &Base<'_>, path: &Path, text: &str, holder: &RawElement, f: &Finding) -> Vec<Plan> {
    let Some((_, fields, target)) = UNRESOLVED.iter().find(|(c, _, _)| *c == f.code) else { return Vec::new() };
    let code = f.code;
    if code == "E311" && !f.message.contains("cannot be resolved") {
        return Vec::new();
    }
    let Some(bad) = quoted(&f.message).first().map(|s| s.to_string()) else { return Vec::new() };
    let Some((line, a, b)) = locate(text, fields, &bad) else { return Vec::new() };
    let holder_ty = Base::ty(holder);
    let ty = target_type(*target, holder_ty);
    let mut out = Vec::new();
    // "Did you mean": the nearest ids (or qualified names, for a qualified reference) of the expected type.
    let by_qname = bad.contains("::");
    let pool: Vec<(String, &RawElement)> = base
        .elements
        .iter()
        .filter(|e| ty.as_deref().is_none_or(|t| Base::ty(e) == t) && base.candidate(e) && e.qualified_name != holder.qualified_name)
        .map(|e| (if by_qname { e.qualified_name.clone() } else { label(e) }, e))
        .filter(|(l, _)| !l.is_empty())
        .collect();
    let near = crate::suggest::nearest(&bad, pool.iter().map(|(l, _)| l.as_str()), 3);
    for (k, s) in near.iter().enumerate() {
        let e = pool.iter().find(|(l, _)| l == s).map(|(_, e)| *e);
        let what = e.map(|e| format!(" ({} {})", Base::ty(e), e.frontmatter.name.as_deref().map(quote).unwrap_or_default())).unwrap_or_default();
        let mut plan = Plan::fix(format!("Did you mean '{s}'? Change the reference{what}"), code, vec![Change::Edit(path.to_path_buf(), vec![TextEdit { range: span(line, a, b), new_text: s.to_string() }])]);
        plan.preferred = k == 0;
        out.push(plan);
    }
    // "Create <Type> X": a skeleton of the expected type, named or identified as written.
    if let (true, Some(ty)) = (base.caps.create, ty) {
        if let Some(file) = home_for(base, &ty, &bad, holder) {
            if let Some(mut t) = skeleton_text(base, &ty, &file) {
                if is_stable_id_type_name(&ty) {
                    t = put_key(&t, "id", &[format!("id: {bad}")]);
                }
                let title = format!("Create {ty} '{bad}': new file {}", base.rel(&file));
                out.push(Plan::fix(title, code, vec![Change::Create(file, t)]));
            }
        }
    }
    out
}

// ── Id pattern ────────────────────────────────────────────────────────────────────────────

/// The nearest valid id of a `ty` element to `old`: upper case, `-` separators, a prefix the type
/// accepts (`[ids.prefixes]` included), a numeric suffix padded to three digits; the next free number
/// of that prefix when the result is taken or has no number.
fn nearest_id(base: &Base<'_>, ty: &str, old: &str, ids: &IdContext) -> Option<String> {
    let (_, prefix, numeric) = STABLE_ID_KINDS.iter().find(|(t, _, _)| *t == ty)?;
    let mut allowed: Vec<String> = vec![prefix.to_string()];
    allowed.extend(base.store.config.id_extra_prefixes.get(ty).cloned().unwrap_or_default());
    let up = old.to_uppercase();
    let mut segs: Vec<String> = up.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).map(String::from).collect();
    if segs.is_empty() {
        return None;
    }
    if !allowed.contains(&segs[0]) {
        match allowed.iter().find(|p| segs[0].starts_with(p.as_str()) && segs[0].len() > p.len()) {
            // `REQ001` → `REQ-001`.
            Some(p) => {
                let rest = segs[0][p.len()..].to_string();
                segs[0] = p.clone();
                segs.insert(1, rest);
            }
            None => segs.insert(0, prefix.to_string()),
        }
    }
    let (middle, number) = if *numeric {
        match segs.last() {
            Some(n) if segs.len() > 1 && n.bytes().all(|b| b.is_ascii_digit()) => {
                let n = n.trim_start_matches('0');
                let n = if n.is_empty() { "0" } else { n };
                (segs[1..segs.len() - 1].to_vec(), (n.len() <= 8).then(|| format!("{n:0>3}")))
            }
            _ => (segs[1..].to_vec(), None),
        }
    } else {
        (segs[1..].to_vec(), None)
    };
    if middle.iter().any(|s| s.len() < 2 || s.len() > 12) {
        return None;
    }
    let area = std::iter::once(segs[0].as_str()).chain(middle.iter().map(String::as_str)).collect::<Vec<_>>().join("-");
    match (numeric, number) {
        (true, Some(n)) if !ids.is_taken(&format!("{area}-{n}")) => Some(format!("{area}-{n}")),
        (true, _) => Some(ids.next_in(&area)),
        (false, _) if !middle.is_empty() && !ids.is_taken(&area) => Some(area),
        _ => None,
    }
}

fn fix_id(base: &Base<'_>, elem: &RawElement, f: &Finding) -> Option<Plan> {
    let old = elem.frontmatter.id.as_deref()?;
    if !f.message.contains("does not match") || quoted(&f.message).first() != Some(&old) {
        return None;
    }
    let ty = Base::ty(elem);
    let path = PathBuf::from(&elem.file_path);
    let ids = base.ids_for(&dir_of(elem));
    let new = nearest_id(base, ty, old, &ids)?;
    if new == old {
        return None;
    }
    let mut changes = Vec::new();
    let mut refs = 0;
    for e in &base.elements {
        let mine = e.file_path == elem.file_path;
        if !mine && !super::rename::value_contains_needle(&serde_yaml::to_value(&e.frontmatter).unwrap_or_default(), old) {
            continue;
        }
        if !mine && e.imported.is_some() {
            return None;
        }
        let p = PathBuf::from(&e.file_path);
        if changes.iter().any(|c| matches!(c, Change::Edit(q, _) if *q == p)) {
            continue;
        }
        let Some(t) = base.text(&p) else { continue };
        if let Some(edits) = super::rename::replace_whole_word_edits(&t, old, &new) {
            refs += usize::from(!mine);
            changes.push(Change::Edit(p, edits));
        }
    }
    let mut title = format!("Change id to {new}");
    if refs > 0 {
        title.push_str(&format!(" and in {refs} referencing file{}", if refs == 1 { "" } else { "s" }));
    }
    if base.caps.rename && path.file_stem().is_some_and(|s| s == old) {
        let to = path.with_file_name(format!("{new}.md"));
        title.push_str(&format!(", renaming the file to {new}.md"));
        changes.push(Change::Rename(path, to));
    }
    let mut plan = Plan::fix(title, f.code, changes);
    plan.preferred = true;
    Some(plan)
}

// ── Status ────────────────────────────────────────────────────────────────────────────────

fn fix_status(path: &Path, text: &str, elem: &RawElement, f: &Finding) -> Vec<Plan> {
    let (Some(et), Some(status)) = (&elem.frontmatter.element_type, elem.frontmatter.status.as_deref()) else { return Vec::new() };
    let Some(vocab) = syscribe_model::hints::status_vocabulary(et) else { return Vec::new() };
    if vocab.contains(&status) || !f.message.contains("status") || !quoted(&f.message).contains(&status) {
        return Vec::new();
    }
    let near = crate::suggest::nearest(status, vocab.iter().copied(), 3);
    let options: Vec<&str> = if near.is_empty() { vocab.to_vec() } else { near.clone() };
    options
        .iter()
        .enumerate()
        .filter_map(|(k, v)| {
            let edit = set_scalar(text, "status", v)?;
            let mut plan = Plan::fix(format!("Set status to `{v}` (was `{status}`)"), f.code, vec![Change::Edit(path.to_path_buf(), vec![edit])]);
            plan.preferred = k == 0 && !near.is_empty();
            Some(plan)
        })
        .collect()
}

// ── Create child requirement ──────────────────────────────────────────────────────────────

fn create_child(base: &Base<'_>, req: &RawElement) -> Option<Plan> {
    if !base.caps.create {
        return None;
    }
    let pid = req.frontmatter.id.as_deref()?;
    let dir = dir_of(req);
    let ids = base.ids_for(&dir);
    let area = area_of_id(pid).map(String::from).or_else(|| ids.area_of("Requirement")).unwrap_or_else(|| "REQ".to_string());
    let id = ids.next_in(&area);
    let file = dir.join(format!("{id}.md"));
    let (adr, adr_title, create) = resolve_adr(base, req, &dir)?;
    let mut t = skeleton_text(base, "Requirement", &file)?;
    t = put_key(&t, "id", &[format!("id: {id}")]);
    t = put_key(&t, "name", &[format!("name: {}", quote(&format!("Derived from {pid}")))]);
    if let Some(d) = &req.frontmatter.req_domain {
        t = put_key(&t, "reqDomain", &[format!("reqDomain: {d}")]);
    }
    t = put_key(&t, "derivedFrom", &[format!("derivedFrom: [{pid}]")]);
    t = put_key(&t, "breakdownAdr", &[format!("breakdownAdr: {adr}")]);
    let title = format!("Create child requirement {id} (derivedFrom: {pid}, {adr_title}): new file {}", base.rel(&file));
    let mut changes = vec![Change::Create(file, t)];
    changes.extend(create);
    Some(Plan { title, kind: CodeActionKind::REFACTOR_EXTRACT, preferred: false, changes, answers: None, disabled: None, check: Check::Report, raises: Vec::new() })
}

// ── Entry point ───────────────────────────────────────────────────────────────────────────

/// The `data` of an action: the code it answers and, in a list sent for `codeAction/resolve`, the
/// candidate (the document and its title before what it raises is added).
fn data_of(plan: &Plan, lazy_for: Option<&Path>) -> Option<serde_json::Value> {
    let mut d = serde_json::Map::new();
    if let Some(c) = plan.answers {
        d.insert("code".into(), c.into());
    }
    if let Some(p) = lazy_for {
        d.insert(RESOLVE_KEY.into(), serde_json::json!({ "path": p.display().to_string(), "title": plan.title }));
    }
    (!d.is_empty()).then_some(serde_json::Value::Object(d))
}

/// The action of a verified `plan`, its edit built.
fn to_action(plan: Plan) -> CodeAction {
    let data = data_of(&plan, None);
    let title = plan.shown_title();
    if let Some(reason) = plan.disabled {
        return CodeAction {
            title,
            kind: Some(plan.kind),
            disabled: Some(CodeActionDisabled { reason }),
            data,
            ..Default::default()
        };
    }
    let ops = plan.changes.iter().any(|c| !matches!(c, Change::Edit(..)));
    let uri = |p: &Path| Url::from_file_path(p).ok();
    let edit = if ops {
        let mut v: Vec<DocumentChangeOperation> = Vec::new();
        for c in plan.changes {
            match c {
                Change::Edit(p, edits) => {
                    if let Some(u) = uri(&p) {
                        v.push(DocumentChangeOperation::Edit(TextDocumentEdit {
                            text_document: OptionalVersionedTextDocumentIdentifier { uri: u, version: None },
                            edits: edits.into_iter().map(OneOf::Left).collect(),
                        }));
                    }
                }
                Change::Create(p, text) => {
                    if let Some(u) = uri(&p) {
                        v.push(DocumentChangeOperation::Op(ResourceOp::Create(CreateFile {
                            uri: u.clone(),
                            options: Some(CreateFileOptions { overwrite: Some(false), ignore_if_exists: Some(false) }),
                            annotation_id: None,
                        })));
                        v.push(DocumentChangeOperation::Edit(TextDocumentEdit {
                            text_document: OptionalVersionedTextDocumentIdentifier { uri: u, version: None },
                            edits: vec![OneOf::Left(TextEdit { range: Range::new(Position::new(0, 0), Position::new(0, 0)), new_text: text })],
                        }));
                    }
                }
                Change::Rename(a, b) => {
                    if let (Some(a), Some(b)) = (uri(&a), uri(&b)) {
                        v.push(DocumentChangeOperation::Op(ResourceOp::Rename(RenameFile {
                            old_uri: a,
                            new_uri: b,
                            options: Some(RenameFileOptions { overwrite: Some(false), ignore_if_exists: Some(false) }),
                            annotation_id: None,
                        })));
                    }
                }
            }
        }
        WorkspaceEdit { document_changes: Some(DocumentChanges::Operations(v)), ..Default::default() }
    } else {
        let mut changes: HashMap<Url, Vec<TextEdit>> = HashMap::new();
        for c in plan.changes {
            if let Change::Edit(p, edits) = c {
                if let Some(u) = uri(&p) {
                    changes.entry(u).or_default().extend(edits);
                }
            }
        }
        WorkspaceEdit { changes: Some(changes), ..Default::default() }
    };
    CodeAction { title, kind: Some(plan.kind), diagnostics: None, edit: Some(edit), command: None, is_preferred: Some(plan.preferred), disabled: None, data }
}

/// The key of a candidate in the `data` of an action listed for `codeAction/resolve`.
pub(super) const RESOLVE_KEY: &str = "syscribeFix";

/// The candidate quick fixes and refactors of GH #384 for the document `path`, unverified, and the
/// document's key. `None` when the document is not an element the fixes may edit.
fn candidates(base: &Base<'_>, path: &Path) -> Option<(Vec<Plan>, String)> {
    let key = path.to_string_lossy().to_string();
    let text = base.text(path)?;
    // An imported element's file is a read-only base (ADR-SYS-OVERLAY-001).
    let elem = base.elements.iter().find(|e| e.file_path == key && e.imported.is_none())?;
    if !base.candidate(elem) {
        return None;
    }
    let caps = base.caps;
    let is_req = Base::ty(elem) == "Requirement";
    let mut plans: Vec<Plan> = Vec::new();
    let mine: Vec<&Finding> = base.findings.iter().filter(|f| f.file == key).collect();
    for f in &mine {
        match f.code {
            "W001" if is_req => plans.extend(w001(base, path, &text)),
            "W002" | "W305" if is_req && caps.create => plans.extend(create_test(base, elem, f.code)),
            "W300" if is_req => plans.extend(add_satisfies(base, elem)),
            "W005" if is_req => plans.extend(set_parent(base, path, &text, elem)),
            "E310" if is_req => plans.extend(create_adr(base, path, &text, elem)),
            c if UNRESOLVED.iter().any(|(u, _, _)| *u == c) => plans.extend(unresolved(base, path, &text, elem, f)),
            _ => {}
        }
        if f.message.contains("does not match") {
            plans.extend(fix_id(base, elem, f));
        }
        plans.extend(fix_status(path, &text, elem, f));
    }
    if is_req {
        plans.extend(create_child(base, elem));
    }
    // Two findings may ask for the same fix (a status outside the vocabulary).
    let mut seen = HashSet::new();
    plans.retain(|p| seen.insert(p.title.clone()));
    Some((plans, key))
}

/// For each finding, the only fix offered for it is the obvious one.
fn mark_preferred(plans: &mut [Plan]) {
    let codes: Vec<Option<&'static str>> = plans.iter().map(|p| p.answers).collect();
    for p in plans.iter_mut() {
        if p.disabled.is_none() && p.answers.is_some() && codes.iter().filter(|c| **c == p.answers).count() == 1 && p.kind == CodeActionKind::QUICKFIX {
            p.preferred = true;
        }
    }
}

/// The quick fixes and refactors of GH #384 for the document `path`, over the model with `dirty` laid
/// over it and, with a configuration selected, in its projection (`sel`). The caller offers them for a
/// range that touches the frontmatter, where every diagnostic is.
///
/// Eager (the client cannot resolve an edit): each candidate is applied in memory, in parallel, and
/// only those that pass their [`Check`] are listed, with their edits. Lazy (`caps.resolve`): every
/// candidate is listed at once with no edit and a `data` naming it; [`resolve`] verifies it and builds
/// its edit. The child refactor is checked in both, since its title names what it raises.
pub(super) fn actions(store: &LspStore, dirty: &[(PathBuf, String)], path: &Path, sel: Option<&Selection>, caps: Caps) -> Vec<CodeActionOrCommand> {
    if caps.resolve {
        return lazy_actions(store, dirty, path, sel, caps);
    }
    let base = Base::new(store, dirty, sel, caps);
    let Some((mut plans, key)) = candidates(&base, path) else { return Vec::new() };
    // Applied in memory, in parallel: each is kept only if it passes its check.
    let held: Vec<bool> = {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 4);
        let chunk = plans.len().div_ceil(n).max(1);
        let base = &base;
        let key = key.as_str();
        std::thread::scope(|s| {
            let handles: Vec<_> = plans.chunks_mut(chunk).map(|ps| s.spawn(move || ps.iter_mut().map(|p| base.judge(p, key).is_ok()).collect::<Vec<bool>>())).collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        })
    };
    let mut kept: Vec<Plan> = plans.into_iter().zip(held).filter(|(_, h)| *h).map(|(p, _)| p).collect();
    mark_preferred(&mut kept);
    kept.into_iter().map(|p| CodeActionOrCommand::CodeAction(to_action(p))).collect()
}

/// The lazy list of [`actions`]: every candidate with no edit. The child refactor is the one checked
/// now (its title names what it raises); its in-memory validation runs alongside that of the model, so
/// the list costs about one validation.
fn lazy_actions(store: &LspStore, dirty: &[(PathBuf, String)], path: &Path, sel: Option<&Selection>, caps: Caps) -> Vec<CodeActionOrCommand> {
    let mut base = Base::unvalidated(store, dirty, sel, caps);
    let key = path.to_string_lossy().to_string();
    let child = base
        .elements
        .iter()
        .find(|e| e.file_path == key && e.imported.is_none() && Base::ty(e) == "Requirement" && base.candidate(e))
        .and_then(|e| create_child(&base, e));
    let (findings, child) = {
        let b = &base;
        std::thread::scope(|s| {
            let applied = s.spawn(move || child.map(|c| (b.apply(&c), c)));
            let findings = b.validate(&b.elements);
            (findings, applied.join().ok().flatten())
        })
    };
    base.findings = findings;
    let Some((mut plans, key)) = candidates(&base, path) else { return Vec::new() };
    // The child refactor (the only `Check::Report` action) is the plan prepared above.
    if let Some((applied, child)) = child {
        for p in plans.iter_mut().filter(|p| p.check == Check::Report && p.title == child.title) {
            let _ = base.judge_applied(p, applied.as_ref(), &key);
        }
    }
    mark_preferred(&mut plans);
    plans
        .into_iter()
        .map(|p| {
            if p.disabled.is_some() {
                return CodeActionOrCommand::CodeAction(to_action(p));
            }
            CodeActionOrCommand::CodeAction(CodeAction {
                title: p.shown_title(),
                kind: Some(p.kind.clone()),
                is_preferred: Some(p.preferred),
                data: data_of(&p, Some(path)),
                ..Default::default()
            })
        })
        .collect()
}

/// The path of the document a listed candidate belongs to, when `action` is one of ours.
pub(super) fn resolve_path(action: &CodeAction) -> Option<PathBuf> {
    action.data.as_ref()?.get(RESOLVE_KEY)?.get("path")?.as_str().map(PathBuf::from)
}

/// `codeAction/resolve` of a candidate listed by [`actions`] in lazy mode: recomputed over the model as
/// it is now, checked in memory, and returned with its edit. When it fails its check (or is no longer a
/// candidate), it is returned with no edit, and the reason: as `disabled` when the client shows
/// disabled actions, else for the caller to tell the user.
pub(super) fn resolve(store: &LspStore, dirty: &[(PathBuf, String)], sel: Option<&Selection>, caps: Caps, action: CodeAction) -> (CodeAction, Option<String>) {
    let fail = |mut a: CodeAction, reason: String| {
        a.edit = None;
        if caps.disabled {
            a.disabled = Some(CodeActionDisabled { reason: reason.clone() });
        }
        (a, Some(reason))
    };
    let Some(path) = resolve_path(&action) else { return (action, None) };
    let Some(title) = action.data.as_ref().and_then(|d| d[RESOLVE_KEY]["title"].as_str()).map(String::from) else { return (action, None) };
    let base = Base::new(store, dirty, sel, caps);
    let Some((plans, key)) = candidates(&base, &path) else {
        return fail(action, "The document is no longer an element this fix may edit.".to_string());
    };
    let Some(mut plan) = plans.into_iter().find(|p| p.title == title) else {
        return fail(action, "The model changed since the actions were listed; ask for them again.".to_string());
    };
    match base.judge(&mut plan, &key) {
        Ok(()) => {
            let mut done = to_action(plan);
            // The client keeps what it listed; only the edit is resolved.
            done.title = action.title;
            done.is_preferred = action.is_preferred;
            done.data = action.data;
            (done, None)
        }
        Err(reason) => fail(action, reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, edits: &[TextEdit]) -> String {
        super::super::ple_actions::apply(text, edits)
    }

    #[test]
    fn a_value_is_added_to_every_shape_of_list() {
        let t = "---\ntype: PartDef\nname: X\n---\nbody\n";
        assert_eq!(apply(t, &add_to_list(t, "satisfies", "REQ-1").unwrap()), "---\ntype: PartDef\nname: X\nsatisfies: [REQ-1]\n---\nbody\n");
        let t = "---\nsatisfies: [REQ-0]\n---\n";
        assert_eq!(apply(t, &add_to_list(t, "satisfies", "REQ-1").unwrap()), "---\nsatisfies: [REQ-0, REQ-1]\n---\n");
        let t = "---\nsatisfies: []\n---\n";
        assert_eq!(apply(t, &add_to_list(t, "satisfies", "REQ-1").unwrap()), "---\nsatisfies: [REQ-1]\n---\n");
        let t = "---\nsatisfies:\n    - REQ-0\nname: X\n---\n";
        assert_eq!(apply(t, &add_to_list(t, "satisfies", "REQ-1").unwrap()), "---\nsatisfies:\n    - REQ-0\n    - REQ-1\nname: X\n---\n");
        let t = "---\nsatisfies: REQ-0  # one\n---\n";
        assert_eq!(apply(t, &add_to_list(t, "satisfies", "REQ-1").unwrap()), "---\nsatisfies: [REQ-0, REQ-1]  # one\n---\n");
    }

    #[test]
    fn a_status_is_set_in_place() {
        let t = "---\nstatus: aproved # x\n---\n";
        assert_eq!(apply(t, &[set_scalar(t, "status", "approved").unwrap()]), "---\nstatus: approved # x\n---\n");
    }

    #[test]
    fn put_key_replaces_a_block_and_its_commented_example() {
        let t = "---\nid: X\n# derivedFrom:\n#   - REQ-PARENT-001\nverifies:\n  - A\nname: n\n---\nbody";
        let t = put_key(t, "verifies", &["verifies:".into(), "  - B".into()]);
        let t = put_key(&t, "derivedFrom", &["derivedFrom: [P]".into()]);
        assert_eq!(t, "---\nid: X\nverifies:\n  - B\nname: n\nderivedFrom: [P]\n---\nbody");
    }

    #[test]
    fn shall_goes_where_the_obligation_is() {
        let rewrite = |s: &str| {
            let w = words_of(&[(0, s)]);
            shall_rewrite(&w).map(|(a, b, new)| format!("{}{}{}", s.chars().take(w[a].a).collect::<String>(), new, s.chars().skip(w[b].b).collect::<String>()))
        };
        assert_eq!(rewrite("The system must log every fault.").as_deref(), Some("The system shall log every fault."));
        assert_eq!(rewrite("The pump is required to stop within 2 s.").as_deref(), Some("The pump shall stop within 2 s."));
        assert_eq!(rewrite("The response time is below 10 ms.").as_deref(), Some("The response time shall be below 10 ms."));
        assert_eq!(rewrite("The controller responds within 10 ms.").as_deref(), Some("The controller shall respond within 10 ms."));
        assert_eq!(rewrite("The brake controller applies the brakes.").as_deref(), Some("The brake controller shall apply the brakes."));
        assert_eq!(rewrite("The unit carries a label.").as_deref(), Some("The unit shall carry a label."));
        assert_eq!(rewrite("The sensors report faults."), None, "a plural subject is left alone");
        assert_eq!(rewrite("Faults get logged."), None, "no determiner, no modal: no guess");
    }

    #[test]
    fn ids_take_the_counterpart_prefix() {
        assert_eq!(counterpart_area("REQ-TRS-LSP-014", "TC"), "TC-TRS-LSP");
        assert_eq!(counterpart_area("STK-SCHED-001", "TC"), "TC-SCHED");
        assert_eq!(counterpart_area("REQ-001", "TC"), "TC");
    }
}

