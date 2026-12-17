//! The Component generator (`REQ-TRS-VIS-033`, GH #367).
//!
//! Parts as components, and each port typed by a `PortDef` or an `InterfaceDef` drawn as the interface the part
//! *provides* (a lollipop) or *requires* (a socket). Which one is derived, never stored: a port is required when it
//! is conjugated — `isConjugated: true`, a `~` type, or a type that is a conjugate `PortDef` (`conjugates:`) — or,
//! unconjugated, when its `direction:` is `in`; otherwise it is provided. Conjugating a conjugate `PortDef` gives
//! back the provided side. The interface of a port is its type, or for a conjugate `PortDef` the one it conjugates.
//! A port with no interface type is a plain port, as in the IBD.
//!
//! Subject: a `PartDef`/`Part` (a boundary with its own ports and a component per owned part usage, wired by the
//! subject's connection lists exactly as the IBD wires them, [`super::ibd::connect`]) or a
//! `Package`/`LibraryPackage`/`Namespace` (a component per `PartDef` under it that has an interface port, framed by
//! owning package; an edge where any part definition in the model connects usages typed by two of them).
//!
//! An interface port is a `Port` node with the stereotype `provided` or `required`, the interface's name as its
//! only line, and — unless its `side:` says otherwise — the east side when provided, the west side when required.
//! An edge touching one is labelled with the interface. A socket no edge reaches and whose interface no lollipop on
//! the diagram provides is `W422`.

use std::collections::{BTreeMap, HashSet};

use crate::connections::parse_entry;
use crate::element::{ElementType, RawElement};
use crate::members::direct_members;
use crate::resolver::Resolver;

use super::super::ir::{derived_shape_id, DiagramGraph, Edge, EdgeKind, FlowKind, Node, NodeKind, PortDirection, Side};
use super::super::manifest::Issue;
use super::ibd::{connect, fresh_id, usages_of};
use super::requirement::is_under;
use super::{block_node, display_name, features_of, map_str, port_element_flow, port_node, short_name, w418, w420, w422, yaml_strings, Feature, FeatureRole, Filters};

/// Whether a port is the provided or the required side of its interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Provided,
    Required,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Provided => "provided",
            Role::Required => "required",
        }
    }
}

/// The interface of a port and which side of it the port is: `None` for a port with no interface type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceEnd {
    /// The qualified name of the interface (`PortDef`/`InterfaceDef`), the conjugated one for a conjugate `PortDef`.
    pub interface: String,
    /// Its display name.
    pub label: String,
    pub role: Role,
}

fn is_interface_type(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::PortDef) | Some(ElementType::InterfaceDef))
}

/// Classify a port typed `typed_by` (as written, possibly `~T`), conjugated by `isConjugated` or not, with
/// `direction`.
pub fn classify(typed_by: Option<&str>, is_conjugated: bool, direction: Option<PortDirection>, elements: &[RawElement], resolver: &Resolver) -> Option<InterfaceEnd> {
    let t = typed_by?.trim();
    let tilde = t.starts_with('~');
    let def = resolver.resolve_ref(elements, t.trim_start_matches('~').trim()).filter(|d| is_interface_type(d))?;
    // a conjugate PortDef stands for the PortDef it conjugates
    let original = def
        .frontmatter
        .conjugates
        .as_deref()
        .map(str::trim)
        .filter(|c| def.frontmatter.element_type == Some(ElementType::PortDef) && !c.is_empty())
        .and_then(|c| resolver.resolve_scoped_ref(elements, &def.qualified_name, c).or_else(|| resolver.resolve_ref(elements, c)))
        .filter(|o| o.frontmatter.element_type == Some(ElementType::PortDef));
    let conjugated = (is_conjugated || tilde) != original.is_some();
    let iface = original.unwrap_or(def);
    let role = if conjugated || direction == Some(PortDirection::In) { Role::Required } else { Role::Provided };
    Some(InterfaceEnd { interface: iface.qualified_name.clone(), label: display_name(iface), role })
}

/// The ports `owner` declares: its inline port features (a `~`-typed feature with no `type:` counts when its type
/// is an interface), then its child `Port` elements.
fn ports_of(owner: &RawElement, elements: &[RawElement], resolver: &Resolver) -> Vec<Feature> {
    let mut out: Vec<Feature> = features_of(owner, elements, resolver)
        .into_iter()
        .filter(|f| {
            f.role == FeatureRole::Port
                || (f.role == FeatureRole::Attribute
                    && f.typed_by.as_deref().is_some_and(|t| t.trim().starts_with('~') && resolver.resolve_ref(elements, t.trim().trim_start_matches('~').trim()).is_some_and(is_interface_type)))
        })
        .collect();
    for p in direct_members(elements, &owner.qualified_name) {
        if p.frontmatter.element_type != Some(ElementType::Port) {
            continue;
        }
        let name = short_name(&p.qualified_name).to_string();
        if out.iter().any(|f| f.name == name) {
            continue;
        }
        out.push(Feature {
            name,
            role: FeatureRole::Port,
            typed_by: yaml_strings(p.frontmatter.typed_by.as_ref()).into_iter().next(),
            direction: p.frontmatter.direction.as_deref().and_then(PortDirection::parse),
            multiplicity: p.frontmatter.multiplicity.clone(),
            unit: None,
            flow: port_element_flow(p, elements, resolver),
            side: None,
            applies_when: None,
            usage_role: None,
            conjugated: p.frontmatter.is_conjugated == Some(true),
            is_reference: false,
            value: None,
            declared: None,
        });
    }
    out
}

/// The ports of every element in `owners`, the first declaration of a name winning.
fn merged_ports(owners: &[&RawElement], elements: &[RawElement], resolver: &Resolver) -> Vec<Feature> {
    let mut out: Vec<Feature> = Vec::new();
    for o in owners {
        for f in ports_of(o, elements, resolver) {
            if !out.iter().any(|g| g.name == f.name) {
                out.push(f);
            }
        }
    }
    out
}

/// What the generator records about each interface port it drew, by node id.
struct Drawn {
    /// `owner.port`, for the `W422` message.
    path: String,
    end: InterfaceEnd,
}

/// Draw the ports `fs` of `owner_qn` on node `parent`, recording the interface ports.
fn draw_ports(graph: &mut DiagramGraph, fs: &[Feature], owner_qn: &str, owner_label: &str, parent: &str, elements: &[RawElement], resolver: &Resolver, drawn: &mut BTreeMap<String, Drawn>) {
    for f in fs {
        let id = fresh_id(graph, derived_shape_id(&format!("{owner_qn}::{}", f.name)));
        let mut n = port_node(id.clone(), owner_qn, f, parent);
        if let Some(end) = classify(f.typed_by.as_deref(), f.conjugated, f.direction, elements, resolver) {
            n.stereotype = Some(end.role.as_str().to_string());
            n.lines = vec![end.label.clone()];
            n.side = f.side.or(Some(if end.role == Role::Provided { Side::East } else { Side::West }));
            drawn.insert(id, Drawn { path: format!("{owner_label}.{}", f.name), end });
        }
        graph.nodes.push(n);
    }
}

/// A frame (`Swimlane`) per key, holding the members that have one; `None` keys stay where they are.
fn frame(graph: &mut DiagramGraph, members: &[(String, Option<(String, String)>)], parent: Option<&str>, scope: &str, word: &str) {
    let mut keys: Vec<(String, String)> = Vec::new();
    for (_, k) in members {
        if let Some(k) = k {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
    }
    if word == "domain" {
        let rank = |d: &str| ["system", "hardware", "software"].iter().position(|x| *x == d).unwrap_or(3);
        keys.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then(a.0.cmp(&b.0)));
    } else {
        keys.sort();
    }
    for (key, label) in keys {
        let id = fresh_id(graph, derived_shape_id(&format!("{scope}::{word}::{key}")));
        graph.nodes.push(Node {
            id: id.clone(),
            element_ref: if word == "package" { key.clone() } else { scope.to_string() },
            resolved: true,
            element_type: None,
            kind: NodeKind::Swimlane,
            label,
            stereotype: Some(word.to_string()),
            parent: parent.map(str::to_string),
            direction: None,
            side: None,
            lines: Vec::new(),
            is_abstract: false,
            pin: None,
            banners: Vec::new(),
            stereo: None,
            feature: None,
            mark: None,
            flow: None,
            faded: false,
        });
        for (m, k) in members {
            if k.as_ref().map(|k| &k.0) == Some(&key) {
                if let Some(n) = graph.nodes.iter_mut().find(|n| n.id == *m) {
                    n.parent = Some(id.clone());
                }
            }
        }
    }
}

/// The package an element belongs to, as `(qualified name, display name)`.
fn package_of(e: &RawElement, elements: &[RawElement]) -> Option<(String, String)> {
    let (pkg, _) = e.qualified_name.rsplit_once("::")?;
    let label = elements.iter().find(|p| p.qualified_name == pkg).map(display_name).unwrap_or_else(|| short_name(pkg).to_string());
    Some((pkg.to_string(), label))
}

fn domain_of(es: &[&RawElement]) -> Option<(String, String)> {
    es.iter().find_map(|e| e.frontmatter.domain.clone()).map(|d| (d.clone(), d))
}

/// Label each edge that touches an interface port with the interface, and report every unmatched socket.
fn finish(graph: &mut DiagramGraph, drawn: &BTreeMap<String, Drawn>, issues: &mut Vec<Issue>) {
    for e in graph.edges.iter_mut() {
        if !matches!(e.kind, EdgeKind::Connection | EdgeKind::Flow | EdgeKind::Binding) {
            continue;
        }
        let ends: Vec<&Drawn> = [&e.source, &e.target].iter().filter_map(|id| drawn.get(id.as_str())).collect();
        // the provided end names the interface; else the required one
        if let Some(d) = ends.iter().find(|d| d.end.role == Role::Provided).or_else(|| ends.first()) {
            e.label = Some(d.end.label.clone());
        }
    }
    let reached: HashSet<&str> = graph.edges.iter().flat_map(|e| [e.source.as_str(), e.target.as_str()]).collect();
    for (id, d) in drawn.iter().filter(|(_, d)| d.end.role == Role::Required) {
        let provided = drawn.values().any(|p| p.end.role == Role::Provided && p.end.interface == d.end.interface);
        if !provided && !reached.contains(id.as_str()) {
            issues.push(w422(format!(
                "port '{}' requires '{}', which nothing on the diagram provides and no connection reaches",
                d.path, d.end.interface
            )));
        }
    }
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
    let is_package = matches!(st, ElementType::Package | ElementType::LibraryPackage | ElementType::Namespace);
    let group = match filters.group_by.as_deref() {
        None if is_package => Some("package"),
        None => None,
        Some(g @ ("domain" | "package")) => Some(g),
        Some(other) => {
            issues.push(w420(format!("`groupBy` '{other}' is not a grouping of a Component diagram (the groupings are: domain, package) — ignored")));
            is_package.then_some("package")
        }
    };
    if is_package {
        package_subject(graph, subject, elements, resolver, filters, group, issues);
    } else if matches!(st, ElementType::PartDef | ElementType::Part) {
        part_subject(graph, subject, elements, resolver, filters, group, issues);
    } else {
        issues.push(w418(format!(
            "`subject` '{}' is a {} — a Component diagram subject must be a Package, a PartDef or a Part",
            subject.qualified_name,
            st.name()
        )));
    }
}

fn part_subject(
    graph: &mut DiagramGraph,
    subject: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
    filters: &Filters,
    group: Option<&str>,
    issues: &mut Vec<Issue>,
) {
    let sq = subject.qualified_name.as_str();
    let mut drawn: BTreeMap<String, Drawn> = BTreeMap::new();
    let boundary = derived_shape_id(sq);
    graph.nodes.push(block_node(boundary.clone(), subject, NodeKind::Boundary, None, display_name(subject), elements, resolver));
    let subject_def = (subject.frontmatter.element_type == Some(ElementType::Part))
        .then(|| yaml_strings(subject.frontmatter.typed_by.as_ref()).first().and_then(|t| resolver.resolve_ref(elements, t)))
        .flatten();
    let owners: Vec<&RawElement> = std::iter::once(subject).chain(subject_def).collect();
    let fs = merged_ports(&owners, elements, resolver);
    draw_ports(graph, &fs, sq, &display_name(subject), &boundary, elements, resolver, &mut drawn);

    let mut usages = usages_of(subject, true, elements, resolver);
    let candidates: Vec<(String, String)> = usages.iter().map(|u| (format!("{sq}::{}", u.name), u.name.clone())).collect();
    filters.unmatched_issues(&candidates, issues);
    usages.retain(|u| filters.keeps(&format!("{sq}::{}", u.name), &u.name));

    let mut members: Vec<(String, Option<(String, String)>)> = Vec::new();
    for u in &usages {
        let qn = format!("{sq}::{}", u.name);
        let id = fresh_id(graph, derived_shape_id(&qn));
        let mut label = match u.definition {
            Some(d) => format!("{} : {}", u.name, display_name(d)),
            None => u.name.clone(),
        };
        if let Some(m) = u.multiplicity.as_deref().filter(|m| *m != "1") {
            label.push_str(&format!(" [{m}]"));
        }
        let mut node = match u.element {
            Some(e) => block_node(id.clone(), e, NodeKind::Block, Some(boundary.clone()), label, elements, resolver),
            None => {
                let mut n = block_node(id.clone(), subject, NodeKind::Block, Some(boundary.clone()), label, elements, resolver);
                n.element_ref = qn.clone();
                n.is_abstract = false;
                n.banners = Vec::new();
                n
            }
        };
        node.element_type = Some("Part".to_string());
        node.stereotype = Some("component".to_string());
        if let Some(d) = u.definition {
            graph.node_defs.insert(id.clone(), d.qualified_name.clone());
        }
        graph.nodes.push(node);
        let srcs: Vec<&RawElement> = u.element.into_iter().chain(u.definition).collect();
        let mut fs = u.own_ports.clone();
        for f in merged_ports(&srcs, elements, resolver) {
            if !fs.iter().any(|g| g.name == f.name) {
                fs.push(f);
            }
        }
        draw_ports(graph, &fs, &qn, &u.name, &id, elements, resolver, &mut drawn);
        let key = match group {
            Some("domain") => domain_of(&srcs),
            Some("package") => u.definition.or(u.element).and_then(|d| package_of(d, elements)),
            _ => None,
        };
        members.push((id, key));
    }
    connect(graph, subject, sq, elements, resolver);
    if let Some(word) = group {
        frame(graph, &members, Some(&boundary), sq, word);
    }
    finish(graph, &drawn, issues);
    graph.parents_first();
}

fn package_subject(
    graph: &mut DiagramGraph,
    subject: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
    filters: &Filters,
    group: Option<&str>,
    issues: &mut Vec<Issue>,
) {
    let sq = subject.qualified_name.as_str();
    // every PartDef under the package with an interface port, by qualified name
    let mut defs: Vec<(&RawElement, Vec<Feature>)> = elements
        .iter()
        .filter(|e| e.frontmatter.element_type == Some(ElementType::PartDef) && is_under(&e.qualified_name, sq) && e.qualified_name != sq)
        .map(|e| (e, ports_of(e, elements, resolver)))
        .filter(|(_, fs)| fs.iter().any(|f| classify(f.typed_by.as_deref(), f.conjugated, f.direction, elements, resolver).is_some()))
        .collect();
    defs.sort_by(|a, b| a.0.qualified_name.cmp(&b.0.qualified_name));
    if defs.is_empty() {
        issues.push(w418(format!(
            "`subject` '{sq}' covers no PartDef with a port typed by a PortDef or InterfaceDef — nothing to draw"
        )));
        return;
    }
    let candidates: Vec<(String, String)> = defs.iter().map(|(d, _)| (d.qualified_name.clone(), short_name(&d.qualified_name).to_string())).collect();
    filters.unmatched_issues(&candidates, issues);
    defs.retain(|(d, _)| filters.keeps(&d.qualified_name, short_name(&d.qualified_name)));

    let mut drawn: BTreeMap<String, Drawn> = BTreeMap::new();
    let mut members: Vec<(String, Option<(String, String)>)> = Vec::new();
    for (d, fs) in &defs {
        let id = derived_shape_id(&d.qualified_name);
        let mut node = block_node(id.clone(), d, NodeKind::Block, None, display_name(d), elements, resolver);
        node.stereotype = Some("component".to_string());
        graph.nodes.push(node);
        draw_ports(graph, fs, &d.qualified_name, &display_name(d), &id, elements, resolver, &mut drawn);
        let key = match group {
            Some("domain") => domain_of(&[*d]),
            // a component directly in the subject package needs no frame
            Some("package") => package_of(d, elements).filter(|(p, _)| p != sq),
            _ => None,
        };
        members.push((id, key));
    }

    // edges: wherever a part definition connects usages typed by two drawn components
    let drawn_defs: HashSet<&str> = defs.iter().map(|(d, _)| d.qualified_name.as_str()).collect();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut edges: Vec<Edge> = Vec::new();
    for owner in elements.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::PartDef) | Some(ElementType::Part))) {
        let lists = [
            (owner.frontmatter.connections.as_ref(), EdgeKind::Connection),
            (owner.frontmatter.flow_connections.as_ref(), EdgeKind::Flow),
            (owner.frontmatter.binding_connections.as_ref(), EdgeKind::Binding),
        ];
        if lists.iter().all(|(l, _)| l.is_none()) {
            continue;
        }
        let usages = usages_of(owner, true, elements, resolver);
        // `a.p` → the port `p` of the component typing usage `a`; `p` → the owner's own port, when it is drawn
        let port_id = |chain: &str| -> Option<String> {
            let segs: Vec<&str> = chain.trim().split('.').collect();
            let (def, port) = match segs.as_slice() {
                [u, p] => (usages.iter().find(|x| x.name == *u)?.definition?.qualified_name.as_str(), *p),
                [p] => (owner.qualified_name.as_str(), *p),
                _ => return None,
            };
            if !drawn_defs.contains(def) {
                return None;
            }
            let id = derived_shape_id(&format!("{def}::{port}"));
            graph.node(&id).map(|_| id)
        };
        for (list, kind) in lists {
            for entry in list.into_iter().flatten() {
                let Some(p) = parse_entry(entry) else { continue };
                if p.endpoints.len() < 2 {
                    continue;
                }
                let (Some(src), Some(tgt)) = (port_id(&p.endpoints[0].chain), port_id(&p.endpoints[1].chain)) else { continue };
                if !seen.insert((src.clone(), tgt.clone())) {
                    continue;
                }
                // what it carries (GH #335): the entry's own `flowKind:`, else either port's
                let flow = matches!(kind, EdgeKind::Connection | EdgeKind::Flow)
                    .then(|| {
                        entry
                            .as_mapping()
                            .and_then(|m| map_str(m, "flowKind"))
                            .and_then(FlowKind::parse)
                            .or_else(|| graph.node(&src).and_then(|n| n.flow))
                            .or_else(|| graph.node(&tgt).and_then(|n| n.flow))
                    })
                    .flatten();
                edges.push(Edge {
                    id: format!("e-{}-{src}-{tgt}", kind.as_str()),
                    element_ref: Some(owner.qualified_name.clone()),
                    source: src,
                    target: tgt,
                    kind,
                    label: None,
                    waypoints: None,
                    flow,
                    faded: false,
                });
            }
        }
    }
    graph.edges.extend(edges);
    if let Some(word) = group {
        frame(graph, &members, None, sq, word);
    }
    finish(graph, &drawn, issues);
    graph.parents_first();
}
