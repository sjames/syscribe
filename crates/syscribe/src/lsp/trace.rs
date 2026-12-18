//! Trace navigation through the standard hierarchy requests (GH #385): the type hierarchy walks
//! `derivedFrom:` (supertypes are the parents, subtypes the derived children) and `supertype:` between
//! definitions (supertypes are its `supertype:` targets, subtypes the elements whose `supertype:` names
//! it; GH #385 owner decision), and the call hierarchy
//! walks `satisfies:`/`verifies:` (incoming: satisfiers and verifiers; outgoing: what an element
//! satisfies or verifies). User-defined link types that `extends` one of these bases with `coverage`
//! on count as the base, exactly as in the `derivedChildren`/`satisfiedBy`/`verifiedBy` reverse
//! indices (`link_types::coverage_view`). Computed over the saved model; nothing is written.

use std::path::Path;

use serde_json::json;
use tower_lsp::lsp_types::*;

use syscribe_model::element::RawElement;
use syscribe_model::link_types::{coverage_view_with_provenance, BaseLink};

use super::outline::{frontmatter_end, kind_for, label, utf16_col, utf16_len, ytree};
use super::store::LspStore;
use super::variant::{State, View};

/// The relation behind an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rel {
    DerivedFrom,
    /// `supertype:` (specialization, SysML `:>`), resolved as the validator resolves it.
    Supertype,
    Satisfies,
    Verifies,
}

impl Rel {
    fn word(self) -> &'static str {
        match self {
            Rel::DerivedFrom => "derivedFrom",
            Rel::Supertype => "supertype",
            Rel::Satisfies => "satisfies",
            Rel::Verifies => "verifies",
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Edge {
    /// The element at the other end (an index into `LspStore::elements`).
    pub other: usize,
    pub rel: Rel,
    /// The user-defined link type the edge comes from, when it is not the built-in field.
    pub via: Option<String>,
}

/// The trace edges of the saved model, by element index. Built once per store (reload).
#[derive(Debug, Default)]
pub(super) struct TraceIndex {
    parents: Vec<Vec<Edge>>,
    children: Vec<Vec<Edge>>,
    outgoing: Vec<Vec<Edge>>,
    incoming: Vec<Vec<Edge>>,
}

impl TraceIndex {
    pub(super) fn build(store: &LspStore) -> TraceIndex {
        let elements = &store.elements;
        let n = elements.len();
        let mut ix = TraceIndex { parents: vec![Vec::new(); n], children: vec![Vec::new(); n], outgoing: vec![Vec::new(); n], incoming: vec![Vec::new(); n] };
        let (cov, prov) = coverage_view_with_provenance(elements, &store.config.link_types);
        // The coverage view keeps the element order; anything else would be a bug upstream.
        let cov: &[RawElement] = if cov.len() == n { &cov } else { elements };
        let resolve = |r: &str| store.resolver.resolve_ref(elements, r).and_then(|t| store.resolver.by_qname.get(&t.qualified_name).copied());
        for (i, e) in cov.iter().enumerate() {
            let fm = &e.frontmatter;
            for (base, rel, field) in [
                (BaseLink::DerivedFrom, Rel::DerivedFrom, fm.derived_from.as_ref()),
                (BaseLink::Satisfies, Rel::Satisfies, fm.satisfies.as_ref()),
                (BaseLink::Verifies, Rel::Verifies, fm.verifies.as_ref()),
            ] {
                for (k, r) in field.into_iter().flatten().enumerate() {
                    let Some(t) = resolve(r) else { continue };
                    if t == i {
                        continue;
                    }
                    let via = prov.via(&e.qualified_name, base, k).map(str::to_string);
                    let (fwd, back) = match rel {
                        Rel::DerivedFrom => (&mut ix.parents, &mut ix.children),
                        _ => (&mut ix.outgoing, &mut ix.incoming),
                    };
                    if !fwd[i].iter().any(|x: &Edge| x.other == t && x.rel == rel) {
                        fwd[i].push(Edge { other: t, rel, via: via.clone() });
                        back[t].push(Edge { other: i, rel, via });
                    }
                }
            }
            // `supertype:` on any element (the resolver does not gate it by type): a string or a
            // list, each entry resolved outward from the element's own namespace as `E110` resolves
            // it. A library type or a `[repos]` peer resolves to no local element and is not listed.
            for r in fm.supertype.iter().flat_map(yaml_strings) {
                let Some(t) = store.resolver.resolve_scoped_ref(elements, &e.qualified_name, r).and_then(|t| store.resolver.by_qname.get(&t.qualified_name).copied()) else { continue };
                if t == i || ix.parents[i].iter().any(|x| x.other == t && x.rel == Rel::Supertype) {
                    continue;
                }
                ix.parents[i].push(Edge { other: t, rel: Rel::Supertype, via: None });
                ix.children[t].push(Edge { other: i, rel: Rel::Supertype, via: None });
            }
        }
        let key = |i: usize| elements[i].frontmatter.id.clone().unwrap_or_else(|| elements[i].qualified_name.clone());
        for c in ix.children.iter_mut() {
            c.sort_by_key(|x| key(x.other));
        }
        for c in ix.incoming.iter_mut() {
            // Satisfiers first, then verifiers; each group by id, else qualified name.
            c.sort_by_key(|x| (x.rel != Rel::Satisfies, key(x.other)));
        }
        // Outgoing: as written, satisfies before verifies (the order the fields were read in).
        ix
    }

    /// The parents of element `i` (its `derivedFrom:`, then its `supertype:`), in the order written.
    pub(super) fn parents_of(&self, i: usize) -> &[Edge] {
        self.parents.get(i).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The derived children and the subtypes of element `i`.
    pub(super) fn children_of(&self, i: usize) -> &[Edge] {
        self.children.get(i).map(Vec::as_slice).unwrap_or(&[])
    }

    /// What satisfies and verifies element `i`: satisfiers first, then verifiers.
    pub(super) fn incoming_of(&self, i: usize) -> &[Edge] {
        self.incoming.get(i).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// The strings of a `supertype:` value: a string or a list of strings.
fn yaml_strings(v: &serde_yaml::Value) -> Vec<&str> {
    match v {
        serde_yaml::Value::String(s) => vec![s.as_str()],
        serde_yaml::Value::Sequence(q) => q.iter().filter_map(serde_yaml::Value::as_str).collect(),
        _ => Vec::new(),
    }
}

// ── items ─────────────────────────────────────────────────────────────────────

/// The value of an element's identity line in `text`: its `id:` value, else its `name:` value (a
/// name-identified element), on the top level of the frontmatter.
fn identity_value(lines: &[&str], end: usize) -> Option<Range> {
    let t = ytree(lines, end);
    ["id", "name"].iter().find_map(|k| t.top(k)).and_then(|n| {
        let line = lines[n.line];
        let b = line.find(&n.value).filter(|_| !n.value.is_empty())?;
        Some(Range::new(Position::new(n.line as u32, utf16_col(line, b)), Position::new(n.line as u32, utf16_col(line, b + n.value.len()))))
    })
}

/// Where another element is pointed at from a diagnostic's `relatedInformation` (GH #386): its `id:`
/// line, else its `name:` line (the value), else the top of its file; a feature of a `featureTree:`
/// sheet: its entry's line. `text` is the file's unsaved text when it has one, else it is read.
pub(super) fn identity_range(store: &LspStore, e: &RawElement, text: Option<&str>) -> Range {
    let def = super::definition_range(store, e);
    if def.start.line > 0 {
        return def;
    }
    let disk;
    let text = match text {
        Some(t) => t,
        None => {
            disk = std::fs::read_to_string(&e.file_path).unwrap_or_default();
            disk.as_str()
        }
    };
    let lines: Vec<&str> = text.lines().collect();
    frontmatter_end(&lines).and_then(|end| identity_value(&lines, end)).unwrap_or(def)
}

/// Where an element's item points: its file, the frontmatter as the range and the id/name value as
/// the selection (a feature of a `featureTree:` sheet: its entry's line).
fn location(store: &LspStore, e: &RawElement) -> Option<(Url, Range, Range)> {
    let uri = super::path_to_uri(&e.file_path)?;
    let def = super::definition_range(store, e);
    if def.start.line > 0 {
        return Some((uri, def, def));
    }
    let text = std::fs::read_to_string(&e.file_path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let Some(end) = frontmatter_end(&lines) else {
        let r = Range::new(Position::new(0, 0), Position::new(0, lines.first().map(|l| utf16_len(l)).unwrap_or(0)));
        return Some((uri, r, r));
    };
    let range = Range::new(Position::new(0, 0), Position::new(end as u32, 3));
    let sel = identity_value(&lines, end).unwrap_or_else(|| Range::new(Position::new(0, 0), Position::new(0, 3)));
    Some((uri, range, sel))
}

fn item_label(e: &RawElement) -> String {
    let fm = &e.frontmatter;
    label(fm.element_type.as_ref(), fm.id.as_deref(), fm.name.as_deref(), &e.qualified_name)
}

/// `Type · status · label` (the label when the item's name is not already it).
fn summary(e: &RawElement) -> String {
    let fm = &e.frontmatter;
    let mut parts = vec![fm.element_type.as_ref().map(crate::query::type_label).unwrap_or("?").to_string()];
    if let Some(s) = &fm.status {
        parts.push(s.clone());
    }
    if let Some(n) = fm.name.as_deref().filter(|n| *n != item_label(e)) {
        parts.push(n.to_string());
    }
    parts.join(" · ")
}

/// The relation words of a set of edges to one element: `satisfies (via partSat)`, `verifies`.
fn relation(edges: &[&Edge]) -> String {
    let mut words: Vec<String> = Vec::new();
    for e in edges {
        let w = match &e.via {
            Some(v) => format!("{} (via {v})", e.rel.word()),
            None => e.rel.word().to_string(),
        };
        if !words.contains(&w) {
            words.push(w);
        }
    }
    words.join(", ")
}

fn data(e: &RawElement) -> serde_json::Value {
    json!({ "qname": e.qualified_name })
}

pub(super) fn type_item(store: &LspStore, e: &RawElement, prefix: Option<String>) -> Option<TypeHierarchyItem> {
    let (uri, range, selection_range) = location(store, e)?;
    let detail = match prefix {
        Some(p) => format!("{p} · {}", summary(e)),
        None => summary(e),
    };
    Some(TypeHierarchyItem {
        name: item_label(e),
        kind: kind_for(e.frontmatter.element_type.as_ref()),
        tags: None,
        detail: Some(detail),
        uri,
        range,
        selection_range,
        data: Some(data(e)),
    })
}

pub(super) fn call_item(store: &LspStore, e: &RawElement, prefix: Option<String>) -> Option<CallHierarchyItem> {
    let t = type_item(store, e, prefix)?;
    Some(CallHierarchyItem { name: t.name, kind: t.kind, tags: None, detail: t.detail, uri: t.uri, range: t.range, selection_range: t.selection_range, data: t.data })
}

/// The element an item names (its `data.qname`), in the current store.
pub(super) fn item_element(store: &LspStore, data: Option<&serde_json::Value>) -> Option<usize> {
    let q = data?.get("qname")?.as_str()?;
    store.resolver.by_qname.get(q).copied()
}

/// The element a hierarchy is prepared on: the id or qualified name under the cursor in `text`, else
/// the element the document defines. In the frontmatter the token resolves as go-to-definition
/// resolves it; in the body only an exact stable id or qualified name counts (as a document link), so a
/// prose word that happens to be some element's name does not replace the document's element.
pub(super) fn prepare<'a>(store: &'a LspStore, path: &Path, text: Option<&str>, position: Position) -> Option<&'a RawElement> {
    if let Some(text) = text {
        let lines: Vec<&str> = text.lines().collect();
        let in_frontmatter = frontmatter_end(&lines).is_some_and(|e| (position.line as usize) < e);
        if let Some(tok) = lines.get(position.line as usize).and_then(|l| super::token_at(l, position.character as usize)) {
            let hit = if in_frontmatter {
                store.resolver.resolve_ref(&store.elements, &tok)
            } else {
                syscribe_model::req_items::resolve_elem(&store.elements, &store.resolver, &tok)
            };
            if let Some(e) = hit {
                return Some(e);
            }
        }
    }
    let p = path.to_string_lossy();
    store.elements.iter().find(|e| e.file_path == p)
}

pub(super) fn visible(store: &LspStore, view: Option<&View>, i: usize) -> bool {
    view.is_none_or(|v| !matches!(v.state(&store.elements, &store.elements[i]), State::Inactive(_)))
}

/// Group edges by the element at the other end, keeping the first occurrence's order.
fn grouped(edges: &[Edge]) -> Vec<(usize, Vec<&Edge>)> {
    let mut out: Vec<(usize, Vec<&Edge>)> = Vec::new();
    for e in edges {
        match out.iter_mut().find(|(o, _)| *o == e.other) {
            Some((_, v)) => v.push(e),
            None => out.push((e.other, vec![e])),
        }
    }
    out
}

/// `typeHierarchy/supertypes` (`up`) or `typeHierarchy/subtypes`.
pub(super) fn type_neighbours(store: &LspStore, ix: &TraceIndex, view: Option<&View>, of: usize, up: bool) -> Vec<TypeHierarchyItem> {
    let edges = if up { &ix.parents[of] } else { &ix.children[of] };
    grouped(edges)
        .into_iter()
        .filter(|(o, _)| visible(store, view, *o))
        .filter_map(|(o, es)| {
            let via: Vec<&str> = es.iter().filter_map(|e| e.via.as_deref()).collect();
            let prefix = (!via.is_empty() && es.iter().all(|e| e.via.is_some())).then(|| format!("via {}", via.join(", ")));
            type_item(store, &store.elements[o], prefix)
        })
        .collect()
}

/// The lines of `file`'s frontmatter, within its trace fields (`satisfies`, `verifies`,
/// `derivedFrom`, `links`), that name the element `target`.
fn naming_ranges(store: &LspStore, file: &str, target: &RawElement) -> Vec<Range> {
    let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
    let lines: Vec<&str> = text.lines().collect();
    let Some(end) = frontmatter_end(&lines) else { return Vec::new() };
    let t = ytree(&lines, end);
    let mut out = Vec::new();
    for key in ["satisfies", "verifies", "derivedFrom", "links"] {
        let Some(n) = t.top(key) else { continue };
        for i in n.line..=n.end {
            let line = lines[i];
            let body = if i == n.line { line.find(':').map(|c| c + 1).unwrap_or(0) } else { 0 };
            for (s, e) in super::links::token_spans(line, body) {
                let tok = &line[s..e];
                if store.resolver.resolve_ref(&store.elements, tok).is_some_and(|x| x.qualified_name == target.qualified_name) {
                    out.push(Range::new(Position::new(i as u32, utf16_col(line, s)), Position::new(i as u32, utf16_col(line, e))));
                }
            }
        }
    }
    if out.is_empty() {
        out.push(Range::new(Position::new(0, 0), Position::new(0, 0)));
    }
    out
}

pub(super) fn incoming_calls(store: &LspStore, ix: &TraceIndex, view: Option<&View>, of: usize) -> Vec<CallHierarchyIncomingCall> {
    let target = &store.elements[of];
    grouped(&ix.incoming[of])
        .into_iter()
        .filter(|(o, _)| visible(store, view, *o))
        .filter_map(|(o, es)| {
            let from = &store.elements[o];
            Some(CallHierarchyIncomingCall { from: call_item(store, from, Some(relation(&es)))?, from_ranges: naming_ranges(store, &from.file_path, target) })
        })
        .collect()
}

pub(super) fn outgoing_calls(store: &LspStore, ix: &TraceIndex, view: Option<&View>, of: usize) -> Vec<CallHierarchyOutgoingCall> {
    let source = &store.elements[of];
    grouped(&ix.outgoing[of])
        .into_iter()
        .filter(|(o, _)| visible(store, view, *o))
        .filter_map(|(o, es)| {
            let to = &store.elements[o];
            Some(CallHierarchyOutgoingCall { to: call_item(store, to, Some(relation(&es)))?, from_ranges: naming_ranges(store, &source.file_path, to) })
        })
        .collect()
}
