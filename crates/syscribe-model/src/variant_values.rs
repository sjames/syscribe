//! Values that differ between products (GH #601, `ADR-SYS-VARVAL-001`, `REQ-TRS-VARVAL-002`/`-003`).
//!
//! An inline entry of `features:` (nested `features:` included), `connections:`, `flowConnections:`,
//! `bindingConnections:` or `successionConnections:` may carry its own `appliesWhen:`. The entry is part of a
//! product only where its own condition, the condition of every entry it is nested in and the owning element's
//! effective condition all hold (`projection::project_raw` drops it otherwise). This module reads those gates:
//!
//! - [`entries`] lists the entries of an element with their path (`outer.inner`, `connections[1]`) and gates;
//! - [`gate_findings`] is `E209` for an entry gate that is malformed or names no `FeatureDef`;
//! - [`groups`] are the *alternative groups*: same-name entries of one `features:` list (each nesting level on
//!   its own; an inherited feature of the same name is a redefinition, never part of a group);
//! - [`clash_findings`] is `E252` (a stored Configuration makes two entries of a group with a gated entry
//!   active) and `W252` (a group none of whose entries is gated: a plain duplicate);
//! - [`gated_entries`] are the entries whose gate names a feature (or one beneath it), for `feature <F>` and
//!   `list --feature <F>`.
//!
//! A `subStates:` or `transitions:` entry of a state machine may carry `appliesWhen:` as well (GH #649,
//! `ADR-SYS-SMVAR-001`): [`entries`] lists them (`subStates` by dotted path, `transitions` by position, a nested
//! one after its sub-state), gated by their own condition and by that of every sub-state they are nested in.
//! They take part in `E209` and in `feature <F>`/`list --feature <F>`; alternative groups are for `features:` only.
//!
//! `W253` (any valid product with two active entries of a group, or none) is the SAT engine's, in
//! `feature_model::check_feature_model_deep`.

use std::collections::{HashMap, HashSet};

use serde_yaml::Value as Y;

use crate::element::{ElementType, RawElement, RawFrontmatter};
use crate::resolver::Resolver;
use crate::validator::{Finding, Severity};
use crate::variability::{self, FeatureExpr};

/// The inline lists whose entries may be gated.
pub const LISTS: &[&str] = &["features", "connections", "flowConnections", "bindingConnections", "successionConnections"];

/// One inline entry of an element.
#[derive(Debug, Clone)]
pub struct Entry<'a> {
    /// The list it is in (`features`, `connections`, …).
    pub list: &'static str,
    /// `outer.inner` for a features entry (its `name:`, else `#<index>`), `connections[1]` for the others.
    pub path: String,
    /// The path of the entry whose nested `features:` holds this one (`""` at the top).
    pub parent: String,
    /// Identifies the list the entry is in (two holders with the same path have different lists).
    pub list_id: usize,
    /// Its `name:`.
    pub name: Option<&'a str>,
    pub map: &'a serde_yaml::Mapping,
    /// Its own `appliesWhen:`.
    pub own: Option<&'a Y>,
    /// The `appliesWhen:` of every enclosing entry, outermost first, then its own.
    pub gates: Vec<&'a Y>,
}

impl Entry<'_> {
    /// The entry's conditions as written, joined with `and`; `None` when nothing gates it.
    pub fn when(&self) -> Option<String> {
        condition_text(&self.gates)
    }
}

fn list_of<'a>(fm: &'a RawFrontmatter, list: &str) -> Option<&'a Vec<Y>> {
    match list {
        "features" => fm.features.as_ref(),
        "connections" => fm.connections.as_ref(),
        "flowConnections" => fm.flow_connections.as_ref(),
        "bindingConnections" => fm.binding_connections.as_ref(),
        "successionConnections" => fm.succession_connections.as_ref(),
        _ => None,
    }
}

fn walk_features<'a>(list: &'a [Y], parent: &str, gates: &[&'a Y], out: &mut Vec<Entry<'a>>) {
    for (i, v) in list.iter().enumerate() {
        let Some(m) = v.as_mapping() else { continue };
        let name = m.get("name").and_then(Y::as_str);
        let seg = name.map(str::to_string).unwrap_or_else(|| format!("#{i}"));
        let path = if parent.is_empty() { seg } else { format!("{parent}.{seg}") };
        let own = m.get("appliesWhen").filter(|a| !a.is_null());
        let mut g: Vec<&Y> = gates.to_vec();
        g.extend(own);
        out.push(Entry { list: "features", path: path.clone(), parent: parent.to_string(), list_id: list.as_ptr() as usize, name, map: m, own, gates: g.clone() });
        if let Some(Y::Sequence(sub)) = m.get("features") {
            walk_features(sub, &path, &g, out);
        }
    }
}

/// The lists of a state machine whose entries may be gated (GH #649).
pub const STATE_LISTS: &[&str] = &["subStates", "transitions"];

/// The transitions of one list: `transitions[i]` at the top, `<sub-state path>.transitions[i]` inside a sub-state.
fn walk_transitions<'a>(list: &'a [Y], owner: &str, gates: &[&'a Y], out: &mut Vec<Entry<'a>>) {
    for (i, v) in list.iter().enumerate() {
        let Some(m) = v.as_mapping() else { continue };
        let own = m.get("appliesWhen").filter(|a| !a.is_null());
        let mut g: Vec<&Y> = gates.to_vec();
        g.extend(own);
        let path = if owner.is_empty() { format!("transitions[{i}]") } else { format!("{owner}.transitions[{i}]") };
        out.push(Entry { list: "transitions", path, parent: owner.to_string(), list_id: list.as_ptr() as usize, name: m.get("name").and_then(Y::as_str), map: m, own, gates: g });
    }
}

/// The sub-states of one list by dotted path, each followed by its transitions and its nested sub-states.
fn walk_states<'a>(list: &'a [Y], parent: &str, gates: &[&'a Y], out: &mut Vec<Entry<'a>>) {
    for (i, v) in list.iter().enumerate() {
        let Some(m) = v.as_mapping() else { continue };
        let name = m.get("name").and_then(Y::as_str);
        let seg = name.map(str::to_string).unwrap_or_else(|| format!("#{i}"));
        let path = if parent.is_empty() { seg } else { format!("{parent}.{seg}") };
        let own = m.get("appliesWhen").filter(|a| !a.is_null());
        let mut g: Vec<&Y> = gates.to_vec();
        g.extend(own);
        out.push(Entry { list: "subStates", path: path.clone(), parent: parent.to_string(), list_id: list.as_ptr() as usize, name, map: m, own, gates: g.clone() });
        if let Some(Y::Sequence(ts)) = m.get("transitions") {
            walk_transitions(ts, &path, &g, out);
        }
        if let Some(Y::Sequence(sub)) = m.get("subStates") {
            walk_states(sub, &path, &g, out);
        }
    }
}

/// Every inline entry of `fm` (see the module docs), in written order (a nested features entry after its holder).
pub fn entries(fm: &RawFrontmatter) -> Vec<Entry<'_>> {
    let mut out = Vec::new();
    if let Some(l) = fm.features.as_ref() {
        walk_features(l, "", &[], &mut out);
    }
    for list in &LISTS[1..] {
        for (i, v) in list_of(fm, list).into_iter().flatten().enumerate() {
            let Some(m) = v.as_mapping() else { continue };
            let own = m.get("appliesWhen").filter(|a| !a.is_null());
            out.push(Entry { list, path: format!("{list}[{i}]"), parent: String::new(), list_id: 0, name: None, map: m, own, gates: own.into_iter().collect() });
        }
    }
    if let Some(l) = fm.sub_states.as_ref() {
        walk_states(l, "", &[], &mut out);
    }
    if let Some(l) = fm.transitions.as_ref() {
        walk_transitions(l, "", &[], &mut out);
    }
    out
}

/// Whether any inline entry of `fm` carries its own `appliesWhen:` (cheap pre-check).
pub fn any_gated(fm: &RawFrontmatter) -> bool {
    fn nested(list: &[Y]) -> bool {
        list.iter().any(|v| v.get("appliesWhen").is_some_and(|a| !a.is_null()) || matches!(v.get("features"), Some(Y::Sequence(s)) if nested(s)))
    }
    fn states(list: &[Y]) -> bool {
        list.iter().any(|v| {
            v.get("appliesWhen").is_some_and(|a| !a.is_null())
                || matches!(v.get("transitions"), Some(Y::Sequence(s)) if states(s))
                || matches!(v.get("subStates"), Some(Y::Sequence(s)) if states(s))
        })
    }
    LISTS.iter().any(|l| list_of(fm, l).is_some_and(|v| nested(v))) || fm.sub_states.as_deref().is_some_and(states) || fm.transitions.as_deref().is_some_and(states)
}

/// Whether a sub-state or a transition of `fm` carries its own `appliesWhen:` (GH #649): the machine as written
/// is then the machine of no single product.
pub fn state_entries_gated(fm: &RawFrontmatter) -> bool {
    (fm.sub_states.is_some() || fm.transitions.is_some()) && entries(fm).iter().any(|e| STATE_LISTS.contains(&e.list) && e.own.is_some())
}

fn one_condition(v: &Y) -> Option<String> {
    match v {
        Y::String(s) => Some(s.trim().to_string()),
        Y::Sequence(xs) => {
            let parts: Vec<String> = xs.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).collect();
            (!parts.is_empty()).then(|| parts.join(" and "))
        }
        _ => None,
    }
}

/// Conditions as written, joined with `and` (a compound one in parentheses when there are several).
pub fn condition_text(gates: &[&Y]) -> Option<String> {
    let parts: Vec<String> = gates.iter().filter_map(|g| one_condition(g)).collect();
    match parts.len() {
        0 => None,
        1 => parts.into_iter().next(),
        _ => Some(
            parts
                .into_iter()
                .map(|p| if p.contains(' ') { format!("({p})") } else { p })
                .collect::<Vec<_>>()
                .join(" and "),
        ),
    }
}

/// The conjunction of `gates`, canonicalized to feature qualified names. `Err` when one is malformed (E209).
pub fn gates_expr(gates: &[&Y], alias: &HashMap<String, String>) -> Result<Option<FeatureExpr>, String> {
    let mut acc: Option<FeatureExpr> = None;
    for g in gates {
        if let Some(x) = variability::applies_when_expr(g)? {
            let x = x.canonicalize(&|q: &str| variability::canon_feature_ref(q, alias));
            acc = Some(match acc {
                None => x,
                Some(prev) => FeatureExpr::And(Box::new(prev), Box::new(x)),
            });
        }
    }
    Ok(acc)
}

fn error(code: &'static str, file: &str, message: String) -> Finding {
    Finding { code, file: file.to_string(), message, severity: Severity::Error }
}

fn warning(code: &'static str, file: &str, message: String) -> Finding {
    Finding { code, file: file.to_string(), message, severity: Severity::Warning }
}

/// How an entry is named in a message: ``features entry `maxV` `` / ``connections[1]``.
pub fn describe(e: &Entry) -> String {
    let text = |k: &str| e.map.get(k).and_then(Y::as_str);
    match e.list {
        "features" => format!("features entry `{}`", e.path),
        "subStates" => format!("sub-state `{}`", e.path),
        // A transition is found by its endpoints: the source is its own, or the sub-state that holds it.
        "transitions" => {
            let source = text("source").or_else(|| text("from")).unwrap_or(if e.parent.is_empty() { "?" } else { e.parent.as_str() });
            let target = text("target").or_else(|| text("to")).unwrap_or(if e.map.get("internal").and_then(Y::as_bool) == Some(true) { "(internal)" } else { "?" });
            format!("transition `{source} → {target}` ({})", e.path)
        }
        _ => format!("entry `{}`", e.path),
    }
}

/// `E209` for every entry whose own `appliesWhen:` is malformed or has an operand that is not a `FeatureDef`
/// (`REQ-TRS-VARVAL-002` #check). `E228` (placement) does not apply to entries.
pub fn gate_findings(elements: &[RawElement], resolver: &Resolver) -> Vec<Finding> {
    let mut out = Vec::new();
    for elem in elements {
        if !any_gated(&elem.frontmatter) {
            continue;
        }
        for en in entries(&elem.frontmatter) {
            let Some(aw) = en.own else { continue };
            let what = describe(&en);
            match variability::applies_when_expr(aw) {
                Err(msg) => out.push(error("E209", &elem.file_path, format!("{what}: invalid appliesWhen expression: {msg}"))),
                Ok(None) => {}
                Ok(Some(expr)) => {
                    for r in expr.operands() {
                        match resolver.resolve_ref(elements, &r) {
                            None => out.push(error(
                                "E209",
                                &elem.file_path,
                                format!(
                                    "{what}: unresolved appliesWhen reference '{r}' ({}){}",
                                    variability::FORMS_FEATURE_REF,
                                    variability::did_you_mean_feature(&r, elements)
                                ),
                            )),
                            Some(t) if !Resolver::is_feature_def(t) => out.push(error(
                                "E209",
                                &elem.file_path,
                                format!(
                                    "{what}: appliesWhen reference '{r}' resolves to a {}, not a FeatureDef ({}){}",
                                    t.frontmatter.element_type.as_ref().map(|t| format!("{t:?}")).unwrap_or_else(|| "non-FeatureDef".into()),
                                    variability::FORMS_FEATURE_REF,
                                    variability::did_you_mean_feature(&r, elements)
                                ),
                            )),
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    out
}

/// Same-name entries of one `features:` list (two or more).
#[derive(Debug, Clone)]
pub struct Group<'a> {
    /// The path of the list's owner entry (`""` at the top).
    pub parent: String,
    pub name: String,
    pub members: Vec<Entry<'a>>,
}

impl Group<'_> {
    /// `outer.maxV` — the attribute path every member answers to.
    pub fn path(&self) -> String {
        if self.parent.is_empty() {
            self.name.clone()
        } else {
            format!("{}.{}", self.parent, self.name)
        }
    }

    /// Whether at least one member carries its own `appliesWhen:`.
    pub fn gated(&self) -> bool {
        self.members.iter().any(|m| m.own.is_some())
    }
}

/// The alternative groups of `fm`, in the order their first member is written.
pub fn groups(fm: &RawFrontmatter) -> Vec<Group<'_>> {
    let mut out: Vec<Group> = Vec::new();
    let all: Vec<Entry> = entries(fm).into_iter().filter(|e| e.list == "features" && e.name.is_some()).collect();
    let mut seen: HashSet<(usize, &str)> = HashSet::new();
    for e in &all {
        let name = e.name.unwrap_or_default();
        if !seen.insert((e.list_id, name)) {
            continue;
        }
        let members: Vec<Entry> = all.iter().filter(|x| x.list_id == e.list_id && x.name == e.name).cloned().collect();
        if members.len() >= 2 {
            out.push(Group { parent: e.parent.clone(), name: name.to_string(), members });
        }
    }
    out
}

/// Whether `fm` has an alternative group (cheap pre-check: a repeated top-level or nested name).
pub fn has_groups(fm: &RawFrontmatter) -> bool {
    fn dup(list: &[Y]) -> bool {
        let mut names: HashSet<&str> = HashSet::new();
        for v in list {
            if let Some(n) = v.get("name").and_then(Y::as_str) {
                if !names.insert(n) {
                    return true;
                }
            }
            if let Some(Y::Sequence(s)) = v.get("features") {
                if dup(s) {
                    return true;
                }
            }
        }
        false
    }
    fm.features.as_deref().is_some_and(dup)
}

/// How a member is named in a clash message: `` `x` when Features::Extra `` / `` `x` (ungated) ``.
pub fn member_label(g: &Group, m: &Entry) -> String {
    match m.when() {
        Some(w) => format!("`{}` when {w}", g.path()),
        None => format!("`{}` (ungated)", g.path()),
    }
}

/// `E252` and `W252` over `elements` (`REQ-TRS-VARVAL-003` #clash, #duplicate). A staged Configuration's
/// undecided entries (their feature still open) are not a clash; a malformed gate is left to `E209`.
pub fn clash_findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut out = Vec::new();
    let owners: Vec<&RawElement> = elements.iter().filter(|e| has_groups(&e.frontmatter)).collect();
    if owners.is_empty() {
        return out;
    }
    let alias = variability::feature_id_to_qname(elements);
    let pkg = variability::package_conditions(elements);
    let windowed = elements.iter().any(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef) && e.frontmatter.binding_time.is_some());
    // (display id, canonical selection, features still open at its stage)
    let configs: Vec<(String, crate::projection::Selection, HashSet<String>)> = elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.frontmatter.element_type == Some(ElementType::Configuration))
        .map(|(i, c)| {
            let open = if windowed { crate::staging::open_features(elements, i) } else { HashSet::new() };
            (
                c.frontmatter.id.clone().unwrap_or_else(|| c.qualified_name.clone()),
                variability::canon_selection(&c.frontmatter.feature_selections(), &alias),
                open,
            )
        })
        .collect();
    for e in owners {
        let owner_expr = variability::effective_expr(e, &pkg).map(|x| x.canonicalize(&|q: &str| variability::canon_feature_ref(q, &alias)));
        for g in groups(&e.frontmatter) {
            if !g.gated() {
                out.push(warning(
                    "W252",
                    &e.file_path,
                    format!(
                        "'{}' has {} `features:` entries named `{}` and none carries appliesWhen — readers take the first; rename one, or make them alternatives with exclusive appliesWhen conditions (a feature of the same name inherited through supertype/typedBy is a redefinition, not a duplicate)",
                        e.qualified_name,
                        g.members.len(),
                        g.path()
                    ),
                ));
                continue;
            }
            let exprs: Vec<Option<Result<Option<FeatureExpr>, String>>> = g.members.iter().map(|m| Some(gates_expr(&m.gates, &alias))).collect();
            for (cid, sel, open) in &configs {
                let known = |q: &str| if open.contains(q) { None } else { Some(sel.get(q).copied().unwrap_or(false)) };
                let owner_on = owner_expr.as_ref().map_or(Some(true), |x| x.eval_tri(&known));
                if owner_on != Some(true) {
                    continue;
                }
                let active: Vec<&Entry> = g
                    .members
                    .iter()
                    .zip(&exprs)
                    .filter(|(_, x)| match x {
                        Some(Ok(None)) => true,
                        Some(Ok(Some(x))) => x.eval_tri(&known) == Some(true),
                        _ => false,
                    })
                    .map(|(m, _)| m)
                    .collect();
                if active.len() >= 2 {
                    out.push(error(
                        "E252",
                        &e.file_path,
                        format!(
                            "configuration {cid} makes {} `features:` entries named `{}` of '{}' active: {} — readers would take the first; make their appliesWhen conditions exclusive",
                            active.len(),
                            g.path(),
                            e.qualified_name,
                            active.iter().map(|m| member_label(&g, m)).collect::<Vec<_>>().join(", ")
                        ),
                    ));
                }
            }
        }
    }
    out
}

/// The entries of `e` whose gates (own or an enclosing entry's) name `feature_qname` or a feature beneath it
/// (`REQ-TRS-VARVAL-002` #discover): their paths, in written order, deduplicated.
pub fn gated_entries(e: &RawElement, feature_qname: &str, alias: &HashMap<String, String>) -> Vec<String> {
    if !any_gated(&e.frontmatter) {
        return Vec::new();
    }
    let beneath = format!("{feature_qname}::");
    let mut out: Vec<String> = Vec::new();
    for en in entries(&e.frontmatter) {
        let hit = en.gates.iter().any(|g| {
            variability::applies_when_expr(g).ok().flatten().is_some_and(|x| {
                x.operands().iter().map(|o| variability::canon_feature_ref(o, alias)).any(|o| o == feature_qname || o.starts_with(&beneath))
            })
        });
        if hit && !out.contains(&en.path) {
            out.push(en.path);
        }
    }
    out
}

// ── readers (REQ-TRS-VARVAL-005) ────────────────────────────────────────────────────────────────────────────

fn scalar_text(v: &Y) -> Option<String> {
    match v {
        Y::String(s) => Some(s.trim().to_string()),
        Y::Number(n) => Some(n.to_string()),
        Y::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// An entry's `value:` (else `default:`) with its `unit:` (`SI::` dropped), as readers show it: `253 V`, or the
/// placeholder of a value bound to a parameter (`{{Features::Inv.limitV}} V`). `None` when it holds no scalar.
pub fn entry_value_text(m: &serde_yaml::Mapping) -> Option<String> {
    let v = m.get("value").and_then(scalar_text).or_else(|| m.get("default").and_then(scalar_text))?;
    let unit = m.get("unit").and_then(scalar_text).map(|u| u.strip_prefix("SI::").map(str::to_string).unwrap_or(u)).filter(|u| !u.is_empty());
    Some(match unit {
        Some(u) => format!("{v} {u}"),
        None => v,
    })
}

/// One variant-dependent value of an element, for a reader that lists them (`show`, the web detail panel): a member
/// of an alternative group, or a value bound to a feature parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct VariantValue {
    /// The attribute path (`maxV`, `outer.inner`, `value`).
    pub path: String,
    /// `253 V`, or `bound to Features::Inv.limitV` for a bound one.
    pub value: String,
    /// The conditions gating it (its own and its enclosing entries'), joined with `and`.
    pub when: Option<String>,
}

/// The variant-dependent values held in `e`'s own file, in written order: every member of an alternative group (two
/// or more same-name entries, one gated at least) and every value bound to a feature parameter.
pub fn variant_values(elements: &[RawElement], resolver: &Resolver, e: &RawElement) -> Vec<VariantValue> {
    let attrs = crate::value_refs::own_attributes(elements, resolver, e);
    attrs
        .iter()
        .filter(|a| a.bound.is_some() || (a.kind == crate::value_refs::AttrKind::Feature && !crate::value_refs::alternatives(&attrs, &a.path).is_empty()))
        .map(|a| VariantValue {
            path: a.path.clone(),
            value: match &a.bound {
                Some(b) => format!("bound to {}", b.trim_start_matches('{').trim_end_matches('}').trim()),
                None => a.rendered().unwrap_or_else(|| "(no value)".into()),
            },
            when: a.when.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fm(yaml: &str) -> RawFrontmatter {
        serde_yaml::from_str(yaml).unwrap()
    }

    #[test]
    fn entries_carry_their_path_and_every_enclosing_gate() {
        let f = fm("type: PartDef\nfeatures:\n  - name: o\n    appliesWhen: A\n    features:\n      - {name: i, appliesWhen: [B, C]}\nconnections:\n  - {from: a, to: b, appliesWhen: D}\n");
        let es = entries(&f);
        let i = es.iter().find(|e| e.path == "o.i").unwrap();
        assert_eq!(i.parent, "o");
        assert_eq!(i.when().as_deref(), Some("A and (B and C)"));
        assert!(es.iter().any(|e| e.path == "connections[0]" && e.when().as_deref() == Some("D")));
        assert!(any_gated(&f));
    }

    #[test]
    fn groups_are_per_list_and_need_two_members() {
        let f = fm("type: PartDef\nfeatures:\n  - {name: x, appliesWhen: A}\n  - {name: y}\n  - {name: x, appliesWhen: B}\n  - name: a\n    features: [{name: z}]\n  - name: b\n    features: [{name: z}]\n");
        let gs = groups(&f);
        assert_eq!(gs.len(), 1);
        assert_eq!(gs[0].path(), "x");
        assert!(gs[0].gated());
        assert!(has_groups(&f));
        assert!(!has_groups(&fm("type: PartDef\nfeatures:\n  - name: a\n    features: [{name: z}]\n  - name: b\n    features: [{name: z}]\n")));
        // two alternatives that hold the same nested name: the nested entries are in different lists
        let f = fm("type: PartDef\nfeatures:\n  - name: a\n    appliesWhen: A\n    features: [{name: z}]\n  - name: a\n    appliesWhen: B\n    features: [{name: z}]\n");
        let gs = groups(&f);
        assert_eq!(gs.len(), 1);
        assert_eq!(gs[0].path(), "a");
    }
}
