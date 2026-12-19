//! The resolved variability contract of a `Configuration` at a stage (`ADR-SYS-GEN-002`,
//! `REQ-TRS-GENVAR-002..005`).
//!
//! One computation answers, for every `FeatureDef`, every declared parameter and every
//! `parameterConstraints:` entry, what a consumer of a late-bound configuration needs:
//!
//! * a feature's **state** — `selected`, `deselected` or `undecided`;
//! * whether a feature or parameter is still **open** to a later change;
//! * a parameter's effective **value** and the **source** and **stage** of the decision;
//! * each constraint's state (`satisfied`, `violated`, `undetermined`).
//!
//! `params export`, `params check` ([`crate::params`]), the generator request's `variability`
//! object ([`crate::plugins::generate`]), `residual` and the `E203` check all read it, so they
//! cannot disagree.
//!
//! **Undecided.** A feature is undecided when no Configuration of the `derivedFrom:` chain names it,
//! it is a real choice (not abstract, not mandatory), and its binding window reaches a stage later
//! than the contract's stage — or the contract's stage is `runtime` and the window contains it.
//!
//! **Open.** A feature or parameter is open when its window reaches a later stage or contains
//! `runtime`, and no Configuration of a stage before `runtime` decided it. A value set by a
//! `runtime`-stage Configuration is an initial value: the item stays open. A fixed or derived
//! parameter and an item with no window are never open; a default or fallback decides nothing. A
//! parameter of a deselected feature that is closed is not open either (nothing can bind it any
//! more, `E203`). Without a stage nothing is undecided and nothing is open.

use std::collections::{HashMap, HashSet};

use serde_yaml::Value;

use crate::binding_time::{BindingTime, BindingWindow};
use crate::element::{ElementType, RawElement};
use crate::feature_model::Tri;
use crate::provenance::{provenance_including, Source};
use crate::staging::{label, StageContext};

/// A feature's resolved selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureState {
    Selected,
    Deselected,
    /// No Configuration has decided it and a later stage still can.
    Undecided,
}

impl FeatureState {
    pub fn name(self) -> &'static str {
        match self {
            FeatureState::Selected => "selected",
            FeatureState::Deselected => "deselected",
            FeatureState::Undecided => "undecided",
        }
    }
}

/// Where a feature's state or a parameter's value comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// `own`, `inherited`, `subConfiguration`, `bindTo`, `derived`, `fixed`, `default`,
    /// `fallback` or `abstract`.
    pub source: String,
    /// The Configuration that decided it, for `own` and `inherited`.
    pub by: Option<String>,
    /// The `bindingStage:` of that Configuration, when it is staged.
    pub stage: Option<String>,
    /// The short human rendering `params export` writes (`inherited from CONF-X (load)`).
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedFeature {
    pub id: Option<String>,
    pub qname: String,
    pub name: String,
    /// The Markdown body.
    pub description: String,
    pub ext_ref: Vec<String>,
    /// The parent feature's qualified name.
    pub parent: Option<String>,
    /// `optional`, `alternative` or `or`.
    pub group_kind: String,
    pub mandatory: bool,
    pub is_abstract: bool,
    /// Qualified names.
    pub requires: Vec<String>,
    pub excludes: Vec<String>,
    pub window: Option<BindingWindow>,
    pub state: FeatureState,
    pub open: bool,
    pub decision: Option<Decision>,
}

impl ResolvedFeature {
    /// The stable `FEAT-*` id, else the qualified name.
    pub fn key(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.qname)
    }

    /// A choice a Configuration makes: neither abstract nor mandatory.
    pub fn is_choice(&self) -> bool {
        !self.is_abstract && !self.mandatory
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedParam {
    /// The owning feature's `FEAT-*` id, else its qualified name.
    pub feature: String,
    pub feature_qname: String,
    pub name: String,
    /// The declared type, e.g. `ScalarValues::Real`.
    pub ty: String,
    pub unit: Option<String>,
    pub range: Option<(f64, f64)>,
    pub enum_values: Option<Vec<String>>,
    pub is_array: bool,
    pub default: Option<Value>,
    pub fallback: Option<Value>,
    /// `isRequired: true` and not fixed.
    pub required: bool,
    /// `isFixed: true` or a fixed `value:`.
    pub fixed: bool,
    /// The `derivedFrom:` expression.
    pub derived_from: Option<String>,
    pub window: Option<BindingWindow>,
    /// The effective value; `None` when nothing supplies one.
    pub value: Option<Value>,
    pub open: bool,
    pub decision: Option<Decision>,
    pub consumed_by: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedConstraint {
    pub id: String,
    pub expression: String,
    pub applies_when: Option<String>,
    /// Whether `appliesWhen:` holds; `None` while it reads an undecided feature.
    pub applies: Option<bool>,
    /// `severity: warning`.
    pub warning: bool,
    pub state: Tri,
    /// Parameter references with no value yet.
    pub open: Vec<String>,
}

/// The whole resolved variability of a Configuration at a stage.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The Configuration's id, else its qualified name.
    pub configuration: String,
    /// The Configuration's `derivedFrom:` ancestors (ids, else qualified names), nearest first.
    pub derived_from: Vec<String>,
    pub stage: Option<BindingTime>,
    /// Sorted by key (id, else qualified name).
    pub features: Vec<ResolvedFeature>,
    /// Sorted by owning feature key, then name.
    pub params: Vec<ResolvedParam>,
    /// Sorted by id.
    pub constraints: Vec<ResolvedConstraint>,
}

impl Resolved {
    pub fn feature(&self, qname: &str) -> Option<&ResolvedFeature> {
        self.features.iter().find(|f| f.qname == qname)
    }
}

fn runtime() -> Option<BindingTime> {
    BindingTime::parse("runtime")
}

/// Whether `w` reaches beyond `stage`: a later stage, or `runtime` itself.
fn reaches_later(w: &BindingWindow, stage: BindingTime) -> bool {
    w.latest > stage || runtime().is_some_and(|r| w.contains(r))
}

/// Whether a decision made by Configuration `by` closes the item: it does unless `by` binds at
/// `runtime` or later (an initial value). An unstaged Configuration decides at once.
fn closes(ctx: &StageContext, by: usize) -> bool {
    match (ctx.stage(by), runtime()) {
        (Some(s), Some(r)) => s < r,
        _ => true,
    }
}

fn is_real_choice(e: &RawElement) -> bool {
    let fm = &e.frontmatter;
    fm.is_abstract != Some(true) && fm.mandatory != Some(true) && fm.group_kind.as_deref() != Some("mandatory")
}

fn window_of(e: &RawElement) -> Option<BindingWindow> {
    BindingWindow::read(e.frontmatter.binding_time.as_deref(), e.frontmatter.latest_binding_time.as_deref()).0
}

/// The features of Configuration `cfg_idx` that are `undecided` at `stage` (qualified names).
pub fn undecided_at(ctx: &StageContext, elements: &[RawElement], cfg_idx: usize, stage: Option<BindingTime>) -> HashSet<String> {
    let Some(st) = stage else { return HashSet::new() };
    let chain: Vec<usize> = std::iter::once(cfg_idx).chain(ctx.ancestors(cfg_idx)).collect();
    let named: HashSet<String> = chain.iter().flat_map(|&c| ctx.own_selection(c).into_keys()).collect();
    let at_runtime = runtime() == Some(st);
    elements
        .iter()
        .filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef)) && is_real_choice(e))
        .filter(|e| !named.contains(&e.qualified_name))
        .filter(|e| window_of(e).is_some_and(|w| w.latest > st || (at_runtime && w.contains(st))))
        .map(|e| e.qualified_name.clone())
        .collect()
}

/// The features Configuration `cfg_idx` leaves `undecided` at its own `bindingStage:` (empty for
/// an unstaged one). A parameter of such a feature may be bound (`REQ-TRS-GENVAR-005`).
pub fn undecided_features(elements: &[RawElement], cfg_idx: usize) -> HashSet<String> {
    let ctx = StageContext::new(elements);
    let stage = ctx.stage(cfg_idx);
    undecided_at(&ctx, elements, cfg_idx, stage)
}

fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Sequence(items)) => items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

/// A `lo..hi` / `lo..=hi` range.
pub fn parse_range(s: &str) -> Option<(f64, f64)> {
    let (lo, hi) = s.split_once("..")?;
    let hi = hi.trim().strip_prefix('=').unwrap_or(hi.trim()).trim();
    Some((lo.trim().parse().ok()?, hi.parse().ok()?))
}

fn source_label(s: &Source, stage: Option<&str>) -> String {
    match stage {
        Some(st) => format!("{} ({st})", s.describe()),
        None => s.describe(),
    }
}

fn decision(s: &Source, stage: Option<&str>, own: &str) -> Decision {
    let by = match s {
        Source::Own => Some(own.to_string()),
        Source::Inherited { from } => Some(from.clone()),
        _ => None,
    };
    Decision { source: s.kind().to_string(), by, stage: stage.map(str::to_string), label: source_label(s, stage) }
}

/// Resolve Configuration `elements[cfg_idx]` at `stage` (callers pass the Configuration's own
/// `bindingStage:` unless another is asked for; `None` for an unstaged one).
pub fn resolve(elements: &[RawElement], cfg_idx: usize, stage: Option<BindingTime>) -> Resolved {
    let ctx = StageContext::new(elements);
    let cfg = &elements[cfg_idx];
    let me = label(cfg);
    let chain: Vec<usize> = std::iter::once(cfg_idx).chain(ctx.ancestors(cfg_idx)).collect();
    let sel = ctx.effective_selection(cfg_idx);
    let undecided = undecided_at(&ctx, elements, cfg_idx, stage);
    let feature_decider = |q: &str| chain.iter().copied().find(|&c| ctx.own_selection(c).contains_key(q));
    let tree: HashMap<String, crate::feature_tree::FeatureNode> =
        crate::feature_tree::feature_tree(elements).into_iter().map(|n| (n.qname.clone(), n)).collect();

    // Features first: a parameter's values and openness depend on its feature.
    let mut features = Vec::new();
    for fd in elements.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef))) {
        let fm = &fd.frontmatter;
        let q = fd.qualified_name.clone();
        let node = tree.get(&q);
        let window = window_of(fd);
        let state = if undecided.contains(&q) {
            FeatureState::Undecided
        } else if sel.get(&q) == Some(&true) {
            FeatureState::Selected
        } else {
            FeatureState::Deselected
        };
        let by = feature_decider(&q);
        let derived = cfg.frontmatter.inherited.as_ref().is_some_and(|h| h.derived.contains(&q));
        let decision = if derived && sel.contains_key(&q) {
            Some(decision(&Source::AbstractFollows, None, &me))
        } else {
            by.map(|b| {
                let src = if b == cfg_idx { Source::Own } else { Source::Inherited { from: label(&elements[b]) } };
                decision(&src, ctx.stage(b).map(|s| s.name()).as_deref(), &me)
            })
        };
        let open = match (stage, window) {
            (Some(st), Some(w)) => is_real_choice(fd) && reaches_later(&w, st) && !by.is_some_and(|b| closes(&ctx, b)),
            _ => false,
        };
        features.push(ResolvedFeature {
            id: fm.id.clone(),
            name: node.map(|n| n.name.clone()).unwrap_or_else(|| q.rsplit("::").next().unwrap_or(&q).to_string()),
            description: fd.doc.trim().to_string(),
            ext_ref: fm.ext_ref.clone().unwrap_or_default(),
            parent: node.and_then(|n| n.parent.clone()),
            group_kind: node.map_or("optional", |n| n.group_kind.as_str()).to_string(),
            mandatory: node.is_some_and(|n| n.mandatory),
            is_abstract: fm.is_abstract == Some(true),
            requires: node.map(|n| n.requires.clone()).unwrap_or_default(),
            excludes: node.map(|n| n.excludes.clone()).unwrap_or_default(),
            qname: q,
            window,
            state,
            open,
            decision,
        });
    }
    features.sort_by(|a, b| a.key().cmp(b.key()));

    // Values: the parameters of a selected or undecided feature, and of a deselected one that is
    // still open (a runtime-stage initial `false`), get their model-level values too.
    let live: HashSet<String> = features.iter().filter(|f| f.state != FeatureState::Deselected || f.open).map(|f| f.qname.clone()).collect();
    let prov = provenance_including(elements, cfg_idx, &live);
    // A parameter is decided only by a binding the Configuration effectively has: inheritance drops
    // the binding of a feature a descendant switches off (§9.8).
    let effective: HashSet<String> = match cfg.frontmatter.effective_parameter_bindings() {
        Some(Value::Mapping(m)) => m.keys().filter_map(|k| k.as_str()).map(|k| ctx.canon_key(k)).collect(),
        _ => HashSet::new(),
    };

    let mut params = Vec::new();
    for f in &features {
        let Some(fd) = elements.iter().find(|e| e.qualified_name == f.qname && matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef))) else { continue };
        for p in fd.frontmatter.parameters.iter().flatten() {
            let Value::Mapping(m) = p else { continue };
            let get = |k: &str| m.get(Value::String(k.to_string()));
            let Some(name) = get("name").and_then(|v| v.as_str()) else { continue };
            let key = format!("{}.{name}", f.qname);
            let window = BindingWindow::read(get("bindingTime").and_then(|v| v.as_str()), get("latestBindingTime").and_then(|v| v.as_str())).0;
            let fixed = get("isFixed").and_then(|v| v.as_bool()).unwrap_or(false) || get("value").is_some();
            let derived_from = get("derivedFrom").and_then(|v| v.as_str()).map(str::to_string);
            let fallback = get("fallback").cloned();
            let (value, decision) = if live.contains(&f.qname) {
                match prov.parameters.iter().find(|x| x.key == key) {
                    Some(x) => (Some(x.value.clone()), Some(decision(&x.source, x.stage.as_deref(), &me))),
                    None => match &fallback {
                        Some(fb) => (Some(fb.clone()), Some(Decision { source: "fallback".into(), by: None, stage: None, label: "fallback".into() })),
                        None => (None, None),
                    },
                }
            } else {
                (None, None)
            };
            let by = chain.iter().copied().filter(|_| effective.contains(&key)).find(|&c| ctx.own_bindings(c).contains_key(&key));
            let open = match (stage, window) {
                (Some(st), Some(w)) => {
                    !fixed
                        && derived_from.is_none()
                        && (f.state != FeatureState::Deselected || f.open)
                        && reaches_later(&w, st)
                        && !by.is_some_and(|b| closes(&ctx, b))
                }
                _ => false,
            };
            params.push(ResolvedParam {
                feature: f.key().to_string(),
                feature_qname: f.qname.clone(),
                name: name.to_string(),
                ty: get("type").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                unit: get("unit").and_then(|v| v.as_str()).map(str::to_string),
                range: get("range").and_then(|v| v.as_str()).and_then(parse_range),
                enum_values: get("enumValues").and_then(|v| v.as_sequence()).map(|s| s.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()),
                is_array: get("isArray").and_then(|v| v.as_bool()).unwrap_or(false),
                default: get("default").cloned(),
                fallback,
                required: get("isRequired").and_then(|v| v.as_bool()).unwrap_or(false) && !fixed,
                fixed,
                derived_from,
                window,
                value,
                open,
                decision,
                consumed_by: strings(get("consumedBy")),
            });
        }
    }
    params.sort_by(|a, b| (&a.feature, &a.name).cmp(&(&b.feature, &b.name)));

    let known = |q: &str| -> Option<bool> {
        match features.iter().find(|f| f.qname == q).map(|f| f.state) {
            Some(FeatureState::Undecided) => None,
            Some(s) => Some(s == FeatureState::Selected),
            None => Some(sel.get(q).copied().unwrap_or(false)),
        }
    };
    let constraints = crate::feature_model::constraint_entries(elements, cfg_idx, &known)
        .into_iter()
        .map(|e| ResolvedConstraint {
            id: e.state.id,
            expression: e.state.expression,
            applies_when: e.applies_when,
            applies: e.applies,
            warning: e.state.warning,
            state: e.state.state,
            open: e.state.open,
        })
        .collect();

    let derived_from = ctx.ancestors(cfg_idx).into_iter().map(|a| label(&elements[a])).collect();
    Resolved { configuration: me, derived_from, stage, features, params, constraints }
}
