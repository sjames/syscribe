//! The Class generator (`REQ-TRS-VIS-034`, GH #366 item 1): a class and data diagram.
//!
//! Subject: a `Package`/`LibraryPackage`/`Namespace` (its direct class-kind members, plus `include:` entries
//! naming a definition elsewhere by a relative or qualified name or an id) or a definition of a class kind (itself
//! and the class-kind definitions directly under it). The class kinds are `PartDef`, `ItemDef`, `AttributeDef`,
//! `EnumerationDef`, `PortDef` and `InterfaceDef`; a `ConnectionDef` is an association, never a class. The types of
//! the part and item usages of a drawn class are drawn too, `depth:` levels deep (default 1), marked `external`,
//! as in the BDD ([`super::bdd`]).
//!
//! Every class is a `Block` with an attribute compartment (`<id>-compartment`: attributes, directed features,
//! ports and the part usages whose type is not drawn — or, for an `EnumerationDef`, its literals) and an
//! operation compartment (`<id>-operations`, from `operations:`). Edges:
//!
//! - **Inheritance** from `supertype:` between two drawn classes; an `AttributeDef` (a typedef) whose supertype is
//!   not drawn shows it as `:> Base` instead.
//! - **Composition** from a part or item usage with no `direction:` typed by a drawn class: `1` at the owner end,
//!   the usage's multiplicity (default `1`) at the part end.
//! - **Aggregation** for the same usage when it is referential — `isReference: true`, `isComposite: false`, or
//!   owned by a `PortDef`/`InterfaceDef`/`AttributeDef`/`EnumerationDef`, whose features SysML v2 makes
//!   referential — drawn with SysML v2's hollow diamond for a non-composite feature membership; nothing at the
//!   owner end, which the model does not state.
//! - **Association** from a `ConnectionDef` whose first two `ends:` type drawn classes: each end shows that end's
//!   `multiplicity:` (default `1`).
//!
//! The end texts go into [`DiagramGraph::edge_ends`]. Nothing is stored; everything is read from fields the
//! format already has, the `{range}` of an attribute from [`crate::data_types`].

use std::collections::HashSet;

use crate::element::{ElementType, RawElement};
use crate::members::direct_members;
use crate::resolver::Resolver;

use super::super::ir::{derived_shape_id, DiagramGraph, Edge, EdgeEnds, EdgeKind, Node, NodeKind, NodeMark};
use super::super::manifest::Issue;
use super::{block_node, display_name, features_of, map_str, scalar_text, short_name, w418, yaml_strings, FeatureRole, Filters};

/// The definition kinds drawn as classes.
fn is_class(t: &ElementType) -> bool {
    matches!(
        t,
        ElementType::PartDef | ElementType::ItemDef | ElementType::AttributeDef | ElementType::EnumerationDef | ElementType::PortDef | ElementType::InterfaceDef
    )
}

/// A member a package subject lists: a class, or a `ConnectionDef` (an association).
fn is_member(t: &ElementType) -> bool {
    is_class(t) || *t == ElementType::ConnectionDef
}

fn is_package(t: &ElementType) -> bool {
    matches!(t, ElementType::Package | ElementType::LibraryPackage | ElementType::Namespace)
}

/// Owners whose non-port features are referential in SysML v2 (a port's flow items, an attribute's features).
fn referential_owner(t: Option<&ElementType>) -> bool {
    matches!(t, Some(ElementType::PortDef) | Some(ElementType::InterfaceDef) | Some(ElementType::AttributeDef) | Some(ElementType::EnumerationDef))
}

fn kind_of(e: &RawElement) -> Option<&ElementType> {
    e.frontmatter.element_type.as_ref()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UsageKind {
    Attribute,
    Port,
    /// A part or item usage.
    Part,
}

/// One usage of a class: an inline `features:` entry or a child usage element.
#[derive(Debug, Clone)]
struct Usage {
    name: String,
    kind: UsageKind,
    typed_by: Option<String>,
    multiplicity: Option<String>,
    unit: Option<String>,
    value: Option<String>,
    direction: Option<String>,
    reference: bool,
}

fn usages_of(e: &RawElement, elements: &[RawElement], resolver: &Resolver) -> Vec<Usage> {
    let mut out: Vec<Usage> = Vec::new();
    for f in features_of(e, elements, resolver) {
        let kind = match f.role {
            FeatureRole::Attribute => UsageKind::Attribute,
            FeatureRole::Port => UsageKind::Port,
            FeatureRole::Part => UsageKind::Part,
            FeatureRole::Other => continue,
        };
        out.push(Usage {
            name: f.name,
            kind,
            typed_by: f.typed_by,
            multiplicity: f.multiplicity,
            unit: f.unit,
            value: f.value,
            direction: f.direction.map(|d| d.as_str().to_string()),
            reference: f.is_reference,
        });
    }
    for child in direct_members(elements, &e.qualified_name) {
        let fm = &child.frontmatter;
        let kind = match fm.element_type {
            Some(ElementType::Part) | Some(ElementType::Item) => UsageKind::Part,
            Some(ElementType::Attribute) => UsageKind::Attribute,
            Some(ElementType::Port) => UsageKind::Port,
            _ => continue,
        };
        out.push(Usage {
            name: short_name(&child.qualified_name).to_string(),
            kind,
            typed_by: yaml_strings(fm.typed_by.as_ref()).into_iter().next(),
            multiplicity: fm.multiplicity.clone(),
            unit: fm.unit.clone(),
            value: fm.value.as_ref().and_then(scalar_text),
            direction: fm.direction.clone(),
            reference: fm.is_reference == Some(true) || fm.is_composite == Some(false),
        });
    }
    if referential_owner(kind_of(e)) {
        for u in out.iter_mut() {
            u.reference = true;
        }
    }
    out
}

/// A part usage drawn as an edge when its type is drawn: no `direction:` (a directed one is a flow feature).
fn is_structural(u: &Usage) -> bool {
    u.kind == UsageKind::Part && u.direction.is_none()
}

/// A multiplicity suffix written onto a type: `[0..*]`, nothing for `1` or none.
fn mult_suffix(m: Option<&str>) -> String {
    match m.map(str::trim) {
        Some(m) if !m.is_empty() && m != "1" => format!("[{m}]"),
        _ => String::new(),
    }
}

/// The attribute compartment line of a usage that is not an edge.
fn usage_line(u: &Usage, elements: &[RawElement], resolver: &Resolver) -> String {
    let target = u.typed_by.as_deref().and_then(|t| resolver.resolve_ref(elements, t.trim_start_matches('~')));
    let ty = u.typed_by.as_deref().map(|t| short_name(t.trim_start_matches('~')).to_string()).unwrap_or_default();
    let typed = |prefix: &str| {
        let mut s = format!("{prefix}{}", u.name);
        if !ty.is_empty() {
            s.push_str(&format!(": {ty}"));
        }
        s.push_str(&mult_suffix(u.multiplicity.as_deref()));
        s
    };
    match u.kind {
        UsageKind::Port => {
            let mut s = typed("port ");
            if let Some(d) = &u.direction {
                s.push_str(&format!(" ({d})"));
            }
            s
        }
        UsageKind::Part if u.direction.is_none() => {
            let word = if target.and_then(kind_of) == Some(&ElementType::ItemDef) { "item" } else { "part" };
            typed(&format!("{}{word} ", if u.reference { "ref " } else { "" }))
        }
        _ => {
            let mut s = typed(&u.direction.as_ref().map(|d| format!("{d} ")).unwrap_or_default());
            let (range, pattern, type_unit) = target.map(|t| crate::data_types::effective_text(t, elements, resolver)).unwrap_or_default();
            if let Some(unit) = u.unit.as_deref().or(type_unit.as_deref()) {
                s.push_str(&format!(" [{}]", short_name(unit)));
            }
            if let Some(v) = &u.value {
                s.push_str(&format!(" = {v}"));
            }
            if let Some(r) = range {
                s.push_str(&format!(" {{{r}}}"));
            }
            if let Some(p) = pattern {
                s.push_str(&format!(" {{pattern: {p}}}"));
            }
            s
        }
    }
}

/// An `EnumerationDef`'s literal lines: `name`, or `name = value [unit]`.
fn literal_lines(e: &RawElement) -> Vec<String> {
    let Some(values) = e.frontmatter.values.as_ref() else { return Vec::new() };
    values
        .iter()
        .filter_map(|v| match v {
            serde_yaml::Value::String(s) => Some(s.clone()),
            serde_yaml::Value::Mapping(m) => {
                let name = map_str(m, "name")?;
                let mut s = name.to_string();
                if let Some(val) = m.get(serde_yaml::Value::String("value".into())).and_then(scalar_text) {
                    s.push_str(&format!(" = {val}"));
                }
                if let Some(u) = map_str(m, "unit") {
                    s.push_str(&format!(" [{}]", short_name(u)));
                }
                Some(s)
            }
            _ => None,
        })
        .collect()
}

/// An `AttributeDef`'s own constraints as `key: value` lines.
fn constraint_lines(e: &RawElement) -> Vec<String> {
    let fm = &e.frontmatter;
    let mut out = Vec::new();
    if let Some(u) = fm.unit.as_deref() {
        out.push(format!("unit: {}", short_name(u)));
    }
    for (key, v) in [("range", fm.range.as_ref()), ("pattern", fm.pattern.as_ref()), ("default", fm.default.as_ref())] {
        if let Some(t) = v.and_then(scalar_text) {
            out.push(format!("{key}: {t}"));
        }
    }
    out
}

/// The operation compartment lines: `name(p: Type[m], out q: Type): Return {query}`.
fn operation_lines(e: &RawElement) -> Vec<String> {
    let Some(ops) = e.frontmatter.operations.as_ref() else { return Vec::new() };
    let mut out = Vec::new();
    for op in ops {
        let Some(m) = op.as_mapping() else { continue };
        let Some(name) = map_str(m, "name") else { continue };
        let params: Vec<String> = m
            .get(serde_yaml::Value::String("parameters".into()))
            .and_then(|p| p.as_sequence())
            .map(|ps| {
                ps.iter()
                    .filter_map(|p| p.as_mapping())
                    .filter_map(|p| {
                        let pname = map_str(p, "name")?;
                        let mut s = match map_str(p, "direction") {
                            Some(d) if d != "in" => format!("{d} {pname}"),
                            _ => pname.to_string(),
                        };
                        if let Some(t) = map_str(p, "typedBy") {
                            s.push_str(&format!(": {}", short_name(t)));
                        }
                        s.push_str(&mult_suffix(map_str(p, "multiplicity")));
                        if let Some(u) = map_str(p, "unit") {
                            s.push_str(&format!(" [{}]", short_name(u)));
                        }
                        Some(s)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut s = format!("{name}({})", params.join(", "));
        if let Some(r) = map_str(m, "returnType") {
            s.push_str(&format!(": {}", short_name(r)));
        }
        let flag = |k: &str| m.get(serde_yaml::Value::String(k.into())).and_then(|v| v.as_bool()) == Some(true);
        if flag("isQuery") {
            s.push_str(" {query}");
        }
        if flag("isAsync") {
            s.push_str(" {async}");
        }
        out.push(s);
    }
    out
}

fn compartment(id: String, e: &RawElement, parent: &str, lines: Vec<String>) -> Node {
    Node {
        id,
        element_ref: e.qualified_name.clone(),
        resolved: true,
        element_type: None,
        kind: NodeKind::Compartment,
        label: String::new(),
        stereotype: None,
        parent: Some(parent.to_string()),
        direction: None,
        side: None,
        lines,
        is_abstract: false,
        pin: None,
        banners: Vec::new(),
        stereo: None,
        feature: None,
        mark: None,
        flow: None,
        faded: false,
    }
}

fn edge(id: String, element_ref: String, source: String, target: String, kind: EdgeKind, label: Option<String>) -> Edge {
    Edge { id, element_ref: Some(element_ref), source, target, kind, label, waypoints: None, flow: None, faded: false }
}

pub fn generate(
    graph: &mut DiagramGraph,
    subject: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
    filters: &Filters,
    issues: &mut Vec<Issue>,
) {
    let Some(st) = subject.frontmatter.element_type.as_ref() else { return };
    let mut normalised = filters.clone();
    let filters = &mut normalised;
    let member_kind = |e: &RawElement| kind_of(e).map(is_member).unwrap_or(false);
    let candidates: Vec<&RawElement> = if is_package(st) {
        let mut v: Vec<&RawElement> = direct_members(elements, &subject.qualified_name).into_iter().filter(|e| member_kind(e)).collect();
        // An `include:` entry naming a definition elsewhere — relative to the subject, a qualified name or an id,
        // never a bare display name — adds it, and is rewritten to its qualified name for the filter.
        for entry in filters.include.iter_mut() {
            if v.iter().any(|e| &e.qualified_name == entry || short_name(&e.qualified_name) == entry) {
                continue;
            }
            let rel = format!("{}::{entry}", subject.qualified_name);
            let by_exact = |q: &str| elements.iter().find(|e| e.qualified_name == q || e.frontmatter.id.as_deref() == Some(q));
            if let Some(t) = by_exact(&rel).or_else(|| by_exact(entry)).filter(|t| member_kind(t)) {
                if !v.iter().any(|e| e.qualified_name == t.qualified_name) {
                    v.push(t);
                }
                *entry = t.qualified_name.clone();
            }
        }
        v
    } else if is_class(st) {
        let mut v = vec![subject];
        v.extend(direct_members(elements, &subject.qualified_name).into_iter().filter(|e| member_kind(e)));
        v
    } else {
        issues.push(w418(format!(
            "`subject` '{}' is a {} — a Class subject must be a Package or a PartDef, ItemDef, AttributeDef, EnumerationDef, PortDef or InterfaceDef",
            subject.qualified_name,
            st.name()
        )));
        return;
    };
    let filters = &*filters;
    let names: Vec<(String, String)> = candidates.iter().map(|e| (e.qualified_name.clone(), short_name(&e.qualified_name).to_string())).collect();
    let cand_names: HashSet<String> = candidates.iter().map(|e| e.qualified_name.clone()).collect();
    let kept: Vec<&RawElement> = candidates.into_iter().filter(|e| filters.keeps(&e.qualified_name, short_name(&e.qualified_name))).collect();
    let members: Vec<&RawElement> = kept.iter().copied().filter(|e| kind_of(e).map(is_class).unwrap_or(false)).collect();
    let connections: Vec<&RawElement> = kept.iter().copied().filter(|e| kind_of(e) == Some(&ElementType::ConnectionDef)).collect();

    // ── external classes: the types of part usages, `depth:` levels out ──
    let depth = filters.depth.unwrap_or(1);
    let mut have: HashSet<String> = members.iter().map(|e| e.qualified_name.clone()).collect();
    let mut externals: Vec<&RawElement> = Vec::new();
    let mut excluded_externals: Vec<(String, String)> = Vec::new();
    let mut frontier: Vec<&RawElement> = members.clone();
    for _ in 0..depth {
        let mut next: Vec<&RawElement> = Vec::new();
        for e in &frontier {
            for u in usages_of(e, elements, resolver).iter().filter(|u| is_structural(u)) {
                let Some(t) = u.typed_by.as_deref().and_then(|t| resolver.resolve_ref(elements, t)) else { continue };
                if !kind_of(t).map(is_class).unwrap_or(false) || cand_names.contains(&t.qualified_name) {
                    continue;
                }
                if filters.exclude.iter().any(|x| x == &t.qualified_name || x == short_name(&t.qualified_name)) {
                    excluded_externals.push((t.qualified_name.clone(), short_name(&t.qualified_name).to_string()));
                    continue;
                }
                if have.insert(t.qualified_name.clone()) {
                    externals.push(t);
                    next.push(t);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    let mut known = names;
    known.extend(excluded_externals);
    filters.unmatched_issues(&known, issues);
    let all: Vec<&RawElement> = members.iter().chain(externals.iter()).copied().collect();
    let drawn: HashSet<&str> = all.iter().map(|e| e.qualified_name.as_str()).collect();
    let drawn_id = |r: &str| -> Option<String> {
        resolver.resolve_ref(elements, r.trim_start_matches('~')).filter(|t| drawn.contains(t.qualified_name.as_str())).map(|t| derived_shape_id(&t.qualified_name))
    };

    // ── nodes ───────────────────────────────────────────────────────────
    for e in &all {
        let id = derived_shape_id(&e.qualified_name);
        let mut node = block_node(id.clone(), e, NodeKind::Block, None, display_name(e), elements, resolver);
        if externals.iter().any(|x| x.qualified_name == e.qualified_name) {
            node.mark = Some(NodeMark { status: Some("external".to_string()), ..Default::default() });
        }
        graph.nodes.push(node);
        let mut lines: Vec<String> = Vec::new();
        if kind_of(e) == Some(&ElementType::AttributeDef) {
            for sup in yaml_strings(e.frontmatter.supertype.as_ref()) {
                if drawn_id(&sup).is_none() {
                    lines.push(format!(":> {}", short_name(&sup)));
                }
            }
        }
        if kind_of(e) == Some(&ElementType::EnumerationDef) {
            lines.extend(literal_lines(e));
        }
        for u in usages_of(e, elements, resolver) {
            if is_structural(&u) && u.typed_by.as_deref().and_then(drawn_id).is_some() {
                continue;
            }
            lines.push(usage_line(&u, elements, resolver));
        }
        if kind_of(e) == Some(&ElementType::AttributeDef) {
            lines.extend(constraint_lines(e));
        }
        if !lines.is_empty() {
            graph.nodes.push(compartment(format!("{id}-compartment"), e, &id, lines));
        }
        let ops = operation_lines(e);
        if !ops.is_empty() {
            graph.nodes.push(compartment(format!("{id}-operations"), e, &id, ops));
        }
    }

    // ── edges ───────────────────────────────────────────────────────────
    for e in &all {
        let src = derived_shape_id(&e.qualified_name);
        for sup in yaml_strings(e.frontmatter.supertype.as_ref()) {
            if let Some(tgt) = drawn_id(&sup) {
                graph.edges.push(edge(format!("e-inheritance-{src}-{tgt}"), e.qualified_name.clone(), src.clone(), tgt, EdgeKind::Inheritance, None));
            }
        }
        for u in usages_of(e, elements, resolver).iter().filter(|u| is_structural(u)) {
            let Some(tgt) = u.typed_by.as_deref().and_then(drawn_id) else { continue };
            let (kind, word, owner_end) = if u.reference { (EdgeKind::Aggregation, "aggregation", None) } else { (EdgeKind::Composition, "composition", Some("1".to_string())) };
            let id = format!("e-{word}-{src}-{tgt}-{}", u.name.to_ascii_lowercase());
            let part_end = u.multiplicity.clone().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| "1".to_string());
            graph.edge_ends.insert(id.clone(), EdgeEnds { source: owner_end, target: Some(part_end) });
            graph.edges.push(edge(id, format!("{}::{}", e.qualified_name, u.name), src.clone(), tgt, kind, Some(u.name.clone())));
        }
    }
    for c in &connections {
        let ends: Vec<(Option<String>, Option<String>)> = c
            .frontmatter
            .ends
            .as_ref()
            .map(|v| v.iter().filter_map(|x| x.as_mapping()).map(|m| (map_str(m, "typedBy").and_then(drawn_id), map_str(m, "multiplicity").map(str::to_string))).collect())
            .unwrap_or_default();
        if let [(Some(a), ma), (Some(b), mb), ..] = ends.as_slice() {
            let id = format!("e-association-{a}-{b}-{}", short_name(&c.qualified_name).to_ascii_lowercase());
            let end = |m: &Option<String>| Some(m.clone().filter(|m| !m.trim().is_empty()).unwrap_or_else(|| "1".to_string()));
            graph.edge_ends.insert(id.clone(), EdgeEnds { source: end(ma), target: end(mb) });
            graph.edges.push(edge(id, c.qualified_name.clone(), a.clone(), b.clone(), EdgeKind::Association, Some(display_name(c))));
        }
    }
}
