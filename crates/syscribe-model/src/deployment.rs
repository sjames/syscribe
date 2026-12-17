//! Deployment structure (`REQ-TRS-DEPL-001`..`-004`, GH #370, GH #567): `deploymentKind:` on parts, nesting
//! order, a component deployed once unless `replicated`, the integrity of a host against what it hosts, and a
//! software component deployed nowhere. The derived `Deployment` diagram (`REQ-TRS-DEPL-005`) reads the same
//! allocations through [`hosted`].
//!
//! Opt-in: a part that declares no `deploymentKind` is not a node, and nothing is checked about it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::arch_rules::{build_graph, Via};
use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;

/// `(is_error, code, file, message)`.
pub type Finding = (bool, &'static str, String, String);

/// Outermost first.
pub(crate) const KINDS: [&str; 6] = ["soc", "core", "partition", "container", "process", "thread"];

pub(crate) fn is_part(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::PartDef | ElementType::Part))
}

/// The position of `e`'s `deploymentKind` in [`KINDS`]: `Some` exactly when `e` is a deployment node.
pub(crate) fn rank(e: &RawElement) -> Option<usize> {
    let k = e.frontmatter.deployment_kind.as_deref()?;
    KINDS.iter().position(|x| *x == k)
}

/// `QM` < `A` < `B` < `C` < `D`.
fn asil(s: &str) -> Option<u8> {
    match s.trim().to_ascii_uppercase().as_str() {
        "QM" => Some(0),
        "A" => Some(1),
        "B" => Some(2),
        "C" => Some(3),
        "D" => Some(4),
        _ => None,
    }
}

pub fn check(elements: &[RawElement], resolver: &Resolver) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    for e in elements.iter().filter(|e| is_part(e)) {
        if let Some(k) = &e.frontmatter.deployment_kind {
            if !KINDS.contains(&k.as_str()) {
                out.push((true, "E730", e.file_path.clone(), format!("{}: deploymentKind '{k}' is not one of {}", e.qualified_name, KINDS.join(", "))));
            }
        }
    }
    if !elements.iter().any(|e| is_part(e) && rank(e).is_some()) {
        return out;
    }
    let by_name = |q: &str| elements.iter().find(|e| e.qualified_name == q);

    // nesting: a node contains only nodes of a later kind
    let contain: BTreeSet<Via> = [Via::TypedBy].into();
    let (gc, _) = build_graph(elements, resolver, &contain);
    for (x, deps) in gc.deps.iter().enumerate() {
        let Some(ex) = by_name(&gc.names[x]) else { continue };
        let Some(rx) = rank(ex) else { continue };
        for &y in deps.keys() {
            let Some(ey) = by_name(&gc.names[y]) else { continue };
            if let Some(ry) = rank(ey) {
                if ry <= rx {
                    out.push((
                        true,
                        "E731",
                        ex.file_path.clone(),
                        format!("{} ({}) contains {} ({}), which is not a later kind ({})", ex.qualified_name, KINDS[rx], ey.qualified_name, KINDS[ry], KINDS.join(" > ")),
                    ));
                }
            }
        }
    }

    // deployment: what each component is allocated to
    let alloc: BTreeSet<Via> = [Via::Allocations].into();
    let (ga, _) = build_graph(elements, resolver, &alloc);
    for (x, deps) in ga.deps.iter().enumerate() {
        let Some(comp) = by_name(&ga.names[x]) else { continue };
        let nodes: Vec<&RawElement> = deps.keys().filter_map(|&y| by_name(&ga.names[y])).filter(|n| rank(n).is_some()).collect();
        if nodes.len() > 1 && comp.frontmatter.replicated != Some(true) {
            let names = nodes.iter().map(|n| n.qualified_name.as_str()).collect::<Vec<_>>().join(", ");
            out.push((true, "E732", comp.file_path.clone(), format!("{} is allocated to {} deployment nodes ({names}); mark it `replicated: true` if that is intended", comp.qualified_name, nodes.len())));
        }
        for n in &nodes {
            let (host, guest) = (&n.frontmatter, &comp.frontmatter);
            let asil_pair = host.asil_level.as_deref().and_then(asil).zip(guest.asil_level.as_deref().and_then(asil));
            let sil_pair = host.sil_level.zip(guest.sil_level);
            let lower = match (asil_pair, sil_pair) {
                (Some((h, g)), _) if g > h => Some(format!("ASIL {} < ASIL {}", host.asil_level.as_deref().unwrap_or(""), guest.asil_level.as_deref().unwrap_or(""))),
                (_, Some((h, g))) if g > h => Some(format!("SIL {h} < SIL {g}")),
                _ => None,
            };
            if let Some(why) = lower {
                out.push((true, "E733", comp.file_path.clone(), format!("{} is allocated to {}, which has a lower integrity level ({why})", comp.qualified_name, n.qualified_name)));
            }
        }
    }

    // W734: a software component deployed on no node — neither it, a part containing it, nor a part it
    // contains is allocated to one (REQ-TRS-DEPL-004). `ga` and `gc` index the same parts in the same order.
    let direct: Vec<usize> = (0..ga.names.len())
        .filter(|&x| ga.deps[x].keys().any(|&y| by_name(&ga.names[y]).is_some_and(|n| rank(n).is_some())))
        .collect();
    let mut deployed: BTreeSet<usize> = direct.iter().copied().collect();
    let mut contained_by: Vec<Vec<usize>> = vec![Vec::new(); gc.names.len()];
    for (x, deps) in gc.deps.iter().enumerate() {
        for &y in deps.keys() {
            contained_by[y].push(x);
        }
    }
    // down (what a deployed part contains) and up (what contains a deployed part)
    for step in [Direction::Down, Direction::Up] {
        let mut q: VecDeque<usize> = direct.iter().copied().collect();
        let mut seen: BTreeSet<usize> = direct.iter().copied().collect();
        while let Some(x) = q.pop_front() {
            let next: Vec<usize> = match step {
                Direction::Down => gc.deps[x].keys().copied().collect(),
                Direction::Up => contained_by[x].clone(),
            };
            for y in next {
                if seen.insert(y) {
                    deployed.insert(y);
                    q.push_back(y);
                }
            }
        }
    }
    for (x, name) in gc.names.iter().enumerate() {
        let Some(e) = by_name(name) else { continue };
        if e.frontmatter.domain.as_deref() != Some("software") || rank(e).is_some() || deployed.contains(&x) {
            continue;
        }
        out.push((
            false,
            "W734",
            e.file_path.clone(),
            format!("{} is a software component deployed on no node: neither it, a part containing it, nor a part it contains is allocated to a part with a `deploymentKind`", e.qualified_name),
        ));
    }
    out
}

#[derive(Clone, Copy)]
enum Direction {
    Down,
    Up,
}

/// The components allocated to each deployment node, in any §12.9 form, resolved as `E732`/`E733` and the budget
/// roll-up resolve them: node qualified name → component qualified names, sorted.
pub(crate) fn hosted(elements: &[RawElement], resolver: &Resolver) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if !elements.iter().any(|e| is_part(e) && rank(e).is_some()) {
        return out;
    }
    let is_node: BTreeSet<&str> = elements.iter().filter(|e| is_part(e) && rank(e).is_some()).map(|e| e.qualified_name.as_str()).collect();
    let alloc: BTreeSet<Via> = [Via::Allocations].into();
    let (ga, _) = build_graph(elements, resolver, &alloc);
    for (x, deps) in ga.deps.iter().enumerate() {
        for &y in deps.keys() {
            if is_node.contains(ga.names[y].as_str()) {
                out.entry(ga.names[y].clone()).or_default().push(ga.names[x].clone());
            }
        }
    }
    for v in out.values_mut() {
        v.sort();
        v.dedup();
    }
    out
}
