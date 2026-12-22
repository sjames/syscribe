//! The binding a `features:` entry derives (GH #612, `ADR-SYS-BT-002`, `REQ-TRS-BT-042`/`-044`).
//!
//! An entry (a `features:` entry, nested ones included, an inline connection entry, or the own `value:`/`default:` of
//! an `Attribute`/`AttributeDef`) has no binding time of its own. Its **value** is decided by the parameter it is
//! bound to (`value: "{{Features::F.p}}"`), its **presence** by the features its effective gate names (its own
//! `appliesWhen:`, every enclosing entry's, and the owning element's effective condition). For one Configuration at
//! its stage, [`derive`] reads the resolved contract ([`crate::resolved_variability::resolve`]) and gives every
//! *variant-dependent* entry (gated or bound):
//!
//! - **presence** — `present`, `absent` or `undecided`: the gate evaluated three-valued with the Configuration's
//!   undecided features unknown, as `variant_values::clash_findings` does;
//! - **value** — the parameter, and the source, stage and Configuration the contract records for it;
//! - **open** — the presence is undecided, or an open gate feature can still change it (the gate evaluated with
//!   every open feature unknown is unknown), or the entry is not absent and its parameter is open;
//! - **dependsOn** — the parameter and each gate feature, with its declared window, state and openness.
//!
//! No window is computed for the entry: the window of `A or B` depends on which one a product selects. Readers
//! without a Configuration print each dependency's declared window instead ([`window_suffix`],
//! [`annotate_condition`]).

use std::collections::HashMap;

use serde_json::{json, Value as J};
use serde_yaml::Value as Y;

use crate::binding_time::{BindingTime, BindingWindow};
use crate::element::{ElementType, RawElement};
use crate::resolved_variability::{FeatureState, Resolved, ResolvedParam};
use crate::resolver::Resolver;
use crate::variability::{self, FeatureExpr};

/// Whether an entry is part of the product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Present,
    Absent,
    /// A gate feature is still undecided at the Configuration's stage.
    Undecided,
}

impl Presence {
    pub fn name(self) -> &'static str {
        match self {
            Presence::Present => "present",
            Presence::Absent => "absent",
            Presence::Undecided => "undecided",
        }
    }
}

/// One item an entry depends on.
#[derive(Debug, Clone, PartialEq)]
pub struct Dependency {
    /// `Features::P.maxCurrentA` for a parameter, `Features::Telemetry` for a feature.
    pub item: String,
    /// `parameter` or `feature`.
    pub kind: &'static str,
    pub window: Option<BindingWindow>,
    /// A feature's `selected`/`deselected`/`undecided`; a parameter's `bound` (a Configuration, fixed, derived or
    /// `bindTo:` value), `default` (a default or fallback stands in) or `unbound`.
    pub state: String,
    pub open: bool,
}

/// The value side of a bound entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueBinding {
    /// `Features::P.maxCurrentA`.
    pub parameter: String,
    /// The contract's source (`own`, `inherited`, `default`, …); `None` when nothing supplies a value.
    pub source: Option<String>,
    /// The `bindingStage:` of the Configuration that decided it.
    pub stage: Option<String>,
    /// The Configuration that decided it.
    pub by: Option<String>,
    pub open: bool,
    /// The part of the parameter's window still open after the Configuration's stage.
    pub left: Option<BindingWindow>,
}

/// The binding one variant-dependent entry derives in one Configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryBinding {
    /// The entry's path (`currentLimit`, `outer.inner`, `connections[1]`); `""` for an element's own value.
    pub path: String,
    /// The list it is in (`features`, `connections`, …); `""` for an element's own value.
    pub list: &'static str,
    /// Its own and enclosing conditions as written (not the owner's), joined with `and`.
    pub when: Option<String>,
    pub presence: Presence,
    pub open: bool,
    /// A decided presence that an open gate feature can still change.
    pub gate_open: bool,
    pub value: Option<ValueBinding>,
    pub depends_on: Vec<Dependency>,
}

impl EntryBinding {
    /// The JSON `binding` object (`REQ-TRS-BT-044` #json).
    pub fn binding_json(&self) -> J {
        let mut b = json!({
            "open": self.open,
            "presence": self.presence.name(),
            "dependsOn": self.depends_on.iter().map(|d| json!({
                "item": d.item,
                "kind": d.kind,
                "window": d.window.map(|w| w.describe()),
                "state": d.state,
                "open": d.open,
            })).collect::<Vec<_>>(),
        });
        if let Some(v) = &self.value {
            b["value"] = json!({"parameter": v.parameter, "source": v.source, "stage": v.stage, "decidedBy": v.by});
        }
        b
    }

    /// `{path, binding}`, as `show --json` and MCP `get_element` list it.
    pub fn to_json(&self) -> J {
        json!({"path": self.path, "binding": self.binding_json()})
    }

    /// The mark after an open value (`(default; open, load..runtime)`, `(initial; open at runtime)`); `None` when the
    /// value is closed (owner decision 1: only what is open is marked).
    pub fn value_mark(&self) -> Option<String> {
        let v = self.value.as_ref().filter(|v| v.open && self.presence != Presence::Absent)?;
        let runtime_stage = v.stage.as_deref().and_then(BindingTime::parse).is_some_and(BindingTime::is_runtime);
        let source = match v.source.as_deref() {
            _ if runtime_stage => "initial",
            Some(s) => s,
            None => "unbound",
        };
        Some(match v.left {
            Some(l) if l.earliest.is_runtime() => format!("({source}; open at runtime)"),
            Some(l) => format!("({source}; open, {})", l.describe()),
            None => format!("({source}; open)"),
        })
    }

    /// The mark after the gate: `(undecided)`, or `(open)` for a decided presence an open feature can still change.
    pub fn when_mark(&self) -> Option<&'static str> {
        match self.presence {
            Presence::Undecided => Some("(undecided)"),
            _ if self.gate_open => Some("(open)"),
            _ => None,
        }
    }
}

/// The index of the stored Configuration `arg` names (id or qualified name), if any.
pub fn config_index(elements: &[RawElement], arg: &str) -> Option<usize> {
    elements.iter().position(|e| {
        e.frontmatter.element_type == Some(ElementType::Configuration) && (e.frontmatter.id.as_deref() == Some(arg) || e.qualified_name == arg)
    })
}

/// The bindings of `e`'s variant-dependent entries in Configuration `elements[cfg_idx]` at its own stage.
pub fn derive(elements: &[RawElement], resolver: &Resolver, e: &RawElement, cfg_idx: usize) -> Vec<EntryBinding> {
    if !is_variant_dependent(e) {
        return Vec::new();
    }
    let stage = crate::staging::stage_of(&elements[cfg_idx]).ok().flatten();
    let r = crate::resolved_variability::resolve(elements, cfg_idx, stage);
    derive_with(elements, resolver, &r, e)
}

/// Whether `e` has an entry that is gated or bound (cheap pre-check).
pub fn is_variant_dependent(e: &RawElement) -> bool {
    crate::variant_values::any_gated(&e.frontmatter) || !crate::placeholders::value_uses(e).is_empty()
}

/// A bound value: the whole `value:` (else `default:`) is one placeholder.
fn bound(m: &serde_yaml::Mapping) -> Option<crate::placeholders::Placeholder> {
    ["value", "default"]
        .iter()
        .find_map(|k| m.get(*k).and_then(Y::as_str).filter(|s| s.contains("{{")).and_then(crate::placeholders::parse_whole))
}

/// As [`derive`], with the contract already resolved.
pub fn derive_with(elements: &[RawElement], resolver: &Resolver, r: &Resolved, e: &RawElement) -> Vec<EntryBinding> {
    let alias = variability::feature_id_to_qname(elements);
    let pkg = variability::package_conditions(elements);
    let owner = variability::effective_expr_canon(e, &pkg, &alias);
    let canon_param = |ph: &crate::placeholders::Placeholder| -> String {
        let q = resolver.resolve_ref(elements, &ph.feature).map(|f| f.qualified_name.clone()).unwrap_or_else(|| ph.feature.clone());
        format!("{q}.{}", ph.param)
    };
    // (path, list, when, gate expressions written on entries, bound placeholder)
    let mut items: Vec<(String, &'static str, Option<String>, Option<FeatureExpr>, Option<crate::placeholders::Placeholder>)> = Vec::new();
    for en in crate::variant_values::entries(&e.frontmatter) {
        let ph = if en.list == "features" { bound(en.map) } else { None };
        if en.gates.is_empty() && ph.is_none() {
            continue;
        }
        // A malformed gate is `E209`'s; read it as no gate.
        let g = crate::variant_values::gates_expr(&en.gates, &alias).ok().flatten();
        items.push((en.path.clone(), en.list, en.when(), g, ph));
    }
    let own = match e.frontmatter.element_type {
        Some(ElementType::Attribute) => e.frontmatter.value.as_ref(),
        Some(ElementType::AttributeDef) => e.frontmatter.default.as_ref(),
        _ => None,
    };
    if let Some(ph) = own.and_then(Y::as_str).filter(|s| s.contains("{{")).and_then(crate::placeholders::parse_whole) {
        items.push((String::new(), "", None, None, Some(ph)));
    }
    let stage = r.stage;
    items
        .into_iter()
        .map(|(path, list, when, gate, ph)| {
            let full = match (&owner, gate) {
                (Some(o), Some(g)) => Some(FeatureExpr::And(Box::new(o.clone()), Box::new(g))),
                (Some(o), None) => Some(o.clone()),
                (None, g) => g,
            };
            let known = |q: &str| match r.feature(q).map(|f| f.state) {
                Some(FeatureState::Undecided) => None,
                Some(s) => Some(s == FeatureState::Selected),
                None => Some(false),
            };
            let open_known = |q: &str| match r.feature(q) {
                Some(f) if f.open || f.state == FeatureState::Undecided => None,
                Some(f) => Some(f.state == FeatureState::Selected),
                None => Some(false),
            };
            let presence = match full.as_ref().map_or(Some(true), |x| x.eval_tri(&known)) {
                Some(true) => Presence::Present,
                Some(false) => Presence::Absent,
                None => Presence::Undecided,
            };
            let gate_open = presence != Presence::Undecided && full.as_ref().is_some_and(|x| x.eval_tri(&open_known).is_none());
            let mut depends_on: Vec<Dependency> = Vec::new();
            let mut value = None;
            if let Some(ph) = &ph {
                let key = canon_param(ph);
                let p: Option<&ResolvedParam> = r.params.iter().find(|p| format!("{}.{}", p.feature_qname, p.name) == key);
                let window = p.and_then(|p| p.window).or_else(|| crate::placeholders::param_window(elements, resolver, &ph.feature, &ph.param));
                let decision = p.and_then(|p| p.decision.as_ref());
                let open = p.is_some_and(|p| p.open);
                let state = match decision.map(|d| d.source.as_str()) {
                    None => "unbound",
                    Some("default" | "fallback") => "default",
                    Some(_) => "bound",
                };
                depends_on.push(Dependency { item: key.clone(), kind: "parameter", window, state: state.into(), open });
                value = Some(ValueBinding {
                    parameter: key,
                    source: decision.map(|d| d.source.clone()),
                    stage: decision.and_then(|d| d.stage.clone()),
                    by: decision.and_then(|d| d.by.clone()),
                    open,
                    left: match (window, stage) {
                        (Some(w), Some(st)) => w.after(st),
                        (w, None) => w,
                        _ => None,
                    },
                });
            }
            let mut seen: Vec<String> = Vec::new();
            for q in full.iter().flat_map(|x| x.operands()) {
                if seen.contains(&q) {
                    continue;
                }
                seen.push(q.clone());
                let f = r.feature(&q);
                depends_on.push(Dependency {
                    item: q,
                    kind: "feature",
                    window: f.and_then(|f| f.window),
                    state: f.map_or("deselected", |f| f.state.name()).into(),
                    open: f.is_some_and(|f| f.open || f.state == FeatureState::Undecided),
                });
            }
            let value_open = presence != Presence::Absent && value.as_ref().is_some_and(|v| v.open);
            EntryBinding { path, list, when, presence, open: presence == Presence::Undecided || gate_open || value_open, gate_open, value, depends_on }
        })
        .collect()
}

/// ` [load..runtime]` after a value bound to a parameter that declares a window (`show` without `--config`); empty
/// otherwise.
pub fn window_suffix(elements: &[RawElement], resolver: &Resolver, value: &Y) -> String {
    value
        .as_str()
        .and_then(crate::placeholders::parse_whole)
        .and_then(|ph| crate::placeholders::param_window(elements, resolver, &ph.feature, &ph.param))
        .map(|w| format!(" [{}]", w.describe()))
        .unwrap_or_default()
}

/// The windows of the features that declare one, keyed by qualified name and by `FEAT-*` id.
pub fn feature_windows(elements: &[RawElement]) -> HashMap<String, BindingWindow> {
    let mut out = crate::staging::feature_windows(elements);
    for (id, q) in variability::feature_id_to_qname(elements) {
        if let Some(w) = out.get(&q).copied() {
            out.insert(id, w);
        }
    }
    out
}

/// A condition as written with each feature that declares a window followed by it
/// (`not Features::Telemetry [load..runtime]`). Unchanged when no operand declares one.
pub fn annotate_condition(text: &str, windows: &HashMap<String, BindingWindow>) -> String {
    if windows.is_empty() {
        return text.to_string();
    }
    let is_ref = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-');
    let mut out = String::new();
    let mut tok = String::new();
    let flush = |tok: &mut String, out: &mut String| {
        out.push_str(tok);
        if let Some(w) = windows.get(tok.as_str()) {
            out.push_str(&format!(" [{}]", w.describe()));
        }
        tok.clear();
    };
    for c in text.chars() {
        if is_ref(c) {
            tok.push(c);
        } else {
            flush(&mut tok, &mut out);
            out.push(c);
        }
    }
    flush(&mut tok, &mut out);
    out
}

/// The entries of `e` whose effective entry gate names `feature_qname` itself (not a feature beneath it), as
/// `Elem.path`, in written order with repeats (two alternatives of one name are two entries). For the generator
/// request's `features[].gates` (owner decision 3).
pub fn gated_by(e: &RawElement, feature_qname: &str, alias: &HashMap<String, String>) -> Vec<String> {
    if !crate::variant_values::any_gated(&e.frontmatter) {
        return Vec::new();
    }
    crate::variant_values::entries(&e.frontmatter)
        .into_iter()
        .filter(|en| {
            en.gates.iter().any(|g| {
                variability::applies_when_expr(g)
                    .ok()
                    .flatten()
                    .is_some_and(|x| x.operands().iter().any(|o| variability::canon_feature_ref(o, alias) == feature_qname))
            })
        })
        .map(|en| format!("{}.{}", e.qualified_name, en.path))
        .collect()
}

/// The entries bound to parameter `param` of `feature_qname`: `Elem.path` for a features entry, the qualified name
/// for an `Attribute`/`AttributeDef` bound by its own value; written order, deduplicated (owner decision 2).
pub fn consuming_entries(elements: &[RawElement], resolver: &Resolver, feature_qname: &str, param: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in elements {
        for u in crate::placeholders::value_uses(e) {
            let q = resolver.resolve_ref(elements, &u.ph.feature).map(|f| f.qualified_name.as_str()).unwrap_or(&u.ph.feature);
            if q == feature_qname && u.ph.param == param {
                let k = if u.path.is_empty() { e.qualified_name.clone() } else { format!("{}.{}", e.qualified_name, u.path) };
                if !out.contains(&k) {
                    out.push(k);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_condition_names_each_windowed_feature_with_its_window() {
        let w = BindingWindow::read(Some("load"), Some("runtime")).0.unwrap();
        let m: HashMap<String, BindingWindow> = [("Features::Telemetry".to_string(), w), ("FEAT-T".to_string(), w)].into();
        assert_eq!(annotate_condition("not Features::Telemetry", &m), "not Features::Telemetry [load..runtime]");
        assert_eq!(annotate_condition("(FEAT-T or Features::X) and Features::Telemetry", &m), "(FEAT-T [load..runtime] or Features::X) and Features::Telemetry [load..runtime]");
        assert_eq!(annotate_condition("Features::Telemetry2", &m), "Features::Telemetry2");
        assert_eq!(annotate_condition("Features::Telemetry", &HashMap::new()), "Features::Telemetry");
    }

    #[test]
    fn the_window_left_after_a_stage() {
        let w = BindingWindow::read(Some("load"), Some("runtime")).0.unwrap();
        let c = BindingTime::parse("compile").unwrap();
        let l = BindingTime::parse("load").unwrap();
        let r = BindingTime::parse("runtime").unwrap();
        assert_eq!(w.after(c).map(|x| x.describe()).as_deref(), Some("load..runtime"));
        assert_eq!(w.after(l).map(|x| x.describe()).as_deref(), Some("runtime"));
        assert_eq!(w.after(r).map(|x| x.describe()).as_deref(), Some("runtime"));
        let kv = BindingWindow::read(Some("compile"), Some("load")).0.unwrap();
        assert_eq!(kv.after(l), None);
        assert_eq!(kv.after(c).map(|x| x.describe()).as_deref(), Some("load"));
    }
}
