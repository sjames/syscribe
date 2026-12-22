//! `PlanningItem` acceptance criteria (GH #624, `ADR-SYS-PLANITEM-003`, `REQ-TRS-PLANITEM-015..020`).
//!
//! An item may declare `acceptance: [{id: A<n>, text}]`: what it has to deliver, written before the work
//! starts. An `evidence:` entry names the criteria it proves with `criterion: A1` (or a list). A criterion
//! is **met** by an entry naming it that is not waived and resolves (the test `E719` uses), except that a
//! `ref:` to a PlanningItem counts only once that item is `done`; it is **waived** when only waived entries
//! (a non-empty `rationale:`) name it; otherwise it is **unmet**. A `done` item that declares criteria must
//! meet every one (`E737`, leaf or composite, nothing rolled up). The state is computed from the evidence,
//! never stored.
//!
//! Codes: `E734` malformed list/entry, `E735` duplicate id, `E736` a `criterion:` that is malformed or names
//! an id the item does not define, `E737` a done item with an unmet criterion, `W335` the field on another
//! type (ignored there). `I914` (a prose acceptance section or task list with no field) is in
//! [`crate::hints`]. A criterion is cited `PI-X#A1` ([`crate::req_items`]).

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::validator::{Finding, Severity};
use serde::Serialize;
use serde_yaml::Value;
use std::collections::{BTreeMap, HashSet};

/// One well-formed criterion and the item that declares it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    /// The owning item's stable id (else its qualified name).
    pub item: String,
    pub item_qualified_name: String,
    pub id: String,
    pub text: String,
}

impl Criterion {
    /// `PI-X#A1`.
    pub fn reference(&self) -> String {
        format!("{}#{}", self.item, self.id)
    }
}

fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// A YAML scalar as text; mappings, sequences and null are not text.
fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn field(m: &serde_yaml::Mapping, key: &str) -> Option<String> {
    m.get(Value::String(key.into())).and_then(scalar).filter(|s| !s.trim().is_empty())
}

/// `A<digits>`.
pub fn is_criterion_id(s: &str) -> bool {
    s.len() >= 2 && s.starts_with('A') && s[1..].bytes().all(|b| b.is_ascii_digit())
}

fn is_pi(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::PlanningItem)
}

/// The criteria of one element and the problems found in them: `(code, message)`. Only a `PlanningItem` has
/// criteria; anything else yields nothing.
pub fn parse(e: &RawElement) -> (Vec<Criterion>, Vec<(&'static str, String)>) {
    if !is_pi(e) {
        return (Vec::new(), Vec::new());
    }
    match &e.frontmatter.acceptance {
        Some(raw) => parse_value(&label(e), &e.qualified_name, raw),
        None => (Vec::new(), Vec::new()),
    }
}

/// The criteria in a `.md` file's text, when it is a PlanningItem whose frontmatter parses (the item is named by
/// its `id`; the qualified name is left empty).
pub fn parse_content(content: &str) -> Vec<Criterion> {
    let (Some(yaml), _) = crate::frontmatter::split_frontmatter(content) else { return Vec::new() };
    let Ok(fm) = crate::frontmatter::parse_frontmatter(yaml) else { return Vec::new() };
    if fm.element_type != Some(ElementType::PlanningItem) {
        return Vec::new();
    }
    match &fm.acceptance {
        Some(raw) => parse_value(fm.id.as_deref().unwrap_or(""), "", raw).0,
        None => Vec::new(),
    }
}

/// The criteria of one item's `acceptance:` value; `item` is its stable id (else qualified name).
pub fn parse_value(item: &str, qualified_name: &str, raw: &Value) -> (Vec<Criterion>, Vec<(&'static str, String)>) {
    let mut out = Vec::new();
    let mut problems: Vec<(&'static str, String)> = Vec::new();
    let entries = match raw {
        Value::Sequence(s) => s,
        // `acceptance:` with nothing after it declares nothing.
        Value::Null => return (out, problems),
        _ => {
            problems.push(("E734", format!("`acceptance:` on {item} must be a list of `{{id: A<n>, text}}` mappings")));
            return (out, problems);
        }
    };
    let mut seen: HashSet<String> = HashSet::new();
    for (i, entry) in entries.iter().enumerate() {
        let n = i + 1;
        let Value::Mapping(m) = entry else {
            problems.push(("E734", format!("acceptance criterion #{n} on {item} is not a mapping — write `{{id: A{n}, text: …}}`")));
            continue;
        };
        let Some(id) = field(m, "id") else {
            problems.push(("E734", format!("acceptance criterion #{n} on {item} has no `id` (expected `A1`, `A2`, …)")));
            continue;
        };
        if !is_criterion_id(&id) {
            problems.push(("E734", format!("acceptance criterion id `{id}` on {item} must look like `A1`")));
            continue;
        }
        let Some(text) = field(m, "text") else {
            problems.push(("E734", format!("acceptance criterion {item}#{id} has no `text`")));
            continue;
        };
        if !seen.insert(id.clone()) {
            problems.push(("E735", format!("acceptance criterion id `{id}` is used more than once on {item}")));
            continue;
        }
        out.push(Criterion { item: item.to_string(), item_qualified_name: qualified_name.to_string(), id, text });
    }
    (out, problems)
}

/// The criteria an `evidence:` entry names: empty when it has no `criterion:`; `Err` when the value is not an
/// `A<n>` string or a non-empty list of them.
pub fn entry_criteria(entry: &Value) -> Result<Vec<String>, String> {
    let Some(m) = entry.as_mapping() else { return Ok(Vec::new()) };
    let Some(v) = m.get(Value::String("criterion".into())) else { return Ok(Vec::new()) };
    let bad = |what: &str| Err(format!("`criterion: {what}` is not a criterion id (`A1`) or a list of them"));
    match v {
        Value::String(s) if is_criterion_id(s.trim()) => Ok(vec![s.trim().to_string()]),
        Value::Sequence(items) if !items.is_empty() => {
            let mut out = Vec::new();
            for x in items {
                match x.as_str().map(str::trim) {
                    Some(s) if is_criterion_id(s) => out.push(s.to_string()),
                    _ => return bad(&serde_yaml::to_string(v).unwrap_or_default().trim().replace('\n', " ")),
                }
            }
            Ok(out)
        }
        Value::Sequence(_) => bad("[]"),
        other => bad(&serde_yaml::to_string(other).unwrap_or_default().trim().replace('\n', " ")),
    }
}

/// `E734`/`E735` for a malformed `acceptance:`, `E736` for an evidence `criterion:` that is malformed or names
/// an id the item does not define, `W335` for `acceptance:` on an element that is not a PlanningItem.
pub fn findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut out = Vec::new();
    for e in elements {
        if e.frontmatter.acceptance.is_some() && !is_pi(e) {
            out.push(Finding {
                code: "W335",
                file: e.file_path.clone(),
                message: format!(
                    "`acceptance:` on {} is ignored — only a PlanningItem has acceptance criteria; move them to the PlanningItem that delivers the work (a product obligation belongs in a Requirement), or remove the field",
                    label(e)
                ),
                severity: Severity::Warning,
            });
            continue;
        }
        if !is_pi(e) {
            continue;
        }
        let (crits, problems) = parse(e);
        for (code, message) in problems {
            out.push(Finding { code, file: e.file_path.clone(), message, severity: Severity::Error });
        }
        let defined: Vec<&str> = crits.iter().map(|c| c.id.as_str()).collect();
        for entry in e.frontmatter.evidence.iter().flatten() {
            let what = crate::planning_evidence::entry_label(entry);
            let named = match entry_criteria(entry) {
                Ok(n) => n,
                Err(why) => {
                    out.push(error736(e, &format!("evidence entry `{what}` on {}: {why}", label(e)), &defined));
                    continue;
                }
            };
            for id in named.iter().filter(|id| !defined.contains(&id.as_str())) {
                out.push(error736(e, &format!("evidence entry `{what}` on {} names criterion {id}, which the item does not define", label(e)), &defined));
            }
        }
    }
    out
}

fn error736(e: &RawElement, msg: &str, defined: &[&str]) -> Finding {
    let tail = if defined.is_empty() {
        format!(" — {} declares no `acceptance:` criteria; add one with `syscribe set {} acceptance.add text=…` or drop the `criterion:`", label(e), label(e))
    } else {
        format!(" (defined: {})", defined.join(", "))
    };
    Finding { code: "E736", file: e.file_path.clone(), message: format!("{msg}{tail}"), severity: Severity::Error }
}

// ── state ────────────────────────────────────────────────────────────────────

/// What one evidence entry naming a criterion does for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Not waived and resolving: the criterion is met.
    Proof,
    /// Waived (its `rationale:`): the criterion is met as waived.
    Waived(String),
    /// A `ref:` to a PlanningItem that is not `done` yet: `(item, status)`.
    NotDone(String, String),
    /// Not waived and its target does not resolve.
    Unresolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Met,
    Waived,
    Unmet,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Met => "met",
            State::Waived => "waived",
            State::Unmet => "unmet",
        }
    }
}

/// One criterion with its state and the evidence entries naming it.
#[derive(Debug, Clone)]
pub struct Evaluated {
    pub criterion: Criterion,
    pub state: State,
    /// The entries naming it, labelled (`ref: TC-X-001`), with what each does for it.
    pub entries: Vec<(String, Verdict)>,
}

impl Evaluated {
    /// The rationale of each waived entry naming it.
    pub fn waivers(&self) -> Vec<&str> {
        self.entries.iter().filter_map(|(_, v)| if let Verdict::Waived(r) = v { Some(r.as_str()) } else { None }).collect()
    }

    /// Why an unmet criterion is unmet, in words: no entry names it, or the entries that do do not count.
    pub fn why_unmet(&self) -> String {
        if self.entries.is_empty() {
            return "has no evidence".to_string();
        }
        let parts: Vec<String> = self
            .entries
            .iter()
            .map(|(l, v)| match v {
                Verdict::NotDone(item, status) => format!("`{l}` ({item} is {status}, it counts once done)"),
                Verdict::Unresolved => format!("`{l}` (does not resolve)"),
                _ => format!("`{l}`"),
            })
            .collect();
        format!("has only evidence that does not count: {}", parts.join(", "))
    }

    /// One line: `A2 met`, `A3 waived: <rationale>`, `A1 unmet (… )`.
    pub fn describe(&self) -> String {
        match self.state {
            State::Met => format!("{} met", self.criterion.id),
            State::Waived => format!("{} waived: {}", self.criterion.id, self.waivers().join("; ")),
            State::Unmet => format!("{} unmet ({})", self.criterion.id, self.why_unmet()),
        }
    }

    /// `{id, text, state, evidence: [<entry label>], waived?: [<rationale>]}` (`steps --json`, `context --format json`).
    pub fn to_json(&self) -> serde_json::Value {
        let mut v = serde_json::json!({
            "id": self.criterion.id,
            "text": self.criterion.text,
            "state": self.state.name(),
            "evidence": self.entries.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>(),
        });
        let w = self.waivers();
        if !w.is_empty() {
            v["waived"] = serde_json::json!(w);
        }
        if self.state == State::Unmet {
            v["why"] = serde_json::json!(self.why_unmet());
        }
        v
    }
}

/// What `entry` does for a criterion it names. `resolves` is the `E719` test for an entry's own target.
pub fn entry_verdict(entry: &Value, elements: &[RawElement], resolver: &Resolver, resolves: &dyn Fn(&Value) -> bool) -> Verdict {
    if crate::planning_evidence::entry_is_waived(entry) {
        let r = entry.get("rationale").and_then(Value::as_str).unwrap_or("").trim().to_string();
        return Verdict::Waived(r);
    }
    if !resolves(entry) {
        return Verdict::Unresolved;
    }
    // A step still open proves nothing: a `ref:` to a PlanningItem counts once that item is done.
    if let Some(r) = entry.get("ref").and_then(Value::as_str) {
        if let Some(t) = resolver.resolve_ref(elements, r).filter(|t| is_pi(t)) {
            let status = t.frontmatter.status.as_deref().unwrap_or("");
            if status != "done" {
                return Verdict::NotDone(label(t), if status.is_empty() { "(no status)".to_string() } else { status.to_string() });
            }
        }
    }
    Verdict::Proof
}

/// Each criterion of `e` with its state, in declared order. `resolves` is the `E719` test for an entry's own
/// target (the validator's, so the two never disagree).
pub fn evaluate(e: &RawElement, elements: &[RawElement], resolver: &Resolver, resolves: &dyn Fn(&Value) -> bool) -> Vec<Evaluated> {
    let crits = parse(e).0;
    if crits.is_empty() {
        return Vec::new();
    }
    let entries: Vec<(&Value, Vec<String>)> =
        e.frontmatter.evidence.iter().flatten().map(|v| (v, entry_criteria(v).unwrap_or_default())).filter(|(_, c)| !c.is_empty()).collect();
    crits
        .into_iter()
        .map(|c| {
            let mine: Vec<(String, Verdict)> = entries
                .iter()
                .filter(|(_, ids)| ids.contains(&c.id))
                .map(|(v, _)| (crate::planning_evidence::entry_label(v), entry_verdict(v, elements, resolver, resolves)))
                .collect();
            let state = if mine.iter().any(|(_, v)| *v == Verdict::Proof) {
                State::Met
            } else if mine.iter().any(|(_, v)| matches!(v, Verdict::Waived(_))) {
                State::Waived
            } else {
                State::Unmet
            };
            Evaluated { criterion: c, state, entries: mine }
        })
        .collect()
}

/// [`evaluate`] for a caller outside the validator: entries resolve exactly as `validate` resolves them under
/// `config` (commits checked in the model's repository, or the one an entry's `repo:` names).
pub fn evaluate_with_config(e: &RawElement, elements: &[RawElement], resolver: &Resolver, config: &crate::config::ValidateConfig) -> Vec<Evaluated> {
    if parse(e).0.is_empty() {
        return Vec::new();
    }
    let commits = crate::commit_evidence::CommitCheck::with_base(
        config.model_root.as_deref(),
        crate::commit_evidence::repo_base(config).as_deref(),
        e.frontmatter.evidence.iter().flatten().filter(|v| !crate::planning_evidence::entry_is_waived(v)),
    );
    evaluate(e, elements, resolver, &|v| crate::validator::evidence_entry_target_resolves(v, elements, resolver, config, &commits))
}

/// The `E737` message for a done item with unmet criteria, or `None` when every criterion is met.
pub fn unmet_message(e: &RawElement, evals: &[Evaluated]) -> Option<String> {
    let unmet: Vec<&Evaluated> = evals.iter().filter(|x| x.state == State::Unmet).collect();
    if unmet.is_empty() {
        return None;
    }
    let id = label(e);
    let each: Vec<String> = unmet.iter().map(|x| format!("criterion {} (\"{}\") {}", x.criterion.id, x.criterion.text, x.why_unmet())).collect();
    let cmd_id = if unmet.len() == 1 { unmet[0].criterion.id.clone() } else { "<id>".to_string() };
    Some(format!(
        "PlanningItem {id} is `status: done` but {} — add {} with `syscribe set {id} evidence.add ref=<id> criterion={cmd_id}` (or path=<file>, commit=<sha>)",
        each.join("; "),
        if unmet.len() == 1 { "it" } else { "evidence for each" }
    ))
}

/// The `done` check's pass line: `all 3 criteria met (A3 waived: <rationale>)`.
pub fn pass_summary(evals: &[Evaluated]) -> String {
    let waived: Vec<String> = evals.iter().filter(|x| x.state == State::Waived).map(|x| format!("{} waived: {}", x.criterion.id, x.waivers().join("; "))).collect();
    let n = evals.len();
    let head = if n == 1 { "the 1 criterion is met".to_string() } else { format!("all {n} criteria met") };
    if waived.is_empty() {
        head
    } else {
        format!("{head} ({})", waived.join("; "))
    }
}

/// `{total, met, waived}` for `list --json` (`met` counts criteria met by real proof; `waived` those met only by
/// waivers).
pub fn counts(evals: &[Evaluated]) -> serde_json::Value {
    serde_json::json!({
        "total": evals.len(),
        "met": evals.iter().filter(|x| x.state == State::Met).count(),
        "waived": evals.iter().filter(|x| x.state == State::Waived).count(),
    })
}

// ── the agent rule: add, never remove or reword (decision 8) ──────────────────

/// Every PlanningItem's criteria as `(id, text)`, keyed by the item's stable id (else qualified name). An item
/// with no criteria is present with an empty list, so dropping its last criterion is seen.
pub fn snapshot(elements: &[RawElement]) -> BTreeMap<String, Vec<(String, String)>> {
    elements.iter().filter(|e| is_pi(e)).map(|e| (label(e), parse(e).0.into_iter().map(|c| (c.id, c.text)).collect())).collect()
}

/// The refusal message for an agent's write that removes or rewords a criterion.
fn refusal(item: &str, id: &str, what: &str) -> String {
    format!(
        "{item}#{id} would be {what}: an agent may add acceptance criteria but not remove or reword one — a person removes or rewords a criterion. If it cannot be met as written, record a question (`syscribe set {item} question.add text=…`) or a waived evidence entry naming it (`evidence.add … criterion={id} rationale=…`), and leave the criterion as it is."
    )
}

/// Refuse a change that removes a criterion of an item present before and after, or changes its `text`.
/// Additions and reordering pass; an item absent from `after` (deleted, or moved under another name) is not
/// compared.
pub fn check_change(before: &BTreeMap<String, Vec<(String, String)>>, after: &BTreeMap<String, Vec<(String, String)>>) -> Result<(), String> {
    for (item, crits) in before {
        let Some(now) = after.get(item) else { continue };
        for (id, text) in crits {
            match now.iter().find(|(i, _)| i == id) {
                None => return Err(refusal(item, id, "removed")),
                Some((_, t)) if t.trim() != text.trim() => return Err(refusal(item, id, "reworded")),
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// [`check_change`] on the text of one file before (`None`: a new file, which passes) and after a write.
pub fn check_content(old: Option<&str>, new: &str) -> Result<(), String> {
    let Some(old) = old else { return Ok(()) };
    let before = parse_content(old);
    if before.is_empty() {
        return Ok(());
    }
    let item = before[0].item.clone();
    let to_map = |cs: Vec<Criterion>| -> Vec<(String, String)> { cs.into_iter().map(|c| (c.id, c.text)).collect() };
    let b = BTreeMap::from([(item.clone(), to_map(before))]);
    let a = BTreeMap::from([(item, to_map(parse_content(new)))]);
    check_change(&b, &a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pi(acceptance: &str) -> String {
        format!("---\nid: PI-1\ntype: PlanningItem\nname: P\nstatus: todo\n{acceptance}---\n\nx\n")
    }

    #[test]
    fn ids_and_entry_criteria_parse() {
        assert!(is_criterion_id("A1") && is_criterion_id("A12"));
        assert!(!is_criterion_id("A") && !is_criterion_id("a1") && !is_criterion_id("Q1") && !is_criterion_id("A1x"));
        let e = |s: &str| serde_yaml::from_str::<Value>(s).unwrap();
        assert_eq!(entry_criteria(&e("{ref: X}")).unwrap(), Vec::<String>::new());
        assert_eq!(entry_criteria(&e("{ref: X, criterion: A1}")).unwrap(), vec!["A1"]);
        assert_eq!(entry_criteria(&e("{ref: X, criterion: [A1, A2]}")).unwrap(), vec!["A1", "A2"]);
        assert!(entry_criteria(&e("{ref: X, criterion: one}")).is_err());
        assert!(entry_criteria(&e("{ref: X, criterion: []}")).is_err());
        assert!(entry_criteria(&e("{ref: X, criterion: [A1, b]}")).is_err());
        assert!(entry_criteria(&e("{ref: X, criterion: 1}")).is_err());
    }

    #[test]
    fn malformed_lists_and_entries_are_problems() {
        let v = |s: &str| serde_yaml::from_str::<Value>(s).unwrap();
        let (c, p) = parse_value("PI-1", "", &v("[{id: A1, text: a}, {id: A1, text: b}, {id: B2, text: c}, {id: A3}, x, {text: t}]"));
        assert_eq!(c.len(), 1);
        let codes: Vec<&str> = p.iter().map(|(c, _)| *c).collect();
        assert_eq!(codes, vec!["E735", "E734", "E734", "E734", "E734"]);
        assert_eq!(parse_value("PI-1", "", &v("text")).1[0].0, "E734");
        assert!(parse_value("PI-1", "", &Value::Null).1.is_empty());
    }

    #[test]
    fn an_agent_may_add_and_reorder_but_not_remove_or_reword() {
        let two = pi("acceptance:\n  - id: A1\n    text: one\n  - id: A2\n    text: two\n");
        assert!(check_content(None, &two).is_ok(), "a new file");
        assert!(check_content(Some(&pi("")), &two).is_ok(), "the first criteria");
        let three = pi("acceptance:\n  - id: A2\n    text: two\n  - id: A1\n    text: one\n  - id: A3\n    text: three\n");
        assert!(check_content(Some(&two), &three).is_ok(), "reorder and add");
        let dropped = pi("acceptance:\n  - id: A2\n    text: two\n");
        let err = check_content(Some(&two), &dropped).unwrap_err();
        assert!(err.contains("PI-1#A1") && err.contains("removed") && err.contains("a person"), "{err}");
        let reworded = pi("acceptance:\n  - id: A1\n    text: one, mostly\n  - id: A2\n    text: two\n");
        assert!(check_content(Some(&two), &reworded).unwrap_err().contains("reworded"));
        assert!(check_content(Some(&two), &pi("")).is_err(), "the whole list dropped");
        assert!(check_content(Some(&two), &two.replace("name: P", "name: Q")).is_ok(), "an unrelated edit");
    }
}
