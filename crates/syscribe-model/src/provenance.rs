//! Provenance of a `Configuration`'s effective values (`ADR-SYS-BT-001`,
//! `REQ-TRS-BT-021..022`): where each effective feature selection and parameter value
//! came from, and the stage at which it was bound.
//!
//! The *source* of a value is one of: the Configuration's own binding; an own binding that
//! overrides a `derivedFrom:` ancestor's different value (naming it and the value it replaced,
//! `ADR-SYS-CFGVAL-003` decision 7); a `derivedFrom:` ancestor's (naming it); a `subConfigurations:` tier (a binding that reaches a
//! parameter of a consolidated lower tier); propagation from the parameter that `drives:` it
//! (or that a deprecated `bindTo:` names); a `derivedFrom:` expression on the parameter; its fixed `value:`; or its
//! `default:`. The *stage* is the `bindingStage:` of the Configuration that bound it,
//! when that Configuration is staged; a model-level source (fixed, derived, default)
//! has none.

use std::collections::{BTreeMap, HashMap};

use serde_yaml::Value;

use crate::element::{ElementType, RawElement};
use crate::staging::{label, StageContext};

/// Where an effective value came from.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Bound by the Configuration itself.
    Own,
    /// Bound by the Configuration itself, overriding the different value `was` that the nearest
    /// `derivedFrom:` ancestor authoring the key, `from`, gave it (`REQ-TRS-CFGVAL-017`).
    Override { from: String, was: Value },
    /// Bound by a `derivedFrom:` ancestor.
    Inherited { from: String },
    /// Reaches a parameter of a `subConfigurations:` tier.
    SubConfiguration { tiers: Vec<String> },
    /// Propagated from the parameter whose `drives:` names this one (`ADR-SYS-HPLE-002`).
    Drives { from: String },
    /// Propagated from the parameter named by the deprecated `bindTo:`.
    BindTo { from: String },
    /// Computed by the parameter's own `derivedFrom:` expression.
    Derived { expr: String },
    /// The parameter's fixed `value:`.
    Fixed,
    /// The parameter's `default:`.
    Default,
    /// An abstract feature whose selection follows from the concrete ones.
    AbstractFollows,
    /// A mandatory feature no Configuration names: it follows its parent (`REQ-TRS-GENVAR-003`).
    Mandatory,
    /// A feature no Configuration names, selected because the selected child `by` is below it.
    Implied { by: String },
}

impl Source {
    pub fn kind(&self) -> &'static str {
        match self {
            Source::Own => "own",
            Source::Override { .. } => "override",
            Source::Inherited { .. } => "inherited",
            Source::SubConfiguration { .. } => "subConfiguration",
            Source::Drives { .. } => "drives",
            Source::BindTo { .. } => "bindTo",
            Source::Derived { .. } => "derived",
            Source::Fixed => "fixed",
            Source::Default => "default",
            Source::AbstractFollows => "abstract",
            Source::Mandatory => "mandatory",
            Source::Implied { .. } => "implied",
        }
    }

    /// A short human rendering: `own`, `inherited from CONF-X`, `default`, …
    pub fn describe(&self) -> String {
        match self {
            Source::Own => "own".into(),
            Source::Override { from, was } => format!("overrides {from}: {}", show(was)),
            Source::Inherited { from } => format!("inherited from {from}"),
            Source::SubConfiguration { tiers } => format!("subConfiguration {}", tiers.join(", ")),
            Source::Drives { from } => format!("drives {from}"),
            Source::BindTo { from } => format!("bindTo {from}"),
            Source::Derived { expr } => format!("derived: {expr}"),
            Source::Fixed => "fixed".into(),
            Source::Default => "default".into(),
            Source::AbstractFollows => "follows the concrete features".into(),
            Source::Mandatory => "mandatory".into(),
            Source::Implied { by } => format!("implied by {by}"),
        }
    }

    fn json(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert("kind".into(), self.kind().into());
        match self {
            Source::Inherited { from } | Source::Drives { from } | Source::BindTo { from } => {
                m.insert("from".into(), from.clone().into());
            }
            Source::Override { from, was } => {
                m.insert("from".into(), from.clone().into());
                m.insert("was".into(), serde_json::to_value(was).unwrap_or_default());
            }
            Source::Implied { by } => {
                m.insert("by".into(), by.clone().into());
            }
            Source::SubConfiguration { tiers } => {
                m.insert("tiers".into(), tiers.clone().into());
            }
            Source::Derived { expr } => {
                m.insert("expr".into(), expr.clone().into());
            }
            _ => {}
        }
        serde_json::Value::Object(m)
    }
}

/// A value as `describe` shows it: a scalar as written, anything else as one line of JSON.
fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// One effective feature selection and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectionProvenance {
    pub feature: String,
    pub selected: bool,
    pub source: Source,
    pub stage: Option<String>,
}

/// One effective parameter value and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterProvenance {
    /// `<FeatureDef qname>.<param>`.
    pub key: String,
    pub value: Value,
    pub source: Source,
    pub stage: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConfigProvenance {
    /// The Configuration's own `bindingStage:`, when valid.
    pub stage: Option<String>,
    pub selections: Vec<SelectionProvenance>,
    pub parameters: Vec<ParameterProvenance>,
}

/// A local parameter's model-level value sources.
struct ParamDef {
    fixed: Option<Value>,
    derived: Option<String>,
    default: Option<Value>,
}

fn local_params(elements: &[RawElement]) -> BTreeMap<String, ParamDef> {
    let mut out = BTreeMap::new();
    for fd in elements.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef))) {
        for p in fd.frontmatter.parameters.iter().flatten() {
            let Value::Mapping(m) = p else { continue };
            let get = |k: &str| m.get(Value::String(k.to_string())).cloned();
            let Some(name) = get("name").and_then(|v| v.as_str().map(str::to_string)) else { continue };
            out.insert(
                format!("{}.{}", fd.qualified_name, name),
                ParamDef {
                    fixed: get("value"),
                    derived: get("derivedFrom").and_then(|v| v.as_str().map(str::to_string)),
                    default: get("default"),
                },
            );
        }
    }
    out
}

/// Provenance of Configuration `cfg_idx` (an index into `elements`).
pub fn provenance(elements: &[RawElement], cfg_idx: usize) -> ConfigProvenance {
    provenance_including(elements, cfg_idx, &std::collections::HashSet::new())
}

/// As [`provenance`], with the model-level values (fixed, derived, driven, default) of the
/// parameters of the features in `also` as well as those of the selected features: the resolved
/// contract gives values to the parameters of a feature that is still undecided
/// (`REQ-TRS-GENVAR-003`).
pub fn provenance_including(elements: &[RawElement], cfg_idx: usize, also: &std::collections::HashSet<String>) -> ConfigProvenance {
    let ctx = StageContext::new(elements);
    let cfg = &elements[cfg_idx];
    let stage_name = |i: usize| ctx.stage(i).map(|s| s.name());
    let chain: Vec<usize> = std::iter::once(cfg_idx).chain(ctx.ancestors(cfg_idx)).collect();
    // The nearest of self/ancestors declaring `declared(i)`, as (source, stage).
    let origin = |declares: &dyn Fn(usize) -> bool| -> Option<(Source, Option<String>)> {
        let &i = chain.iter().find(|&&i| declares(i))?;
        Some(if i == cfg_idx {
            (Source::Own, stage_name(i))
        } else {
            (Source::Inherited { from: label(&elements[i]) }, stage_name(i))
        })
    };

    let mut out = ConfigProvenance { stage: stage_name(cfg_idx), ..Default::default() };
    // An own entry that changes an ancestor's value is an override (`ADR-SYS-CFGVAL-003` decision 7).
    let overrides: HashMap<(bool, String), (String, Value)> = ctx
        .overrides(cfg_idx)
        .into_iter()
        .map(|o| ((o.param, o.key), (label(&elements[o.from]), o.was)))
        .collect();
    let mark = |param: bool, key: &str, found: (Source, Option<String>)| -> (Source, Option<String>) {
        match (&found.0, overrides.get(&(param, key.to_string()))) {
            (Source::Own, Some((from, was))) => (Source::Override { from: from.clone(), was: was.clone() }, found.1),
            _ => found,
        }
    };

    // Selections: the effective ones, then the features no Configuration names that are selected
    // anyway — a mandatory feature and a parent of a selected child (`REQ-TRS-GENVAR-003`).
    let derived = cfg.frontmatter.inherited.as_ref().map(|h| h.derived.clone()).unwrap_or_default();
    for (feature, selected) in ctx.effective_selection(cfg_idx) {
        let (source, stage) = if derived.contains(&feature) {
            (Source::AbstractFollows, None)
        } else {
            mark(false, &feature, origin(&|i| ctx.own_selection(i).contains_key(&feature)).unwrap_or((Source::Own, None)))
        };
        out.selections.push(SelectionProvenance { feature, selected, source, stage });
    }
    let states = crate::resolved_variability::feature_states(&ctx, elements, cfg_idx, ctx.stage(cfg_idx));
    for (feature, why) in &states.implied {
        if states.state.get(feature) == Some(&crate::resolved_variability::FeatureState::Selected) {
            out.selections.push(SelectionProvenance { feature: feature.clone(), selected: true, source: why.source(), stage: None });
        }
    }
    out.selections.sort_by(|a, b| a.feature.cmp(&b.feature));

    // Parameters bound by a Configuration in the chain (local or reaching a lower tier).
    let params = local_params(elements);
    let drives = crate::drives::DriveGraph::new(elements);
    let resolver = crate::resolver::Resolver::new(elements);
    let tiers: Vec<String> = cfg.frontmatter.sub_configurations.clone().unwrap_or_default();
    let mut bound: HashMap<String, Value> = HashMap::new();
    for &i in chain.iter().rev() {
        bound.extend(ctx.own_bindings(i));
    }
    // Only what the Configuration effectively binds: inheritance drops the binding of a feature a
    // descendant switches off (§9.8).
    if cfg.frontmatter.inherited.is_some() {
        let effective: std::collections::HashSet<String> = match cfg.frontmatter.effective_parameter_bindings() {
            Some(Value::Mapping(m)) => m.keys().filter_map(|k| k.as_str()).map(|k| ctx.canon_key(k)).collect(),
            _ => std::collections::HashSet::new(),
        };
        bound.retain(|k, _| effective.contains(k));
    }
    for (key, value) in &bound {
        let (source, stage) = if !params.contains_key(key) && !tiers.is_empty() {
            (Source::SubConfiguration { tiers: tiers.clone() }, None)
        } else {
            mark(true, key, origin(&|i| ctx.own_bindings(i).contains_key(key)).unwrap_or((Source::Own, None)))
        };
        out.parameters.push(ParameterProvenance { key: key.clone(), value: value.clone(), source, stage });
    }

    // Parameters of selected features (a mandatory or implied one included) that no Configuration
    // bound: model-level values.
    for (key, def) in &params {
        if bound.contains_key(key) {
            continue;
        }
        let feat = key.rsplit_once('.').map_or(key.as_str(), |(f, _)| f);
        if states.state.get(feat) != Some(&crate::resolved_variability::FeatureState::Selected) && !also.contains(feat) {
            continue;
        }
        let mut stage = None;
        let (value, source) = if let Some(v) = &def.fixed {
            (v.clone(), Source::Fixed)
        } else if let Some(e) = &def.derived {
            // GH #490: the computed value; the expression itself when it cannot be computed yet.
            let (feat_q, pname) = key.rsplit_once('.').unwrap_or((key.as_str(), ""));
            let shown = crate::derived::text(elements, &resolver, Some(cfg), feat_q, pname, e).ok();
            let value = shown
                .map(|t| crate::expr::parse_value(&t).map_or(Value::String(t.clone()), |v| match v {
                    crate::expr::Value::Num(q) => serde_yaml::to_value(if q.v.fract() == 0.0 && q.v.abs() < 9.0e15 { serde_yaml::Number::from(q.v as i64) } else { serde_yaml::Number::from(q.v) }).unwrap_or(Value::String(t)),
                    _ => Value::String(t),
                }))
                .unwrap_or_else(|| Value::String(e.clone()));
            (value, Source::Derived { expr: e.clone() })
        } else if let Some((e, v)) = drives.driver_of(key).and_then(|e| bound.get(&e.driver).map(|v| (e, v))) {
            // The stage is the one the driver was bound at (`REQ-TRS-GENVAR-003`).
            stage = origin(&|i| ctx.own_bindings(i).contains_key(&e.driver)).and_then(|(_, s)| s);
            let source = match e.via {
                crate::drives::Via::Drives => Source::Drives { from: e.from.clone() },
                crate::drives::Via::BindTo => Source::BindTo { from: e.from.clone() },
            };
            (v.clone(), source)
        } else if let Some(v) = &def.default {
            (v.clone(), Source::Default)
        } else {
            continue;
        };
        out.parameters.push(ParameterProvenance { key: key.clone(), value, source, stage });
    }
    out.parameters.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

/// The JSON form shared by `configure --json`, and (later) `residual` and `params export`.
pub fn to_json(p: &ConfigProvenance) -> serde_json::Value {
    let src = |s: &Source| s.json();
    serde_json::json!({
        "bindingStage": p.stage,
        "selections": p.selections.iter().map(|s| serde_json::json!({
            "feature": s.feature, "selected": s.selected, "source": src(&s.source), "stage": s.stage,
        })).collect::<Vec<_>>(),
        "parameters": p.parameters.iter().map(|q| serde_json::json!({
            "key": q.key, "value": serde_json::to_value(&q.value).unwrap_or_default(),
            "source": src(&q.source), "stage": q.stage,
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_kinds_and_descriptions() {
        assert_eq!(Source::Own.kind(), "own");
        assert_eq!(Source::Inherited { from: "CONF-A".into() }.describe(), "inherited from CONF-A");
        assert_eq!(Source::Default.describe(), "default");
        assert_eq!(Source::BindTo { from: "S::P.x".into() }.kind(), "bindTo");
        assert_eq!(Source::Drives { from: "S::P.x".into() }.describe(), "drives S::P.x");
        assert_eq!(Source::Derived { expr: "a > 1".into() }.describe(), "derived: a > 1");
        let o = Source::Override { from: "CONF-A".into(), was: Value::from(100) };
        assert_eq!((o.kind(), o.describe().as_str()), ("override", "overrides CONF-A: 100"));
        assert_eq!(o.json()["was"], 100);
    }
}
