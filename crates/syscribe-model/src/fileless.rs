//! Elements without a file of their own (GH #573, REQ-TRS-SUS-LINKS-009).
//!
//! Three subsystems synthesize elements that no `.md` file declares:
//!
//! - a `foreignFormat:` package's stdio plugin (`ADR-SYS-PLUGIN-002`) — the element's
//!   `file_path` is the anchor `_index.md`;
//! - an `annotationFormat:` package's comment-marker scan (`ADR-SYS-ANNOTATE-001`) — the
//!   element's `file_path` is the scanned source file (model-root-relative);
//! - a `sysmlSubmodel: true` package's `.sysml`/`.kerml` ingestion (`ADR-SYS-SYSMLV2-001`)
//!   — the element's `file_path` is the `.sysml`/`.kerml` source.
//!
//! Each subsystem already records which elements it synthesized
//! ([`crate::plugins::synthesized_qnames`], [`crate::annotations::synthesized_qnames`],
//! [`crate::sysmlv2::synthesized_qnames`]). [`anchors`] maps each of them to its **anchor**,
//! the package `_index.md` that declares the plugin, annotation format or submodel: the one
//! file such an element's per-element data can be written to. The suspect-link baselines
//! of these elements live there, under [`FIELD`], keyed by the element's qualified name.
//!
//! A fourth kind shares the problem: the `FeatureDef`s a `type: FeatureModel` sheet's
//! `featureTree:` explodes into (§9.6a) carry the sheet's `file_path` but none of its own
//! frontmatter, so they go through the same map, with the sheet as their anchor. Rows of an
//! FMEA/TARA sheet are not covered: a row's stable id differs from its sheet's (both required),
//! and the `suspect` command refuses to baseline them.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::element::RawElement;

/// The frontmatter key on an anchor `_index.md` holding the baselines of its elements:
/// `<element qname>: {<target as authored>: blake3:<hex>}`.
pub const FIELD: &str = "elementBaselines";

/// Which subsystem an anchor hands its subtree to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorKind {
    /// `foreignFormat: <alias>` — a stdio plugin.
    Plugin,
    /// `annotationFormat: <label>` — annotated source.
    Annotation,
    /// `sysmlSubmodel: true` — SysML v2/KerML files.
    SysmlSubmodel,
    /// A `type: FeatureModel` sheet with `featureTree:` — its exploded `FeatureDef` entries.
    FeatureTree,
}

/// The kind of anchor `e` is, if it is the package `_index.md` of a `foreignFormat:`,
/// `annotationFormat:` or `sysmlSubmodel: true` package, or a `FeatureModel` sheet with a
/// `featureTree:`.
pub fn anchor_kind(e: &RawElement) -> Option<AnchorKind> {
    let fm = &e.frontmatter;
    if fm.element_type == Some(crate::element::ElementType::FeatureModel) && fm.feature_tree.is_some() {
        return Some(AnchorKind::FeatureTree);
    }
    if Path::new(&e.file_path).file_name().is_none_or(|n| n != "_index.md") {
        return None;
    }
    if fm.foreign_format.is_some() {
        Some(AnchorKind::Plugin)
    } else if fm.annotation_format.is_some() {
        Some(AnchorKind::Annotation)
    } else if fm.sysml_submodel == Some(true) {
        Some(AnchorKind::SysmlSubmodel)
    } else {
        None
    }
}

/// Every element without a file of its own, by qualified name, mapped to the index of its
/// anchor in the `elements` slice [`anchors`] was built from.
#[derive(Debug, Default, Clone)]
pub struct Anchors {
    by_qname: HashMap<String, usize>,
}

/// True if `qname` lies strictly under the package `pkg`.
fn nested_under(qname: &str, pkg: &str) -> bool {
    qname.len() > pkg.len() && qname.starts_with(pkg) && qname[pkg.len()..].starts_with("::")
}

/// Build the anchor map of `elements` from the three provenance sets.
pub fn anchors(elements: &[RawElement]) -> Anchors {
    let anchor_list: Vec<(usize, AnchorKind)> =
        elements.iter().enumerate().filter_map(|(i, e)| anchor_kind(e).map(|k| (i, k))).collect();
    let mut by_qname = HashMap::new();
    if anchor_list.is_empty() {
        return Anchors { by_qname };
    }

    // Plugin and annotation elements: the innermost anchor of that kind whose qname encloses theirs
    // (the derivation their provenance sets use).
    for (kind, set) in [
        (AnchorKind::Plugin, crate::plugins::synthesized_qnames(elements)),
        (AnchorKind::Annotation, crate::annotations::synthesized_qnames(elements)),
    ] {
        for q in set {
            let owner = anchor_list
                .iter()
                .filter(|(i, k)| *k == kind && nested_under(&q, &elements[*i].qualified_name))
                .max_by_key(|(i, _)| elements[*i].qualified_name.len());
            if let Some((i, _)) = owner {
                by_qname.insert(q, *i);
            }
        }
    }

    // SysML v2 elements: the innermost `sysmlSubmodel: true` anchor whose directory holds the
    // `.sysml`/`.kerml` file the element was read from.
    let sysml = crate::sysmlv2::synthesized_qnames(elements);
    if !sysml.is_empty() {
        for e in elements.iter().filter(|e| sysml.contains(&e.qualified_name)) {
            let owner = anchor_list
                .iter()
                .filter(|(_, k)| *k == AnchorKind::SysmlSubmodel)
                .filter_map(|(i, _)| Path::new(&elements[*i].file_path).parent().map(|d| (*i, d)))
                .filter(|(_, dir)| !dir.as_os_str().is_empty() && Path::new(&e.file_path).starts_with(dir))
                .max_by_key(|(_, dir)| dir.components().count());
            if let Some((i, _)) = owner {
                by_qname.insert(e.qualified_name.clone(), i);
            }
        }
    }
    // `featureTree:` entries: the elements other than the sheet itself that carry the sheet's file.
    for (i, _) in anchor_list.iter().filter(|(_, k)| *k == AnchorKind::FeatureTree) {
        let sheet = &elements[*i];
        for e in elements.iter().filter(|e| {
            e.file_path == sheet.file_path
                && e.qualified_name != sheet.qualified_name
                && e.frontmatter.element_type == Some(crate::element::ElementType::FeatureDef)
        }) {
            by_qname.insert(e.qualified_name.clone(), *i);
        }
    }
    Anchors { by_qname }
}

impl Anchors {
    /// The anchor of the element `qname`, when it has no file of its own. `elements` must be the
    /// slice the map was built from.
    pub fn anchor_of<'a>(&self, elements: &'a [RawElement], qname: &str) -> Option<&'a RawElement> {
        self.by_qname.get(qname).and_then(|i| elements.get(*i))
    }

    /// True when no element of the model lacks a file of its own.
    pub fn is_empty(&self) -> bool {
        self.by_qname.is_empty()
    }

    /// The baselines stored for `src`, merged: for an element without a file of its own, its
    /// anchor's `elementBaselines:` entry, then (for a key the anchor has no entry for) the
    /// element's own `traceBaselines:`, if its source format carries one; for any other element,
    /// its own `traceBaselines:`.
    pub fn stored_baselines(&self, elements: &[RawElement], src: &RawElement) -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = src.frontmatter.trace_baselines.clone().unwrap_or_default();
        if let Some(entry) = self.anchor_of(elements, &src.qualified_name).and_then(|a| element_entry(a, &src.qualified_name)) {
            out.extend(entry.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        out
    }
}

/// The anchor file of `elem` when it has no file of its own — the one helper all three sources
/// go through (for one element; build [`anchors`] once to look up many).
pub fn anchor_of<'a>(elements: &'a [RawElement], elem: &RawElement) -> Option<&'a RawElement> {
    // Cheap exits: only a model with an anchor has such elements.
    if !elements.iter().any(|e| anchor_kind(e).is_some()) {
        return None;
    }
    anchors(elements).anchor_of(elements, &elem.qualified_name)
}

/// The `elementBaselines:` entry of `anchor` for the element `qname`.
pub fn element_entry<'a>(anchor: &'a RawElement, qname: &str) -> Option<&'a BTreeMap<String, String>> {
    anchor.frontmatter.element_baselines.as_ref().and_then(|m| m.get(qname))
}

/// `W097` (REQ-TRS-SUS-LINKS-009, GH #575): `(file, message)` for every `elementBaselines:` or
/// `elementLinkProvenance:` key of an anchor that is not the qualified name of an element without a
/// file of its own under that anchor — the element was renamed or removed, so the entry is never read.
pub fn stale_entries(elements: &[RawElement]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let holders: Vec<&RawElement> = elements
        .iter()
        .filter(|e| (e.frontmatter.element_baselines.is_some() || e.frontmatter.element_link_provenance.is_some()) && anchor_kind(e).is_some())
        .collect();
    if holders.is_empty() {
        return out;
    }
    let map = anchors(elements);
    for a in holders {
        let baselines = a.frontmatter.element_baselines.iter().flat_map(|m| m.keys().cloned()).map(|q| (FIELD, q, "baseline the element's links again with `suspect accept`"));
        let provenance = crate::link_provenance::parse_elements(&a.frontmatter)
            .0
            .into_iter()
            .map(|(q, _)| (crate::link_provenance::ELEMENT_FIELD, q, "record its links' provenance again with `link-review`"));
        for (field, qname, again) in baselines.chain(provenance) {
            let owned = map
                .anchor_of(elements, &qname)
                .is_some_and(|o| o.qualified_name == a.qualified_name && o.file_path == a.file_path);
            if !owned {
                out.push((
                    a.file_path.clone(),
                    format!(
                        "`{field}:` entry `{qname}` names no element without a file of its own under `{}` \
                         (renamed or removed?) — the entry is never read. Remove it, and {again} under the \
                         element's current name",
                        a.qualified_name
                    ),
                ));
            }
        }
    }
    out
}
