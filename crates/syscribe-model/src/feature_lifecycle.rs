//! The lifecycle of a feature in the catalogue (GH #620 item 3, `ADR-SYS-FEATLIFE-001`,
//! `REQ-TRS-FEATLIFE-001..006`).
//!
//! A `FeatureDef` (or a `featureTree:` entry, which the walker turns into one) may carry
//! `status: proposed | active | deprecated | retired`; absent means `active`. The status is the
//! feature's own and is never inherited by its children. A `deprecated` or `retired` feature may
//! name its successor with `replacedBy:` (a string or list of feature references, resolved like
//! `requires:`).
//!
//! Codes raised here, by `validate`:
//!
//! - `E007` a status outside the vocabulary;
//! - `E258` a `replacedBy:` that is malformed, names no `FeatureDef`, the feature itself or a
//!   retired feature, or sits on a `proposed`/`active` feature;
//! - `W236` a `review`/`approved`/`released` Configuration whose effective selection contains a
//!   deprecated feature, `W237` an `approved`/`released` one with a proposed feature, `E246` any
//!   non-retired Configuration with a retired feature (a retired Configuration is not checked);
//! - `W241` the direct dependants of a retired feature: a feature below it or whose `requires:`
//!   names it, and a non-draft element whose own `appliesWhen:` is false once every retired
//!   feature is deselected (three-valued evaluation).
//!
//! The SAT analyses add "not F" for every retired feature (`crate::feature_model`), and
//! `feature-check --deep` reports every feature or element dead only because of a retirement as
//! `W241` in place of `E224`/`W021`.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::element::{ElementType, RawElement};
use crate::validator::{Finding, Severity};

/// The four statuses of a feature, in lifecycle order.
pub const STATUSES: &[&str] = &["proposed", "active", "deprecated", "retired"];

/// A feature's lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lifecycle {
    Proposed,
    Active,
    Deprecated,
    Retired,
}

impl Lifecycle {
    pub fn parse(s: &str) -> Option<Lifecycle> {
        match s {
            "proposed" => Some(Lifecycle::Proposed),
            "active" => Some(Lifecycle::Active),
            "deprecated" => Some(Lifecycle::Deprecated),
            "retired" => Some(Lifecycle::Retired),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lifecycle::Proposed => "proposed",
            Lifecycle::Active => "active",
            Lifecycle::Deprecated => "deprecated",
            Lifecycle::Retired => "retired",
        }
    }

    /// Whether the feature may name a replacement (`replacedBy:`).
    pub fn may_be_replaced(self) -> bool {
        matches!(self, Lifecycle::Deprecated | Lifecycle::Retired)
    }
}

fn is_feature(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::FeatureDef)
}

/// The lifecycle of a `FeatureDef`: its `status:`, `active` when absent. A value outside the
/// vocabulary (`E007`) is read as `active`.
pub fn status(e: &RawElement) -> Lifecycle {
    e.frontmatter.status.as_deref().and_then(Lifecycle::parse).unwrap_or(Lifecycle::Active)
}

/// Whether `e` is a `retired` `FeatureDef`.
pub fn is_retired(e: &RawElement) -> bool {
    is_feature(e) && status(e) == Lifecycle::Retired
}

/// The qualified names of every retired feature.
pub fn retired(elements: &[RawElement]) -> HashSet<String> {
    elements.iter().filter(|e| is_retired(e)).map(|e| e.qualified_name.clone()).collect()
}

/// Whether any `FeatureDef` declares a lifecycle field (`status:` or `replacedBy:`).
pub fn any_declared(elements: &[RawElement]) -> bool {
    elements.iter().any(|e| is_feature(e) && (e.frontmatter.status.is_some() || e.frontmatter.replaced_by.is_some()))
}

/// `replacedBy:` as written: the references, or `Err` when the value is not a string or a list
/// of strings.
pub fn replaced_by_raw(e: &RawElement) -> Result<Vec<String>, String> {
    match &e.frontmatter.replaced_by {
        None | Some(serde_yaml::Value::Null) => Ok(Vec::new()),
        Some(serde_yaml::Value::String(s)) => Ok(vec![s.clone()]),
        Some(serde_yaml::Value::Sequence(seq)) => seq
            .iter()
            .map(|v| v.as_str().map(str::to_string).ok_or_else(|| "`replacedBy:` must be a feature reference or a list of them".to_string()))
            .collect(),
        Some(_) => Err("`replacedBy:` must be a feature reference or a list of them".to_string()),
    }
}

/// Resolve one `replacedBy:` entry of `holder` to the qualified name of the `FeatureDef` it
/// names (a qualified name or a `FEAT-*` id; a `featureTree:` dotted path was rewritten by the
/// walker), or say why it is not a valid replacement (`E258`).
pub fn check_replacement(elements: &[RawElement], alias: &HashMap<String, String>, holder: &RawElement, raw: &str) -> Result<String, String> {
    let q = crate::variability::canon_feature_ref(raw, alias);
    let Some(target) = elements.iter().find(|e| is_feature(e) && e.qualified_name == q) else {
        let resolver = crate::resolver::Resolver::new(elements);
        return Err(match resolver.resolve_ref(elements, raw) {
            Some(t) => format!(
                "`replacedBy: {raw}` names a {}, not a FeatureDef",
                t.frontmatter.element_type.as_ref().map(crate::baseline::element_type_name).unwrap_or_else(|| "element".into())
            ),
            None => format!("`replacedBy: {raw}` does not resolve to a FeatureDef ({}){}", crate::variability::FORMS_TREE_REF, crate::variability::did_you_mean_feature(raw, elements)),
        });
    };
    if target.qualified_name == holder.qualified_name {
        return Err(format!("`replacedBy: {raw}` names the feature itself"));
    }
    if status(target) == Lifecycle::Retired {
        return Err(format!("`replacedBy: {raw}` names '{}', which is retired — name a feature a product can still select", target.qualified_name));
    }
    Ok(target.qualified_name.clone())
}

/// The replacements of feature `q` that resolve, as qualified names, in the order written.
pub fn replaced_by(elements: &[RawElement], q: &str) -> Vec<String> {
    let alias = crate::variability::feature_id_to_qname(elements);
    let Some(e) = elements.iter().find(|e| is_feature(e) && e.qualified_name == q) else { return Vec::new() };
    replaced_by_raw(e).unwrap_or_default().iter().map(|r| crate::variability::canon_feature_ref(r, &alias)).collect()
}

/// The end of each replacement chain of `q`: `replacedBy:` followed through deprecated features
/// to the first feature that is not deprecated (`ADR-SYS-FEATLIFE-001` decision 2). Sorted, no
/// duplicates; a cycle stops where it closes.
pub fn replacement_ends(elements: &[RawElement], q: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::from([q.to_string()]);
    let mut stack: Vec<String> = replaced_by(elements, q);
    while let Some(r) = stack.pop() {
        if !seen.insert(r.clone()) {
            continue;
        }
        match elements.iter().find(|e| is_feature(e) && e.qualified_name == r) {
            Some(t) if status(t) == Lifecycle::Deprecated && !replaced_by(elements, &r).is_empty() => stack.extend(replaced_by(elements, &r)),
            _ => out.push(r),
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The Configurations whose effective (closed) selection contains feature `q`, by their status
/// (`(none)` for a Configuration without one), each list sorted by id.
pub fn selected_by(elements: &[RawElement], q: &str) -> BTreeMap<String, Vec<String>> {
    let alias = crate::variability::feature_id_to_qname(elements);
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::Configuration)) {
        if crate::variability::canon_selection(&c.frontmatter.feature_selections(), &alias).get(q).copied() == Some(true) {
            out.entry(c.frontmatter.status.clone().unwrap_or_else(|| "(none)".into())).or_default().push(crate::staging::label(c));
        }
    }
    for v in out.values_mut() {
        v.sort();
    }
    out
}

/// The `lifecycle` object of a reader (`feature --json`, `features --json`, `show --json`):
/// `{status, replacedBy, replacement}` — `replacement` the active ends of the chain — or `None` for
/// an active feature that names no replacement, so the output of a model without lifecycle fields
/// does not change.
pub fn lifecycle_json(elements: &[RawElement], e: &RawElement) -> Option<serde_json::Value> {
    let st = status(e);
    if st == Lifecycle::Active && e.frontmatter.replaced_by.is_none() {
        return None;
    }
    let q = &e.qualified_name;
    Some(serde_json::json!({
        "status": st.name(),
        "replacedBy": replaced_by(elements, q),
        "replacement": replacement_ends(elements, q),
    }))
}

fn finding(code: &'static str, file: &str, message: String, severity: Severity) -> Finding {
    Finding { code, file: file.to_string(), message, severity }
}

/// The nearest retired ancestor of each non-retired feature, by the feature tree's parent chain.
fn retired_ancestors(elements: &[RawElement]) -> HashMap<String, String> {
    let tree = crate::feature_tree::feature_tree(elements);
    let parent: HashMap<&str, Option<&str>> = tree.iter().map(|n| (n.qname.as_str(), n.parent.as_deref())).collect();
    let retired = retired(elements);
    let mut out = HashMap::new();
    for n in &tree {
        if retired.contains(&n.qname) {
            continue;
        }
        let mut cur = n.parent.as_deref();
        let mut steps = 0;
        while let Some(p) = cur {
            if retired.contains(p) {
                out.insert(n.qname.clone(), p.to_string());
                break;
            }
            steps += 1;
            if steps > tree.len() {
                break; // a parentFeature: cycle, reported elsewhere
            }
            cur = parent.get(p).copied().flatten();
        }
    }
    out
}

/// The `validate` findings of the feature lifecycle (module docs). Empty, and cheap, for a model
/// whose features declare no `status:` and no `replacedBy:`.
pub fn findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut out = Vec::new();
    if !any_declared(elements) {
        return out;
    }
    let alias = crate::variability::feature_id_to_qname(elements);
    let features: Vec<&RawElement> = elements.iter().filter(|e| is_feature(e)).collect();
    let by_q: HashMap<&str, &RawElement> = features.iter().map(|e| (e.qualified_name.as_str(), *e)).collect();

    // E007 and E258 on each feature.
    for e in &features {
        if let Some(s) = e.frontmatter.status.as_deref() {
            if Lifecycle::parse(s).is_none() {
                out.push(finding(
                    "E007",
                    &e.file_path,
                    format!("unknown FeatureDef status '{s}' on '{}' — one of {} (absent means active)", e.qualified_name, STATUSES.join(", ")),
                    Severity::Error,
                ));
            }
        }
        if e.frontmatter.replaced_by.is_none() {
            continue;
        }
        let st = status(e);
        if !st.may_be_replaced() {
            out.push(finding(
                "E258",
                &e.file_path,
                format!("'{}' is {} and names a replacement: only a deprecated or retired feature has `replacedBy:` — set `status: deprecated` or drop the field", e.qualified_name, st.name()),
                Severity::Error,
            ));
            continue;
        }
        match replaced_by_raw(e) {
            Err(m) => out.push(finding("E258", &e.file_path, format!("{m} (on '{}')", e.qualified_name), Severity::Error)),
            Ok(refs) => {
                for r in refs {
                    if let Err(m) = check_replacement(elements, &alias, e, &r) {
                        out.push(finding("E258", &e.file_path, format!("{m} (on '{}')", e.qualified_name), Severity::Error));
                    }
                }
            }
        }
    }

    // W236 / W237 / E246 on each Configuration, over its effective (closed) selection.
    let ctx = crate::staging::StageContext::new(elements);
    for (i, c) in elements.iter().enumerate().filter(|(_, e)| e.frontmatter.element_type == Some(ElementType::Configuration)) {
        let cst = c.frontmatter.status.as_deref().unwrap_or("");
        if cst == "retired" {
            continue;
        }
        let implied = c.frontmatter.implied_feature_selections();
        let why = |q: &str| -> String {
            // The explicit feature at the bottom of the chain of implications.
            let mut cur = q.to_string();
            let mut seen = HashSet::new();
            let mut mandatory = false;
            loop {
                match implied.get(&cur) {
                    Some(Some(child)) if seen.insert(cur.clone()) => cur = child.clone(),
                    Some(None) => {
                        mandatory = true;
                        break;
                    }
                    _ => break,
                }
            }
            match (cur == q, mandatory) {
                (true, false) => String::new(),
                (true, true) => " (implied: a mandatory member of a selected feature)".to_string(),
                (false, false) => format!(" (implied by its selected descendant '{cur}')"),
                (false, true) => format!(" (implied by its descendant '{cur}', a mandatory member of a selected feature)"),
            }
        };
        let label = crate::staging::label(c);
        for (q, on) in ctx.closed_selection(i) {
            if !on {
                continue;
            }
            let Some(f) = by_q.get(q.as_str()) else { continue };
            match status(f) {
                Lifecycle::Retired => out.push(finding(
                    "E246",
                    &c.file_path,
                    format!("Configuration '{label}' selects '{q}'{}, which is retired: no product may contain it{} — deselect it", why(&q), replacement_hint(elements, &q)),
                    Severity::Error,
                )),
                Lifecycle::Deprecated if matches!(cst, "review" | "approved" | "released") => out.push(finding(
                    "W236",
                    &c.file_path,
                    format!("{cst} Configuration '{label}' selects '{q}'{}, which is deprecated{}", why(&q), replacement_hint(elements, &q)),
                    Severity::Warning,
                )),
                Lifecycle::Proposed if matches!(cst, "approved" | "released") => out.push(finding(
                    "W237",
                    &c.file_path,
                    format!("{cst} Configuration '{label}' selects '{q}'{}, which is only proposed: no released product should rely on it until it is active", why(&q)),
                    Severity::Warning,
                )),
                _ => {}
            }
        }
    }

    // W241 — what a retirement makes dead (the direct cases).
    let retired = retired(elements);
    if retired.is_empty() {
        return out;
    }
    for (q, anc) in retired_ancestors(elements) {
        if let Some(f) = by_q.get(q.as_str()) {
            out.push(finding(
                "W241",
                &f.file_path,
                format!("feature '{q}' is in no product: it is below '{anc}', which is retired — retire it too (`status: retired`) or move it"),
                Severity::Warning,
            ));
        }
    }
    for f in &features {
        if retired.contains(&f.qualified_name) {
            continue;
        }
        let reqs: Vec<String> = f
            .frontmatter
            .requires
            .as_deref()
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str())
            .map(|r| crate::variability::canon_feature_ref(r, &alias))
            .filter(|r| retired.contains(r))
            .collect();
        for r in reqs {
            out.push(finding(
                "W241",
                &f.file_path,
                format!("feature '{}' is in no product: it requires '{r}', which is retired — retire it too or change the constraint", f.qualified_name),
                Severity::Warning,
            ));
        }
    }
    let pkg = crate::variability::package_conditions(elements);
    for e in elements {
        if e.frontmatter.applies_when.is_none()
            || e.frontmatter.status.as_deref() == Some("draft")
            || matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef) | Some(ElementType::Configuration))
        {
            continue;
        }
        let Some(expr) = crate::variability::effective_expr(e, &pkg).map(|x| x.canonicalize(&|q: &str| crate::variability::canon_feature_ref(q, &alias))) else {
            continue;
        };
        let known = |q: &str| if retired.contains(q) { Some(false) } else { None };
        if expr.eval_tri(&known) == Some(false) {
            let mut names: Vec<String> = expr.operands().into_iter().filter(|o| retired.contains(o)).collect();
            names.sort();
            names.dedup();
            out.push(finding(
                "W241",
                &e.file_path,
                format!(
                    "'{}' is in no product: its appliesWhen is false once the retired feature(s) {} are deselected — remove the element or change its appliesWhen",
                    e.frontmatter.id.as_deref().unwrap_or(&e.qualified_name),
                    names.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ")
                ),
                Severity::Warning,
            ));
        }
    }
    out
}

/// ` — use 'X'` naming the end of the replacement chain of `q`, or nothing when it names none.
fn replacement_hint(elements: &[RawElement], q: &str) -> String {
    let ends = replacement_ends(elements, q);
    if ends.is_empty() {
        String::new()
    } else {
        format!("; its replacement is {}", ends.iter().map(|e| format!("'{e}'")).collect::<Vec<_>>().join(", "))
    }
}

/// What `configure` marks (`ADR-SYS-FEATLIFE-001` decision 6).
pub struct ConfigureMarks {
    /// Every retired feature, sorted: deselected in every product.
    pub retired: Vec<String>,
    /// Every deprecated feature with the ends of its replacement chain, sorted.
    pub deprecated: Vec<(String, Vec<String>)>,
}

/// The retired and deprecated features of the model, for `configure`.
pub fn configure_marks(elements: &[RawElement]) -> ConfigureMarks {
    let mut retired: Vec<String> = Vec::new();
    let mut deprecated: Vec<(String, Vec<String>)> = Vec::new();
    for e in elements.iter().filter(|e| is_feature(e)) {
        match status(e) {
            Lifecycle::Retired => retired.push(e.qualified_name.clone()),
            Lifecycle::Deprecated => deprecated.push((e.qualified_name.clone(), replacement_ends(elements, &e.qualified_name))),
            _ => {}
        }
    }
    retired.sort();
    deprecated.sort();
    ConfigureMarks { retired, deprecated }
}
