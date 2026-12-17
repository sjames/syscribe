//! The Deployment generator (`REQ-TRS-DEPL-005`, GH #567).
//!
//! Subject: a `Package`/`LibraryPackage`/`Namespace` (every deployment node under it that no node contains is a
//! root) or a `PartDef`/`Part` that declares a `deploymentKind` (that node). A deployment node (§8.22) is drawn as a
//! `Block` whose stereotype is its kind; it holds, as child shapes, the nodes it contains — inline `features:`
//! typed by a node and child `Part` elements that are (or are typed by) a node — and the components allocated to
//! it in any §12.9 form ([`crate::deployment::hosted`], the resolution `E732`/`E733` and the budget roll-up use).
//! A component shows its integrity level as its mark value, a `replicated` badge, and a compartment listing the
//! parts it contains. A component allocated to no node is not drawn (`W734` reports it).
//!
//! Ids: a node is `s-` + its usage path (`Hw::Soc::core0`), a component the node path followed by its qualified
//! name, so a component replicated on two nodes has one shape in each and `layout:` pins survive regeneration.

use std::collections::BTreeMap;

use crate::deployment::{hosted, is_part, rank, KINDS};
use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;

use super::super::ir::{derived_shape_id, DiagramGraph, Node, NodeKind, NodeMark, Tone};
use super::super::manifest::Issue;
use super::requirement::is_under;
use super::{block_node, display_name, feature_line, features_of, map_str, short_name, w418, yaml_strings, FeatureRole, Filters};

/// Deeper than any real SoC > core > partition > container > process > thread chain; a guard, not a rule.
const MAX_DEPTH: usize = 16;

fn is_package(t: &ElementType) -> bool {
    matches!(t, ElementType::Package | ElementType::LibraryPackage | ElementType::Namespace)
}

/// One node usage inside another: its name, the element it refers to, and the definition it is typed by.
struct Child<'a> {
    name: String,
    element: &'a RawElement,
    def: Option<&'a RawElement>,
}

impl Child<'_> {
    fn kind(&self) -> Option<&'static str> {
        rank(self.element).or_else(|| self.def.and_then(rank)).map(|r| KINDS[r])
    }

    /// The elements whose allocations land on this usage.
    fn hosts(&self) -> Vec<&str> {
        let mut v = vec![self.element.qualified_name.as_str()];
        v.extend(self.def.map(|d| d.qualified_name.as_str()));
        v
    }
}

fn is_node(e: &RawElement) -> bool {
    is_part(e) && rank(e).is_some()
}

/// The node usages `e` contains: inline `features:` typed by a node, and direct child `Part` elements that are a
/// node or are typed by one. In declaration order, then child elements by name.
fn child_nodes<'a>(e: &RawElement, elements: &'a [RawElement], resolver: &Resolver) -> Vec<Child<'a>> {
    let mut out = Vec::new();
    for m in e.frontmatter.features.iter().flatten().filter_map(|v| v.as_mapping()) {
        let Some(name) = map_str(m, "name") else { continue };
        let t = yaml_strings(m.get(serde_yaml::Value::String("typedBy".into()))).into_iter().next().or_else(|| map_str(m, "type").map(str::to_string));
        let Some(def) = t.as_deref().and_then(|t| resolver.resolve_ref(elements, t)).filter(|d| is_node(d)) else { continue };
        out.push(Child { name: name.to_string(), element: def, def: None });
    }
    let prefix = format!("{}::", e.qualified_name);
    let mut parts: Vec<&RawElement> = elements
        .iter()
        .filter(|p| p.frontmatter.element_type == Some(ElementType::Part))
        .filter(|p| p.qualified_name.strip_prefix(&prefix).is_some_and(|rest| !rest.contains("::")))
        .collect();
    parts.sort_by(|a, b| a.qualified_name.cmp(&b.qualified_name));
    for p in parts {
        let def = yaml_strings(p.frontmatter.typed_by.as_ref()).first().and_then(|t| resolver.resolve_ref(elements, t)).filter(|d| is_node(d));
        if rank(p).is_some() || def.is_some() {
            out.push(Child { name: short_name(&p.qualified_name).to_string(), element: p, def });
        }
    }
    out
}

/// `ASIL D`, `SIL 2`, both joined by ` · `, or nothing.
fn integrity(e: &RawElement) -> Option<String> {
    let fm = &e.frontmatter;
    let mut v = Vec::new();
    if let Some(a) = fm.asil_level.as_deref().map(str::trim).filter(|a| !a.is_empty()) {
        v.push(format!("ASIL {a}"));
    }
    if let Some(s) = fm.sil_level {
        v.push(format!("SIL {s}"));
    }
    (!v.is_empty()).then(|| v.join(" · "))
}

fn integrity_mark(value: Option<String>, badges: Vec<String>) -> Option<NodeMark> {
    (value.is_some() || !badges.is_empty()).then(|| NodeMark { detail: None, status: None, value, tone: Tone::Neutral, badges, emphasis: false })
}

struct Ctx<'a> {
    elements: &'a [RawElement],
    resolver: &'a Resolver,
    filters: &'a Filters,
    hosted: BTreeMap<String, Vec<String>>,
    /// `(qname, short)` of every component met, for `W417`.
    candidates: Vec<(String, String)>,
}

/// Draw the node `element` (and `def`) at `path` under `parent`, then its nodes and components, recursively.
fn draw_node(
    graph: &mut DiagramGraph,
    ctx: &mut Ctx,
    path: &str,
    label: String,
    child: &Child,
    parent: Option<String>,
    stack: &mut Vec<String>,
) {
    let id = derived_shape_id(path);
    if graph.node(&id).is_some() {
        return;
    }
    let mut node = block_node(id.clone(), child.element, NodeKind::Block, parent, label, ctx.elements, ctx.resolver);
    node.stereotype = child.kind().map(str::to_string);
    node.mark = integrity_mark(integrity(child.element).or_else(|| child.def.and_then(integrity)), Vec::new());
    graph.nodes.push(node);

    // nested nodes, guarded against a containment cycle (E731 reports one) and runaway depth
    let key = child.def.unwrap_or(child.element).qualified_name.clone();
    stack.push(key);
    if stack.len() < MAX_DEPTH {
        let mut kids = child_nodes(child.element, ctx.elements, ctx.resolver);
        if let Some(d) = child.def {
            let names: Vec<String> = kids.iter().map(|k| k.name.clone()).collect();
            kids.extend(child_nodes(d, ctx.elements, ctx.resolver).into_iter().filter(|k| !names.contains(&k.name)));
        }
        for k in kids {
            let k_key = k.def.unwrap_or(k.element).qualified_name.clone();
            if stack.contains(&k_key) {
                continue;
            }
            let def_name = k.def.map(display_name).or_else(|| (k.element.frontmatter.element_type == Some(ElementType::PartDef)).then(|| display_name(k.element)));
            let label = match def_name {
                Some(d) => format!("{} : {d}", k.name),
                None => k.name.clone(),
            };
            draw_node(graph, ctx, &format!("{path}::{}", k.name), label, &k, Some(id.clone()), stack);
        }
    }
    stack.pop();

    // the components allocated to this usage or its definition
    let mut comps: Vec<String> = child.hosts().iter().flat_map(|h| ctx.hosted.get(*h).cloned().unwrap_or_default()).collect();
    comps.sort();
    comps.dedup();
    for q in comps {
        let Some(c) = ctx.elements.iter().find(|e| e.qualified_name == q) else { continue };
        let short = short_name(&c.qualified_name).to_string();
        if !ctx.candidates.iter().any(|(x, _)| *x == q) {
            ctx.candidates.push((q.clone(), short.clone()));
        }
        if !ctx.filters.keeps(&q, &short) {
            continue;
        }
        let cid = derived_shape_id(&format!("{path}::{q}"));
        if graph.node(&cid).is_some() {
            continue;
        }
        let mut n = block_node(cid.clone(), c, NodeKind::Block, Some(id.clone()), display_name(c), ctx.elements, ctx.resolver);
        let badges = if c.frontmatter.replicated == Some(true) { vec!["replicated".to_string()] } else { Vec::new() };
        n.mark = integrity_mark(integrity(c), badges);
        graph.nodes.push(n);
        let lines: Vec<String> = features_of(c, ctx.elements, ctx.resolver).iter().filter(|f| f.role == FeatureRole::Part).map(feature_line).collect();
        if !lines.is_empty() {
            graph.nodes.push(compartment(format!("{cid}-compartment"), &c.qualified_name, cid, lines));
        }
    }
}

fn compartment(id: String, element_ref: &str, parent: String, lines: Vec<String>) -> Node {
    Node {
        id,
        element_ref: element_ref.to_string(),
        resolved: true,
        element_type: None,
        kind: NodeKind::Compartment,
        label: String::new(),
        stereotype: None,
        parent: Some(parent),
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

pub fn generate(
    graph: &mut DiagramGraph,
    subject: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
    filters: &Filters,
    issues: &mut Vec<Issue>,
) {
    let Some(st) = subject.frontmatter.element_type.as_ref() else { return };
    let roots: Vec<&RawElement> = if is_package(st) {
        // a node under the package that no node in the model contains
        let nodes: Vec<&RawElement> = elements.iter().filter(|e| is_node(e)).collect();
        let contained: Vec<String> = nodes
            .iter()
            .flat_map(|n| child_nodes(n, elements, resolver))
            .flat_map(|c| c.hosts().into_iter().map(str::to_string).collect::<Vec<_>>())
            .collect();
        let mut r: Vec<&RawElement> = nodes
            .into_iter()
            .filter(|n| is_under(&n.qualified_name, &subject.qualified_name) && !contained.contains(&n.qualified_name))
            .collect();
        r.sort_by(|a, b| a.qualified_name.cmp(&b.qualified_name));
        if r.is_empty() {
            issues.push(w418(format!("`subject` '{}' covers no deployment node (a part with a `deploymentKind`) — nothing to draw", subject.qualified_name)));
            return;
        }
        r
    } else if is_node(subject) {
        vec![subject]
    } else {
        issues.push(w418(format!(
            "`subject` '{}' is a {} — a Deployment diagram subject must be a Package or a part with a `deploymentKind`",
            subject.qualified_name,
            if is_part(subject) { "part with no `deploymentKind`" } else { st.name() }
        )));
        return;
    };

    let mut ctx = Ctx { elements, resolver, filters, hosted: hosted(elements, resolver), candidates: Vec::new() };
    for r in roots {
        let child = Child { name: display_name(r), element: r, def: None };
        let mut stack = Vec::new();
        draw_node(graph, &mut ctx, &r.qualified_name, display_name(r), &child, None, &mut stack);
    }
    filters.unmatched_issues(&ctx.candidates, issues);
}
