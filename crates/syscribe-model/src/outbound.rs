//! An element's outbound cross-references as `(relationship, target)` pairs —
//! the built-in reference fields, then its user-defined `links:` entries. Shared
//! by the CLI read queries (`links`, `refs`, `trace`, `context`, …), the MCP and
//! language servers and the web server (the peer view's "linked from",
//! ADR-SYS-REPO-001 §6), so every front end reports the same relationships.

use crate::element::{ElementType, RawElement};

fn yaml_strings(v: &serde_yaml::Value) -> Vec<String> {
    match v {
        serde_yaml::Value::String(s) => vec![s.clone()],
        serde_yaml::Value::Sequence(seq) => {
            seq.iter().filter_map(|x| x.as_str().map(String::from)).collect()
        }
        _ => vec![],
    }
}

/// Collect (relationship_label, target_qname) pairs from a single element's
/// frontmatter: the built-in fields, then its user-defined `links:` entries.
pub fn outbound_refs(elem: &RawElement) -> Vec<(String, String)> {
    let mut out = builtin_outbound_refs(elem);
    out.extend(custom_outbound_refs(elem));
    out
}

/// REQ-TRS-LINKTYPE-009 — an element's `links:` entries as (link-type name,
/// target) pairs, in authored order. Every well-formed entry is listed, declared
/// or not (an undeclared key is still visible here; `validate` reports it as E630).
pub fn custom_outbound_refs(elem: &RawElement) -> Vec<(String, String)> {
    use crate::link_types::{parse_links, LinksField};
    let LinksField::Entries(entries) = parse_links(&elem.frontmatter) else { return Vec::new() };
    entries
        .into_iter()
        .filter(|e| e.key_ok)
        .flat_map(|e| {
            let key = e.key;
            e.targets.unwrap_or_default().into_iter().map(move |t| (key.clone(), t))
        })
        .collect()
}

/// Collect the built-in (non-`links:`) outbound references of an element.
pub fn builtin_outbound_refs(elem: &RawElement) -> Vec<(String, String)> {
    let fm = &elem.frontmatter;
    let mut out: Vec<(String, String)> = Vec::new();

    let mut push_yaml = |label: &str, v: &serde_yaml::Value| {
        for s in yaml_strings(v) {
            out.push((label.to_string(), s));
        }
    };

    if let Some(ref v) = fm.supertype { push_yaml("supertype", v); }
    if let Some(ref v) = fm.typed_by { push_yaml("typedBy", v); }
    if let Some(ref v) = fm.redefines { push_yaml("redefines", v); }
    if let Some(ref subs) = fm.subsets {
        for s in subs { out.push(("subsets".into(), s.clone())); }
    }
    // GH #580: reference and cross subsetting.
    for s in fm.references.iter().flatten() { out.push(("references".into(), s.clone())); }
    for s in fm.crosses.iter().flatten() { out.push(("crosses".into(), s.clone())); }
    if let Some(ref df) = fm.derived_from {
        for s in df { out.push(("derivedFrom".into(), s.clone())); }
    }
    if let Some(ref ver) = fm.verifies {
        for s in ver { out.push(("verifies".into(), s.clone())); }
    }
    if let Some(ref sat) = fm.satisfies {
        for s in sat { out.push(("satisfies".into(), s.clone())); }
    }
    // GH #330: an executable part's behavioural-model trace link.
    for s in fm.models.iter().flatten() { out.push(("models".into(), s.clone())); }
    if let Some(d) = crate::plant_def::plant_def_ref(fm.plant.as_ref()) { out.push(("plant".into(), d)); }
    // Feature-parameter placeholders in the body or name (GH #267).
    for ph in crate::placeholders::of_element(elem) {
        if !out.iter().any(|(l, t)| l == "placeholder" && t == &ph.feature) {
            out.push(("placeholder".into(), ph.feature));
        }
    }
    if matches!(fm.element_type, Some(ElementType::ADR)) {
        for s in fm.supersedes.iter().flatten() { out.push(("supersedes".into(), s.clone())); }
    }
    if let Some(ref aw) = fm.applies_when {
        if let Ok(Some(expr)) = crate::variability::applies_when_expr(aw) {
            for op in expr.operands() {
                out.push(("appliesWhen".into(), op));
            }
        }
    }
    if let Some(ref s) = fm.breakdown_adr { out.push(("breakdownAdr".into(), s.clone())); }
    for g in fm.derived_from_cybersecurity_goal.iter().flatten() { out.push(("derivedFromCybersecurityGoal".into(), g.clone())); }
    if let Some(ref g) = fm.derived_from_safety_goal { out.push(("derivedFromSafetyGoal".into(), g.clone())); }
    if let Some(ref ss) = fm.supports {
        for s in ss { out.push(("supports".into(), s.clone())); }
    }
    // PlanningItem (ADR-SYS-PLANITEM-001): parent: (single scalar — the strict
    // single-parent tree) and achieves: (one or more Requirements). Both are
    // ordinary outbound cross-references; without these, `refs <target>` never
    // surfaces a PlanningItem's children or which items achieve a Requirement.
    if let Some(ref p) = fm.parent { out.push(("parent".into(), p.clone())); }
    if let Some(ref ach) = fm.achieves {
        for s in ach { out.push(("achieves".into(), s.clone())); }
    }
    if let Some(ref bs) = fm.blocked_by {
        for s in bs { out.push(("blockedBy".into(), s.clone())); }
    }
    if let Some(ref ev) = fm.evidence {
        // Argument.evidence entries are scalar refs; PlanningItem.evidence
        // entries are ref:/path:/rationale: mappings, not cross-reference
        // strings in their own right, so they are skipped here (this listing
        // is specifically the element's outbound scalar cross-references).
        for s in ev.iter().filter_map(|v| v.as_str()) {
            out.push(("evidence".into(), s.to_string()));
        }
    }
    for (label, list) in [("runsOn", &fm.runs_on), ("analyses", &fm.analyses), ("covers", &fm.covers)] {
        for s in list.iter().flatten() { out.push((label.into(), s.clone())); }
    }
    if let Some(ref at) = fm.applies_to {
        for s in at { out.push(("appliesTo".into(), s.clone())); }
    }
    if let Some(ref afs) = fm.allocated_from {
        for s in afs { out.push(("allocatedFrom".into(), s.clone())); }
    }
    if let Some(ref ats) = fm.allocated_to {
        for s in ats { out.push(("allocatedTo".into(), s.clone())); }
    }
    if let Some(ref es) = fm.exhibits_states {
        for s in es { out.push(("exhibitsStates".into(), s.clone())); }
    }
    if let Some(ref impls) = fm.implemented_by {
        for s in impls { out.push(("implementedBy".into(), s.clone())); }
    }
    if let Some(ref s) = fm.subject { out.push(("subject".into(), s.clone())); }
    if let Some(ref r) = fm.fmea_ref { out.push(("fmeaRef".into(), r.clone())); }
    if matches!(fm.element_type, Some(ElementType::FaultTreeEvent)) {
        if let Some(ref r) = fm.event_ref { out.push(("ref".into(), r.clone())); }
    }
    if let Some(ref r) = fm.fta_ref { out.push(("ftaRef".into(), r.clone())); }
    if let Some(ref cl) = fm.clients {
        for s in cl { out.push(("clients".into(), s.clone())); }
    }
    if let Some(ref su) = fm.suppliers {
        for s in su { out.push(("suppliers".into(), s.clone())); }
    }

    // Walk shapes and edges YAML trees for nested "ref" keys
    fn collect_yaml_refs(v: &serde_yaml::Value, out: &mut Vec<(String, String)>, label: &str) {
        match v {
            serde_yaml::Value::Mapping(m) => {
                if let Some(r) = m.get("ref") {
                    if let Some(s) = r.as_str() {
                        out.push((label.to_string(), s.to_string()));
                    }
                }
                for val in m.values() {
                    collect_yaml_refs(val, out, label);
                }
            }
            serde_yaml::Value::Sequence(seq) => {
                for item in seq { collect_yaml_refs(item, out, label); }
            }
            _ => {}
        }
    }

    if let Some(ref shapes) = fm.shapes {
        collect_yaml_refs(shapes, &mut out, "shapes.ref");
    }
    if let Some(ref edges) = fm.edges {
        collect_yaml_refs(edges, &mut out, "edges.ref");
    }

    // connections / features typed-by, and an inline feature's `subsets:` (GH #600): a container
    // subsetting a shared feature is one of its users.
    if let Some(ref feats) = fm.features {
        for feat in feats {
            if let serde_yaml::Value::Mapping(m) = feat {
                for key in ["typedBy", "typed_by", "supertype", "subsets"] {
                    if let Some(v) = m.get(key) {
                        for s in yaml_strings(v) {
                            out.push((format!("feature.{key}"), s));
                        }
                    }
                }
            }
        }
    }

    out
}

