//! GH #543, REQ-TRS-REPO-010 — the opt-in `--repos` view of `requirement-coverage`,
//! `coverage` and `matrix`: the **peer** requirements (`REQ-TRS-REPO-001`) that a
//! local element references through `verifies:`, `satisfies:`, `derivedFrom:` or
//! `refines:` (or a `links:` type extending one of them), graded with **local**
//! evidence only.
//!
//! The validator deliberately keeps peer targets out of `verifiedBy` /
//! `satisfiedBy` / `derivedChildren` (so `W002`/`W305`/`W300` never change). This
//! module builds the composed view at the report layer instead: a copy of the
//! local elements plus one stand-in per referenced peer requirement, so each
//! report grades it with exactly the function it uses for a local requirement.
//!
//! A stand-in carries the peer requirement's identity and grading fields (id,
//! name, status, domain, verification method, integrity levels) and **none** of
//! its outbound links, so nothing inside the peer model counts as evidence: its
//! verifiers, satisfiers and derived children are local elements only. It has no
//! `appliesWhen:` (a peer feature expression means nothing to the local feature
//! model), so it applies in every local Configuration. Its qualified name is
//! `repo:<alias>::<peer-native qname>`, which no local package can contain, so no
//! local package condition reaches it; reports show it under its peer display
//! name, tagged `[repo <alias>]` / `"repo": "<alias>"`.

use std::collections::{BTreeMap, HashMap, HashSet};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::{ElementType, RawElement, RawFrontmatter};
use syscribe_model::peer_view::peer_lookup;
use syscribe_model::resolver::Resolver;

/// One peer requirement in the composed view.
#[derive(Debug, Clone)]
pub struct PeerReq {
    /// The `[repos]` alias it belongs to.
    pub alias: String,
    /// Its name as shown in the composing model ([`ValidateConfig::peer_display_name`]).
    pub display: String,
    /// It has derived children inside its own peer model (a parent there).
    pub peer_parent: bool,
}

/// The local elements plus a stand-in for every referenced peer requirement.
pub struct Composed {
    pub elements: Vec<RawElement>,
    /// Stand-in qualified name → the peer requirement it stands for, in model order.
    pub peers: BTreeMap<String, PeerReq>,
}

impl Composed {
    /// The peer requirement a stand-in qualified name stands for.
    pub fn peer(&self, qname: &str) -> Option<&PeerReq> {
        self.peers.get(qname)
    }

    /// Display id (stable `id:`, else the stand-in qualified name) → alias, for
    /// reports keyed by display id (`matrix`).
    pub fn tags_by_display_id(&self) -> HashMap<String, String> {
        self.elements
            .iter()
            .filter_map(|e| {
                let p = self.peers.get(&e.qualified_name)?;
                Some((e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone()), p.alias.clone()))
            })
            .collect()
    }
}

/// `[repo <alias>]`.
pub fn tag(alias: &str) -> String {
    format!("[repo {alias}]")
}

/// The four links a peer requirement is referenced through, as authored on `fm`.
fn base_refs(fm: &RawFrontmatter) -> impl Iterator<Item = &String> {
    [&fm.verifies, &fm.satisfies, &fm.derived_from, &fm.refines].into_iter().flatten().flatten()
}

/// Every string target of a `links:` map (`<type>: <ref | [refs]>`).
fn link_strings_mut(v: &mut serde_yaml::Value) -> Vec<&mut String> {
    let mut out = Vec::new();
    if let serde_yaml::Value::Mapping(m) = v {
        for (_, t) in m.iter_mut() {
            match t {
                serde_yaml::Value::String(s) => out.push(s),
                serde_yaml::Value::Sequence(seq) => out.extend(seq.iter_mut().filter_map(|x| match x {
                    serde_yaml::Value::String(s) => Some(s),
                    _ => None,
                })),
                _ => {}
            }
        }
    }
    out
}

/// The stand-in frontmatter: identity and grading fields only, no links.
fn stand_in_frontmatter(fm: &RawFrontmatter, keep_id: bool) -> RawFrontmatter {
    let mut out = RawFrontmatter {
        element_type: fm.element_type.clone(),
        id: if keep_id { fm.id.clone() } else { None },
        name: fm.name.clone(),
        status: fm.status.clone(),
        req_domain: fm.req_domain.clone(),
        req_class: fm.req_class.clone(),
        verification_method: fm.verification_method.clone(),
        tags: fm.tags.clone(),
        display_order: fm.display_order,
        ..RawFrontmatter::default()
    };
    // Rarely-set (cold-tier) fields: set only when present.
    if fm.sil_level.is_some() {
        out.sil_level = fm.sil_level;
    }
    if fm.asil_level.is_some() {
        out.asil_level = fm.asil_level.clone();
    }
    out
}

/// Build the composed view of `elements` (the local model, possibly lensed).
/// With no `[repos]` configured, or no local reference to a peer requirement,
/// the view is the local elements unchanged and `peers` is empty.
pub fn compose(elements: &[RawElement], vcfg: &ValidateConfig) -> Composed {
    let mut out = Composed { elements: elements.to_vec(), peers: BTreeMap::new() };
    if !vcfg.has_repos() {
        return out;
    }
    let resolver = Resolver::new(elements);
    // Detection includes `links:` types extending a base link (every extending
    // type, `coverage = false` too: it still references the requirement). The
    // link-type views contribute only locally resolved targets, so the `links:`
    // map is read directly; the composed view below lets those views see them.
    let reg = &vcfg.link_types;
    let refs_of = |fm: &RawFrontmatter| -> Vec<String> {
        let mut v: Vec<String> = base_refs(fm).cloned().collect();
        for (ti, targets) in syscribe_model::link_types::declared_links(fm, reg) {
            if reg.types()[ti].extends.is_some() {
                v.extend(targets);
            }
        }
        v
    };

    let local_qnames: HashSet<&str> = elements.iter().map(|e| e.qualified_name.as_str()).collect();
    // (alias, peer-native qname) → stand-in qname
    let mut chosen: HashMap<(String, String), String> = HashMap::new();
    let mut stand_ins: Vec<RawElement> = Vec::new();
    for e in elements {
        for r in refs_of(&e.frontmatter) {
            let Some(pe) = peer_lookup(elements, &resolver, vcfg, &r) else { continue };
            if !matches!(pe.elem.frontmatter.element_type, Some(ElementType::Requirement)) {
                continue;
            }
            let key = (pe.repo.alias.clone(), pe.elem.qualified_name.clone());
            if chosen.contains_key(&key) {
                continue;
            }
            let qname = format!("repo:{}::{}", pe.repo.alias, pe.elem.qualified_name);
            if local_qnames.contains(qname.as_str()) {
                continue;
            }
            // A peer id that a local element also carries is the local element's.
            let keep_id = pe.elem.frontmatter.id.as_deref().is_none_or(|id| resolver.get_by_id(elements, id).is_none())
                && !stand_ins.iter().any(|s| s.frontmatter.id.is_some() && s.frontmatter.id == pe.elem.frontmatter.id);
            let mut si = pe.elem.clone();
            si.qualified_name = qname.clone();
            si.frontmatter = stand_in_frontmatter(&pe.elem.frontmatter, keep_id);
            si.derive_findings.clear();
            si.derived.clear();
            stand_ins.push(si);
            out.peers.insert(
                qname.clone(),
                PeerReq { alias: pe.repo.alias.clone(), display: vcfg.peer_display_name(&pe), peer_parent: pe.repo.model.has_derived_children(pe.elem) },
            );
            chosen.insert(key, qname);
        }
    }
    if stand_ins.is_empty() {
        return out;
    }
    out.elements.extend(stand_ins);

    // A local reference that names a stand-in's peer requirement but would not
    // resolve to the stand-in in the composed view (a mount path, a peer-native
    // qualified name) is rewritten to the stand-in's qualified name, so every
    // consumer — resolver-based or string-keyed (`matrix`) — sees the link.
    let aug_resolver = Resolver::new(&out.elements);
    let target_of = |r: &str| -> Option<String> {
        let pe = peer_lookup(elements, &resolver, vcfg, r)?;
        let q = chosen.get(&(pe.repo.alias.clone(), pe.elem.qualified_name.clone()))?;
        let lands = aug_resolver.resolve_ref(&out.elements, r).is_some_and(|t| &t.qualified_name == q);
        (!lands).then(|| q.clone())
    };
    let mut rewrites: Vec<(usize, String, String)> = Vec::new();
    for (i, e) in elements.iter().enumerate() {
        let fm = &e.frontmatter;
        let mut seen: HashSet<&str> = HashSet::new();
        let link_refs: Vec<&str> = match &fm.links {
            Some(serde_yaml::Value::Mapping(m)) => m
                .values()
                .flat_map(|t| match t {
                    serde_yaml::Value::Sequence(seq) => seq.iter().filter_map(|x| x.as_str()).collect(),
                    t => t.as_str().into_iter().collect::<Vec<_>>(),
                })
                .collect(),
            _ => Vec::new(),
        };
        for r in base_refs(fm).map(|s| s.as_str()).chain(link_refs) {
            if seen.insert(r) {
                if let Some(q) = target_of(r) {
                    rewrites.push((i, r.to_string(), q));
                }
            }
        }
    }
    for (i, from, to) in rewrites {
        let fm = &mut out.elements[i].frontmatter;
        let replace = |list: &mut Option<Vec<String>>| {
            for s in list.iter_mut().flatten().filter(|s| **s == from) {
                *s = to.clone();
            }
        };
        replace(&mut fm.verifies);
        replace(&mut fm.satisfies);
        replace(&mut fm.derived_from);
        if fm.refines.is_some() {
            replace(&mut fm.refines);
        }
        if let Some(v) = fm.links.as_mut() {
            for s in link_strings_mut(v).into_iter().filter(|s| **s == from) {
                *s = to.clone();
            }
        }
    }
    out
}
