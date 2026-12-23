//! Parameter propagation edges (`ADR-SYS-HPLE-002` decisions 3 and 4, `REQ-TRS-HPLE-008`).
//!
//! A `FeatureDef` parameter entry may declare `drives: <ref> | [<ref>, …]`, each `<ref>` the dotted
//! parameter reference `<FeatureDef>.<param>` (the `FeatureDef` by qualified name or `FEAT-*` id).
//! The declaring parameter is the *driver*, each named parameter is *driven*: in a
//! `Configuration` the driven parameter takes the driver's value after its own binding and its
//! fixed `value:`, and before its `default:`. The deprecated `bindTo: <driver>` on the driven
//! parameter states the same edge from the other end and is still honoured (`W256`).
//!
//! [`DriveGraph`] is the one reading of both forms; every consumer that used to read `bindTo:`
//! (`feature_model`, `provenance`, `resolved_variability`, `residual`, `placeholders`, `knockout`)
//! reads the graph instead, so the two forms behave identically. [`findings`] are the `validate`
//! checks: `E256` (malformed or unresolved `drives:`), `E257` (two drivers, a fixed, derived or
//! self-driven parameter, a cycle) and `W256` (`bindTo:`). A `drives:` reference resolves within
//! its own model only; a lower tier's parameter is set with `parameterBindings:`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_yaml::Value;

use crate::element::{ElementType, RawElement};
use crate::validator::{Finding, Severity};

/// Which form states an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// `drives:` on the driver.
    Drives,
    /// The deprecated `bindTo:` on the driven parameter.
    BindTo,
}

/// One propagation edge between two parameters, keys `<FeatureDef qname>.<param>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub driver: String,
    pub driven: String,
    pub via: Via,
    /// For a `bindTo:` edge, the reference as written (provenance shows it unchanged); for a
    /// `drives:` edge, the driver's canonical key.
    pub from: String,
}

/// Every propagation edge of a model, by driven parameter.
#[derive(Debug, Clone, Default)]
pub struct DriveGraph {
    by_driven: BTreeMap<String, Vec<Edge>>,
}

/// A parameter entry of a `FeatureDef`: its key and its mapping.
struct Entry<'a> {
    feature: &'a RawElement,
    key: String,
    map: &'a serde_yaml::Mapping,
}

fn entries(elements: &[RawElement]) -> Vec<Entry<'_>> {
    let mut out = Vec::new();
    for fd in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)) {
        for p in fd.frontmatter.parameters.iter().flatten() {
            let Value::Mapping(map) = p else { continue };
            let Some(name) = map.get("name").and_then(Value::as_str) else { continue };
            out.push(Entry { feature: fd, key: format!("{}.{name}", fd.qualified_name), map });
        }
    }
    out
}

/// The `drives:` value of an entry as a list of strings; `Err` when it is neither a string nor a
/// list of strings.
fn drives_list(v: &Value) -> Result<Vec<String>, ()> {
    match v {
        Value::String(s) => Ok(vec![s.clone()]),
        Value::Sequence(items) => items.iter().map(|i| i.as_str().map(str::to_string).ok_or(())).collect(),
        _ => Err(()),
    }
}

/// The model's parameter index: canonical key → declared, and the `FEAT-*` id → qname alias.
struct Index {
    alias: HashMap<String, String>,
    features: HashMap<String, BTreeSet<String>>,
}

impl Index {
    fn new(elements: &[RawElement]) -> Self {
        let alias = crate::variability::feature_id_to_qname(elements);
        let mut features: HashMap<String, BTreeSet<String>> = HashMap::new();
        for fd in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)) {
            let names = fd
                .frontmatter
                .parameters
                .iter()
                .flatten()
                .filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string))
                .collect();
            features.insert(fd.qualified_name.clone(), names);
        }
        Index { alias, features }
    }

    /// A dotted reference with its `FeatureDef` part canonicalised (an id → its qname).
    fn canon(&self, r: &str) -> String {
        match r.trim().rsplit_once('.') {
            Some((f, p)) => format!("{}.{}", crate::variability::canon_feature_ref(f.trim(), &self.alias), p.trim()),
            None => r.trim().to_string(),
        }
    }

    /// Whether the canonical key names a declared parameter.
    fn declared(&self, key: &str) -> bool {
        key.rsplit_once('.').is_some_and(|(f, p)| self.features.get(f).is_some_and(|ps| ps.contains(p)))
    }
}

impl DriveGraph {
    /// Read every `drives:` and `bindTo:` of `elements`. An edge whose reference resolves to no
    /// declared parameter is kept for `bindTo:` (as before: it simply never finds a value) and
    /// dropped for `drives:` (`E256`). A `bindTo:` and a `drives:` stating the same edge are one
    /// edge, kept as `drives:`.
    pub fn new(elements: &[RawElement]) -> Self {
        let idx = Index::new(elements);
        let mut by_driven: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
        let mut add = |e: Edge| {
            let list = by_driven.entry(e.driven.clone()).or_default();
            match list.iter_mut().find(|x| x.driver == e.driver) {
                Some(x) if e.via == Via::Drives => *x = e,
                Some(_) => {}
                None => list.push(e),
            }
        };
        for en in entries(elements) {
            if let Some(v) = en.map.get("drives") {
                for r in drives_list(v).unwrap_or_default() {
                    let driven = idx.canon(&r);
                    if idx.declared(&driven) {
                        add(Edge { driver: en.key.clone(), driven, via: Via::Drives, from: en.key.clone() });
                    }
                }
            }
            if let Some(t) = en.map.get("bindTo").and_then(Value::as_str) {
                add(Edge { driver: idx.canon(t), driven: en.key.clone(), via: Via::BindTo, from: t.to_string() });
            }
        }
        for list in by_driven.values_mut() {
            list.sort_by(|a, b| a.driver.cmp(&b.driver));
        }
        DriveGraph { by_driven }
    }

    /// The edge that drives `key` (a canonical `<FeatureDef>.<param>`), if any. With two drivers
    /// (`E257`) the first by driver key, so the reading stays deterministic.
    pub fn driver_of(&self, key: &str) -> Option<&Edge> {
        self.by_driven.get(key).and_then(|l| l.first())
    }

    /// Whether some parameter drives `key`.
    pub fn is_driven(&self, key: &str) -> bool {
        self.by_driven.get(key).is_some_and(|l| !l.is_empty())
    }

    /// Every edge.
    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        self.by_driven.values().flatten()
    }
}

/// Whether the parameter `feature_qname.param`, declared by `entry`, takes its value from another
/// parameter: `derivedFrom:`, its own `bindTo:` or a `drives:` naming it.
pub fn takes_value_elsewhere(graph: &DriveGraph, feature_qname: &str, param: &str, entry: &serde_yaml::Mapping) -> bool {
    entry.contains_key("derivedFrom") || entry.contains_key("bindTo") || graph.is_driven(&format!("{feature_qname}.{param}"))
}

fn err(code: &'static str, file: &str, message: String) -> Finding {
    Finding { code, file: file.to_string(), message, severity: Severity::Error }
}

const SCOPE_HINT: &str = "a `drives:` reference resolves within its own model only; a parameter of a consolidated lower tier is set with `parameterBindings:` on the Configuration";

/// `E256`, `E257` and `W256` (`REQ-TRS-HPLE-008`), run by `validate`.
pub fn findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut f = Vec::new();
    let all = entries(elements);
    if all.is_empty() {
        return f;
    }
    let idx = Index::new(elements);
    let file_of: HashMap<String, &str> = all.iter().map(|e| (e.key.clone(), e.feature.file_path.as_str())).collect();
    let entry_of: HashMap<&str, &serde_yaml::Mapping> = all.iter().map(|e| (e.key.as_str(), e.map)).collect();

    // E256: the shape and resolution of every drives: entry.
    for en in &all {
        let Some(v) = en.map.get("drives") else { continue };
        let file = &en.feature.file_path;
        let Ok(list) = drives_list(v) else {
            f.push(err("E256", file, format!(
                "parameter '{}' has a `drives:` that is not a string or a list of strings — write `drives: [<FeatureDef>.<param>, …]`", en.key)));
            continue;
        };
        for r in list {
            let Some((feat, p)) = r.trim().rsplit_once('.').filter(|(a, b)| !a.trim().is_empty() && !b.trim().is_empty()) else {
                f.push(err("E256", file, format!(
                    "parameter '{}' has `drives:` entry '{r}', which is not a dotted parameter reference `<FeatureDef>.<param>` (the FeatureDef by qualified name or FEAT- id)", en.key)));
                continue;
            };
            let fq = crate::variability::canon_feature_ref(feat.trim(), &idx.alias);
            match idx.features.get(&fq) {
                None => f.push(err("E256", file, format!(
                    "parameter '{}' has `drives:` entry '{r}': '{}' is no FeatureDef of this model — {SCOPE_HINT}", en.key, feat.trim()))),
                Some(ps) if !ps.contains(p.trim()) => f.push(err("E256", file, format!(
                    "parameter '{}' has `drives:` entry '{r}': FeatureDef '{fq}' declares no parameter '{}' (it declares: {})",
                    en.key, p.trim(), if ps.is_empty() { "none".to_string() } else { ps.iter().cloned().collect::<Vec<_>>().join(", ") }))),
                Some(_) => {}
            }
        }
    }

    let graph = DriveGraph::new(elements);

    // W256: the deprecated bindTo:, with the drives: entry that replaces it.
    for en in &all {
        let Some(t) = en.map.get("bindTo").and_then(Value::as_str) else { continue };
        let driver = idx.canon(t);
        f.push(Finding {
            code: "W256",
            file: en.feature.file_path.clone(),
            message: format!(
                "parameter '{}' uses the deprecated `bindTo: {t}` — the driver names what it drives (ADR-SYS-HPLE-002): delete it and write `drives: [{}]` on parameter '{driver}'",
                en.key, en.key
            ),
            severity: Severity::Warning,
        });
    }

    // E257: more than one distinct driver.
    for (driven, list) in &graph.by_driven {
        if list.len() > 1 {
            let named: Vec<String> = list
                .iter()
                .map(|e| format!("{} ({})", e.driver, if e.via == Via::Drives { "drives:" } else { "bindTo:" }))
                .collect();
            let file = file_of.get(driven).copied().unwrap_or_default();
            f.push(err("E257", file, format!(
                "parameter '{driven}' has {} drivers: {} — a parameter takes its value from one driver", list.len(), named.join(", "))));
        }
    }
    // E257: a fixed, derived or self-driven parameter named by drives:.
    for e in graph.edges().filter(|e| e.via == Via::Drives) {
        let file = file_of.get(&e.driver).copied().unwrap_or_default();
        if e.driver == e.driven {
            f.push(err("E257", file, format!("parameter '{}' drives itself", e.driver)));
            continue;
        }
        let Some(m) = entry_of.get(e.driven.as_str()) else { continue };
        let fixed = m.get("isFixed").and_then(Value::as_bool).unwrap_or(false) || m.contains_key("value");
        if fixed {
            f.push(err("E257", file, format!(
                "parameter '{}' drives '{}', which is fixed (`isFixed: true` or `value:`) — a fixed parameter takes no value from a driver", e.driver, e.driven)));
        } else if m.contains_key("derivedFrom") {
            f.push(err("E257", file, format!(
                "parameter '{}' drives '{}', which is derived (`derivedFrom:`) — a derived parameter is computed, it takes no value from a driver", e.driver, e.driven)));
        }
    }
    // E257: a cycle of edges with at least one drives: (a pure bindTo: cycle keeps its old silence).
    for cycle in cycles(&graph) {
        let file = file_of.get(&cycle[0]).copied().unwrap_or_default();
        f.push(err("E257", file, format!("parameters drive each other in a cycle: {} → {}", cycle.join(" → "), cycle[0])));
    }
    f
}

/// The cycles (strongly connected components of two or more parameters) that contain a `drives:`
/// edge, each listed from its smallest key.
fn cycles(graph: &DriveGraph) -> Vec<Vec<String>> {
    let mut succ: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in graph.edges().filter(|e| e.driver != e.driven) {
        succ.entry(e.driver.as_str()).or_default().push(e.driven.as_str());
        succ.entry(e.driven.as_str()).or_default();
    }
    // Tarjan's algorithm, iterative over a small graph.
    struct T<'a> {
        succ: &'a BTreeMap<&'a str, Vec<&'a str>>,
        index: HashMap<&'a str, usize>,
        low: HashMap<&'a str, usize>,
        on: BTreeSet<&'a str>,
        stack: Vec<&'a str>,
        next: usize,
        out: Vec<Vec<&'a str>>,
    }
    fn visit<'a>(t: &mut T<'a>, v: &'a str) {
        t.index.insert(v, t.next);
        t.low.insert(v, t.next);
        t.next += 1;
        t.stack.push(v);
        t.on.insert(v);
        for &w in t.succ.get(v).map(|x| x.as_slice()).unwrap_or(&[]) {
            if !t.index.contains_key(w) {
                visit(t, w);
                let lw = t.low[w];
                let lv = t.low.get_mut(v).expect("visited");
                *lv = (*lv).min(lw);
            } else if t.on.contains(w) {
                let iw = t.index[w];
                let lv = t.low.get_mut(v).expect("visited");
                *lv = (*lv).min(iw);
            }
        }
        if t.low[v] == t.index[v] {
            let mut comp = Vec::new();
            while let Some(w) = t.stack.pop() {
                t.on.remove(w);
                comp.push(w);
                if w == v {
                    break;
                }
            }
            t.out.push(comp);
        }
    }
    let mut t = T { succ: &succ, index: HashMap::new(), low: HashMap::new(), on: BTreeSet::new(), stack: Vec::new(), next: 0, out: Vec::new() };
    let keys: Vec<&str> = succ.keys().copied().collect();
    for v in keys {
        if !t.index.contains_key(v) {
            visit(&mut t, v);
        }
    }
    let mut out = Vec::new();
    for comp in t.out.into_iter().filter(|c| c.len() > 1) {
        let members: BTreeSet<&str> = comp.iter().copied().collect();
        let has_drives = graph.edges().any(|e| e.via == Via::Drives && members.contains(e.driver.as_str()) && members.contains(e.driven.as_str()));
        if !has_drives {
            continue;
        }
        // Walk the cycle from its smallest member along edges inside the component.
        let start = *members.iter().next().expect("non-empty");
        let mut order = vec![start.to_string()];
        let mut cur = start;
        loop {
            let Some(&n) = succ.get(cur).and_then(|s| s.iter().find(|n| members.contains(**n) && !order.iter().any(|o| o == **n))) else { break };
            order.push(n.to_string());
            cur = n;
        }
        for m in &members {
            if !order.iter().any(|o| o == m) {
                order.push(m.to_string());
            }
        }
        out.push(order);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fd(qname: &str, id: &str, params: &str) -> RawElement {
        let yaml = format!("type: FeatureDef\nid: {id}\nname: {}\nparameters:\n{params}", qname.rsplit("::").next().unwrap());
        RawElement {
            frontmatter: serde_yaml::from_str(&yaml).expect("yaml"),
            qualified_name: qname.to_string(),
            file_path: format!("{}.md", qname.replace("::", "/")),
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: Vec::new(),
            locale_docs: Default::default(),
            about_notes: Vec::new(),
            imported: None,
        }
    }

    #[test]
    fn bind_to_and_drives_read_as_one_edge() {
        let els = vec![
            fd("F::S", "FEAT-SRC", "  - name: p\n    drives: [F::T.q]\n"),
            fd("F::T", "FEAT-TGT", "  - name: q\n    bindTo: FEAT-SRC.p\n"),
        ];
        let g = DriveGraph::new(&els);
        let e = g.driver_of("F::T.q").expect("driven");
        assert_eq!((e.driver.as_str(), e.via), ("F::S.p", Via::Drives));
        assert_eq!(g.edges().count(), 1);
        let f = findings(&els);
        assert_eq!(f.iter().map(|x| x.code).collect::<Vec<_>>(), vec!["W256"]);
    }

    #[test]
    fn cycle_is_reported_once_naming_every_member() {
        let els = vec![
            fd("F::A", "FEAT-A", "  - name: x\n    drives: F::B.y\n"),
            fd("F::B", "FEAT-B", "  - name: y\n    drives: F::C.z\n"),
            fd("F::C", "FEAT-C", "  - name: z\n    drives: F::A.x\n"),
        ];
        let f: Vec<_> = findings(&els).into_iter().filter(|x| x.code == "E257").collect();
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].message.contains("F::A.x → F::B.y → F::C.z → F::A.x"), "{}", f[0].message);
    }
}
