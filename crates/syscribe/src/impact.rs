//! Change impact analysis (§17, GH #65). Read-only: traverses the traceability graph
//! from a named element and reports every reachable node, its hop distance, and the edge
//! kind that connects it. Downstream follows reverse links (who depends on me);
//! upstream follows forward links (what I depend on).

use std::collections::{BTreeMap, HashMap, HashSet};
use syscribe_model::{element::RawElement, resolver::Resolver};

/// One adjacency edge: the neighbour's qname, the base kind (for `--kinds` filtering),
/// and the human `via` label for the chosen direction.
#[derive(Clone)]
struct Adj {
    to: String,
    base: &'static str,
    via: &'static str,
}

#[derive(Clone, Copy)]
pub enum Direction {
    Downstream,
    Upstream,
    Both,
}

/// Forward (upstream) traceability fields of an element: (qnames it points to, base kind,
/// upstream `via`, downstream `via`).
fn upstream_targets<'a>(
    e: &'a RawElement,
    resolver: &Resolver,
    elements: &'a [RawElement],
) -> Vec<(String, &'static str, &'static str, &'static str)> {
    let fm = &e.frontmatter;
    let mut out: Vec<(String, &'static str, &'static str, &'static str)> = Vec::new();
    for (refs, base, up, down) in field_refs(e) {
        for r in &refs {
            // typedBy is resolved through the enclosing-package scope chain, as the graph does
            // (REQ-TRS-SYSMLV2-017): an ingested `typedBy:` is often relative to the usage.
            let t = if base == "typedBy" { resolver.resolve_scoped_ref(elements, &e.qualified_name, r) } else { resolver.resolve_ref(elements, r) };
            if let Some(t) = t {
                out.push((t.qualified_name.clone(), base, up, down));
            }
        }
    }
    // Reference-typed tagged values of an applied stereotype (REQ-TRS-META-013).
    for (_, r) in syscribe_model::tagged_values::reference_values(elements, resolver, e) {
        if let Some(t) = resolver.resolve_ref(elements, &r) {
            out.push((t.qualified_name.clone(), "taggedValue", "taggedValue", "taggedValueOf"));
        }
    }
    // appliesWhen: feature references in the (opaque) expression — best-effort token resolve.
    if let Some(expr) = applies_when_str(&fm.applies_when) {
        for tok in expr.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':' || c == '-')) {
            if tok.len() < 2 {
                continue;
            }
            if let Some(t) = resolver.resolve_ref(elements, tok) {
                if matches!(t.frontmatter.element_type, Some(syscribe_model::element::ElementType::FeatureDef)) {
                    out.push((t.qualified_name.clone(), "appliesWhen", "appliesWhen", "conditionalOn"));
                }
            }
        }
    }
    out
}

/// The reference-list fields `upstream_targets` follows, unresolved, in order:
/// (references as written, base kind, upstream `via`, downstream `via`).
#[allow(clippy::type_complexity)]
fn field_refs(e: &RawElement) -> Vec<(Vec<String>, &'static str, &'static str, &'static str)> {
    let fm = &e.frontmatter;
    let mut out: Vec<(Vec<String>, &'static str, &'static str, &'static str)> = Vec::new();
    // supertype (string or list)
    let supers: Vec<String> = match &fm.supertype {
        Some(serde_yaml::Value::String(s)) => vec![s.clone()],
        Some(serde_yaml::Value::Sequence(seq)) => seq.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    out.push((supers, "supertype", "supertype", "specializedBy"));
    let list = |v: &Option<Vec<String>>| v.clone().unwrap_or_default();
    // The values of `keys` on each inline `features:` entry (a string or a list).
    let inline = |keys: &[&str]| -> Vec<String> {
        let mut out = Vec::new();
        for m in fm.features.iter().flatten().filter_map(|f| f.as_mapping()) {
            for v in keys.iter().filter_map(|k| m.get(*k)) {
                match v {
                    serde_yaml::Value::String(s) => out.push(s.clone()),
                    serde_yaml::Value::Sequence(seq) => out.extend(seq.iter().filter_map(|v| v.as_str().map(String::from))),
                    _ => {}
                }
            }
        }
        out
    };
    // subsets (GH #600): the element's own and those of its inline `features:` entries, so a change to
    // a subsetted feature reaches every container that subsets it.
    let mut subsets = list(&fm.subsets);
    subsets.extend(inline(&["subsets"]));
    out.push((subsets, "subsets", "subsets", "subsettedBy"));
    // typedBy (GH #605): the element's own and those of its inline `features:` entries, so a change to
    // a definition reaches every usage it types.
    let mut typed: Vec<String> = match &fm.typed_by {
        Some(serde_yaml::Value::String(s)) => vec![s.clone()],
        Some(serde_yaml::Value::Sequence(seq)) => seq.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    typed.extend(inline(&["typedBy", "typed_by"]));
    out.push((typed, "typedBy", "typedBy", "typedUsages"));
    out.push((list(&fm.derived_from), "derivedFrom", "derivedFrom", "derivedChildren"));
    out.push((list(&fm.verifies), "verifies", "verifies", "verifiedBy"));
    out.push((list(&fm.satisfies), "satisfies", "satisfies", "satisfiedBy"));
    out.push((list(&fm.refines), "refines", "refines", "refinedBy"));
    out.push((list(&fm.models), "models", "models", "modeledBy"));
    out.push((list(&fm.allocated_to), "allocatedTo", "allocatedTo", "allocatedFrom"));
    if let Some(sg) = &fm.derived_from_safety_goal {
        out.push((vec![sg.clone()], "derivedFromSafetyGoal", "derivedFromSafetyGoal", "safetyGoalChildren"));
    }
    // User-defined links (REQ-TRS-LINKTYPE-009): upstream along the link, labelled
    // with the type name (also its `--kinds` base); downstream against it,
    // labelled with the declared inverse or `<type> (inbound)`.
    let link_types = syscribe_model::link_types::active();
    for (ti, targets) in syscribe_model::link_types::declared_links(fm, &link_types) {
        let decl = &link_types.types()[ti];
        let name = syscribe_model::link_types::static_str(&decl.name);
        let down = syscribe_model::link_types::static_str(&decl.inbound_label());
        out.push((targets, name, name, down));
    }
    out
}

/// Impact of a peer element (ADR-SYS-REPO-001 §6, REQ-TRS-REPO-004): downstream, the local
/// elements whose references resolve to it (one hop, `via` the reverse link) and then everything
/// downstream of those in the local model; upstream, nothing — links inside the peer are not followed.
fn peer_order(
    elements: &[RawElement],
    resolver: &Resolver,
    vcfg: &syscribe_model::config::ValidateConfig,
    target: &syscribe_model::config::PeerElement<'_>,
    root_q: &str,
    opts: &ImpactOptions,
    kind_ok: &dyn Fn(&str) -> bool,
) -> Vec<Node> {
    let mut order: Vec<Node> = Vec::new();
    if opts.depth == Some(0) || matches!(opts.direction, Direction::Upstream) {
        return order;
    }
    let mut first: Vec<(String, &'static str)> = Vec::new();
    for e in elements {
        for (refs, base, _, down) in field_refs(e) {
            if !kind_ok(base) {
                continue;
            }
            let hit = refs.iter().any(|r| {
                crate::peerview::peer_lookup(elements, resolver, vcfg, r).is_some_and(|pe| crate::peerview::same(&pe, target))
            });
            if hit && !first.iter().any(|(q, _)| q == &e.qualified_name) {
                first.push((e.qualified_name.clone(), down));
            }
        }
    }
    first.sort();
    for (q, via) in &first {
        order.push(Node { qname: q.clone(), depth: 1, via, parent: Some(root_q.to_string()) });
    }
    let starts: Vec<String> = first.into_iter().map(|(q, _)| q).collect();
    let rest = traverse(elements, resolver, &starts, Direction::Downstream, opts.depth.map(|d| d - 1), kind_ok);
    order.extend(rest.into_iter().map(|mut n| {
        n.depth += 1;
        n
    }));
    order
}

fn applies_when_str(v: &Option<serde_yaml::Value>) -> Option<String> {
    match v {
        Some(serde_yaml::Value::String(s)) => Some(s.clone()),
        Some(serde_yaml::Value::Sequence(seq)) => {
            Some(seq.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "))
        }
        _ => None,
    }
}

/// Build the up/down adjacency over all elements in one pass.
fn build_adjacency(
    elements: &[RawElement],
    resolver: &Resolver,
) -> (HashMap<String, Vec<Adj>>, HashMap<String, Vec<Adj>>) {
    let mut up: HashMap<String, Vec<Adj>> = HashMap::new();
    let mut down: HashMap<String, Vec<Adj>> = HashMap::new();
    for e in elements {
        let q = &e.qualified_name;
        for (target, base, up_via, down_via) in upstream_targets(e, resolver, elements) {
            up.entry(q.clone()).or_default().push(Adj { to: target.clone(), base, via: up_via });
            down.entry(target).or_default().push(Adj { to: q.clone(), base, via: down_via });
        }
    }
    (up, down)
}

/// The built-in base kinds `upstream_targets` emits — the `--kinds` vocabulary
/// besides declared link types and their inverses.
const BUILTIN_BASES: &[&str] = &[
    "supertype",
    "subsets",
    "typedBy",
    "derivedFrom",
    "verifies",
    "satisfies",
    "refines",
    "models",
    "allocatedTo",
    "derivedFromSafetyGoal",
    "appliesWhen",
    "taggedValue",
];

pub struct ImpactOptions<'a> {
    pub root: &'a str,
    pub direction: Direction,
    pub depth: Option<usize>,
    pub format: &'a str,
    pub kinds: Option<Vec<String>>,
}

pub(crate) struct Node {
    pub(crate) qname: String,
    pub(crate) depth: usize,
    pub(crate) via: &'static str,
    pub(crate) parent: Option<String>,
}

/// Breadth-first reach from `roots` (all at depth 0) in `direction`, following only edges whose base
/// kind `kind_ok` accepts, to at most `depth` hops. Cycle-safe: each element is visited once, and the
/// roots themselves are not in the result. Shared by `impact <element>` and `impact --files/--since`.
pub(crate) fn traverse(
    elements: &[RawElement],
    resolver: &Resolver,
    roots: &[String],
    direction: Direction,
    depth: Option<usize>,
    kind_ok: &dyn Fn(&str) -> bool,
) -> Vec<Node> {
    let (up, down) = build_adjacency(elements, resolver);
    let mut seen: HashSet<String> = roots.iter().cloned().collect();
    let mut order: Vec<Node> = Vec::new();
    let mut queue: std::collections::VecDeque<(String, usize)> = roots.iter().map(|r| (r.clone(), 0usize)).collect();
    while let Some((cur, d)) = queue.pop_front() {
        if let Some(max) = depth {
            if d >= max {
                continue;
            }
        }
        let mut neighbours: Vec<&Adj> = Vec::new();
        if matches!(direction, Direction::Downstream | Direction::Both) {
            neighbours.extend(down.get(&cur).into_iter().flatten());
        }
        if matches!(direction, Direction::Upstream | Direction::Both) {
            neighbours.extend(up.get(&cur).into_iter().flatten());
        }
        // Stable order for reproducible output.
        let mut sorted: Vec<&Adj> = neighbours.into_iter().filter(|a| kind_ok(a.base)).collect();
        sorted.sort_by(|a, b| a.to.cmp(&b.to));
        for a in sorted {
            if seen.insert(a.to.clone()) {
                order.push(Node { qname: a.to.clone(), depth: d + 1, via: a.via, parent: Some(cur.clone()) });
                queue.push_back((a.to.clone(), d + 1));
            }
        }
    }
    order
}

/// Impact of an item / question (GH #453, REQ-TRS-ITEMREF-004): downstream, the elements
/// citing it in prose (`via cites`) and then everything downstream of those; upstream, the
/// element that owns it (`via item of`).
fn item_order(
    elements: &[RawElement],
    resolver: &Resolver,
    owner: &RawElement,
    part: &syscribe_model::req_items::Part,
    root_q: &str,
    opts: &ImpactOptions,
    kind_ok: &dyn Fn(&str) -> bool,
) -> Vec<Node> {
    let mut order: Vec<Node> = Vec::new();
    if opts.depth == Some(0) {
        return order;
    }
    if matches!(opts.direction, Direction::Upstream | Direction::Both) {
        order.push(Node { qname: owner.qualified_name.clone(), depth: 1, via: "item of", parent: Some(root_q.to_string()) });
    }
    if matches!(opts.direction, Direction::Downstream | Direction::Both) {
        let mut citers: Vec<String> = syscribe_model::req_items::citers_of(elements, resolver, &owner.qualified_name, Some(part))
            .into_iter()
            .map(|c| c.source.qualified_name.clone())
            .filter(|q| q != &owner.qualified_name)
            .collect();
        citers.sort();
        citers.dedup();
        for c in &citers {
            order.push(Node { qname: c.clone(), depth: 1, via: "cited by", parent: Some(root_q.to_string()) });
        }
        let rest = traverse(elements, resolver, &citers, Direction::Downstream, opts.depth.map(|d| d - 1), kind_ok);
        let known: HashSet<String> = order.iter().map(|n| n.qname.clone()).collect();
        order.extend(rest.into_iter().filter(|n| !known.contains(&n.qname)).map(|mut n| {
            n.depth += 1;
            n
        }));
    }
    order
}

pub fn cmd_impact(elements: &[RawElement], vcfg: &syscribe_model::config::ValidateConfig, opts: &ImpactOptions) {
    let resolver = Resolver::new(elements);
    // A peer element as the root (ADR-SYS-REPO-001 §6); `None` without `[repos]`.
    let peer_root = match resolver.resolve_ref(elements, opts.root) {
        Some(_) => None,
        None => crate::peerview::peer_lookup(elements, &resolver, vcfg, opts.root),
    };
    // An item / question reference (GH #453): `REQ-X#slug`, `REQ-X#5`, `PI-Y#Q3`.
    let item_root = match resolver.resolve_ref(elements, opts.root) {
        Some(_) => None,
        None => syscribe_model::req_items::parse_ref(opts.root).and_then(|(e, p)| {
            syscribe_model::req_items::resolve_elem(elements, &resolver, &e).map(|t| (t, p))
        }),
    };
    let root_el = match resolver.resolve_ref(elements, opts.root).or(item_root.as_ref().map(|(t, _)| *t)) {
        Some(e) => Some(e),
        None if peer_root.is_some() => None,
        None => {
            eprintln!("impact: '{}' does not resolve to a known element.", opts.root);
            std::process::exit(1);
        }
    };
    let root_q = match (&item_root, &peer_root, root_el) {
        (_, Some(pe), _) => vcfg.peer_display_name(pe),
        (Some((t, p)), _, _) => {
            if let Err(why) = syscribe_model::req_items::lookup(t, p) {
                eprintln!("impact: '{}' does not resolve: {why}", opts.root);
                std::process::exit(1);
            }
            format!("{}{}", t.qualified_name, p.suffix())
        }
        (None, None, Some(e)) => e.qualified_name.clone(),
        (None, None, None) => unreachable!("an unresolved root exits above"),
    };
    // `--kinds` names match an edge's base kind. A declared link type's `inverse`
    // selects that type's edges too (REQ-TRS-LINKTYPE-009) — in addition to any
    // built-in kind of the same name. An unknown name is a usage error (exit 1).
    let link_types = syscribe_model::link_types::active();
    let kinds: Option<Vec<String>> = opts.kinds.as_ref().map(|ks| {
        let mut out: Vec<String> = ks.clone();
        for k in ks {
            if let Some(decl) = link_types.by_inverse(k) {
                out.push(decl.name.clone());
            }
        }
        out
    });
    if let Some(ks) = &opts.kinds {
        let mut valid: Vec<String> = BUILTIN_BASES.iter().map(|s| s.to_string()).collect();
        for d in link_types.types() {
            valid.push(d.name.clone());
            if let Some(inv) = &d.inverse {
                valid.push(inv.clone());
            }
        }
        if let Some(k) = ks.iter().find(|k| !valid.contains(k)) {
            crate::cliargs::usage_exit(&format!("impact: unknown --kinds name '{}' (valid: {})", k, valid.join(", ")));
        }
    }
    let kind_ok = |base: &str| kinds.as_ref().is_none_or(|ks| ks.iter().any(|k| k == base));

    // BFS spanning tree from the root in the chosen direction(s); cycle-safe.
    let order = match (&item_root, &peer_root) {
        (_, Some(pe)) => peer_order(elements, &resolver, vcfg, pe, &root_q, opts, &kind_ok),
        (None, None) => traverse(elements, &resolver, std::slice::from_ref(&root_q), opts.direction, opts.depth, &kind_ok),
        (Some((t, p)), None) => item_order(elements, &resolver, t, p, &root_q, opts, &kind_ok),
    };
    let peer_tag = peer_root.as_ref().map(crate::peerview::tag);

    let item_label = item_root.as_ref().map(|(t, p)| {
        let id = t.frontmatter.id.clone().unwrap_or_else(|| t.qualified_name.clone());
        let kind = match p {
            syscribe_model::req_items::Part::Question(_) => "question",
            syscribe_model::req_items::Part::Criterion(_) => "criterion",
            _ => "item",
        };
        (format!("{id}{}", p.suffix()), kind)
    });
    let type_of = |q: &str| -> String {
        if q == root_q {
            if let Some((_, kind)) = &item_label {
                return kind.to_string();
            }
            if let Some(pe) = &peer_root {
                return format!("{:?}", pe.elem.frontmatter.element_type.as_ref().unwrap_or(&syscribe_model::element::ElementType::Unknown));
            }
        }
        resolver
            .resolve_ref(elements, q)
            .and_then(|e| e.frontmatter.element_type.as_ref().map(|t| format!("{:?}", t)))
            .unwrap_or_else(|| "?".into())
    };
    let id_of = |q: &str| -> Option<String> {
        if q == root_q {
            if let Some((l, _)) = &item_label {
                return Some(l.clone());
            }
            if let Some(pe) = &peer_root {
                return pe.elem.frontmatter.id.clone();
            }
        }
        resolver.resolve_ref(elements, q).and_then(|e| e.frontmatter.id.clone())
    };
    let status_of = |q: &str| -> Option<String> {
        if let Some(pe) = peer_root.as_ref().filter(|_| q == root_q) {
            return pe.elem.frontmatter.status.clone();
        }
        resolver.resolve_ref(elements, q).and_then(|e| e.frontmatter.status.clone())
    };
    let disp = |q: &str| -> String { id_of(q).unwrap_or_else(|| q.to_string()) };

    match opts.format {
        "json" => {
            let nodes: Vec<serde_json::Value> = order
                .iter()
                .map(|n| {
                    let mut o = serde_json::json!({ "qname": n.qname, "type": type_of(&n.qname), "depth": n.depth, "via": n.via });
                    if let Some(id) = id_of(&n.qname) {
                        o["id"] = serde_json::json!(id);
                    }
                    o
                })
                .collect();
            let mut root = serde_json::json!({ "qname": root_q, "type": type_of(&root_q) });
            if let Some(id) = id_of(&root_q) {
                root["id"] = serde_json::json!(id);
            }
            if let Some(pe) = &peer_root {
                root["repo"] = serde_json::json!(pe.repo.alias);
            }
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({ "root": root, "nodes": nodes })).unwrap());
        }
        "dot" => {
            println!("digraph impact {{");
            println!("  rankdir=LR; node [shape=box, style=rounded];");
            println!("  \"{}\" [style=\"rounded,filled\", fillcolor=\"#cde\"];", root_q);
            for n in &order {
                if let Some(p) = &n.parent {
                    println!("  \"{}\" -> \"{}\" [label=\"{}\"];", p, n.qname, n.via);
                }
            }
            println!("}}");
        }
        _ => {
            let dirname = match opts.direction {
                Direction::Downstream => "downstream",
                Direction::Upstream => "upstream",
                Direction::Both => "both",
            };
            let depthname = opts.depth.map(|d| format!("depth {}", d)).unwrap_or_else(|| "unlimited depth".into());
            println!("Impact of {} ({}, {})\n", disp(&root_q), dirname, depthname);
            let st = status_of(&root_q).map(|s| format!(", {}", s)).unwrap_or_default();
            match &peer_tag {
                Some(t) => println!("{} [{}{}] {}", disp(&root_q), type_of(&root_q), st, t),
                None => println!("{} [{}{}]", disp(&root_q), type_of(&root_q), st),
            }
            // Children grouped by parent for a simple indented tree.
            let mut children: BTreeMap<String, Vec<&Node>> = BTreeMap::new();
            for n in &order {
                if let Some(p) = &n.parent {
                    children.entry(p.clone()).or_default().push(n);
                }
            }
            fn walk(
                q: &str,
                indent: &str,
                children: &BTreeMap<String, Vec<&Node>>,
                disp: &dyn Fn(&str) -> String,
                type_of: &dyn Fn(&str) -> String,
                status_of: &dyn Fn(&str) -> Option<String>,
            ) {
                if let Some(kids) = children.get(q) {
                    let n = kids.len();
                    for (i, k) in kids.iter().enumerate() {
                        let last = i + 1 == n;
                        let conn = if last { "└──" } else { "├──" };
                        let st = status_of(&k.qname).map(|s| format!(", {}", s)).unwrap_or_default();
                        println!("{}{} {} [{}{}] via {}", indent, conn, disp(&k.qname), type_of(&k.qname), st, k.via);
                        let next = format!("{}{}   ", indent, if last { " " } else { "│" });
                        walk(&k.qname, &next, children, disp, type_of, status_of);
                    }
                }
            }
            walk(&root_q, "", &children, &disp, &type_of, &status_of);
            println!("\n{} element(s) reachable", order.len());
        }
    }
}
