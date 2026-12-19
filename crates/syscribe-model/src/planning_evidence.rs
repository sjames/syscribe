//! PlanningItem evidence, read across the model (GH #456, `REQ-TRS-PIEV-001`).
//!
//! `validate` (`W319`, behind `[planning] require_testcase_evidence`) and `coverage` share
//! [`testcases_without_planning_evidence`], so the warning and the report never disagree.

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use std::collections::HashSet;

/// The `ref:` values of a PlanningItem's `evidence:` entries, in authored order.
pub fn evidence_refs(e: &RawElement) -> impl Iterator<Item = &str> {
    e.frontmatter
        .evidence
        .iter()
        .flatten()
        .filter_map(|v| v.as_mapping())
        .filter_map(|m| m.get(serde_yaml::Value::String("ref".into())).and_then(|v| v.as_str()))
}

/// Whether an `evidence:` entry is a waiver: its own `rationale:` is a non-empty string (`REQ-TRS-PLANITEM-005`).
/// A waiver excuses the entry's own check (`E716`/`E717`/`E728`) and never counts as proof that the item is done
/// (`E719`), whether or not its target resolves.
pub fn entry_is_waived(entry: &serde_yaml::Value) -> bool {
    entry
        .as_mapping()
        .and_then(|m| m.get(serde_yaml::Value::String("rationale".into())))
        .and_then(|v| v.as_str())
        .is_some_and(|r| !r.trim().is_empty())
}

/// An `evidence:` entry in a line, as written: `ref: TC-X-001`, `path: src/a.rs`, `commit: 3f9c2a1` (GH #593).
pub fn entry_label(entry: &serde_yaml::Value) -> String {
    let Some(m) = entry.as_mapping() else { return "(not a mapping)".to_string() };
    let scalar = |v: &serde_yaml::Value| match v {
        serde_yaml::Value::String(s) => Some(s.clone()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    ["ref", "path", "commit"]
        .iter()
        .find_map(|k| m.get(serde_yaml::Value::String((*k).into())).and_then(scalar).map(|v| format!("{k}: {v}")))
        .unwrap_or_else(|| "(no ref, path or commit)".to_string())
}

/// The waived entries of a PlanningItem's `evidence:`, labelled ([`entry_label`]), in authored order (GH #593).
pub fn waived_entries(e: &RawElement) -> Vec<String> {
    e.frontmatter.evidence.iter().flatten().filter(|v| entry_is_waived(v)).map(entry_label).collect()
}

/// Why a done leaf has no proof, in words, for `E719` and the `require_before_done` refusal (GH #593): there is
/// no `evidence:` at all, every entry is a waiver (named), or no unwaived entry resolves (the waivers named too).
pub fn missing_proof(e: &RawElement) -> String {
    let all = e.frontmatter.evidence.as_deref().unwrap_or(&[]);
    let waived = waived_entries(e);
    let named = |w: &[String]| w.iter().map(|x| format!("`{x}`")).collect::<Vec<_>>().join(", ");
    if all.is_empty() {
        "it has no `evidence:` entry".to_string()
    } else if waived.len() == all.len() {
        format!(
            "its only evidence is waived ({}): an entry with a `rationale:` is a waiver and does not count as proof — remove the `rationale:` from an entry that is real proof, or add one that is",
            named(&waived)
        )
    } else if waived.is_empty() {
        "none of its `evidence:` entries resolves".to_string()
    } else {
        format!("none of its unwaived `evidence:` entries resolves, and the waived ones ({}) do not count", named(&waived))
    }
}

/// Every `status: active` TestCase that no PlanningItem's `evidence: - ref:` names, in model order.
///
/// A `ref:` names a TestCase when it resolves to it by stable id or qualified name (the resolution
/// `E716` uses). A ref is counted whatever the entry's `rationale:` and whatever the item's status:
/// the question is whether the work is recorded against a plan, not whether the item is finished.
pub fn testcases_without_planning_evidence<'a>(elements: &'a [RawElement], resolver: &Resolver) -> Vec<&'a RawElement> {
    let named: HashSet<&str> = elements
        .iter()
        .filter(|e| e.frontmatter.element_type == Some(ElementType::PlanningItem))
        .flat_map(evidence_refs)
        .filter_map(|r| resolver.resolve_ref(elements, r))
        .map(|t| t.qualified_name.as_str())
        .collect();
    elements
        .iter()
        .filter(|e| e.frontmatter.element_type == Some(ElementType::TestCase))
        .filter(|e| e.frontmatter.status.as_deref() == Some("active"))
        .filter(|e| !named.contains(e.qualified_name.as_str()))
        .collect()
}
