//! `textDocument/completion` (ADR-SYS-LSP-002): field-aware id/qname candidates for
//! cross-reference fields (REQ-TRS-LSP-008), plus enum candidates for `type`/`status`
//! (REQ-TRS-LSP-009).

use std::path::Path;

use tower_lsp::lsp_types::*;

use crate::query::type_label;
use syscribe_model::element::RawElement;

use super::store::LspStore;

/// For a cross-reference field, the element-type label(s) a valid value must resolve
/// to, given the enclosing element's own type label. `None` means the field is not a
/// recognized element cross-reference (no field-aware filtering applies) — notably
/// `implementedBy`, which is a source-artifact **path**, not a model element reference.
fn cross_ref_target_types(field: &str, enclosing_type: &str) -> Option<Vec<String>> {
    match field {
        "supertype" | "subsets" | "references" | "crosses" | "redefines" => Some(vec![enclosing_type.to_string()]),
        "typedBy" => Some(vec![if enclosing_type.ends_with("Def") {
            enclosing_type.to_string()
        } else {
            format!("{enclosing_type}Def")
        }]),
        // satisfies/verifies/derivedFrom all point upstream to a Requirement
        // (§12.1 OSLC link direction).
        "derivedFrom" | "verifies" | "satisfies" => Some(vec!["Requirement".to_string()]),
        "breakdownAdr" => Some(vec!["ADR".to_string()]),
        _ => None,
    }
}

/// The frontmatter fields whose values name other elements, beyond the fields
/// [`cross_ref_target_types`] filters candidates for: the skeletons (GH #381) turn an example
/// value of any of these into an empty tab stop. `features` names elements by its map keys
/// on a `Configuration` only.
const REFERENCE_FIELDS: &[&str] = &[
    "allocatedFrom", "allocatedTo", "featureModel", "members", "fromZone", "toZone", "assetOwner", "relatedSafetyGoal", "goal",
    "faultSet", "mitigatedBy", "achieves", "parent", "blockedBy", "supersedes", "subject", "runsOn", "appliesTo", "supports",
    "derivedFromSafetyGoal", "derivedFromCybersecurityGoal", "exhibitsStates", "clients", "suppliers", "models", "fmeaRef", "ftaRef",
    "subConfigurations",
    // GH #383 owner decision (with #384): the remaining fields a template fills with a `-PREFIX-` id.
    "testCases", "reviews", "hazardousEvents", "topEvent", "damageScenarios", "hazardRef", "assets", "threatScenarios",
];

/// True when `field` of an element of type `ty` holds element references: as its values, or
/// (`features` of a `Configuration`) as its map keys.
pub(super) fn is_reference_field(field: &str, ty: &str) -> bool {
    cross_ref_target_types(field, ty).is_some() || REFERENCE_FIELDS.contains(&field) || (field == "features" && ty == "Configuration")
}

/// The valid `status:` values for an element type, sourced from the same domain table
/// `mcp`'s `describe_type`/`template` tools already use — not a second hand-maintained
/// copy. Empty when the type has no defined status domain.
fn status_domain(type_name: &str) -> Vec<String> {
    crate::mcp::type_field_specs(type_name)
        .into_iter()
        .find(|f| f.get("name").and_then(|n| n.as_str()) == Some("status"))
        .and_then(|f| f.get("enum").cloned())
        .and_then(|e| e.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

/// The nearest enclosing top-level frontmatter key for `line` (0-indexed), or `None`
/// if `line` is outside the frontmatter block. A "top-level" line has no leading
/// whitespace and contains `:` — anything indented under it (list items, nested
/// values) belongs to that key.
fn enclosing_frontmatter_field(lines: &[&str], line: usize) -> Option<String> {
    if lines.first().copied() != Some("---") {
        return None;
    }
    let close = lines.iter().enumerate().skip(1).find(|(_, l)| **l == "---").map(|(i, _)| i)?;
    if line == 0 || line >= close {
        return None;
    }
    for l in lines.iter().take(line + 1).skip(1).rev() {
        if !l.starts_with(char::is_whitespace) {
            if let Some((key, _)) = l.split_once(':') {
                let key = key.trim();
                if !key.is_empty() {
                    return Some(key.to_string());
                }
            }
        }
    }
    None
}

/// Completion at `position` of `text` (the editor's buffer for `path`). Skeletons come first
/// (REQ-TRS-LSP-018); then frontmatter keys (REQ-TRS-LSP-017), the product-line contexts,
/// enumerated values with their meanings (REQ-TRS-LSP-020), and the cross-reference and
/// `type:`/`status:` candidates.
pub(super) fn candidates(store: &LspStore, path: &Path, text: &str, position: Position) -> Option<CompletionResponse> {
    let answer = super::keys::completion(store, path, text, position);
    let with = |mut items: Vec<CompletionItem>| {
        let mut all = answer.skeletons.clone();
        all.append(&mut items);
        Some(CompletionResponse::Array(all))
    };
    let ple = || super::ple_completion::candidates(store, path, text, position);
    let rest = match (&answer.keys, &answer.values) {
        (Some((items, true)), _) => Some(items.clone()),
        (Some((items, false)), _) => Some(match ple() {
            Some(CompletionResponse::Array(a)) => a,
            Some(CompletionResponse::List(l)) => l.items,
            None => items.clone(),
        }),
        (None, _) => match ple() {
            Some(CompletionResponse::Array(a)) => Some(a),
            Some(CompletionResponse::List(l)) => Some(l.items),
            None => answer.values.clone().or_else(|| other(store, path, text, position)),
        },
    };
    match rest {
        Some(items) => with(items),
        None if !answer.skeletons.is_empty() => with(Vec::new()),
        None => None,
    }
}

/// The cross-reference and `type:`/`status:` candidates (REQ-TRS-LSP-008/009).
fn other(store: &LspStore, path: &Path, text: &str, position: Position) -> Option<Vec<CompletionItem>> {
    let lines: Vec<&str> = text.lines().collect();
    let field = enclosing_frontmatter_field(&lines, position.line as usize)?;

    let path_str = path.to_string_lossy();
    let enclosing: Option<&RawElement> = store.elements.iter().find(|e| e.file_path == path_str);
    let enclosing_type = enclosing.and_then(|e| e.frontmatter.element_type.as_ref()).map(type_label).unwrap_or("");

    if field == "status" {
        let items: Vec<CompletionItem> = status_domain(enclosing_type)
            .into_iter()
            .map(|s| CompletionItem { label: s, kind: Some(CompletionItemKind::ENUM_MEMBER), ..Default::default() })
            .collect();
        return Some(items);
    }
    if field == "type" {
        let items: Vec<CompletionItem> = crate::mcp::known_type_names()
            .into_iter()
            .map(|t| CompletionItem { label: t.to_string(), kind: Some(CompletionItemKind::ENUM_MEMBER), ..Default::default() })
            .collect();
        return Some(items);
    }

    let target_types = cross_ref_target_types(&field, enclosing_type)?;
    let items: Vec<CompletionItem> = store
        .elements
        .iter()
        .filter(|e| {
            e.frontmatter
                .element_type
                .as_ref()
                .map(type_label)
                .map(|t| target_types.iter().any(|tt| tt == t))
                .unwrap_or(false)
        })
        .map(|e| CompletionItem {
            label: e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone()),
            detail: e.frontmatter.name.clone(),
            kind: Some(CompletionItemKind::REFERENCE),
            ..Default::default()
        })
        .collect();
    Some(items)
}
