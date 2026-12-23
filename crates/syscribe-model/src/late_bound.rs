//! Validity of late-bound combinations (`ADR-SYS-GEN-002` owner decision 3, GH #632).
//!
//! A flat values file cannot say `requires`, `excludes` or a range, so whoever reads it can set a
//! combination the feature model forbids. Two checks close that gap, both built on the resolved
//! variability contract ([`crate::resolved_variability::resolve`]) and on the evaluators `validate`
//! already uses — no second evaluator:
//!
//! * [`check_values`] (`REQ-TRS-BT-040`, `params check`): the file's toggles and values, taken
//!   together with what the Configuration has closed, are one candidate Configuration. Its feature
//!   rules are judged by [`crate::feature_model::FeatureRules`] (`E216`–`E220`, `E244`, reported here
//!   as `E763`) and its `parameterConstraints:` by the resolved contract's three-valued constraint
//!   states, with derived parameters computed from the file's values (`E764`, or `W755` for
//!   `severity: warning`). A toggle the file marks undecided (`false  # undecided`, as `params
//!   export` writes it for a staged Configuration) is unknown, not a decision: a rule is a failure
//!   only when it is broken whatever the undecided toggles become, and one that some of their values
//!   break is listed as undetermined ([`UndeterminedRule`]). A constraint that reads a value the
//!   file does not set, or applies only with an undecided feature, is `undetermined` too. Neither
//!   is a failure.
//! * Feature rules are `parent`, `group` (cardinality), `requires` and `excludes`; a mandatory
//!   member follows its parent, so the mandatory rule never breaks on an open choice.
//! * [`breakable`] (`REQ-TRS-BT-041`, `residual`, `W756`): for a staged Configuration, each feature
//!   rule some values of its open features can break — found with the solver, with one example —
//!   and each `parameterConstraints:` entry some values inside the effective ranges of its open
//!   parameters can break. Interval reasoning proves a constraint safe; a corner of the ranges that
//!   breaks it is the example; when neither settles it the entry is `unknown`, never safe.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_yaml::{Mapping, Value};

use crate::element::{ElementType, RawElement};
use crate::feature_model::{breakable_feature_rules, constraint_entries, eval_constraint, eval_constraint_tri, extract_param_paths, FeatureRules, Tri};
use crate::params::Contract;
use crate::resolved_variability::{resolve, FeatureState, ResolvedFeature};
use crate::staging::{label, Narrow, StageContext};
use crate::validator::{Finding, Severity};

/// A `parameterConstraints:` entry the values file leaves undetermined: it reads a value the file
/// does not set.
#[derive(Debug, Clone, PartialEq)]
pub struct Undetermined {
    pub id: String,
    /// The guard id of the entry (`ADR-SYS-GEN-003` decision 5): its constraint id.
    pub guard: String,
    pub expression: String,
    /// The parameters it reads that have no value.
    pub open: Vec<String>,
}

/// A feature rule the values file leaves undetermined: it reads a toggle the file marks undecided,
/// and some value of those toggles breaks it while another keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct UndeterminedRule {
    /// `parent`, `group`, `requires` or `excludes`.
    pub kind: &'static str,
    /// The guard id of the rule (`ADR-SYS-GEN-003` decision 5), `rule:<kind>:<FEAT-id>[:<FEAT-id>]`.
    pub guard: String,
    /// The rule in words.
    pub label: String,
    /// The features the rule names.
    pub features: Vec<String>,
    /// The undecided features it reads (directly, or through a feature that follows them).
    pub undecided: Vec<String>,
}

/// What [`check_values`] found.
#[derive(Debug, Clone, Default)]
pub struct ValuesValidity {
    pub findings: Vec<Finding>,
    /// The guard id of each of `findings` (same order): the rule an `E763`, `E764` or `W755` names.
    pub finding_guards: Vec<Option<String>>,
    pub undetermined: Vec<Undetermined>,
    pub undetermined_rules: Vec<UndeterminedRule>,
}

/// The `features:` keys a values file marks undecided: written `false` with a comment that starts
/// with `undecided`, as `params export` writes a toggle a staged Configuration leaves undecided
/// (`false  # undecided`). Only the block style the export writes carries the mark; a toggle
/// written `true`, a plain `false`, or one in a flow mapping or a JSON file is a decision.
pub fn undecided_toggles(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut in_features = false;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !line.starts_with([' ', '\t']) {
            in_features = line.trim_end() == "features:" || line.starts_with("features:") && line["features:".len()..].trim_start().starts_with('#');
            continue;
        }
        if !in_features {
            continue;
        }
        let Some((key, rest)) = line.trim().split_once(':') else { continue };
        let Some((value, comment)) = rest.split_once('#') else { continue };
        let key = key.trim().trim_matches(|c| c == '"' || c == '\'');
        let word = comment.trim().split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        if value.trim() == "false" && word == "undecided" {
            out.insert(key.to_string());
        }
    }
    out
}

/// `<feature>.<param>` with the feature canonical (a `FEAT-*` id names the same feature).
fn canon_param(key: &str, alias: &HashMap<String, String>) -> String {
    match key.rsplit_once('.') {
        Some((f, p)) => format!("{}.{p}", crate::variability::canon_feature_ref(f, alias)),
        None => key.to_string(),
    }
}

/// The toggles (qualified name → value) and parameter values (`<qname>.<param>` → value) a values
/// file sets, as far as the contract knows them; everything else is `check_file`'s to report. A
/// toggle the file marks undecided ([`undecided_toggles`]) sets nothing.
fn file_values(contract: &Contract, text: &str) -> (BTreeMap<String, bool>, BTreeMap<String, Value>) {
    let (mut toggles, mut params) = (BTreeMap::new(), BTreeMap::new());
    let Ok(Value::Mapping(root)) = serde_yaml::from_str::<Value>(text) else { return (toggles, params) };
    let undecided = undecided_toggles(text);
    if let Some(Value::Mapping(f)) = root.get("features") {
        for (k, v) in f {
            let (Some(k), Some(b)) = (k.as_str(), v.as_bool()) else { continue };
            if !b && undecided.contains(k) {
                continue;
            }
            if let Some(t) = contract.toggles.iter().find(|t| t.feature == k) {
                toggles.insert(t.feature_qname.clone(), b);
            }
        }
    }
    if let Some(Value::Mapping(p)) = root.get("parameters") {
        for (fk, pv) in p {
            let (Some(fid), Value::Mapping(pm)) = (fk.as_str(), pv) else { continue };
            for (pk, v) in pm {
                let Some(name) = pk.as_str() else { continue };
                if v.is_null() {
                    continue;
                }
                if let Some(e) = contract.params.iter().find(|e| e.feature == fid && e.name == name) {
                    params.insert(format!("{}.{name}", e.feature_qname), v.clone());
                }
            }
        }
    }
    (toggles, params)
}

/// The model with Configuration `cfg_idx` deciding, at `stage`, what the values file sets: its own
/// `features:` and `parameterBindings:` take the file's toggles and values, and inheritance, the
/// feature-tree closure and the abstract features are recomputed exactly as the loader does.
///
/// The file is the only source of the parameters it carries: one of `carried` it leaves unset (or
/// `null`) has no binding in the candidate, even one the Configuration chain made.
fn candidate(
    elements: &[RawElement],
    cfg_idx: usize,
    stage: &str,
    toggles: &BTreeMap<String, bool>,
    params: &BTreeMap<String, Value>,
    carried: &HashSet<String>,
) -> Vec<RawElement> {
    let alias = crate::variability::feature_id_to_qname(elements);
    let mut cand = elements.to_vec();
    let fm = &mut cand[cfg_idx].frontmatter;
    let mut own = crate::variability::canon_selection(&fm.declared_feature_selections(), &alias);
    own.extend(toggles.iter().map(|(k, v)| (k.clone(), *v)));
    let mut m = Mapping::new();
    for (k, v) in own {
        m.insert(Value::String(k), Value::Bool(v));
    }
    fm.features = Some(vec![Value::Mapping(m)]);
    let mut b: BTreeMap<String, Value> = match &fm.parameter_bindings {
        Some(Value::Mapping(pb)) => pb.iter().filter_map(|(k, v)| k.as_str().map(|k| (canon_param(k, &alias), v.clone()))).collect(),
        _ => BTreeMap::new(),
    };
    b.extend(params.iter().map(|(k, v)| (k.clone(), v.clone())));
    let mut m = Mapping::new();
    for (k, v) in b {
        m.insert(Value::String(k), v);
    }
    fm.parameter_bindings = Some(Value::Mapping(m));
    fm.binding_stage = Some(stage.to_string());
    crate::config_inherit::apply_configuration_inheritance(&mut cand);
    let fm = &mut cand[cfg_idx].frontmatter;
    let mut inh = match fm.inherited.as_deref() {
        Some(h) => h.clone(),
        None => crate::element::InheritedConfiguration {
            features: fm.declared_feature_selections(),
            parameter_bindings: fm.parameter_bindings.clone(),
            ..Default::default()
        },
    };
    if let Some(Value::Mapping(m)) = inh.parameter_bindings.as_mut() {
        m.retain(|k, _| k.as_str().is_none_or(|k| {
            let k = canon_param(k, &alias);
            !carried.contains(&k) || params.contains_key(&k)
        }));
    }
    fm.inherited = Some(Box::new(inh));
    cand
}

/// Check that a values file, with what Configuration `elements[cfg_idx]` has closed, forms a valid
/// product (`REQ-TRS-BT-040`): `E763` a feature rule it breaks (naming the features and the code
/// `validate` gives the rule), `E764` / `W755` a broken `parameterConstraints:` entry of error /
/// warning severity, and the entries it leaves undetermined. `contract` is the one `check_file`
/// judged the file by; `file` names it in findings.
pub fn check_values(elements: &[RawElement], cfg_idx: usize, contract: &Contract, text: &str, file: &str) -> ValuesValidity {
    let mut out = ValuesValidity::default();
    if !crate::feature_model::has_feature_model(elements) {
        return out;
    }
    let (toggles, params) = file_values(contract, text);
    let stage = contract.stage.name();
    let carried: HashSet<String> = contract.params.iter().map(|p| format!("{}.{}", p.feature_qname, p.name)).collect();
    let cand = candidate(elements, cfg_idx, &stage, &toggles, &params, &carried);
    let me = label(&cand[cfg_idx]);
    let push = |out: &mut ValuesValidity, code: &'static str, severity: Severity, message: String, guard: String| {
        out.findings.push(Finding { code, file: file.to_string(), message, severity });
        out.finding_guards.push(Some(guard));
    };
    let ids = crate::guards::feature_ids(elements);
    let id_of = |q: &str| ids.get(q).cloned().unwrap_or_else(|| q.to_string());
    let r = resolve(&cand, cfg_idx, Some(contract.stage));
    // What the file leaves undecided (a toggle marked undecided, or a feature it does not carry that
    // the Configuration leaves undecided at the stage) is unknown, not deselected.
    let unknown: HashSet<String> = r.features.iter().filter(|f| f.state == FeatureState::Undecided).map(|f| f.qname.clone()).collect();
    // As `validate`: a Configuration that selects nothing (`W016`) is not judged against the rules.
    let selects = !cand[cfg_idx].frontmatter.feature_selections().is_empty();
    if let Some(rules) = FeatureRules::new(&cand).filter(|_| selects) {
        let ctx = StageContext::new(&cand);
        let violated = rules.configuration_violations_with(&cand, &ctx, cfg_idx, &unknown);
        // A rule some value of the undecided features breaks, and that is not broken whatever they
        // become, is undetermined.
        if !unknown.is_empty() {
            let fixed: HashMap<String, bool> = r.features.iter().map(|f| (f.qname.clone(), f.state == FeatureState::Selected)).collect();
            for b in breakable_feature_rules(&cand, &fixed, &unknown) {
                if violated.iter().any(|v| same_rule(v, &b)) {
                    continue;
                }
                let undecided = b.example.iter().map(|(q, _)| q.clone()).collect();
                let guard = crate::guards::rule_id(b.kind, &b.owner, b.target.as_deref(), &id_of);
                out.undetermined_rules.push(UndeterminedRule { kind: b.kind, guard, label: b.label, features: b.features, undecided });
            }
        }
        for v in violated {
            let guard = violation_guard(&v, &id_of);
            push(&mut out, "E763", Severity::Error, format!("{} — {me} with this file breaks the rule `validate` reports as {}", v.message, v.code), guard);
        }
    }
    for c in &r.constraints {
        match c.state {
            Tri::Violated => {
                let mut msg = format!("{me} with this file breaks parameterConstraints '{}': {}", c.id, c.expression);
                if !c.open.is_empty() {
                    msg.push_str(&format!(" — whatever the parameters the file does not set ({}) become", c.open.join(", ")));
                }
                if c.warning {
                    push(&mut out, "W755", Severity::Warning, msg, c.id.clone());
                } else {
                    push(&mut out, "E764", Severity::Error, msg, c.id.clone());
                }
            }
            Tri::Undetermined => out.undetermined.push(Undetermined { id: c.id.clone(), guard: c.id.clone(), expression: c.expression.clone(), open: c.open.clone() }),
            Tri::Satisfied => {}
        }
    }
    out
}

/// The guard id of a broken feature rule (`ADR-SYS-GEN-003` decision 5), named as [`breakable`] names it:
/// `E244` the `parent` rule of the child, `E217`/`E218` the `group` rule of the group, `E219`/`E220` the
/// `requires`/`excludes` rule of the declaring feature, `E216` the `mandatory` rule of the member (a rule
/// no guard lists: a mandatory member follows its parent).
fn violation_guard(v: &crate::feature_model::RuleViolation, id_of: &dyn Fn(&str) -> String) -> String {
    let f = |i: usize| v.features.get(i).map(String::as_str);
    let (kind, owner, target) = match v.code {
        "E244" => ("parent", f(0), f(1)),
        "E217" | "E218" => ("group", f(0), None),
        "E219" => ("requires", f(0), f(1)),
        "E220" => ("excludes", f(0), f(1)),
        // features: [parent, member], or [member] for a top-level one
        "E216" if v.features.len() > 1 => ("mandatory", f(1), f(0)),
        "E216" => ("mandatory", f(0), None),
        _ => ("rule", f(0), f(1)),
    };
    crate::guards::rule_id(kind, owner.unwrap_or(""), target, id_of)
}

/// Whether `v` (a rule broken whatever the unknown features become) is the rule `b` names.
fn same_rule(v: &crate::feature_model::RuleViolation, b: &crate::feature_model::OpenRuleBreak) -> bool {
    let code_matches = match b.kind {
        "parent" => v.code == "E244",
        "group" => v.code == "E217" || v.code == "E218",
        "requires" => v.code == "E219",
        "excludes" => v.code == "E220",
        _ => false,
    };
    code_matches && v.features.first() == Some(&b.owner) && b.target.as_ref().is_none_or(|t| v.features.get(1) == Some(t))
}

/// Whether a constraint the open choices can break was shown breakable or could not be decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakStatus {
    /// Some combination of open values breaks it; [`Breakable::example`] is one.
    Breakable,
    /// Neither proved safe nor shown breakable (an unbounded or non-numeric parameter, an expression
    /// the interval evaluator cannot read, or too many open parameters to try).
    Unknown,
}

impl BreakStatus {
    pub fn name(self) -> &'static str {
        match self {
            BreakStatus::Breakable => "breakable",
            BreakStatus::Unknown => "unknown",
        }
    }
}

/// One value of an example combination.
#[derive(Debug, Clone, PartialEq)]
pub enum ExampleValue {
    Bool(bool),
    Num(f64),
}

impl ExampleValue {
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            ExampleValue::Bool(b) => (*b).into(),
            ExampleValue::Num(n) if n.fract() == 0.0 && n.abs() < 9.0e15 => (*n as i64).into(),
            ExampleValue::Num(n) => (*n).into(),
        }
    }

    pub fn render(&self) -> String {
        match self {
            ExampleValue::Bool(b) => b.to_string(),
            ExampleValue::Num(n) => n.to_string(),
        }
    }
}

/// A constraint the open choices of a staged Configuration can break (`REQ-TRS-BT-041`).
#[derive(Debug, Clone, PartialEq)]
pub struct Breakable {
    /// `parent`, `group`, `requires`, `excludes` or `parameterConstraint` (a mandatory member
    /// follows its parent, so the mandatory rule cannot break).
    pub kind: &'static str,
    /// The `parameterConstraints:` entry's id.
    pub id: Option<String>,
    /// The rule in words, or the constraint's expression.
    pub label: String,
    /// The `appliesWhen:` of a `parameterConstraints:` entry, as written.
    pub applies_when: Option<String>,
    /// The features a feature rule names; the parameters a constraint reads.
    pub items: Vec<String>,
    /// `error` or `warning`, for a `parameterConstraints:` entry.
    pub severity: Option<&'static str>,
    pub status: BreakStatus,
    /// One combination that breaks it: open features (`true`/`false`) and open parameters (a value
    /// inside the effective range), sorted by item. Empty when the status is `unknown`.
    pub example: Vec<(String, ExampleValue)>,
    /// The guard id (`ADR-SYS-GEN-003` decision 2): the constraint's id, else
    /// `rule:<kind>:<FEAT-id>[:<FEAT-id>]` ([`crate::guards::rule_id`]).
    pub guard: String,
    /// The rule as a normalised tree over the open items (decision 3): closed items substituted and the
    /// tree simplified, `appliesWhen:` as the antecedent of an implication, derived parameters inlined; or
    /// why it cannot be one.
    pub expr: Result<crate::guards::G, String>,
    /// Every open feature and parameter the rule reads, the features of its `appliesWhen:` included,
    /// sorted (qualified names; `<qname>.<param>`).
    pub guard_items: Vec<String>,
    /// The stages after the Configuration's stage (and `runtime` itself at `runtime`) at which one of
    /// `guard_items` can still be bound, in vocabulary order.
    pub check_at: Vec<String>,
}

impl Breakable {
    /// `error` for a feature rule, else the constraint's severity.
    pub fn guard_severity(&self) -> &'static str {
        self.severity.unwrap_or("error")
    }

    /// The `expr` of the guard in its wire form (each feature by `id_of(qname)`), `null` when the rule
    /// cannot be one.
    pub fn expr_json(&self, id_of: &dyn Fn(&str) -> String) -> serde_json::Value {
        match &self.expr {
            Ok(g) => g.to_json(id_of),
            Err(_) => serde_json::Value::Null,
        }
    }

    /// The `example` as `[{item, value}]`.
    pub fn example_json(&self) -> serde_json::Value {
        self.example.iter().map(|(item, v)| serde_json::json!({"item": item, "value": v.to_json()})).collect()
    }

    /// The guard object of the generator contract (`ADR-SYS-GEN-003` decision 2): `id`, `kind`,
    /// `severity`, `status`, `items`, `checkAt`, `expr`, `reason` (only when `expr` is null), `example`.
    pub fn guard_json(&self, id_of: &dyn Fn(&str) -> String) -> serde_json::Value {
        let mut g = serde_json::json!({
            "id": self.guard,
            "kind": self.kind,
            "severity": self.guard_severity(),
            "status": self.status.name(),
            "items": self.guard_items,
            "checkAt": self.check_at,
            "expr": self.expr_json(id_of),
            "example": self.example_json(),
        });
        if let Err(why) = &self.expr {
            g["reason"] = why.clone().into();
        }
        g
    }
}

/// The most open parameters whose range corners are tried for an example (2^n combinations).
const MAX_CORNER_PARAMS: usize = 10;
/// The most open features of an `appliesWhen:` tried for an example.
const MAX_APPLIES_FEATURES: usize = 12;

/// The features whose value can still change for a Configuration: the open ones, a mandatory one
/// whose parent can (it follows its parent and nothing else), a non-mandatory abstract one with a
/// child that can.
fn variable_features(features: &[ResolvedFeature]) -> HashSet<String> {
    let mut var: HashSet<String> = features.iter().filter(|f| f.open && !(f.mandatory && f.parent.is_some())).map(|f| f.qname.clone()).collect();
    loop {
        let before = var.len();
        for f in features {
            if var.contains(&f.qname) {
                continue;
            }
            let by_parent = f.mandatory && f.parent.as_ref().is_some_and(|p| var.contains(p));
            let by_child = !f.mandatory && f.is_abstract && features.iter().any(|c| c.parent.as_deref() == Some(f.qname.as_str()) && var.contains(&c.qname));
            if by_parent || by_child {
                var.insert(f.qname.clone());
            }
        }
        if var.len() == before {
            return var;
        }
    }
}

/// The constraints the open choices of Configuration `elements[cfg_idx]` can break, feature rules
/// first (in the solver's order), then `parameterConstraints:` entries by id. Empty for an unstaged
/// Configuration: nothing of it is open.
///
/// A feature rule is listed when some values of the open features break it (with that example);
/// one the closed choices guarantee, or one that reads no open feature, is not. A
/// `parameterConstraints:` entry is considered when it reads an open parameter (or a derived one
/// computed from an open parameter), or when its `appliesWhen:` reads an open feature. It is not
/// listed when it cannot apply, or when interval evaluation over the effective ranges (the declared
/// `range:` narrowed along the `derivedFrom:` chain; unbounded when there is none) proves it holds.
/// Otherwise the corners of the ranges are tried in order (lower bound first): the first that breaks
/// it is the example; when none does, or when the corners cannot be tried, it is `unknown`.
pub fn breakable(elements: &[RawElement], cfg_idx: usize) -> Vec<Breakable> {
    let ctx = StageContext::new(elements);
    let Some(stage) = ctx.stage(cfg_idx) else { return Vec::new() };
    if !crate::feature_model::has_feature_model(elements) {
        return Vec::new();
    }
    let r = resolve(elements, cfg_idx, Some(stage));
    let free: HashSet<String> = r.features.iter().filter(|f| f.open).map(|f| f.qname.clone()).collect();
    let fixed: HashMap<String, bool> = r.features.iter().map(|f| (f.qname.clone(), f.state == FeatureState::Selected)).collect();
    let variable = variable_features(&r.features);
    let terms = Terms::new(&r.features, &variable, &fixed);
    let ids = crate::guards::feature_ids(elements);
    let id_of = |q: &str| ids.get(q).cloned().unwrap_or_else(|| q.to_string());
    let mut out: Vec<Breakable> = breakable_feature_rules(elements, &fixed, &free)
        .into_iter()
        .map(|b| {
            let guard = crate::guards::rule_id(b.kind, &b.owner, b.target.as_deref(), &id_of);
            let expr = Ok(rule_expr(&b, &terms, elements));
            let guard_items: Vec<String> = b.example.iter().map(|(k, _)| k.clone()).collect();
            let check_at = check_at(&guard_items, &r, stage);
            Breakable {
                kind: b.kind,
                id: None,
                label: b.label,
                applies_when: None,
                items: b.features,
                severity: None,
                status: BreakStatus::Breakable,
                example: b.example.into_iter().map(|(k, v)| (k, ExampleValue::Bool(v))).collect(),
                guard,
                expr,
                guard_items,
                check_at,
            }
        })
        .collect();

    // ── parameterConstraints ──
    let known = |q: &str| -> Option<bool> {
        if variable.contains(q) {
            return None;
        }
        Some(fixed.get(q).copied().unwrap_or(false))
    };
    let entries = constraint_entries(elements, cfg_idx, &known);
    if entries.is_empty() {
        return out;
    }
    let key = |p: &crate::resolved_variability::ResolvedParam| format!("{}.{}", p.feature_qname, p.name);
    let params: HashMap<String, &crate::resolved_variability::ResolvedParam> = r.params.iter().map(|p| (key(p), p)).collect();
    let open: HashSet<String> = r.params.iter().filter(|p| p.open).map(key).collect();
    let alias = crate::variability::feature_id_to_qname(elements);
    // What each derived parameter reads (`Feature.param`, or a sibling by its bare name), and which
    // derived parameters an open one reaches.
    let reads: HashMap<String, Vec<String>> = r
        .params
        .iter()
        .filter_map(|p| {
            let src = p.derived_from.as_deref()?;
            let names = crate::expr::parse(src).map(|e| e.names()).unwrap_or_default();
            let sibling = |s: &str| params.contains_key(&format!("{}.{s}", p.feature_qname));
            let ins = names
                .iter()
                .filter_map(|n| crate::derived::input(&p.feature_qname, n, sibling))
                .map(|(f, n)| canon_param(&format!("{f}.{n}"), &alias))
                .collect();
            Some((key(p), ins))
        })
        .collect();
    let mut open_derived: HashSet<String> = HashSet::new();
    loop {
        let before = open_derived.len();
        for (d, ins) in &reads {
            if ins.iter().any(|i| open.contains(i) || open_derived.contains(i)) {
                open_derived.insert(d.clone());
            }
        }
        if open_derived.len() == before {
            break;
        }
    }
    let cfg = &elements[cfg_idx];
    let resolver = crate::resolver::Resolver::new(elements);
    let has_derived = !reads.is_empty();
    let derived_now: HashMap<String, f64> = if has_derived { crate::derived::numeric_values(elements, &resolver, cfg) } else { HashMap::new() };
    let num = |v: &Value| v.as_f64().or_else(|| v.as_i64().map(|i| i as f64));
    let point = |k: &str| -> Option<f64> {
        if open.contains(k) || open_derived.contains(k) {
            return None;
        }
        match params.get(k) {
            Some(p) if p.derived_from.is_some() => derived_now.get(k).copied(),
            Some(p) => p.value.as_ref().and_then(num),
            None => None,
        }
    };
    let range_of = |k: &str| -> (f64, f64) {
        let declared = params.get(k).and_then(|p| p.range).unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
        match ctx.effective_narrowing(cfg_idx, k) {
            Some(Narrow::Range(lo, hi)) => (declared.0.max(lo), declared.1.min(hi)),
            _ => declared,
        }
    };
    // The open parameters behind a reference (itself, or what an open derived one reads).
    let inputs_of = |k: &str| -> Vec<String> {
        let mut acc: Vec<String> = Vec::new();
        let mut stack = vec![k.to_string()];
        let mut seen = HashSet::new();
        while let Some(x) = stack.pop() {
            if !seen.insert(x.clone()) {
                continue;
            }
            if open.contains(&x) {
                acc.push(x);
            } else if open_derived.contains(&x) {
                stack.extend(reads.get(&x).cloned().unwrap_or_default());
            }
        }
        acc
    };

    for e in entries {
        if e.applies == Some(false) {
            continue;
        }
        let expr = e.state.expression.as_str();
        let mut refs = extract_param_paths(expr);
        refs.sort();
        refs.dedup();
        let open_refs: Vec<&String> = refs.iter().filter(|k| open.contains(*k) || open_derived.contains(*k)).collect();
        if open_refs.is_empty() && e.applies == Some(true) {
            continue; // nothing late-bound: `validate` judges it
        }
        // The open features that make `appliesWhen:` hold, when it is not yet decided.
        let mut example: Vec<(String, ExampleValue)> = Vec::new();
        if e.applies.is_none() {
            let aw = e
                .applies_when
                .as_deref()
                .and_then(|s| crate::variability::applies_when_expr(&Value::String(s.to_string())).ok().flatten())
                .map(|x| x.canonicalize(&|q: &str| crate::variability::canon_feature_ref(q, &alias)));
            if let Some(aw) = aw {
                let mut ops: Vec<String> = aw.operands().into_iter().filter(|q| variable.contains(q)).collect();
                ops.sort();
                ops.dedup();
                if ops.len() <= MAX_APPLIES_FEATURES {
                    let found = (0u32..(1u32 << ops.len())).find_map(|bits| {
                        let val = |q: &str| ops.iter().position(|o| o == q).map(|i| bits & (1 << (ops.len() - 1 - i)) != 0);
                        let holds = aw.eval_tri(&|q: &str| val(q).or_else(|| known(q)));
                        (holds == Some(true)).then(|| ops.iter().map(|q| (q.clone(), ExampleValue::Bool(val(q).unwrap_or(false)))).collect::<Vec<_>>())
                    });
                    match found {
                        Some(ex) => example = ex,
                        None => continue, // it can never apply
                    }
                }
            }
        }
        let interval = |k: &str| -> Option<(f64, f64)> {
            if open.contains(k) {
                return Some(range_of(k));
            }
            if open_derived.contains(k) {
                return Some((f64::NEG_INFINITY, f64::INFINITY));
            }
            point(k).map(|v| (v, v))
        };
        let tri = eval_constraint_tri(expr, &interval);
        if tri == Some(Tri::Satisfied) {
            continue; // holds for every value the open parameters can take
        }
        // Try the corners of the ranges of the open parameters it reads.
        let mut inputs: Vec<String> = refs.iter().flat_map(|k| inputs_of(k)).collect();
        inputs.sort();
        inputs.dedup();
        let corners: Vec<Vec<f64>> = inputs
            .iter()
            .map(|k| {
                let (lo, hi) = range_of(k);
                let mut c: Vec<f64> = [lo, hi].into_iter().filter(|x| x.is_finite()).collect();
                c.dedup();
                c
            })
            .collect();
        let mut witness: Option<Vec<(String, f64)>> = None;
        if inputs.len() <= MAX_CORNER_PARAMS && corners.iter().all(|c| !c.is_empty()) {
            let total: usize = corners.iter().map(Vec::len).product();
            for n in 0..total {
                // Mixed-radix counter, the first input most significant.
                let mut rest = n;
                let mut combo: Vec<(String, f64)> = vec![(String::new(), 0.0); inputs.len()];
                for (i, k) in inputs.iter().enumerate().rev() {
                    let c = &corners[i];
                    combo[i] = (k.clone(), c[rest % c.len()]);
                    rest /= c.len();
                }
                let values: HashMap<&str, f64> = combo.iter().map(|(k, v)| (k.as_str(), *v)).collect();
                let derived_here: HashMap<String, f64> = if refs.iter().any(|k| open_derived.contains(k)) {
                    let mut c = cfg.clone();
                    let mut b: Mapping = match c.frontmatter.effective_parameter_bindings() {
                        Some(Value::Mapping(m)) => m.clone(),
                        _ => Mapping::new(),
                    };
                    for (k, v) in &combo {
                        b.insert(Value::String(k.clone()), Value::from(*v));
                    }
                    let mut inh = c.frontmatter.inherited.as_deref().cloned().unwrap_or_default();
                    if c.frontmatter.inherited.is_none() {
                        inh.features = c.frontmatter.declared_feature_selections();
                    }
                    inh.parameter_bindings = Some(Value::Mapping(b));
                    c.frontmatter.inherited = Some(Box::new(inh));
                    crate::derived::numeric_values(elements, &resolver, &c)
                } else {
                    HashMap::new()
                };
                let value = |k: &str| values.get(k).copied().or_else(|| derived_here.get(k).copied()).or_else(|| point(k));
                if eval_constraint(expr, &value) == Some(false) {
                    witness = Some(combo);
                    break;
                }
            }
        }
        let status = match (&witness, tri) {
            (Some(_), _) | (None, Some(Tri::Violated)) => BreakStatus::Breakable,
            _ => BreakStatus::Unknown,
        };
        match (&witness, status) {
            (Some(w), _) => example.extend(w.iter().map(|(k, v)| (k.clone(), ExampleValue::Num(*v)))),
            (None, BreakStatus::Unknown) => example.clear(),
            _ => {}
        }
        example.sort_by(|a, b| a.0.cmp(&b.0));
        // The guard (ADR-SYS-GEN-003): the expression over the open items, under its `appliesWhen:`.
        let pctx = ParamCtx { open: &open, open_derived: &open_derived, params: &params, alias: &alias, point: &point };
        let body = crate::expr::parse(expr)
            .map_err(|x| format!("the expression does not parse: {x}"))
            .and_then(|parsed| crate::guards::from_expr(&parsed, &|n: &str| pctx.term(&canon_param(n, &alias), 0)))
            .and_then(|t| match t.pending {
                Some(_) => Err("a literal with a unit that nothing gives a unit to".to_string()),
                None => Ok(t.g),
            });
        let mut guard_items = inputs.clone();
        let gexpr = match (e.applies, e.applies_when.as_deref()) {
            (None, Some(aw)) => match crate::variability::applies_when_expr(&Value::String(aw.to_string())) {
                Ok(Some(aw)) => {
                    let aw = aw.canonicalize(&|q: &str| crate::variability::canon_feature_ref(q, &alias));
                    for q in aw.operands() {
                        terms.support(&q, &mut guard_items);
                    }
                    body.map(|b| crate::guards::G::Implies(Box::new(crate::guards::from_feature_expr(&aw, &|q| terms.term(q))), Box::new(b)))
                }
                _ => Err("the appliesWhen: does not parse".to_string()),
            },
            _ => body,
        }
        .map(crate::guards::G::simplify);
        guard_items.sort();
        guard_items.dedup();
        let check_at = check_at(&guard_items, &r, stage);
        out.push(Breakable {
            kind: "parameterConstraint",
            id: Some(e.state.id.clone()),
            label: e.state.expression.clone(),
            applies_when: e.applies_when.clone(),
            items: refs.clone(),
            severity: Some(if e.state.warning { "warning" } else { "error" }),
            status,
            example,
            guard: e.state.id.clone(),
            expr: gexpr,
            guard_items,
            check_at,
        });
    }
    out
}

/// [`breakable`] for Configuration `elements[cfg_idx]` at `stage` instead of its own `bindingStage:`
/// (`generate --stage`): the Configuration is judged as if staged there. `None`, or its own stage, is
/// [`breakable`] itself.
pub fn breakable_at(elements: &[RawElement], cfg_idx: usize, stage: Option<crate::binding_time::BindingTime>) -> Vec<Breakable> {
    let own = StageContext::new(elements).stage(cfg_idx);
    match stage {
        Some(st) if Some(st) != own => {
            let mut cand = elements.to_vec();
            cand[cfg_idx].frontmatter.binding_stage = Some(st.name());
            breakable(&cand, cfg_idx)
        }
        _ => breakable(elements, cfg_idx),
    }
}

/// How each feature reads in a guard: an open choice is a leaf, a mandatory member follows its parent, a
/// non-mandatory abstract feature with a variable child is the `or` of its children, and every other
/// feature is its decided value (the same definitions [`crate::feature_model::breakable_feature_rules`]
/// gives the solver).
struct Terms<'a> {
    by_q: HashMap<&'a str, &'a ResolvedFeature>,
    children: HashMap<&'a str, Vec<&'a str>>,
    variable: &'a HashSet<String>,
    fixed: &'a HashMap<String, bool>,
}

impl<'a> Terms<'a> {
    fn new(features: &'a [ResolvedFeature], variable: &'a HashSet<String>, fixed: &'a HashMap<String, bool>) -> Self {
        let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
        for f in features {
            if let Some(p) = f.parent.as_deref() {
                children.entry(p).or_default().push(f.qname.as_str());
            }
        }
        Terms { by_q: features.iter().map(|f| (f.qname.as_str(), f)).collect(), children, variable, fixed }
    }

    fn is_free(f: &ResolvedFeature) -> bool {
        f.open && !(f.mandatory && f.parent.is_some())
    }

    fn term(&self, q: &str) -> crate::guards::G {
        use crate::guards::G;
        match self.by_q.get(q) {
            Some(f) if Self::is_free(f) => G::Feature(q.to_string()),
            Some(f) if self.variable.contains(q) => match (&f.parent, f.mandatory) {
                (Some(p), true) => self.term(p),
                _ => G::Or(self.children.get(q).into_iter().flatten().map(|c| self.term(c)).collect()),
            },
            _ => G::Bool(self.fixed.get(q).copied().unwrap_or(false)),
        }
    }

    /// The open choices `q` reads, directly or through what it follows.
    fn support(&self, q: &str, out: &mut Vec<String>) {
        match self.by_q.get(q) {
            Some(f) if Self::is_free(f) => out.push(q.to_string()),
            Some(f) if self.variable.contains(q) => match (&f.parent, f.mandatory) {
                (Some(p), true) => self.support(p, out),
                _ => self.children.get(q).into_iter().flatten().for_each(|c| self.support(c, out)),
            },
            _ => {}
        }
    }
}

/// A feature rule as a guard tree: `parent` and `requires` an implication, `excludes` the negated
/// conjunction, `group` the group implying the cardinality of its children (as `params check` judges it:
/// `E217`/`E218` only for a selected group).
fn rule_expr(b: &crate::feature_model::OpenRuleBreak, t: &Terms, elements: &[RawElement]) -> crate::guards::G {
    use crate::guards::G;
    let owner = t.term(&b.owner);
    let target = || b.target.as_deref().map_or(G::Bool(false), |x| t.term(x));
    let g = match b.kind {
        "excludes" => G::Not(Box::new(G::And(vec![owner, target()]))),
        "group" => {
            let e = elements.iter().find(|e| e.qualified_name == b.owner && e.frontmatter.element_type == Some(ElementType::FeatureDef));
            let ch = b.features.get(1..).unwrap_or(&[]);
            let gk = e.and_then(|e| e.frontmatter.group_kind.as_deref()).unwrap_or("optional");
            let (lo, hi) = crate::feature_model::group_card(gk, e.and_then(|e| e.frontmatter.cardinality.as_deref()), ch.len());
            G::Implies(Box::new(owner), Box::new(G::Count(ch.iter().map(|c| t.term(c)).collect(), lo as u64, hi.map(|h| h as u64))))
        }
        _ => G::Implies(Box::new(owner), Box::new(target())),
    };
    g.simplify()
}

/// A parameter as a guard term: an open one is a leaf, an open derived one is its `derivedFrom:` expression
/// (each input in turn), and a closed one is its decided value.
struct ParamCtx<'a> {
    open: &'a HashSet<String>,
    open_derived: &'a HashSet<String>,
    params: &'a HashMap<String, &'a crate::resolved_variability::ResolvedParam>,
    alias: &'a HashMap<String, String>,
    point: &'a dyn Fn(&str) -> Option<f64>,
}

impl ParamCtx<'_> {
    fn term(&self, k: &str, depth: usize) -> Result<crate::guards::Typed, String> {
        use crate::guards::{Typed, G};
        let Some(p) = self.params.get(k) else { return Err(format!("`{k}` names no parameter")) };
        let unit = p.unit.clone();
        if self.open.contains(k) {
            return Ok(Typed::with_unit(G::Param(p.feature_qname.clone(), p.name.clone()), unit));
        }
        if self.open_derived.contains(k) {
            if depth > 16 {
                return Err(format!("the derived parameter `{k}` nests too deep"));
            }
            let src = p.derived_from.as_deref().unwrap_or_default();
            let parsed = crate::expr::parse(src).map_err(|e| format!("the derivedFrom of `{k}` does not parse: {e}"))?;
            let fq = p.feature_qname.as_str();
            let sibling = |s: &str| self.params.contains_key(&format!("{fq}.{s}"));
            let name = |n: &str| match crate::derived::input(fq, n, sibling) {
                Some((f, nn)) => self.term(&canon_param(&format!("{f}.{nn}"), self.alias), depth + 1),
                None => Err(format!("`{n}` in the derivedFrom of `{k}` names no parameter")),
            };
            let t = crate::guards::from_expr(&parsed, &name)?;
            if t.pending.is_some() {
                return Err(format!("a literal with a unit in the derivedFrom of `{k}`"));
            }
            return Ok(Typed::with_unit(t.g, unit.or(t.unit)));
        }
        match (self.point)(k) {
            Some(v) => Ok(Typed::with_unit(G::Num(v), unit)),
            None => Err(format!("the parameter `{k}` has no numeric value")),
        }
    }
}

/// The stages after `stage` (and `runtime` itself at `runtime`) at which one of `items` can still be
/// bound, from their windows, in vocabulary order.
fn check_at(items: &[String], r: &crate::resolved_variability::Resolved, stage: crate::binding_time::BindingTime) -> Vec<String> {
    use crate::binding_time::BindingTime;
    let vocab = crate::binding_time::active();
    let mut ranks: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    for it in items {
        let w = r
            .features
            .iter()
            .find(|f| f.qname == *it)
            .and_then(|f| f.window)
            .or_else(|| r.params.iter().find(|p| format!("{}.{}", p.feature_qname, p.name) == *it).and_then(|p| p.window));
        let Some(after) = w.and_then(|w| w.after(stage)) else { continue };
        for s in vocab.stages() {
            if let Some(bt) = BindingTime::parse(&s.name).filter(|bt| after.contains(*bt)) {
                ranks.insert(bt.rank());
            }
        }
    }
    ranks.into_iter().filter_map(|i| vocab.stages().get(i).map(|s| s.name.clone())).collect()
}

/// `W756` (opt-in, `[variability] residual_constraints = true`, `REQ-TRS-BT-041`): a staged
/// `Configuration` that is not `draft` and leaves at least one constraint its open choices can break
/// (or that cannot be decided) — the running system has to enforce it.
pub fn findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut out = Vec::new();
    for (i, cfg) in elements.iter().enumerate() {
        if cfg.frontmatter.element_type != Some(ElementType::Configuration) || cfg.frontmatter.status.as_deref() == Some("draft") {
            continue;
        }
        let b = breakable(elements, i);
        if b.is_empty() {
            continue;
        }
        let names: Vec<String> = b
            .iter()
            .map(|x| match (&x.id, x.status) {
                (Some(id), BreakStatus::Unknown) => format!("{id} (unknown)"),
                (Some(id), _) => id.clone(),
                (None, _) => x.label.clone(),
            })
            .collect();
        out.push(Finding {
            code: "W756",
            file: cfg.file_path.clone(),
            message: format!(
                "configuration '{}' leaves {} constraint(s) its open choices can break, which the running system has to enforce: {} — see `residual --config {}`",
                label(cfg),
                b.len(),
                names.join("; "),
                label(cfg)
            ),
            severity: Severity::Warning,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::undecided_toggles;

    #[test]
    fn undecided_marker_is_read_only_on_a_false_block_toggle() {
        let text = "# stage: compile\nfeatures:\n  FEAT-A: false  # undecided\n  FEAT-B: false  # CONF-X\n  FEAT-C: true  # undecided\n  'FEAT-D': false # undecided, chosen at load\n  FEAT-E: false\nparameters:\n  FEAT-A:\n    x: false  # undecided\n";
        let got = undecided_toggles(text);
        let mut got: Vec<&str> = got.iter().map(String::as_str).collect();
        got.sort();
        assert_eq!(got, vec!["FEAT-A", "FEAT-D"]);
        // JSON and flow mappings carry no comment: every toggle there is a decision.
        assert!(undecided_toggles("{\"features\": {\"FEAT-A\": false}, \"parameters\": {}}").is_empty());
        assert!(undecided_toggles("features: {FEAT-A: false}  # undecided\n").is_empty());
    }
}
