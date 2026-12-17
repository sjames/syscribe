//! Evidence codes on trace links (`ADR-SYS-LINKPROV-001`, `REQ-TRS-EVCODE-001..006`, GH #552).
//!
//! The element that holds a link may say how the link was asserted and who reviewed it, in
//! `linkProvenance:`, a map keyed by the target exactly as authored (like `traceBaselines:`):
//!
//! ```yaml
//! linkProvenance:
//!   REQ-BRK-001:
//!     method: agent            # manual | agent | imported | inferred | unknown
//!     by: agent-7
//!     date: 2026-12-16
//!     check: { by: trace-checker, verdict: confirmed, confidence: 0.93 }
//!     reviewedBy: alice
//!     reviewedAt: 2026-12-17
//! ```
//!
//! - `E332` — the map or an entry is malformed.
//! - `W330` — an entry for a target the element does not link to.
//! - `W331` — a review that does not count: the reviewer is an agent, or asserted the link.
//! - `W332` — an external check rejected the link and no person has reviewed it.
//!
//! With `[traceability] require_reviewed_links = true` the validator asks [`uncredited`] which links
//! give no coverage credit. A check is never a review: a confirmation adds no credit, a rejection
//! withholds it until a person reviews the link.
//!
//! An element without a file of its own (a plugin's, an annotated-source package's, a SysML v2
//! submodel's, a `featureTree:` entry — [`crate::fileless`]) keeps its entries on its anchor, under
//! [`ELEMENT_FIELD`] keyed by its qualified name (GH #575). [`Sources`] reads both places. A review in
//! such an element's own source (a comment block, plugin output, a `.sysml` file) does not count:
//! only the anchor, a file the write guard sees, holds a review (`W331`).

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_yaml::Value;

use crate::agent_policy::Refusal;
use crate::element::{RawElement, RawFrontmatter};
use crate::link_types::LinkTypeRegistry;
use crate::resolver::Resolver;
use crate::validator::{Finding, Severity};

/// The frontmatter key.
pub const FIELD: &str = "linkProvenance";
/// The key on an anchor holding the entries of its elements without a file of their own:
/// `<element qname>: {<target as authored>: {method, …}}` (GH #575).
pub const ELEMENT_FIELD: &str = "elementLinkProvenance";
/// How a link was asserted.
pub const METHODS: &[&str] = &["manual", "agent", "imported", "inferred", "unknown"];
/// What an external validator said of a link.
pub const VERDICTS: &[&str] = &["confirmed", "rejected", "uncertain"];
const KEYS: &[&str] = &["method", "by", "date", "note", "check", "reviewedBy", "reviewedAt"];
const CHECK_KEYS: &[&str] = &["by", "verdict", "date", "confidence", "rationale"];

/// The verdict of an external validator on one link.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Check {
    pub by: String,
    pub verdict: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
}

/// The provenance of the links from one element to one target.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed_at: Option<String>,
}

impl Entry {
    pub fn new(method: &str) -> Entry {
        Entry { method: method.to_string(), by: None, date: None, note: None, check: None, reviewed_by: None, reviewed_at: None }
    }

    /// Why a recorded review does not count, or `None` when there is none or it does.
    pub fn review_problem(&self, actors: &[String]) -> Option<String> {
        let who = self.reviewed_by.as_deref()?;
        if actors.iter().any(|g| crate::annotations::glob_match(g, who)) {
            return Some(format!("`reviewedBy: {who}` is an agent ([agents] actors)"));
        }
        if needs_review(&self.method) && self.by.as_deref() == Some(who) {
            return Some(format!("`reviewedBy: {who}` is the actor that asserted the link"));
        }
        None
    }

    pub fn state(&self, actors: &[String]) -> State {
        if self.reviewed_by.is_some() && self.review_problem(actors).is_none() {
            State::Reviewed
        } else if self.check.as_ref().is_some_and(|c| c.verdict == "rejected") {
            State::Rejected
        } else if needs_review(&self.method) {
            State::Unreviewed
        } else if self.method == "unknown" {
            State::Unattributed
        } else {
            State::Asserted
        }
    }
}

/// A link asserted this way is not trusted until a person reviews it.
pub fn needs_review(method: &str) -> bool {
    matches!(method, "agent" | "inferred")
}

/// Where one link stands.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// An external check rejected it and no person has reviewed it.
    Rejected,
    /// Asserted by an agent or inferred, and not reviewed.
    Unreviewed,
    /// No entry, or `method: unknown`.
    Unattributed,
    /// Asserted by a person or imported; no review needed.
    Asserted,
    /// A person reviewed it.
    Reviewed,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Rejected => "rejected",
            State::Unreviewed => "unreviewed",
            State::Unattributed => "unattributed",
            State::Asserted => "asserted",
            State::Reviewed => "reviewed",
        }
    }

    /// Whether a link in this state gives coverage credit under `require_reviewed_links`.
    pub fn credited(self, count_unattributed: bool) -> bool {
        match self {
            State::Rejected | State::Unreviewed => false,
            State::Unattributed => count_unattributed,
            State::Asserted | State::Reviewed => true,
        }
    }
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn key(s: &str) -> Value {
    Value::String(s.to_string())
}

/// Read one mapping: unknown keys and non-scalar values are problems.
fn fields(m: &serde_yaml::Mapping, known: &[&str], nested: &[&str], problems: &mut Vec<String>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (k, v) in m {
        let k = k.as_str().unwrap_or("");
        if !known.contains(&k) {
            problems.push(format!("unknown key `{k}` (expected {})", known.join(", ")));
        } else if !nested.contains(&k) {
            match text(v) {
                Some(s) => {
                    out.insert(k.to_string(), s);
                }
                None => problems.push(format!("`{k}` must be a non-empty string")),
            }
        }
    }
    out
}

fn check_date(name: &str, d: Option<&String>, problems: &mut Vec<String>) {
    if let Some(d) = d.filter(|d| !crate::amendments::is_iso_date(d)) {
        problems.push(format!("`{name}` is `{d}`, not an ISO date (YYYY-MM-DD)"));
    }
}

fn parse_check(v: &Value) -> Result<Check, Vec<String>> {
    let Value::Mapping(m) = v else { return Err(vec!["`check` must be a mapping `{by, verdict, date?, confidence?, rationale?}`".into()]) };
    let mut p = Vec::new();
    let mut f = fields(m, CHECK_KEYS, &["confidence"], &mut p);
    let confidence = match m.get(key("confidence")) {
        None => None,
        Some(c) => match c.as_f64().filter(|c| (0.0..=1.0).contains(c)) {
            Some(c) => Some(c),
            None => {
                p.push("`confidence` must be a number from 0 to 1".into());
                None
            }
        },
    };
    for k in ["by", "verdict"] {
        if !m.contains_key(key(k)) {
            p.push(format!("`{k}` is missing"));
        }
    }
    if let Some(v) = f.get("verdict").filter(|v| !VERDICTS.contains(&v.as_str())) {
        p.push(format!("`verdict` is `{v}` (expected {})", VERDICTS.join(", ")));
    }
    check_date("date", f.get("date"), &mut p);
    if !p.is_empty() {
        return Err(p.into_iter().map(|m| format!("check: {m}")).collect());
    }
    Ok(Check {
        by: f.remove("by").unwrap_or_default(),
        verdict: f.remove("verdict").unwrap_or_default(),
        date: f.remove("date"),
        confidence,
        rationale: f.remove("rationale"),
    })
}

/// One entry, or what is wrong with it.
pub fn parse_entry(v: &Value) -> Result<Entry, Vec<String>> {
    let Value::Mapping(m) = v else { return Err(vec!["must be a mapping with `method:`".into()]) };
    let mut p = Vec::new();
    let mut f = fields(m, KEYS, &["check"], &mut p);
    if !m.contains_key(key("method")) {
        p.push("`method` is missing".into());
    }
    if let Some(v) = f.get("method").filter(|v| !METHODS.contains(&v.as_str())) {
        p.push(format!("`method` is `{v}` (expected {})", METHODS.join(", ")));
    }
    check_date("date", f.get("date"), &mut p);
    check_date("reviewedAt", f.get("reviewedAt"), &mut p);
    if f.contains_key("reviewedAt") && !f.contains_key("reviewedBy") {
        p.push("`reviewedAt` without `reviewedBy`".into());
    }
    let check = match m.get(key("check")).map(parse_check) {
        Some(Err(e)) => {
            p.extend(e);
            None
        }
        Some(Ok(c)) => Some(c),
        None => None,
    };
    if !p.is_empty() {
        return Err(p);
    }
    Ok(Entry {
        method: f.remove("method").unwrap_or_default(),
        by: f.remove("by"),
        date: f.remove("date"),
        note: f.remove("note"),
        check,
        reviewed_by: f.remove("reviewedBy"),
        reviewed_at: f.remove("reviewedAt"),
    })
}

/// The well-formed entries of an element's own `linkProvenance:`, in authored order, and the problems in the others.
pub fn parse(fm: &RawFrontmatter) -> (Vec<(String, Entry)>, Vec<String>) {
    parse_map(fm.link_provenance.as_ref())
}

/// An anchor's `elementLinkProvenance:`: the entries of each element, keyed by its qualified name in authored order,
/// and the problems (each prefixed with the element's key).
pub fn parse_elements(fm: &RawFrontmatter) -> (Vec<(String, Vec<(String, Entry)>)>, Vec<String>) {
    let (mut out, mut problems) = (Vec::new(), Vec::new());
    match &fm.element_link_provenance {
        None | Some(Value::Null) => {}
        Some(Value::Mapping(m)) => {
            for (k, v) in m {
                let Some(qname) = text(k) else {
                    problems.push("a key is not an element's qualified name".to_string());
                    continue;
                };
                let (entries, p) = parse_map(Some(v));
                problems.extend(p.into_iter().map(|p| format!("`{qname}`: {p}")));
                out.push((qname, entries));
            }
        }
        Some(_) => problems.push("must be a map from an element's qualified name to `{<target>: {method, …}}`".to_string()),
    }
    (out, problems)
}

/// The entries `anchor` records for the element `qname` under `elementLinkProvenance:`, and their problems.
fn element_entries(anchor: &RawElement, qname: &str) -> (Vec<(String, Entry)>, Vec<String>) {
    let (all, problems) = parse_elements(&anchor.frontmatter);
    let prefix = format!("`{qname}`: ");
    let problems = problems.into_iter().filter_map(|p| p.strip_prefix(&prefix).map(str::to_string)).collect();
    (all.into_iter().find(|(q, _)| q == qname).map(|(_, e)| e).unwrap_or_default(), problems)
}

fn parse_map(v: Option<&Value>) -> (Vec<(String, Entry)>, Vec<String>) {
    let (mut out, mut problems) = (Vec::new(), Vec::new());
    match v {
        None | Some(Value::Null) => {}
        Some(Value::Mapping(m)) => {
            for (k, v) in m {
                let Some(target) = text(k) else {
                    problems.push("a key is not a link target".to_string());
                    continue;
                };
                match parse_entry(v) {
                    Ok(e) => out.push((target, e)),
                    Err(p) => problems.extend(p.into_iter().map(|p| format!("`{target}`: {p}"))),
                }
            }
        }
        Some(_) => problems.push("must be a map from a link target to `{method, …}`".to_string()),
    }
    (out, problems)
}

/// Every trace link of an element as `(kind, target as authored)`: the links suspect detection tracks,
/// plus user-defined links whose type opted out of it.
pub fn links(fm: &RawFrontmatter, reg: &LinkTypeRegistry) -> Vec<(&'static str, String)> {
    let mut out = crate::suspect::trace_links_with(fm, reg);
    for (ti, targets) in crate::link_types::declared_links(fm, reg) {
        let decl = &reg.types()[ti];
        if !decl.suspect {
            let kind = crate::link_types::static_str(&decl.name);
            out.extend(targets.into_iter().map(|t| (kind, t)));
        }
    }
    out
}

/// One link with its provenance.
#[derive(Debug, Clone)]
pub struct Link<'a> {
    pub source: &'a RawElement,
    pub target: Option<&'a RawElement>,
    pub kind: &'static str,
    /// The target as authored.
    pub target_ref: String,
    pub entry: Option<Entry>,
    pub state: State,
}

/// An element's id, else its qualified name.
pub fn label(e: &RawElement) -> &str {
    e.frontmatter.id.as_deref().unwrap_or(&e.qualified_name)
}

/// Where the entries of each element are read (GH #575): its own `linkProvenance:` and, for an element without a file
/// of its own, its anchor's `elementLinkProvenance:` entry, which wins for a target both name. Build once per model.
pub struct Sources<'a> {
    elements: &'a [RawElement],
    anchors: crate::fileless::Anchors,
}

impl<'a> Sources<'a> {
    pub fn new(elements: &'a [RawElement]) -> Self {
        let anchors = if elements.iter().any(|e| crate::fileless::anchor_kind(e).is_some()) { crate::fileless::anchors(elements) } else { Default::default() };
        Sources { elements, anchors }
    }

    /// The anchor of `e` when it has no file of its own.
    pub fn anchor_of(&self, e: &RawElement) -> Option<&'a RawElement> {
        if self.anchors.is_empty() {
            return None;
        }
        self.anchors.anchor_of(self.elements, &e.qualified_name)
    }

    /// The entries recorded for `e`, and the problems of those it has: for an element without a file of its own, its
    /// own entries with any review dropped (a review there does not count, `W331`), overridden per target by its
    /// anchor's.
    pub fn entries(&self, e: &RawElement) -> (Vec<(String, Entry)>, Vec<String>) {
        let (mut out, mut problems) = parse(&e.frontmatter);
        let Some(anchor) = self.anchor_of(e) else { return (out, problems) };
        for (_, en) in out.iter_mut() {
            en.reviewed_by = None;
            en.reviewed_at = None;
        }
        let (theirs, p) = element_entries(anchor, &e.qualified_name);
        problems.extend(p);
        for (t, en) in theirs {
            match out.iter_mut().find(|(o, _)| *o == t) {
                Some(slot) => slot.1 = en,
                None => out.push((t, en)),
            }
        }
        (out, problems)
    }
}

/// The entries recorded for `e` wherever they live ([`Sources::entries`]); build a [`Sources`] to look up many.
pub fn entries_for(elements: &[RawElement], e: &RawElement) -> Vec<(String, Entry)> {
    if e.frontmatter.link_provenance.is_none() && !elements.iter().any(|x| x.frontmatter.element_link_provenance.is_some()) {
        return Vec::new();
    }
    Sources::new(elements).entries(e).0
}

/// Every link of one element with its state.
pub fn links_of<'a>(elements: &'a [RawElement], resolver: &Resolver, source: &'a RawElement, reg: &LinkTypeRegistry, actors: &[String]) -> Vec<Link<'a>> {
    links_of_in(&Sources::new(elements), resolver, source, reg, actors)
}

/// [`links_of`] with the [`Sources`] of the model built once.
pub fn links_of_in<'a>(sources: &Sources<'a>, resolver: &Resolver, source: &'a RawElement, reg: &LinkTypeRegistry, actors: &[String]) -> Vec<Link<'a>> {
    let elements = sources.elements;
    let entries: HashMap<String, Entry> = sources.entries(source).0.into_iter().collect();
    links(&source.frontmatter, reg)
        .into_iter()
        .map(|(kind, target_ref)| {
            let entry = entries.get(&target_ref).cloned();
            let state = entry.as_ref().map_or(State::Unattributed, |e| e.state(actors));
            Link { source, target: crate::suspect::resolve_target(elements, resolver, &target_ref), kind, target_ref, entry, state }
        })
        .collect()
}

/// Every link of the model, sorted by source, target and kind.
pub fn scan<'a>(elements: &'a [RawElement], resolver: &Resolver, reg: &LinkTypeRegistry, actors: &[String]) -> Vec<Link<'a>> {
    let sources = Sources::new(elements);
    let mut out: Vec<Link> = elements.iter().flat_map(|e| links_of_in(&sources, resolver, e, reg, actors)).collect();
    out.sort_by(|a, b| (label(a.source), &a.source.qualified_name, &a.target_ref, a.kind).cmp(&(label(b.source), &b.source.qualified_name, &b.target_ref, b.kind)));
    out
}

/// The `[agents] actors` globs of a model.
pub fn actors(model_root: Option<&std::path::Path>) -> Vec<String> {
    model_root.and_then(crate::agent_policy::load).map(|p| p.actors).unwrap_or_default()
}

/// The links that give no coverage credit.
#[derive(Debug, Default)]
pub struct Uncredited {
    /// `(source qualified name, target qualified name)`.
    pairs: HashSet<(String, String)>,
}

impl Uncredited {
    pub fn contains(&self, source_qname: &str, target_qname: &str) -> bool {
        !self.pairs.is_empty() && self.pairs.contains(&(source_qname.to_string(), target_qname.to_string()))
    }
}

/// The `(source, target)` pairs no link of which gives credit. An element that reaches one target by two
/// spellings is credited when either link is.
pub fn uncredited(elements: &[RawElement], resolver: &Resolver, reg: &LinkTypeRegistry, actors: &[String], count_unattributed: bool) -> Uncredited {
    let mut credited: HashMap<(String, String), bool> = HashMap::new();
    let sources = Sources::new(elements);
    for e in elements {
        for l in links_of_in(&sources, resolver, e, reg, actors) {
            let Some(t) = l.target else { continue };
            *credited.entry((e.qualified_name.clone(), t.qualified_name.clone())).or_insert(false) |= l.state.credited(count_unattributed);
        }
    }
    Uncredited { pairs: credited.into_iter().filter(|(_, c)| !c).map(|(p, _)| p).collect() }
}

/// `E332`, `W330`, `W331`, `W332` — on an element's own `linkProvenance:`, and on an anchor's `elementLinkProvenance:`
/// for each of its elements without a file of their own (GH #575; an entry for a qualified name that is not one of them
/// is `W097`, [`crate::fileless::stale_entries`]).
pub fn findings(elements: &[RawElement], reg: &LinkTypeRegistry, actors: &[String]) -> Vec<Finding> {
    let mut out = Vec::new();
    if !elements.iter().any(|e| e.frontmatter.link_provenance.is_some() || e.frontmatter.element_link_provenance.is_some()) {
        return out;
    }
    let sources = Sources::new(elements);
    let entry_findings = |out: &mut Vec<Finding>, file: &str, field: &str, e: &RawElement, entries: &[(String, Entry)]| {
        let mut push = |code: &'static str, severity: Severity, message: String| {
            out.push(Finding { code, file: file.to_string(), message, severity });
        };
        let linked: HashSet<String> = links(&e.frontmatter, reg).into_iter().map(|(_, t)| t).collect();
        for (target, entry) in entries {
            if !linked.contains(target) {
                push("W330", Severity::Warning, format!("`{field}:` on {} has an entry for `{target}`, which it does not link to — the key is the target exactly as written on the link", label(e)));
                continue;
            }
            if let Some(why) = entry.review_problem(actors) {
                push("W331", Severity::Warning, format!("the review of the link {} -> {target} does not count: {why}; have a person review it (`link-review accept`)", label(e)));
            }
            if entry.state(actors) == State::Rejected {
                let c = entry.check.as_ref();
                let who = c.map(|c| c.by.as_str()).unwrap_or("?");
                let why = c.and_then(|c| c.rationale.as_deref()).map(|r| format!(" ({r})")).unwrap_or_default();
                push("W332", Severity::Warning, format!("the link {} -> {target} was rejected by {who}{why} and no person has reviewed it — remove it, or review it with `link-review accept`", label(e)));
            }
        }
    };
    for e in elements.iter().filter(|e| e.frontmatter.link_provenance.is_some()) {
        let (mut entries, problems) = parse(&e.frontmatter);
        for p in problems {
            out.push(Finding { code: "E332", file: e.file_path.clone(), message: format!("`{FIELD}:` on {}: {p}", label(e)), severity: Severity::Error });
        }
        if let Some(anchor) = sources.anchor_of(e) {
            // The element has no file of its own: a review in its source is outside the write guard's reach.
            for (target, entry) in entries.iter_mut().filter(|(_, en)| en.reviewed_by.is_some()) {
                out.push(Finding {
                    code: "W331",
                    file: e.file_path.clone(),
                    message: format!(
                        "the review of the link {} -> {target} does not count: it is recorded in the element's own source, and an element without a file of its own keeps its reviews on its anchor {} (`{ELEMENT_FIELD}:`); have a person review it (`link-review accept`)",
                        label(e),
                        anchor.file_path
                    ),
                    severity: Severity::Warning,
                });
                entry.reviewed_by = None;
                entry.reviewed_at = None;
            }
        }
        entry_findings(&mut out, &e.file_path.clone(), FIELD, e, &entries);
    }
    for a in elements.iter().filter(|e| e.frontmatter.element_link_provenance.is_some()) {
        let (per_element, problems) = parse_elements(&a.frontmatter);
        for p in problems {
            out.push(Finding { code: "E332", file: a.file_path.clone(), message: format!("`{ELEMENT_FIELD}:` on {}: {p}", label(a)), severity: Severity::Error });
        }
        for (qname, entries) in per_element {
            let owned = elements.iter().find(|e| e.qualified_name == qname && sources.anchor_of(e).is_some_and(|o| o.qualified_name == a.qualified_name && o.file_path == a.file_path));
            if let Some(e) = owned {
                entry_findings(&mut out, &a.file_path, &format!("{ELEMENT_FIELD}: {qname}"), e, &entries);
            }
        }
    }
    out
}

// ── A review is a person's (REQ-TRS-EVCODE-004) ─────────────────────────────────────────────────

/// What an agent's write is judged on: the entries of one element and the targets it links to.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    owner: String,
    entries: Vec<(String, Entry)>,
    linked: HashSet<String>,
    /// The links are not known (an anchor's `elementLinkProvenance:` entry read from the file's text alone): every
    /// entry is taken to be of a link that remains.
    all_linked: bool,
}

fn linked(fm: &RawFrontmatter) -> HashSet<String> {
    links(fm, &crate::link_types::active()).into_iter().map(|(_, t)| t).collect()
}

/// One snapshot per key of an anchor's `elementLinkProvenance:`, owned by `<prefix><element qname>`.
fn element_snapshots(prefix: &str, fm: &RawFrontmatter, all_linked: bool) -> Vec<Snapshot> {
    parse_elements(fm)
        .0
        .into_iter()
        .map(|(q, entries)| Snapshot { owner: format!("{prefix}{q}"), entries, linked: HashSet::new(), all_linked })
        .collect()
}

/// The snapshots of every element with entries or links: its entries wherever they live ([`Sources`]), and — so that
/// a review written under a key that names no element yet is caught too — every key of every `elementLinkProvenance:`
/// as written.
pub fn collect(elements: &[RawElement]) -> Vec<Snapshot> {
    let sources = Sources::new(elements);
    let mut out: Vec<Snapshot> = elements
        .iter()
        .map(|e| Snapshot { owner: label(e).to_string(), entries: sources.entries(e).0, linked: linked(&e.frontmatter), all_linked: false })
        .filter(|s| !s.entries.is_empty() || !s.linked.is_empty())
        .collect();
    for a in elements.iter().filter(|e| e.frontmatter.element_link_provenance.is_some()) {
        out.extend(element_snapshots(&format!("{}#{ELEMENT_FIELD}:", a.file_path), &a.frontmatter, false));
    }
    out
}

/// The snapshots of one file's text: its own entries (owner left empty) and one per key of its
/// `elementLinkProvenance:` (owner the key; its links unknown, so every entry is taken as of a link that remains).
fn of_content(content: &str) -> Vec<Snapshot> {
    let (fm, _) = crate::frontmatter::split_frontmatter(content);
    let Some(f) = fm.and_then(|f| crate::frontmatter::parse_frontmatter(f).ok()) else { return Vec::new() };
    let mut out = vec![Snapshot { owner: String::new(), entries: parse(&f).0, linked: linked(&f), all_linked: false }];
    out.extend(element_snapshots("", &f, true));
    out
}

fn refuse(message: String) -> Refusal {
    Refusal {
        rule: "link review",
        message: format!("{message}; a person can run `link-review accept <source> <target> --by <name> --as-human`, or edit the file directly."),
    }
}

/// An agent may not write or change a review, nor drop or relabel an entry that still needs one while the
/// link remains.
pub fn check_change(before: &[Snapshot], after: &[Snapshot]) -> Result<(), Refusal> {
    // An owner gone from `after` has no entries left: an anchor's whole key removed, or an element deleted (whose links
    // went with it, unless they are not known).
    let gone: Vec<Snapshot> = before
        .iter()
        .filter(|b| !after.iter().any(|a| a.owner == b.owner))
        .map(|b| Snapshot { owner: b.owner.clone(), entries: Vec::new(), linked: HashSet::new(), all_linked: b.all_linked })
        .collect();
    let before: HashMap<&str, &Snapshot> = before.iter().map(|s| (s.owner.as_str(), s)).collect();
    for a in after.iter().chain(&gone) {
        let b = before.get(a.owner.as_str());
        let source = if a.owner.is_empty() { String::new() } else { format!("{} -> ", a.owner) };
        for (t, e) in &a.entries {
            let then = b.and_then(|b| b.entries.iter().find(|(bt, _)| bt == t)).map(|(_, e)| e);
            if e.reviewed_by.is_some() && then.map(|o| (&o.reviewed_by, &o.reviewed_at)) != Some((&e.reviewed_by, &e.reviewed_at)) {
                return Err(refuse(format!("the review of the link {source}{t} is recorded by a person, not by an agent")));
            }
        }
        for (t, old) in b.iter().flat_map(|b| &b.entries).filter(|(t, _)| a.all_linked || a.linked.contains(t)) {
            let now = a.entries.iter().find(|(nt, _)| nt == t).map(|(_, e)| e);
            let relabelled = needs_review(&old.method) && !now.is_some_and(|n| needs_review(&n.method));
            let unrejected = old.check.as_ref().is_some_and(|c| c.verdict == "rejected") && !now.is_some_and(|n| n.check.is_some());
            if old.reviewed_by.is_none() && (relabelled || unrejected) {
                return Err(refuse(format!("the link {source}{t} still needs a person's review, and an agent may not lift that")));
            }
        }
    }
    Ok(())
}

/// [`check_change`] on the text of one file before (`None`: a new file) and after a write. Both `linkProvenance:` and
/// an anchor's `elementLinkProvenance:` are judged (GH #575). The text is always parsed: a key written with a YAML
/// escape (`"link\x50rovenance"`) is the same key, so no substring test may decide that there is nothing to judge.
pub fn check_content(old: Option<&str>, new: &str) -> Result<(), Refusal> {
    check_change(&old.map(of_content).unwrap_or_default(), &of_content(new))
}

// ── Writing an entry ────────────────────────────────────────────────────────────────────────────

/// `content` with the entry for `target` set (`None`: removed). Only the `linkProvenance:` block is rewritten;
/// the result is checked to change nothing else, and a file the line edit cannot handle (CRLF, a flow mapping
/// closed at column 0) has its whole frontmatter re-serialised instead.
pub fn with_entry(content: &str, target: &str, entry: Option<&Entry>) -> Result<String, String> {
    with_entry_at(content, &[FIELD, target], entry)
}

/// [`with_entry`] for an element without a file of its own: `content` is its anchor's, and the entry is set under
/// `elementLinkProvenance:` → `qname` → `target` (GH #575). An element left with no entry loses its key.
pub fn with_element_entry(content: &str, qname: &str, target: &str, entry: Option<&Entry>) -> Result<String, String> {
    with_entry_at(content, &[ELEMENT_FIELD, qname, target], entry)
}

/// Set (or, `None`, remove) the entry at the key `path` — a top-level key, then map keys — pruning maps left empty.
fn set_at(map: &mut serde_yaml::Mapping, path: &[&str], entry: Option<&Entry>, field: &str) -> Result<(), String> {
    match path {
        [] => Ok(()),
        [last] => {
            match entry {
                Some(e) => {
                    map.insert(key(last), serde_yaml::to_value(e).map_err(|e| e.to_string())?);
                }
                None => {
                    map.remove(key(last));
                }
            }
            Ok(())
        }
        [first, rest @ ..] => {
            let mut inner = match map.get(key(first)) {
                None | Some(Value::Null) => serde_yaml::Mapping::new(),
                Some(Value::Mapping(m)) => m.clone(),
                Some(_) => return Err(format!("`{field}:` entry `{first}` is not a map (E332); fix it first")),
            };
            set_at(&mut inner, rest, entry, field)?;
            if inner.is_empty() {
                map.remove(key(first));
            } else {
                map.insert(key(first), Value::Mapping(inner));
            }
            Ok(())
        }
    }
}

fn with_entry_at(content: &str, path: &[&str], entry: Option<&Entry>) -> Result<String, String> {
    let field = path[0];
    let (fm, body) = crate::frontmatter::split_frontmatter(content);
    let fm = fm.ok_or("the file has no frontmatter")?;
    let mut doc: serde_yaml::Mapping = serde_yaml::from_str(fm).map_err(|e| e.to_string())?;
    let mut map = match doc.get(key(field)) {
        None | Some(Value::Null) => serde_yaml::Mapping::new(),
        Some(Value::Mapping(m)) => m.clone(),
        Some(_) => return Err(format!("`{field}:` is not a map (E332); fix it first")),
    };
    set_at(&mut map, &path[1..], entry, field)?;
    let block = if map.is_empty() {
        doc.remove(key(field));
        String::new()
    } else {
        doc.insert(key(field), Value::Mapping(map.clone()));
        let mut one = serde_yaml::Mapping::new();
        one.insert(key(field), Value::Mapping(map));
        serde_yaml::to_string(&one).map_err(|e| e.to_string())?
    };
    if !fm.contains('\r') {
        let lines: Vec<&str> = fm.split('\n').collect();
        let at = lines.iter().position(|l| l.starts_with(&format!("{field}:")));
        let mut out: Vec<&str> = Vec::new();
        match at {
            None => {
                out.extend(&lines);
                while out.last().is_some_and(|l| l.trim().is_empty()) {
                    out.pop();
                }
                out.extend(block.lines());
            }
            Some(i) => {
                let end = (i + 1..lines.len()).find(|&j| !lines[j].trim().is_empty() && !lines[j].starts_with([' ', '\t'])).unwrap_or(lines.len());
                out.extend(&lines[..i]);
                out.extend(block.lines());
                out.extend(&lines[end..]);
            }
        }
        // `split_frontmatter` may or may not leave the newline before the closing `---` in the text.
        let tail = if fm.ends_with('\n') && !out.last().is_some_and(|l| l.is_empty()) { "\n" } else { "" };
        let new_fm = format!("{}{tail}", out.join("\n"));
        if serde_yaml::from_str::<serde_yaml::Mapping>(&new_fm).is_ok_and(|m| m == doc) {
            let start = fm.as_ptr() as usize - content.as_ptr() as usize;
            return Ok(format!("{}{new_fm}{}", &content[..start], &content[start + fm.len()..]));
        }
    }
    let yaml = serde_yaml::to_string(&doc).map_err(|e| e.to_string())?;
    Ok(format!("---\n{yaml}---\n\n{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "---\ntype: PartDef   # kept\nname: A\nsatisfies: [REQ-A-001]\ntags:\n- x\n---\n\nBody.\n";

    fn yaml(s: &str) -> Value {
        serde_yaml::from_str(s).unwrap()
    }

    #[test]
    fn states_follow_method_check_and_review() {
        let actors = vec!["agent-*".to_string()];
        let st = |s: &str| parse_entry(&yaml(s)).unwrap().state(&actors);
        assert_eq!(st("{method: agent}"), State::Unreviewed);
        assert_eq!(st("{method: inferred}"), State::Unreviewed);
        assert_eq!(st("{method: manual}"), State::Asserted);
        assert_eq!(st("{method: imported}"), State::Asserted);
        assert_eq!(st("{method: unknown}"), State::Unattributed);
        assert_eq!(st("{method: agent, reviewedBy: alice}"), State::Reviewed);
        assert_eq!(st("{method: agent, reviewedBy: agent-9}"), State::Unreviewed);
        assert_eq!(st("{method: agent, by: bob, reviewedBy: bob}"), State::Unreviewed);
        assert_eq!(st("{method: agent, check: {by: c, verdict: confirmed}}"), State::Unreviewed);
        assert_eq!(st("{method: manual, check: {by: c, verdict: rejected}}"), State::Rejected);
        assert_eq!(st("{method: manual, check: {by: c, verdict: rejected}, reviewedBy: alice}"), State::Reviewed);
    }

    #[test]
    fn malformed_entries_are_problems() {
        for bad in [
            "x",
            "{}",
            "{method: guess}",
            "{method: agent, who: x}",
            "{method: agent, date: yesterday}",
            "{method: agent, reviewedAt: 2026-01-01}",
            "{method: agent, check: yes}",
            "{method: agent, check: {by: c}}",
            "{method: agent, check: {by: c, verdict: ok}}",
            "{method: agent, check: {by: c, verdict: confirmed, confidence: 3}}",
            "{method: [agent]}",
        ] {
            assert!(parse_entry(&yaml(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn writing_an_entry_leaves_the_rest_of_the_file_alone() {
        let one = with_entry(DOC, "REQ-A-001", Some(&Entry::new("agent"))).unwrap();
        assert_eq!(one, DOC.replace("- x\n---", "- x\nlinkProvenance:\n  REQ-A-001:\n    method: agent\n---"));
        let mut e = Entry::new("agent");
        e.reviewed_by = Some("alice: the \"lead\"".into());
        let two = with_entry(&one, "REQ-A-001", Some(&e)).unwrap();
        assert!(two.contains("type: PartDef   # kept"));
        assert_eq!(of_content(&two)[0].entries, vec![("REQ-A-001".to_string(), e)]);
        assert_eq!(with_entry(&two, "REQ-A-001", None).unwrap(), DOC);
    }

    #[test]
    fn a_flow_map_and_crlf_are_handled() {
        let flow = DOC.replace("tags:\n- x\n", "linkProvenance: {REQ-B: {method: manual}}\n");
        let out = with_entry(&flow, "REQ-A-001", Some(&Entry::new("agent"))).unwrap();
        assert_eq!(of_content(&out)[0].entries.len(), 2);
        let crlf = with_entry(&DOC.replace('\n', "\r\n"), "REQ-A-001", Some(&Entry::new("agent"))).unwrap();
        assert_eq!(of_content(&crlf)[0].entries.len(), 1);
    }

    #[test]
    fn an_agent_may_not_review_or_lift_a_review() {
        let with = |e: &str| format!("---\ntype: PartDef\nname: A\nsatisfies: [REQ-A-001]\nlinkProvenance:\n  REQ-A-001: {e}\n---\n");
        let unreviewed = with("{method: agent}");
        assert!(check_content(None, &unreviewed).is_ok());
        assert!(check_content(Some(&unreviewed), &with("{method: agent, reviewedBy: alice}")).is_err());
        assert!(check_content(None, &with("{method: agent, reviewedBy: alice}")).is_err());
        assert!(check_content(Some(&unreviewed), &with("{method: manual}")).is_err());
        assert!(check_content(Some(&unreviewed), DOC).is_err(), "entry dropped, link kept");
        assert!(check_content(Some(&unreviewed), "---\ntype: PartDef\nname: A\n---\n").is_ok(), "link removed too");
        let rejected = with("{method: manual, check: {by: c, verdict: rejected}}");
        assert!(check_content(Some(&rejected), &with("{method: manual}")).is_err());
        let reviewed = with("{method: agent, reviewedBy: alice}");
        assert!(check_content(Some(&reviewed), &reviewed.replace("name: A", "name: B")).is_ok());
    }

    const ANCHOR: &str = "---\ntype: Package\nname: Fw\nannotationFormat: c\nmarker: '//@s'\n---\n\nAnchor.\n";

    #[test]
    fn an_element_entry_is_written_under_the_anchor_and_removed_with_its_key() {
        let one = with_element_entry(ANCHOR, "Fw::Ctl", "REQ-A-001", Some(&Entry::new("agent"))).unwrap();
        assert!(one.contains("elementLinkProvenance:\n  Fw::Ctl:\n    REQ-A-001:\n      method: agent\n"), "{one}");
        let two = with_element_entry(&one, "Fw::Other", "REQ-B", Some(&Entry::new("manual"))).unwrap();
        let fm = crate::frontmatter::parse_frontmatter(crate::frontmatter::split_frontmatter(&two).0.unwrap()).unwrap();
        let parsed = parse_elements(&fm).0;
        assert_eq!(parsed.len(), 2, "{two}");
        let back = with_element_entry(&with_element_entry(&two, "Fw::Other", "REQ-B", None).unwrap(), "Fw::Ctl", "REQ-A-001", None).unwrap();
        assert_eq!(back, ANCHOR);
        assert!(with_element_entry(&ANCHOR.replace("---\n\n", "elementLinkProvenance: {Fw::Ctl: x}\n---\n\n"), "Fw::Ctl", "R", Some(&Entry::new("agent"))).is_err());
    }

    #[test]
    fn an_agent_may_not_review_under_element_link_provenance() {
        let with = |e: &str| ANCHOR.replace("---\n\n", &format!("elementLinkProvenance:\n  Fw::Ctl:\n    REQ-A-001: {e}\n---\n\n"));
        let unreviewed = with("{method: agent}");
        assert!(check_content(Some(ANCHOR), &unreviewed).is_ok(), "recording an agent's link is fine");
        assert!(check_content(Some(&unreviewed), &with("{method: agent, reviewedBy: alice}")).is_err());
        assert!(check_content(Some(ANCHOR), &with("{method: agent, reviewedBy: alice}")).is_err());
        assert!(check_content(None, &with("{method: manual, reviewedBy: alice}")).is_err(), "a new file");
        assert!(check_content(Some(&unreviewed), &with("{method: manual}")).is_err(), "relabelled");
        assert!(check_content(Some(&unreviewed), ANCHOR).is_err(), "dropped: the links are not known, so kept");
        // a review under a key that names no element yet, and one under an escaped key, are caught too
        let ghost = ANCHOR.replace("---\n\n", "elementLinkProvenance:\n  Fw::Ghost:\n    REQ-A-001: {method: agent, reviewedBy: alice}\n---\n\n");
        assert!(check_content(Some(ANCHOR), &ghost).is_err());
        let escaped = ANCHOR.replace("---\n\n", "\"elementLink\\x50rovenance\":\n  Fw::Ctl:\n    REQ-A-001: {method: agent, reviewedBy: alice}\n---\n\n");
        assert!(check_content(Some(ANCHOR), &escaped).is_err(), "{escaped}");
        let reviewed = with("{method: agent, reviewedBy: alice}");
        assert!(check_content(Some(&reviewed), &reviewed.replace("name: Fw", "name: Fw\ntags: [x]")).is_ok(), "an unrelated edit");
    }
}
