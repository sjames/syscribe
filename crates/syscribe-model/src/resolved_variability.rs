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
//! than the contract's stage — or the contract's stage is `runtime` and the window contains it. A
//! window that closes exactly at the contract's stage (before `runtime`) reaches no later stage: the
//! feature is deselected and closed (GH #606).
//!
//! **Implied.** A feature no Configuration names is selected when a selected child is below it, and
//! a mandatory one follows its parent (selected at a root); see [`feature_states`] (GH #606).
//!
//! **Open.** A feature or parameter is open when its window reaches a later stage or contains
//! `runtime`, and no Configuration of a stage before `runtime` decided it. A value set by a
//! `runtime`-stage Configuration is an initial value: the item stays open. A fixed or derived
//! parameter and an item with no window are never open; a default or fallback decides nothing. A
//! parameter of a deselected feature that is closed is not open either (nothing can bind it any
//! more, `E203`). A parameter whose driver (`drives:`, or a deprecated `bindTo:`) is bound is decided by that binding: it is
//! closed when the source was bound before `runtime` (GH #606). A parent implied by a selected
//! child is closed when that child is. A mandatory feature is never open: it changes only with its
//! parent. Without a stage nothing is undecided and nothing is open.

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
    /// `own`, `override`, `inherited`, `subConfiguration`, `drives`, `bindTo`, `derived`, `fixed`, `default`,
    /// `fallback` or `abstract`.
    pub source: String,
    /// The Configuration that decided it, for `own`, `override` and `inherited`.
    pub by: Option<String>,
    /// For `override`: the nearest `derivedFrom:` ancestor that authors the key and the different
    /// value it gave it (`ADR-SYS-CFGVAL-003` decision 7, `REQ-TRS-CFGVAL-017`).
    pub overrides: Option<(String, Value)>,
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
    /// The inline entries whose gate names this feature (`Elem.path`, GH #612 owner decision 3).
    pub gates: Vec<String>,
    /// `status:` and the resolved `replacedBy:` of a feature that is not `active`
    /// (`ADR-SYS-FEATLIFE-001` decision 6); `None` for an active one.
    pub lifecycle: Option<(String, Vec<String>)>,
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
    /// The entries bound to the parameter (`Elem.path`; an `Attribute`/`AttributeDef` bound by its own value by its
    /// qualified name), GH #612 owner decision 2. `consumed_by` keeps the elements.
    pub consumed_by_entries: Vec<String>,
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

/// Why a feature that no Configuration of the chain names has its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Implication {
    /// A mandatory feature: it follows its parent, and is selected at a root.
    Mandatory,
    /// Selected because the selected child (qualified name) is below it.
    ByChild(String),
}

impl Implication {
    pub fn source(&self) -> Source {
        match self {
            Implication::Mandatory => Source::Mandatory,
            Implication::ByChild(c) => Source::Implied { by: c.clone() },
        }
    }
}

/// Every feature's state for Configuration `cfg_idx` at `stage`, with what the feature tree implies
/// about the features no Configuration of the chain names (GH #606, `REQ-TRS-GENVAR-003`).
pub struct FeatureStates {
    /// Keyed by qualified name.
    pub state: HashMap<String, FeatureState>,
    /// The features whose state comes from the tree rather than a Configuration.
    pub implied: HashMap<String, Implication>,
}

impl FeatureStates {
    /// The qualified names of every selected feature.
    pub fn selected(&self) -> HashSet<String> {
        self.state.iter().filter(|(_, s)| **s == FeatureState::Selected).map(|(q, _)| q.clone()).collect()
    }
}

/// The state of every `FeatureDef` for Configuration `cfg_idx` at `stage`.
///
/// A feature the effective selection names keeps that value; an unnamed one is `undecided` when
/// [`undecided_at`] says so, else `deselected` — and then, until nothing changes:
///
/// * a feature with a selected child is `selected` (selecting a feature selects its parents);
/// * a mandatory feature takes its parent's state, and is `selected` at a root.
pub fn feature_states(ctx: &StageContext, elements: &[RawElement], cfg_idx: usize, stage: Option<BindingTime>) -> FeatureStates {
    let sel = ctx.effective_selection(cfg_idx);
    let undecided = undecided_at(ctx, elements, cfg_idx, stage);
    let tree = crate::feature_tree::feature_tree(elements);
    let mut state: HashMap<String, FeatureState> = tree
        .iter()
        .map(|n| {
            let s = if undecided.contains(&n.qname) {
                FeatureState::Undecided
            } else if sel.get(&n.qname) == Some(&true) {
                FeatureState::Selected
            } else {
                FeatureState::Deselected
            };
            (n.qname.clone(), s)
        })
        .collect();
    let mut implied: HashMap<String, Implication> = HashMap::new();
    // Each step only moves a feature up (deselected → undecided → selected), so this ends.
    loop {
        let mut changed = false;
        for n in &tree {
            if sel.contains_key(&n.qname) {
                continue;
            }
            let now = state[&n.qname];
            let by_child = n.children.iter().find(|c| state.get(*c) == Some(&FeatureState::Selected));
            let (next, why) = if let Some(c) = by_child {
                (FeatureState::Selected, Implication::ByChild(c.clone()))
            } else if n.mandatory {
                let parent = n.parent.as_ref().and_then(|p| state.get(p)).copied();
                (if n.parent.is_none() { FeatureState::Selected } else { parent.unwrap_or(FeatureState::Deselected) }, Implication::Mandatory)
            } else {
                continue;
            };
            let rank = |s: FeatureState| match s {
                FeatureState::Deselected => 0,
                FeatureState::Undecided => 1,
                FeatureState::Selected => 2,
            };
            if rank(next) > rank(now) {
                state.insert(n.qname.clone(), next);
                implied.insert(n.qname.clone(), why);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    FeatureStates { state, implied }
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
        // An override is the Configuration's own decision, which replaced an ancestor's (GH #626).
        Source::Own | Source::Override { .. } => Some(own.to_string()),
        Source::Inherited { from } => Some(from.clone()),
        _ => None,
    };
    let overrides = match s {
        Source::Override { from, was } => Some((from.clone(), was.clone())),
        _ => None,
    };
    Decision { source: s.kind().to_string(), by, stage: stage.map(str::to_string), label: source_label(s, stage), overrides }
}

/// Resolve Configuration `elements[cfg_idx]` at `stage` (callers pass the Configuration's own
/// `bindingStage:` unless another is asked for; `None` for an unstaged one).
pub fn resolve(elements: &[RawElement], cfg_idx: usize, stage: Option<BindingTime>) -> Resolved {
    let ctx = StageContext::new(elements);
    let cfg = &elements[cfg_idx];
    let me = label(cfg);
    let chain: Vec<usize> = std::iter::once(cfg_idx).chain(ctx.ancestors(cfg_idx)).collect();
    let sel = ctx.effective_selection(cfg_idx);
    let states = feature_states(&ctx, elements, cfg_idx, stage);
    let feature_decider = |q: &str| chain.iter().copied().find(|&c| ctx.own_selection(c).contains_key(q));
    // The own selections that override an ancestor's (`ADR-SYS-CFGVAL-003` decision 7).
    let overridden: HashMap<String, (String, Value)> =
        ctx.overrides(cfg_idx).into_iter().filter(|o| !o.param).map(|o| (o.key, (label(&elements[o.from]), o.was))).collect();
    let tree_list = crate::feature_tree::feature_tree(elements);
    let tree_order: Vec<String> = tree_list.iter().map(|n| n.qname.clone()).collect();
    let tree: HashMap<String, crate::feature_tree::FeatureNode> = tree_list.into_iter().map(|n| (n.qname.clone(), n)).collect();

    // Features first: a parameter's values and openness depend on its feature.
    let mut features = Vec::new();
    for fd in elements.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef))) {
        let fm = &fd.frontmatter;
        let q = fd.qualified_name.clone();
        let node = tree.get(&q);
        let window = window_of(fd);
        let state = states.state.get(&q).copied().unwrap_or(FeatureState::Deselected);
        let by = feature_decider(&q);
        let derived = cfg.frontmatter.inherited.as_ref().is_some_and(|h| h.derived.contains(&q));
        let decision = if derived && sel.contains_key(&q) {
            Some(decision(&Source::AbstractFollows, None, &me))
        } else if let Some(why) = states.implied.get(&q) {
            // The stage and Configuration of an implied parent are filled in below, from its child.
            Some(decision(&why.source(), None, &me))
        } else {
            by.map(|b| {
                let src = match overridden.get(&q) {
                    Some((from, was)) if b == cfg_idx => Source::Override { from: from.clone(), was: was.clone() },
                    _ if b == cfg_idx => Source::Own,
                    _ => Source::Inherited { from: label(&elements[b]) },
                };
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
            gates: Vec::new(),
            lifecycle: match crate::feature_lifecycle::status(fd) {
                crate::feature_lifecycle::Lifecycle::Active => None,
                st => Some((st.name().to_string(), crate::feature_lifecycle::replaced_by(elements, &fd.qualified_name))),
            },
        });
    }
    // A parent implied by a selected child is decided where that child is, and is open only while
    // every selected child is (children before parents, so an implied child is already settled).
    for n in tree_order.iter().rev() {
        let Some(Implication::ByChild(named)) = states.implied.get(n) else { continue };
        let Some(node) = tree.get(n) else { continue };
        let kids: Vec<(String, bool, Option<Decision>)> = features
            .iter()
            .filter(|f| node.children.contains(&f.qname) && f.state == FeatureState::Selected)
            .map(|f| (f.qname.clone(), f.open, f.decision.clone()))
            .collect();
        let all_open = kids.iter().all(|(_, o, _)| *o);
        // The child named by `feature_states`, unless it is open and another child closes the parent.
        let named_kid = kids.iter().find(|(q, _, _)| q == named);
        let from = match named_kid {
            Some(k) if !k.1 || all_open => Some(k),
            _ => kids.iter().find(|(_, o, _)| !*o),
        };
        if let Some(f) = features.iter_mut().find(|f| &f.qname == n) {
            f.open = f.open && all_open;
            if let Some((child, _, d)) = from {
                let src = Source::Implied { by: child.clone() };
                let st = d.as_ref().and_then(|d| d.stage.clone());
                f.decision = Some(Decision {
                    source: src.kind().to_string(),
                    by: d.as_ref().and_then(|d| d.by.clone()),
                    label: source_label(&src, st.as_deref()),
                    stage: st,
                    overrides: None,
                });
            }
        }
    }
    features.sort_by(|a, b| a.key().cmp(b.key()));

    // Values: the parameters of a selected or undecided feature, and of a deselected one that is
    // still open (a runtime-stage initial `false`), get their model-level values too.
    let live: HashSet<String> = features.iter().filter(|f| f.state != FeatureState::Deselected || f.open).map(|f| f.qname.clone()).collect();
    let prov = provenance_including(elements, cfg_idx, &live);
    let drives = crate::drives::DriveGraph::new(elements);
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
            let (value, mut decision) = if live.contains(&f.qname) {
                match prov.parameters.iter().find(|x| x.key == key) {
                    Some(x) => (Some(x.value.clone()), Some(decision(&x.source, x.stage.as_deref(), &me))),
                    None => match &fallback {
                        Some(fb) => (Some(fb.clone()), Some(Decision { source: "fallback".into(), by: None, stage: None, label: "fallback".into(), overrides: None })),
                        None => (None, None),
                    },
                }
            } else {
                (None, None)
            };
            let bound_by = |k: &str| chain.iter().copied().filter(|_| effective.contains(k)).find(|&c| ctx.own_bindings(c).contains_key(k));
            let mut by = bound_by(&key);
            // Openness follows the driver (`drives:`, or a deprecated `bindTo:`): its binding decides
            // this one (GH #606), so it closes it when made before `runtime`.
            let driven_kinds = [Source::Drives { from: String::new() }.kind(), Source::BindTo { from: String::new() }.kind()];
            if by.is_none() && decision.as_ref().is_some_and(|d| driven_kinds.contains(&d.source.as_str())) {
                if let Some(t) = drives.driver_of(&key).map(|e| e.driver.clone()) {
                    by = bound_by(&t);
                    if let (Some(d), Some(b)) = (decision.as_mut(), by) {
                        d.by = Some(label(&elements[b]));
                    }
                }
            }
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
                consumed_by_entries: Vec::new(),
            });
        }
    }
    params.sort_by(|a, b| (&a.feature, &a.name).cmp(&(&b.feature, &b.name)));
    // GH #601 (REQ-TRS-VARVAL-004 #consumers): an element whose `features:` entry, Attribute value or AttributeDef
    // default is bound to a parameter (`value: "{{Features::F.p}}"`) reads it, after the declared `consumedBy:`.
    if crate::placeholders::values_any(elements) {
        let resolver = crate::resolver::Resolver::new(elements);
        for e in elements {
            for u in crate::placeholders::value_uses(e) {
                let q = resolver.resolve_ref(elements, &u.ph.feature).map(|f| f.qualified_name.as_str()).unwrap_or(&u.ph.feature);
                if let Some(p) = params.iter_mut().find(|p| p.feature_qname == q && p.name == u.ph.param) {
                    if !p.consumed_by.contains(&e.qualified_name) {
                        p.consumed_by.push(e.qualified_name.clone());
                    }
                    // GH #612: the entry itself, beside the element
                    let k = if u.path.is_empty() { e.qualified_name.clone() } else { format!("{}.{}", e.qualified_name, u.path) };
                    if !p.consumed_by_entries.contains(&k) {
                        p.consumed_by_entries.push(k);
                    }
                }
            }
        }
    }

    // GH #612 (owner decision 3): the inline entries each feature gates.
    let gated: Vec<&RawElement> = elements.iter().filter(|e| crate::variant_values::any_gated(&e.frontmatter)).collect();
    if !gated.is_empty() {
        let alias = crate::variability::feature_id_to_qname(elements);
        for f in features.iter_mut() {
            f.gates = gated.iter().flat_map(|e| crate::entry_binding::gated_by(e, &f.qname, &alias)).collect();
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    /// GH #626 (`REQ-TRS-CFGVAL-017`): the resolved contract reports an override as its own source
    /// kind, decided by the Configuration itself, with the ancestor and the value it replaced.
    #[test]
    fn an_override_is_its_own_source_kind_in_the_resolved_contract() {
        let d = decision(&Source::Override { from: "CONF-A".into(), was: Value::from(1) }, Some("load"), "CONF-B");
        assert_eq!((d.source.as_str(), d.by.as_deref(), d.stage.as_deref()), ("override", Some("CONF-B"), Some("load")));
        assert_eq!(d.overrides, Some(("CONF-A".to_string(), Value::from(1))));
        assert_eq!(d.label, "overrides CONF-A: 1 (load)");
        let own = decision(&Source::Own, None, "CONF-B");
        assert_eq!((own.source.as_str(), own.overrides), ("own", None));
    }
}
