//! `Configuration` inheritance through `derivedFrom:` (spec §9.8, GH #137).
//!
//! A `Configuration` may name **one** base `Configuration` in `derivedFrom:`.
//! It inherits the base's *effective* `features:` selections and
//! `parameterBindings:` (so inheritance chains compose), and its own entries
//! override the inherited ones:
//!
//! - **features** — the effective selection is the base's effective selection
//!   overlaid by the child's own `features:` map, matched on the canonical
//!   feature key (a `FEAT-*` id and the FeatureDef's qualified name name the
//!   same feature). The result is keyed by qualified name.
//! - **parameterBindings** — every child entry is kept; an inherited entry is
//!   kept unless the child binds the same `<feature>.<param>` itself, or the
//!   child's **effective** (tree-closed) selection deselects that feature
//!   (`ADR-SYS-CFGVAL-003` decision 5, `REQ-TRS-CFGVAL-016`): a binding for a
//!   feature the child switched off, directly or through the feature tree, is
//!   not carried over.
//! - **overrides** — a child entry that gives a key a different value than the
//!   nearest ancestor authoring it is an *override*; it must be listed in the
//!   child's own `overrides:` (`W234` otherwise, `W235` for a stale entry,
//!   `E245` for a malformed one — [`override_findings`]). A staged ancestor's
//!   decision cannot be overridden at all (`E754`, `crate::staging`).
//! - Nothing else is inherited (`subConfigurations:`, `featureModel:`,
//!   `buildOverrides:`, `status:` … stay per-file).
//!
//! The walker materializes the result ([`apply_configuration_inheritance`]) into
//! a non-serialized slot on the child's frontmatter, so every consumer that
//! reads [`RawFrontmatter::feature_selections`] /
//! [`RawFrontmatter::effective_parameter_bindings`] — projection, `matrix`,
//! `configure`, `validate --config`/`--all-configs`, `feature-check`,
//! `build-config`, `subConfigurations:` peers — sees the inherited selection,
//! while the authored file (and anything that re-serializes it) is untouched.
//!
//! Structural problems are reported by the validator from [`analyse`]:
//! `E234` dangling base, `E235` base is not a `Configuration`, `E236` cycle,
//! `E237` more than one base, and `E215` (§9.11) base not `approved`/`released`.
//! A child with any of E234–E237 inherits nothing.
//!
//! [`RawFrontmatter::feature_selections`]: crate::element::RawFrontmatter::feature_selections
//! [`RawFrontmatter::effective_parameter_bindings`]: crate::element::RawFrontmatter::effective_parameter_bindings

use std::collections::{BTreeMap, HashMap};

use crate::element::{ElementType, InheritedConfiguration, RawElement};
use crate::variability;

/// One structural problem with a `Configuration`'s `derivedFrom:`.
#[derive(Debug, Clone, PartialEq)]
pub enum InheritanceProblem {
    /// `E234` — the base reference resolves to no element.
    Dangling { child: usize, target: String },
    /// `E235` — the base reference resolves to an element that is not a `Configuration`.
    NotConfiguration { child: usize, target: String, found: String },
    /// `E236` — the child is on a `derivedFrom:` cycle (the chain, child first).
    Cycle { child: usize, chain: Vec<String> },
    /// `E237` — more than one base is named.
    MultipleBases { child: usize, count: usize },
    /// `E215` — the (valid) base is not `approved` or `released`.
    UnreleasedBase { child: usize, base: String, status: String },
}

fn is_configuration(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::Configuration))
}

fn display_id(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// Resolve a reference by exact qualified name, then by stable id.
fn find(elements: &[RawElement], r: &str) -> Option<usize> {
    let r = r.trim();
    elements
        .iter()
        .position(|e| e.qualified_name == r)
        .or_else(|| elements.iter().position(|e| e.frontmatter.id.as_deref() == Some(r)))
}

/// The inheritance structure of the model: each `Configuration` index with a
/// valid, acyclic single base mapped to that base's index, plus every problem
/// found. Pure — reads only the authored `derivedFrom:` fields.
pub fn analyse(elements: &[RawElement]) -> (HashMap<usize, usize>, Vec<InheritanceProblem>) {
    let mut base_of: HashMap<usize, usize> = HashMap::new();
    let mut problems = Vec::new();
    for (i, e) in elements.iter().enumerate() {
        if !is_configuration(e) {
            continue;
        }
        let refs: Vec<&String> = e
            .frontmatter
            .derived_from
            .iter()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .collect();
        match refs.len() {
            0 => continue,
            1 => {}
            n => {
                problems.push(InheritanceProblem::MultipleBases { child: i, count: n });
                continue;
            }
        }
        let target = refs[0];
        match find(elements, target) {
            None => problems.push(InheritanceProblem::Dangling { child: i, target: target.clone() }),
            Some(b) if !is_configuration(&elements[b]) => {
                let found = elements[b]
                    .frontmatter
                    .element_type
                    .as_ref()
                    .map(|t| format!("{t:?}"))
                    .unwrap_or_else(|| "untyped element".into());
                problems.push(InheritanceProblem::NotConfiguration { child: i, target: target.clone(), found });
            }
            Some(b) => {
                base_of.insert(i, b);
            }
        }
    }
    // Cycle detection: follow each chain; any node that revisits itself is on a
    // cycle. Cycle members inherit nothing.
    let mut on_cycle: Vec<usize> = Vec::new();
    for &start in base_of.keys() {
        let mut chain = vec![start];
        let mut cur = start;
        while let Some(&next) = base_of.get(&cur) {
            if next == start {
                on_cycle.push(start);
                let names = chain.iter().map(|&k| display_id(&elements[k])).collect::<Vec<_>>();
                problems.push(InheritanceProblem::Cycle { child: start, chain: names });
                break;
            }
            if chain.contains(&next) {
                break; // leads into a cycle it is not part of
            }
            chain.push(next);
            cur = next;
        }
    }
    for c in &on_cycle {
        base_of.remove(c);
    }
    // A child whose chain still leads into a cycle has no well-defined
    // inheritance either: drop it (the cycle members carry the E236).
    let mut leads_into_cycle = Vec::new();
    for &start in base_of.keys() {
        let mut cur = start;
        let mut steps = 0usize;
        while let Some(&next) = base_of.get(&cur) {
            cur = next;
            steps += 1;
            if steps > elements.len() {
                leads_into_cycle.push(start);
                break;
            }
        }
        if on_cycle.contains(&cur) {
            leads_into_cycle.push(start);
        }
    }
    for c in &leads_into_cycle {
        base_of.remove(c);
    }
    // E215: a valid base must be approved or released.
    for (&child, &base) in &base_of {
        let status = elements[base].frontmatter.status.as_deref().unwrap_or("");
        if !matches!(status, "approved" | "released") {
            problems.push(InheritanceProblem::UnreleasedBase {
                child,
                base: display_id(&elements[base]),
                status: if status.is_empty() { "(none)".into() } else { status.to_string() },
            });
        }
    }
    problems.sort_by_key(|p| match p {
        InheritanceProblem::Dangling { child, .. }
        | InheritanceProblem::NotConfiguration { child, .. }
        | InheritanceProblem::Cycle { child, .. }
        | InheritanceProblem::MultipleBases { child, .. }
        | InheritanceProblem::UnreleasedBase { child, .. } => *child,
    });
    (base_of, problems)
}

/// The feature part of a `<feature>.<param>` binding key, canonicalized.
fn binding_feature(key: &str, alias: &HashMap<String, String>) -> String {
    match key.rsplit_once('.') {
        Some((f, _)) => variability::canon_feature_ref(f, alias),
        None => key.to_string(),
    }
}

fn canon_binding_key(key: &str, alias: &HashMap<String, String>) -> String {
    match key.rsplit_once('.') {
        Some((f, p)) => format!("{}.{}", variability::canon_feature_ref(f, alias), p),
        None => key.to_string(),
    }
}

/// Compute (memoized) the effective selection and bindings of element `i`.
fn effective(
    i: usize,
    elements: &[RawElement],
    base_of: &HashMap<usize, usize>,
    alias: &HashMap<String, String>,
    memo: &mut HashMap<usize, InheritedConfiguration>,
) -> InheritedConfiguration {
    if let Some(done) = memo.get(&i) {
        return done.clone();
    }
    let fm = &elements[i].frontmatter;
    let own_sel = variability::canon_selection(&fm.declared_feature_selections(), alias);
    let own_bind = fm.parameter_bindings.clone();
    let result = match base_of.get(&i) {
        None => InheritedConfiguration { features: own_sel, parameter_bindings: own_bind, ..Default::default() },
        Some(&b) => {
            let base = effective(b, elements, base_of, alias, memo);
            // features: base overlaid by own.
            let mut features: BTreeMap<String, bool> = base.features.clone();
            for (k, v) in &own_sel {
                features.insert(k.clone(), *v);
            }
            // parameterBindings: own entries + non-overridden inherited ones for
            // features the child did not explicitly deselect.
            let own_map = match &own_bind {
                Some(serde_yaml::Value::Mapping(m)) => m.clone(),
                _ => serde_yaml::Mapping::new(),
            };
            let own_keys: std::collections::HashSet<String> = own_map
                .keys()
                .filter_map(|k| k.as_str())
                .map(|k| canon_binding_key(k, alias))
                .collect();
            let mut merged = serde_yaml::Mapping::new();
            if let Some(serde_yaml::Value::Mapping(bm)) = &base.parameter_bindings {
                for (k, v) in bm {
                    let Some(ks) = k.as_str() else { continue };
                    if own_keys.contains(&canon_binding_key(ks, alias)) {
                        continue;
                    }
                    if own_sel.get(&binding_feature(ks, alias)) == Some(&false) {
                        continue;
                    }
                    merged.insert(k.clone(), v.clone());
                }
            }
            for (k, v) in own_map {
                merged.insert(k, v);
            }
            let parameter_bindings = if merged.is_empty() && own_bind.is_none() && base.parameter_bindings.is_none() {
                None
            } else {
                Some(serde_yaml::Value::Mapping(merged))
            };
            InheritedConfiguration { features, parameter_bindings, ..Default::default() }
        }
    };
    memo.insert(i, result.clone());
    result
}

/// Materialize inheritance: every `Configuration` with a valid base gets its
/// effective selection/bindings stored in the non-serialized
/// `frontmatter.inherited` slot. Configurations without a (valid) base are left
/// exactly as authored. Called by the walker after all elements load.
///
/// Idempotent over the **full** element set: any previously materialized slot
/// is cleared first, so it is safe — and required — to re-run after a
/// consumer rebuilds some elements' frontmatter from YAML (the slot is
/// `#[serde(skip)]`, so a re-parsed `Configuration` silently loses its
/// inherited selection) or edits a `derivedFrom:` base. The LSP's rename
/// candidate model is one such consumer (GH #146, `REQ-TRS-VAR-007`). A
/// single `Configuration` must never be re-derived on its own: its effective
/// selection depends on its base chain, so only the full set is meaningful.
pub fn apply_configuration_inheritance(elements: &mut [RawElement]) {
    for e in elements.iter_mut() {
        e.frontmatter.inherited = None;
    }
    inherit_selections(elements);
    // The tree closure first, so that the abstract features are derived from a selection in which
    // the unnamed mandatory members and ancestors are already on (`ADR-SYS-CFGVAL-002`).
    close_selections(elements);
    // An abstract feature's value is derived from each Configuration's effective selection, so
    // it must follow inheritance here, for the walker and for every consumer that re-runs it.
    crate::feature_model::derive_abstract_selections(elements);
    // Again, from the authored and derived values: a derived abstract value is an entry the
    // closure never changes, and a mandatory member of an abstract feature follows it.
    close_selections(elements);
    // Inherited bindings follow the closed selection (`ADR-SYS-CFGVAL-003` decision 5).
    drop_deselected_inherited_bindings(elements);
}

/// Drop every **inherited** `parameterBindings:` entry whose feature the Configuration's effective
/// (tree-closed) selection deselects (`ADR-SYS-CFGVAL-003` decision 5, `REQ-TRS-CFGVAL-016`): an
/// override that switches a feature off through the feature tree (the only selected child of a
/// parent, whose mandatory member then follows the parent) takes the base's bindings of it along.
/// An own binding is never dropped (it stays `E203`), and neither is the binding of a feature a later
/// stage can still select (`REQ-TRS-GENVAR-005`) or of a feature outside the local tree.
fn drop_deselected_inherited_bindings(elements: &mut [RawElement]) {
    if !elements.iter().any(|e| matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef))) {
        return;
    }
    let mut updates: Vec<(usize, serde_yaml::Mapping)> = Vec::new();
    {
        let ctx = crate::staging::StageContext::new(elements);
        let alias = variability::feature_id_to_qname(elements);
        for (i, e) in elements.iter().enumerate() {
            if !is_configuration(e) || ctx.base(i).is_none() {
                continue;
            }
            let Some(inh) = e.frontmatter.inherited.as_deref() else { continue };
            let Some(serde_yaml::Value::Mapping(bm)) = &inh.parameter_bindings else { continue };
            let own: std::collections::HashSet<String> = ctx.own_bindings(i).into_keys().collect();
            let states = crate::resolved_variability::feature_states(&ctx, elements, i, ctx.stage(i));
            let deselected = |k: &str| {
                states.state.get(&binding_feature(k, &alias)) == Some(&crate::resolved_variability::FeatureState::Deselected)
            };
            let kept: serde_yaml::Mapping = bm
                .iter()
                .filter(|(k, _)| k.as_str().is_none_or(|k| own.contains(&canon_binding_key(k, &alias)) || !deselected(k)))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if kept.len() != bm.len() {
                updates.push((i, kept));
            }
        }
    }
    for (i, kept) in updates {
        if let Some(inh) = elements[i].frontmatter.inherited.as_deref_mut() {
            inh.parameter_bindings = Some(serde_yaml::Value::Mapping(kept));
        }
    }
}

/// A value as a finding message shows it: a scalar as written, anything else as one line of YAML.
fn show_value(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => s.clone(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// One `overrides:` entry resolved against the model: the canonical key and whether it names a
/// parameter, or why it names nothing.
fn resolve_override_entry(
    entry: &str,
    alias: &HashMap<String, String>,
    features: &HashMap<String, std::collections::HashSet<String>>,
) -> Option<(String, bool)> {
    let e = entry.trim();
    let f = variability::canon_feature_ref(e, alias);
    if features.contains_key(&f) {
        return Some((f, false));
    }
    let (feat, param) = e.rsplit_once('.')?;
    let feat = variability::canon_feature_ref(feat.trim(), alias);
    features.get(&feat).filter(|ps| ps.contains(param.trim())).map(|_| (format!("{feat}.{}", param.trim()), true))
}

/// `W234`, `W235` and `E245` (`ADR-SYS-CFGVAL-003` decision 3, `REQ-TRS-CFGVAL-013`/`-014`): an
/// override of an unstaged ancestor's decision that the Configuration's own `overrides:` does not
/// list; an `overrides:` entry that overrides nothing; a malformed `overrides:` or an entry naming no
/// local `FeatureDef` or declared parameter. An override of a staged ancestor's decision is `E754`
/// (`crate::staging`), never `W234`, and listing it is not stale. `overrides:` is not inherited.
pub fn override_findings(elements: &[RawElement]) -> Vec<crate::validator::Finding> {
    use crate::validator::{Finding, Severity};
    let mut out = Vec::new();
    if !elements.iter().any(is_configuration) {
        return out;
    }
    let ctx = crate::staging::StageContext::new(elements);
    let alias = variability::feature_id_to_qname(elements);
    let mut features: HashMap<String, std::collections::HashSet<String>> = HashMap::new();
    for fd in elements.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef))) {
        let params = fd
            .frontmatter
            .parameters
            .iter()
            .flatten()
            .filter_map(|p| p.get("name").and_then(|n| n.as_str()).map(str::to_string))
            .collect();
        features.insert(fd.qualified_name.clone(), params);
    }
    let push = |out: &mut Vec<Finding>, code: &'static str, file: &str, message: String| {
        let severity = if code.starts_with('E') { Severity::Error } else { Severity::Warning };
        out.push(Finding { code, file: file.to_string(), message, severity });
    };
    for (i, e) in elements.iter().enumerate() {
        if !is_configuration(e) {
            continue;
        }
        let (file, me) = (e.file_path.as_str(), display_id(e));
        // The declared keys, canonical.
        let mut declared: Vec<(String, String, bool)> = Vec::new();
        match &e.frontmatter.overrides {
            None => {}
            Some(serde_yaml::Value::Sequence(items)) => {
                for item in items {
                    let Some(entry) = item.as_str() else {
                        push(&mut out, "E245", file, format!(
                            "Configuration '{me}' overrides: entry {} is not a string — write each entry as a feature reference or a `<feature>.<param>` key",
                            show_value(item)));
                        continue;
                    };
                    match resolve_override_entry(entry, &alias, &features) {
                        Some((key, param)) => declared.push((entry.to_string(), key, param)),
                        // With no feature model in the model nothing resolves (as `features:` keys are not
                        // checked then, E239): only the shape of the list is judged.
                        None if features.is_empty() => {}
                        None => push(&mut out, "E245", file, format!(
                            "Configuration '{me}' overrides: entry '{entry}' names no FeatureDef or declared parameter of this model ({}); a key of a subConfigurations: tier is not part of the derivedFrom: chain and cannot be overridden",
                            variability::FORMS_PARAM_REF)),
                    }
                }
            }
            Some(other) => push(&mut out, "E245", file, format!(
                "Configuration '{me}' overrides: must be a list of feature references or `<feature>.<param>` keys, not {} — write `overrides: [{}]`",
                show_value(other), show_value(other))),
        }
        let has_derived_from = e.frontmatter.derived_from.iter().flatten().any(|s| !s.trim().is_empty());
        // W235: an entry that overrides nothing. A Configuration whose base is broken (E234–E237)
        // inherits nothing; that finding is the one to fix, so its entries are not judged.
        if ctx.base(i).is_some() || !has_derived_from {
            let own_sel = ctx.own_selection(i);
            let own_bind = ctx.own_bindings(i);
            for (entry, key, param) in &declared {
                let own = if *param { own_bind.get(key).cloned() } else { own_sel.get(key).map(|b| serde_yaml::Value::Bool(*b)) };
                let why = if !has_derived_from {
                    Some("it has no derivedFrom:, so it inherits nothing to override".to_string())
                } else if own.is_none() {
                    Some(format!("it does not set '{key}' itself"))
                } else {
                    match ctx.nearest_author(i, key, *param) {
                        None => Some(format!("no derivedFrom: ancestor sets '{key}', so its entry is not an override")),
                        Some((a, was)) if own.as_ref().is_some_and(|v| crate::staging::same_value(v, &was)) => Some(format!(
                            "its value equals the one '{}' set ({}) — a restatement is not an override",
                            display_id(&elements[a]), show_value(&was))),
                        Some(_) => None,
                    }
                };
                if let Some(why) = why {
                    push(&mut out, "W235", file, format!(
                        "Configuration '{me}' lists '{entry}' in overrides: but {why}; remove the entry"));
                }
            }
        }
        // W234: an override of an unstaged ancestor's decision that overrides: does not list.
        for o in ctx.overrides(i) {
            if ctx.stage(o.from).is_some() || declared.iter().any(|(_, k, _)| *k == o.key) {
                continue;
            }
            let (what, verb) = if o.param { ("parameter", "bound it to") } else { ("feature", "set it to") };
            push(&mut out, "W234", file, format!(
                "Configuration '{me}' overrides {what} '{}' ({}) — '{}' {verb} {}; declare the change with `overrides: [{}]`, or restate the inherited value",
                o.key, show_value(&o.now), display_id(&elements[o.from]), show_value(&o.was), o.key));
        }
    }
    out
}

/// Close each `Configuration`'s selection under the feature tree (`ADR-SYS-CFGVAL-002`,
/// `REQ-TRS-CFGVAL-007`): add, as selected, every feature
/// [`crate::resolved_variability::feature_states`] selects although no entry names it — an
/// ancestor of a selected feature, a mandatory member of a selected parent, a mandatory top-level
/// feature — and record why in `inherited.implied`. An entry the Configuration, an ancestor or the
/// abstract-feature derivation writes is never changed. A Configuration with no selection (`W016`)
/// is left alone, and so is one at a stage that leaves the parent of a mandatory member undecided
/// (the member is open with it). Re-running recomputes the closure from the explicit entries.
pub fn close_selections(elements: &mut [RawElement]) {
    if !elements.iter().any(|e| matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef))) {
        return;
    }
    let mut updates: Vec<(usize, InheritedConfiguration)> = Vec::new();
    {
        let ctx = crate::staging::StageContext::new(elements);
        let alias = variability::feature_id_to_qname(elements);
        for (i, e) in elements.iter().enumerate() {
            if !is_configuration(e) {
                continue;
            }
            let fm = &e.frontmatter;
            let explicit = variability::canon_selection(&fm.explicit_feature_selections(), &alias);
            let had = fm.inherited.as_ref().is_some_and(|h| !h.implied.is_empty());
            if explicit.is_empty() {
                if had {
                    // Nothing explicit left: drop a stale closure.
                    let mut inh = fm.inherited.as_deref().cloned().unwrap_or_default();
                    inh.features = explicit;
                    inh.implied.clear();
                    updates.push((i, inh));
                }
                continue;
            }
            let states = crate::resolved_variability::feature_states(&ctx, elements, i, ctx.stage(i));
            let implied: BTreeMap<String, Option<String>> = states
                .implied
                .iter()
                .filter(|(q, _)| states.state.get(*q) == Some(&crate::resolved_variability::FeatureState::Selected))
                .map(|(q, why)| {
                    let by = match why {
                        crate::resolved_variability::Implication::ByChild(c) => Some(c.clone()),
                        crate::resolved_variability::Implication::Mandatory => None,
                    };
                    (q.clone(), by)
                })
                .collect();
            if implied.is_empty() && !had {
                continue;
            }
            let mut inh = match fm.inherited.as_deref() {
                Some(h) => h.clone(),
                None => InheritedConfiguration { parameter_bindings: fm.parameter_bindings.clone(), ..Default::default() },
            };
            let mut features = explicit;
            for q in implied.keys() {
                features.insert(q.clone(), true);
            }
            inh.features = features;
            inh.implied = implied;
            updates.push((i, inh));
        }
    }
    for (i, inh) in updates {
        elements[i].frontmatter.inherited = Some(Box::new(inh));
    }
}

fn inherit_selections(elements: &mut [RawElement]) {
    let (base_of, _) = analyse(elements);
    if base_of.is_empty() {
        return;
    }
    let alias = variability::feature_id_to_qname(elements);
    let mut memo = HashMap::new();
    let mut out: Vec<(usize, InheritedConfiguration)> = Vec::new();
    for &child in base_of.keys() {
        out.push((child, effective(child, elements, &base_of, &alias, &mut memo)));
    }
    for (i, eff) in out {
        elements[i].frontmatter.inherited = Some(Box::new(eff));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::RawFrontmatter;

    fn conf(id: &str, status: &str, base: Option<&str>, feats: &str, binds: &str) -> RawElement {
        let yaml = format!(
            "type: Configuration\nid: {id}\nname: x\nstatus: {status}\nfeatureModel: F\n{}features:\n{feats}\n{binds}",
            base.map(|b| format!("derivedFrom: {b}\n")).unwrap_or_default()
        );
        let fm: RawFrontmatter = serde_yaml::from_str(&yaml).expect("yaml");
        RawElement {
            qualified_name: format!("C::{id}"),
            file_path: format!("{id}.md"),
            frontmatter: fm,
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: Vec::new(),
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    #[test]
    fn child_overrides_and_inherits() {
        let mut els = vec![
            conf("CONF-A-001", "approved", None, "  F::X: true\n  F::Y: true", "parameterBindings:\n  F::X.p: 1\n  F::Y.q: 2\n"),
            conf("CONF-B-001", "draft", Some("CONF-A-001"), "  F::Y: false", "parameterBindings:\n  F::X.p: 5\n"),
        ];
        apply_configuration_inheritance(&mut els);
        let sel = els[1].frontmatter.feature_selections();
        assert_eq!(sel.get("F::X"), Some(&true));
        assert_eq!(sel.get("F::Y"), Some(&false));
        let Some(serde_yaml::Value::Mapping(b)) = els[1].frontmatter.effective_parameter_bindings() else {
            panic!("bindings")
        };
        assert_eq!(b.get("F::X.p").and_then(|v| v.as_i64()), Some(5));
        assert!(b.get("F::Y.q").is_none(), "binding for a deselected feature is dropped");
        // The base is untouched.
        assert!(els[0].frontmatter.inherited.is_none());
    }

    #[test]
    fn reapplying_after_a_reparse_restores_the_inherited_selection() {
        // GH #146: the `inherited` slot is `#[serde(skip)]`, so a consumer that
        // re-deserializes a child's frontmatter (the LSP rename candidate) loses
        // it; re-running over the full set must restore it, and re-running must
        // be idempotent (a stale slot is cleared, not kept).
        let mut els = vec![
            conf("CONF-A-001", "approved", None, "  F::X: true", "parameterBindings:\n  F::X.p: 1\n"),
            conf("CONF-B-001", "draft", Some("CONF-A-001"), "  F::Y: true", ""),
        ];
        apply_configuration_inheritance(&mut els);
        let reparsed: RawFrontmatter =
            serde_yaml::from_value(serde_yaml::to_value(&els[1].frontmatter).expect("ser")).expect("de");
        els[1].frontmatter = reparsed;
        assert!(els[1].frontmatter.inherited.is_none(), "a re-parse drops the slot");
        apply_configuration_inheritance(&mut els);
        assert_eq!(els[1].frontmatter.feature_selections().get("F::X"), Some(&true));
        // Dropping the base link and re-applying clears the now-stale slot.
        els[1].frontmatter.derived_from = None;
        apply_configuration_inheritance(&mut els);
        assert!(els[1].frontmatter.inherited.is_none());
        assert_eq!(els[1].frontmatter.feature_selections().get("F::X"), None);
    }

    #[test]
    fn problems_are_classified() {
        let els = vec![
            conf("CONF-A-001", "draft", Some("CONF-B-001"), "  F::X: true", ""),
            conf("CONF-B-001", "draft", Some("CONF-A-001"), "  F::X: true", ""),
            conf("CONF-C-001", "draft", Some("CONF-NOPE-001"), "  F::X: true", ""),
            conf("CONF-D-001", "draft", Some("CONF-E-001"), "  F::X: true", ""),
            conf("CONF-E-001", "draft", None, "  F::X: true", ""),
        ];
        let (base_of, problems) = analyse(&els);
        assert_eq!(base_of.get(&3), Some(&4));
        assert!(problems.iter().any(|p| matches!(p, InheritanceProblem::Cycle { child: 0, .. })));
        assert!(problems.iter().any(|p| matches!(p, InheritanceProblem::Cycle { child: 1, .. })));
        assert!(problems.iter().any(|p| matches!(p, InheritanceProblem::Dangling { child: 2, .. })));
        assert!(problems.iter().any(|p| matches!(p, InheritanceProblem::UnreleasedBase { child: 3, .. })));
    }
}
