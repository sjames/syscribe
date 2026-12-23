//! The generator plugin interface as Rust types (`ADR-SYS-GEN-002`, `REQ-TRS-GENVAR-002`/`006`/`007`).
//!
//! [`GenerateRequest`] is what `generate` writes to a generator's stdin, [`GeneratorResponse`] what it
//! reads back. They are the single definition of the protocol: the JSON Schemas `syscribe schema
//! generator-request` / `generator-response` print are derived from them ([`request_schema`],
//! [`response_schema`]), so the published contract cannot drift from the code. A compatible change adds
//! an optional property; removing or retyping one, or changing what a value means, bumps
//! [`REQUEST_SCHEMA_VERSION`] / [`RESPONSE_SCHEMA_VERSION`].
//!
//! With a Configuration the request carries [`Variability`]: every feature, parameter and constraint with
//! its resolved state ([`crate::resolved_variability`]), so a generator formats values and never resolves
//! them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::binding_time::{BindingTime, BindingWindow};
use crate::element::RawElement;
use crate::feature_model::Tri;
use crate::resolved_variability::{resolve, FeatureState, Resolved};

/// The published `generator-request` schema's version (`syscribe schema`). 2.0 (GH #626): an own entry
/// that overrides an ancestor's decision is reported with `source: "override"` and an `overrides`
/// object, where 1.0 reported it as `own`. 2.1 (GH #620, `ADR-SYS-GEN-003`): `variability.guards[]`,
/// additive.
pub const REQUEST_SCHEMA_VERSION: &str = "2.1";

/// The published `generator-response` schema's version (`syscribe schema`).
pub const RESPONSE_SCHEMA_VERSION: &str = "1.0";

/// The request written to a generator's stdin.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(title = "Syscribe generator request", description = "The one JSON object `syscribe generate <alias>` writes to a generator plugin's stdin (ADR-SYS-GEN-001, ADR-SYS-GEN-002). Unknown properties may be added in later versions; ignore what you do not read.")]
pub struct GenerateRequest {
    /// The protocol version: 1. New optional keys keep it at 1.
    pub protocol_version: u32,
    /// The `[plugins.<alias>]` alias being run.
    pub alias: String,
    /// Absolute path of the model root.
    pub model_root: String,
    /// Absolute path of the output directory. Syscribe writes the files there; the plugin must not.
    pub out_dir: String,
    /// The `--config` Configuration, as given on the command line. Absent without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    /// The `schemaVersion` of the `export` element objects in `elements` (`syscribe spec export`).
    pub export_schema_version: String,
    /// The element objects of `syscribe export --resolved`, projected onto `config` when one is given.
    pub elements: Vec<serde_json::Value>,
    /// The Configuration's effective parameters, as `export --resolved --config` gives them. Absent without a Configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_parameters: Option<serde_json::Value>,
    /// The Configuration's whole resolved variability (REQ-TRS-GENVAR-002). Absent without a Configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variability: Option<Variability>,
    /// The `[plugins.<alias>.options]` table, converted to JSON and passed through unread (REQ-TRS-GENVAR-006). Absent when the table is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<serde_json::Map<String, serde_json::Value>>,
}

/// The resolved variability of a Configuration at a stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Variability {
    /// The Configuration's stable id (its qualified name when it has none).
    pub configuration: String,
    /// The Configuration's `derivedFrom:` ancestors (ids, else qualified names), nearest first.
    pub derived_from: Vec<String>,
    /// The stage the contract is taken at: `--stage`, else the Configuration's `bindingStage:`; null when neither names one (then nothing is undecided or open).
    pub stage: Option<String>,
    /// The effective binding-stage vocabulary, earliest first.
    pub stages: Vec<StageInfo>,
    /// `blake3:<hex>` of this object without `contractHash` itself: it changes exactly when the contract does.
    pub contract_hash: String,
    /// One entry per `FeatureDef`, sorted by `id` (the qualified name when there is none). Nothing is filtered.
    pub features: Vec<VariabilityFeature>,
    /// One entry per declared parameter, sorted by owning feature, then name. Nothing is filtered.
    pub parameters: Vec<VariabilityParameter>,
    /// One entry per well-formed `parameterConstraints:` entry, sorted by id.
    pub constraints: Vec<VariabilityConstraint>,
    /// The rules the items still open at `stage` can break, which the running system has to check (ADR-SYS-GEN-003, REQ-TRS-BT-050): the feature rules first, then the `parameterConstraints:` entries by id, exactly as `residual --json` lists them in `breakable[]`. Omitted when empty, so the `contractHash` of a Configuration with no open rule is unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<Guard>,
}

/// One rule the open items can break (ADR-SYS-GEN-003 decision 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Guard {
    /// Stable id: the `parameterConstraints:` id, or for a feature rule `rule:<kind>:<FEAT-id>[:<FEAT-id>]` (the child then the parent of a `parent` rule, the group of a `group` rule, the declaring then the named feature of `requires`/`excludes`). `params check --json` names the same id in the `guard` key of its findings.
    pub id: String,
    /// The kind of rule.
    pub kind: GuardKind,
    /// `error` for a feature rule; the constraint's `severity`.
    pub severity: Severity,
    /// `breakable` (a breaking example exists) or `unknown` (neither proved safe nor broken). A rule proved safe is not listed.
    pub status: GuardStatus,
    /// Every open feature (qualified name) and parameter (`<feature qualified name>.<parameter>`) the rule reads, the features of its `appliesWhen:` included, sorted.
    pub items: Vec<String>,
    /// The stages after the contract's stage (and `runtime` itself at `runtime`) at which one of `items` can still be bound, in vocabulary order: where the check belongs (the loader, every runtime change, or both).
    pub check_at: Vec<String>,
    /// The rule as a normalised expression over the open items (closed items substituted and simplified, `appliesWhen:` as the antecedent of `implies`, derived parameters inlined, numeric literals in the declared unit of the parameter they are compared with). True when the rule holds. Null when the rule cannot be expressed in the node set; `reason` says why.
    pub expr: Option<GuardExpr>,
    /// Why `expr` is null (a function or calculation call, `if … then … else`, a unit that cannot be converted, …); omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// One breaking assignment of open items, as `residual` gives it; empty when the status is `unknown`.
    pub example: Vec<GuardExample>,
}

/// The kind of rule a guard checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum GuardKind {
    /// A selected feature needs its parent.
    Parent,
    /// A selected `alternative`/`or` group selects a number of its children inside its cardinality.
    Group,
    /// `requires:`.
    Requires,
    /// `excludes:`.
    Excludes,
    /// A `parameterConstraints:` entry.
    ParameterConstraint,
}

/// Whether a guard's rule was shown breakable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum GuardStatus {
    /// Some values of the open items break it; `example` is one.
    Breakable,
    /// Neither proved safe nor shown breakable.
    Unknown,
}

/// One value of a guard's breaking example.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GuardExample {
    /// The item (as in `items`).
    pub item: String,
    /// Its value: a boolean for a feature, a number for a parameter.
    pub value: serde_json::Value,
}

/// A guard expression: one of a closed set of JSON nodes (ADR-SYS-GEN-003 decision 3). Booleans: `feature`, `lit` (boolean), `not`, `and`, `or`, `implies`, `count`, `cmp`; numbers: `param`, `lit` (number), `arith`, `neg`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum GuardExpr {
    Feature(FeatureNode),
    Param(ParamNode),
    Lit(LitNode),
    Not(NotNode),
    And(AndNode),
    Or(OrNode),
    Implies(ImpliesNode),
    Count(CountNode),
    Cmp(CmpNode),
    Arith(ArithNode),
    Neg(NegNode),
}

/// Whether a feature is selected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeatureNode {
    /// The feature's `FEAT-*` id (its qualified name when it has none): the key of the values file's `features:`.
    pub feature: String,
}

/// A parameter's value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParamNode {
    /// The parameter: the values file's `parameters.<feature>.<name>`.
    pub param: ParamRef,
}

/// A parameter, as the values file keys it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ParamRef {
    /// The owning feature's `FEAT-*` id (its qualified name when it has none).
    pub feature: String,
    /// The parameter name.
    pub name: String,
}

/// A literal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LitNode {
    /// A boolean or a number (in the declared unit of the parameter it is compared with).
    pub lit: GuardLit,
}

/// A literal value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum GuardLit {
    Bool(bool),
    Num(serde_json::Number),
}

/// Negation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NotNode {
    /// The negated expression.
    pub not: Box<GuardExpr>,
}

/// Conjunction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AndNode {
    /// True when every member is.
    pub and: Vec<GuardExpr>,
}

/// Disjunction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OrNode {
    /// True when some member is.
    pub or: Vec<GuardExpr>,
}

/// Implication.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImpliesNode {
    /// `[a, b]`: false only when `a` is true and `b` false.
    #[schemars(length(min = 2, max = 2))]
    pub implies: Vec<GuardExpr>,
}

/// Cardinality.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CountNode {
    /// The members counted.
    pub count: Vec<GuardExpr>,
    /// True when at least this many members are true…
    pub min: u64,
    /// …and at most this many (null: no upper bound).
    pub max: Option<u64>,
}

/// A comparison of two numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CmpNode {
    /// The operator; `==`/`!=` compare within `f64::EPSILON`, as `params check` does.
    pub cmp: CmpOp,
    /// The two operands.
    #[schemars(length(min = 2, max = 2))]
    pub args: Vec<GuardExpr>,
}

/// A comparison operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum CmpOp {
    #[serde(rename = "<")]
    Lt,
    #[serde(rename = "<=")]
    Le,
    #[serde(rename = "==")]
    Eq,
    #[serde(rename = "!=")]
    Ne,
    #[serde(rename = ">=")]
    Ge,
    #[serde(rename = ">")]
    Gt,
}

/// Arithmetic on two numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArithNode {
    /// The operator.
    pub arith: ArithOp,
    /// The two operands.
    #[schemars(length(min = 2, max = 2))]
    pub args: Vec<GuardExpr>,
}

/// An arithmetic operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ArithOp {
    #[serde(rename = "+")]
    Add,
    #[serde(rename = "-")]
    Sub,
    #[serde(rename = "*")]
    Mul,
    #[serde(rename = "/")]
    Div,
}

/// Arithmetic negation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NegNode {
    /// The negated number.
    pub neg: Box<GuardExpr>,
}

/// One stage of the vocabulary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StageInfo {
    /// The stage name.
    pub name: String,
    /// What happens at this stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Who resolves values at this stage (`system` for `runtime`), when declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binder: Option<String>,
}

/// A binding window: the earliest and latest stage at which the item may be bound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Window {
    /// The earliest stage (`bindingTime:`).
    pub earliest: String,
    /// The latest stage (`latestBindingTime:`, else `bindingTime:`).
    pub latest: String,
}

/// An inclusive numeric range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Range {
    /// Lower bound (inclusive).
    pub min: f64,
    /// Upper bound (inclusive).
    pub max: f64,
}

/// A feature's resolved selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Selected by the effective selection.
    Selected,
    /// Not selected, and no later stage can change that (unless the feature is `open`).
    Deselected,
    /// No Configuration has decided it and a later stage can (REQ-TRS-GENVAR-003).
    Undecided,
}

/// Where a decision came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum SourceKind {
    /// The Configuration itself.
    Own,
    /// The Configuration itself (named in `decidedBy`), replacing the different value that the nearest `derivedFrom:` ancestor authoring the key gave it; `overrides` names that ancestor and its value (GH #626, ADR-SYS-CFGVAL-003).
    Override,
    /// A `derivedFrom:` ancestor (named in `decidedBy`).
    Inherited,
    /// A `subConfigurations:` tier.
    SubConfiguration,
    /// Propagated from the parameter whose `drives:` names this one (ADR-SYS-HPLE-002); `decidedBy` and `stage` are those of the binding of the driver, which closes this one when made before `runtime`.
    Drives,
    /// Propagated from the parameter named by the deprecated `bindTo:`; `decidedBy` and `stage` are those of the binding of that parameter, which closes this one when made before `runtime`.
    BindTo,
    /// Computed from the parameter's `derivedFrom:` expression.
    Derived,
    /// The parameter's fixed `value:`.
    Fixed,
    /// The parameter's `default:`.
    Default,
    /// The parameter's `fallback:`.
    Fallback,
    /// An abstract feature, selected when one of its concrete features is.
    Abstract,
    /// A mandatory feature no Configuration names: it takes its parent's state, and is selected at a root.
    Mandatory,
    /// A feature no Configuration names, selected because a selected child is below it; `decidedBy` and `stage` are those of that child.
    Implied,
}

impl SourceKind {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "own" => Self::Own,
            "override" => Self::Override,
            "inherited" => Self::Inherited,
            "subConfiguration" => Self::SubConfiguration,
            "drives" => Self::Drives,
            "bindTo" => Self::BindTo,
            "derived" => Self::Derived,
            "fixed" => Self::Fixed,
            "default" => Self::Default,
            "fallback" => Self::Fallback,
            "abstract" => Self::Abstract,
            "mandatory" => Self::Mandatory,
            "implied" => Self::Implied,
            _ => return None,
        })
    }
}

/// The decision an `override` replaced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Overridden {
    /// The nearest `derivedFrom:` ancestor that authors the key (its id, else its qualified name).
    pub from: String,
    /// That ancestor's value: a boolean for a feature selection, the bound value for a parameter.
    pub was: serde_json::Value,
}

/// One `FeatureDef`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VariabilityFeature {
    /// The stable `FEAT-*` id; null when the feature has none.
    pub id: Option<String>,
    /// The feature's qualified name (`Features::Telemetry`).
    pub qualified_name: String,
    /// The display name (`name:`, else the last qualified-name segment); for a parameter, its declared name.
    pub name: String,
    /// The feature's Markdown body.
    pub description: String,
    /// `extRef:` entries (an issue or tracker reference), in order.
    pub ext_ref: Vec<String>,
    /// The parent feature's qualified name; null for a root.
    pub parent: Option<String>,
    /// How this feature's children are grouped: `optional`, `alternative` or `or`.
    pub group_kind: String,
    /// A mandatory member of its parent's selection.
    pub mandatory: bool,
    /// `isAbstract: true`: selected when one of its concrete features is; never a choice.
    pub is_abstract: bool,
    /// Qualified names of the features it `requires:`.
    pub requires: Vec<String>,
    /// Qualified names of the features it `excludes:`.
    pub excludes: Vec<String>,
    /// The binding window; null when the feature declares none (outside binding-time analysis, never open).
    pub window: Option<Window>,
    /// `selected`, `deselected` or `undecided` (no Configuration in the chain decides it and a later stage still can).
    pub state: State,
    /// A later stage, or the running system, may still change the selection. A selection made by a `runtime`-stage Configuration is an initial value and stays open.
    pub open: bool,
    /// Where the selection came from; null when nothing decided it.
    pub source: Option<SourceKind>,
    /// The Configuration that decided it (`own`, `override` and `inherited`; for `implied`, the one that decided the child).
    pub decided_by: Option<String>,
    /// The `bindingStage:` of that Configuration.
    pub stage: Option<String>,
    /// For `source: override`, the ancestor's decision it replaced; omitted otherwise, so a model with no override keeps its `contractHash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrides: Option<Overridden>,
    /// The inline entries (`Elem.path`) whose `appliesWhen:`, or an enclosing entry's, names this feature: the
    /// feature decides whether they exist (GH #612). Omitted when there are none, so a model without gated entries
    /// keeps its `contractHash`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gates: Vec<String>,
    /// The earliest realisation stage (`realisedAt:`, or the build stage of a build variable) among the consumers of
    /// this feature present in the Configuration: the latest stage at which every one of them can still accept the
    /// decision (GH #616, `ADR-SYS-BT-003`). Omitted when no consumer states one, so a model without realisations
    /// keeps its `contractHash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_accepted: Option<String>,
    /// The feature's lifecycle when it is not `active` (`ADR-SYS-FEATLIFE-001` decision 6): its `status`
    /// (`proposed`, `deprecated` or `retired`) and the qualified names its `replacedBy:` names. Omitted for an
    /// active feature, so a model without lifecycle fields keeps its `contractHash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifecycle: Option<FeatureLifecycle>,
}

/// The lifecycle of a feature that is not `active` (`ADR-SYS-FEATLIFE-001`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct FeatureLifecycle {
    /// `proposed`, `deprecated` or `retired`.
    pub status: String,
    /// The qualified names of the features `replacedBy:` names, in the order written; empty when it names none.
    pub replaced_by: Vec<String>,
}

/// One declared parameter of a `FeatureDef`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VariabilityParameter {
    /// The owning feature's `FEAT-*` id, else its qualified name.
    pub feature: String,
    /// The owning feature's qualified name.
    pub feature_qualified_name: String,
    /// The display name (`name:`, else the last qualified-name segment); for a parameter, its declared name.
    pub name: String,
    /// The declared type, e.g. `ScalarValues::Real`; empty when undeclared.
    #[serde(rename = "type")]
    pub ty: String,
    /// The declared unit, e.g. `Hz`.
    pub unit: Option<String>,
    /// The declared `range:`.
    pub range: Option<Range>,
    /// The declared `enumValues:`.
    pub enum_values: Option<Vec<String>>,
    /// `isArray: true`: the value is a list.
    pub is_array: bool,
    /// The declared `default:`.
    pub default: Option<serde_json::Value>,
    /// The declared `fallback:` — the safe value when a late binding is missing or invalid.
    pub fallback: Option<serde_json::Value>,
    /// `isRequired: true` and not fixed.
    pub required: bool,
    /// `isFixed: true` or a fixed `value:`.
    pub fixed: bool,
    /// The `derivedFrom:` expression of a derived parameter.
    pub derived_from: Option<String>,
    /// The binding window; null when the parameter declares none.
    pub window: Option<Window>,
    /// The effective value: a binding of the chain, the fixed value, the derived value, the driver's value (`drives:`, or a deprecated `bindTo:`), the default, then the fallback. Null when nothing supplies one, and for a parameter of a deselected feature that is not open.
    pub value: Option<serde_json::Value>,
    /// A later stage, or the running system, may still change the value.
    pub open: bool,
    /// Where the value came from; null when there is none.
    pub source: Option<SourceKind>,
    /// The Configuration that bound it (`own`, `override` and `inherited`; for `drives` and `bindTo`, the one that bound the driver).
    pub decided_by: Option<String>,
    /// The `bindingStage:` of that Configuration.
    pub stage: Option<String>,
    /// For `source: override`, the ancestor's binding it replaced; omitted otherwise, so a model with no override keeps its `contractHash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrides: Option<Overridden>,
    /// Elements or source files that read the parameter (`consumedBy:`).
    pub consumed_by: Vec<String>,
    /// The entries bound to the parameter: `Elem.path` for a `features:` entry, the qualified name for an `Attribute`
    /// or `AttributeDef` bound by its own value (GH #612). `consumedBy` keeps the elements. Omitted when there are
    /// none, so a model without bound entries keeps its `contractHash`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumed_by_entries: Vec<String>,
    /// The earliest realisation stage (`realisedAt:`, or the build stage of a `buildVar:`) among the consumers of this
    /// parameter present in the Configuration (GH #616, `ADR-SYS-BT-003`). Omitted when no consumer states one, so a
    /// model without realisations keeps its `contractHash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_accepted: Option<String>,
}

/// A constraint's state for this Configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ConstraintStateName {
    /// Holds whatever the open items become (also: it does not apply).
    Satisfied,
    /// Fails whatever the open items become.
    Violated,
    /// Depends on what is still open.
    Undetermined,
}

/// A constraint's severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// One `parameterConstraints:` entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct VariabilityConstraint {
    /// The constraint's `id:` (`(unnamed)` when it has none).
    pub id: String,
    /// The constraint's expression over parameter references.
    pub expression: String,
    /// The `appliesWhen:` feature expression as written (a list joined with `and`); null when absent.
    pub applies_when: Option<String>,
    /// Whether `appliesWhen:` holds; null while it reads an undecided feature.
    pub applies: Option<bool>,
    /// `error` (a violation is `E221`) or `warning` (`W025`).
    pub severity: Severity,
    /// As `residual` reports it; `satisfied` when the constraint does not apply.
    pub state: ConstraintStateName,
    /// Parameter references with no value yet.
    pub open: Vec<String>,
}

/// A generator's stdout.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Syscribe generator response", description = "The one JSON object a generator plugin writes to its stdout (ADR-SYS-GEN-001). Unknown properties are rejected.")]
pub struct GeneratorResponse {
    /// The files to write; may be empty.
    pub files: Vec<ResponseFile>,
    /// Printed as `generator '<alias>': …`; never fails the run.
    #[serde(default)]
    pub diagnostics: Vec<Diagnostic>,
}

/// One file a generator returns.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResponseFile {
    /// Relative to the output directory, `/`-separated, with no `.`, `..` or empty segment.
    pub path: String,
    /// The whole file.
    pub content: String,
    /// The elements (id or qualified name) the file was generated from; each must name an element that was sent.
    #[serde(default)]
    pub sources: Vec<String>,
}

/// A diagnostic: a message, or an object with a `message` and any other properties.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Diagnostic {
    Text(String),
    Structured(StructuredDiagnostic),
    /// Accepted for compatibility (printed as JSON); not part of the published contract.
    #[schemars(skip)]
    Other(serde_json::Value),
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct StructuredDiagnostic {
    pub message: String,
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

impl Diagnostic {
    /// The line printed for it.
    pub fn text(&self) -> String {
        match self {
            Diagnostic::Text(s) => s.clone(),
            Diagnostic::Structured(d) => d.message.clone(),
            Diagnostic::Other(v) => v.to_string(),
        }
    }
}

fn schema_text(mut schema: schemars::Schema, id: &str, version: &str) -> String {
    if let Some(o) = schema.as_object_mut() {
        o.insert("$id".into(), format!("https://syscribe.dev/schemas/{id}.schema.json").into());
        o.insert("x-syscribe-schemaVersion".into(), version.into());
    }
    let mut t = serde_json::to_string_pretty(&schema).unwrap_or_default();
    t.push('\n');
    t
}

/// `syscribe schema generator-request`: JSON Schema (draft 2020-12) of [`GenerateRequest`], as Syscribe
/// serialises it: a property that is always written is `required` (a nullable one stays nullable).
pub fn request_schema() -> String {
    let generator = schemars::generate::SchemaSettings::draft2020_12().for_serialize().into_generator();
    schema_text(generator.into_root_schema_for::<GenerateRequest>(), "generator-request", REQUEST_SCHEMA_VERSION)
}

/// `syscribe schema generator-response`: JSON Schema (draft 2020-12) of [`GeneratorResponse`].
pub fn response_schema() -> String {
    schema_text(schemars::schema_for!(GeneratorResponse), "generator-response", RESPONSE_SCHEMA_VERSION)
}

fn window(w: &Option<BindingWindow>) -> Option<Window> {
    w.map(|w| Window { earliest: w.earliest.name(), latest: w.latest.name() })
}

fn overridden(d: &crate::resolved_variability::Decision) -> Option<Overridden> {
    d.overrides.as_ref().map(|(from, was)| Overridden { from: from.clone(), was: json(was) })
}

fn json(v: &serde_yaml::Value) -> serde_json::Value {
    serde_json::to_value(v).unwrap_or(serde_json::Value::Null)
}

/// The `variability` object of Configuration `elements[cfg_idx]` at `stage` (`None`: its own
/// `bindingStage:`).
pub fn variability(elements: &[RawElement], cfg_idx: usize, stage: Option<BindingTime>) -> Variability {
    let stage = stage.or_else(|| crate::staging::stage_of(&elements[cfg_idx]).ok().flatten());
    let mut v = from_resolved(&resolve(elements, cfg_idx, stage));
    // GH #616 (REQ-TRS-BT-049 #contract): what the realisations present in the Configuration still accept.
    let la = crate::realisation::latest_accepted(elements, cfg_idx, stage);
    if !la.is_empty() {
        for f in v.features.iter_mut() {
            f.latest_accepted = la.get(&f.qualified_name).map(|s| s.name());
        }
        for p in v.parameters.iter_mut() {
            p.latest_accepted = la.get(&format!("{}.{}", p.feature_qualified_name, p.name)).map(|s| s.name());
        }
    }
    // GH #620 (ADR-SYS-GEN-003, REQ-TRS-BT-050): the rules the open items can break, as `residual` lists them.
    v.guards = guards(elements, cfg_idx, stage);
    if !la.is_empty() || !v.guards.is_empty() {
        v.contract_hash = contract_hash(&v);
    }
    v
}

/// `blake3:<hex>` of a contract serialized with an empty `contractHash`: the value `contractHash` carries.
pub fn contract_hash(v: &Variability) -> String {
    let mut v = v.clone();
    v.contract_hash = String::new();
    let text = serde_json::to_string(&v).unwrap_or_default();
    format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex())
}

/// The guards of Configuration `elements[cfg_idx]` at `stage`: [`crate::late_bound::breakable_at`] in wire form.
pub fn guards(elements: &[RawElement], cfg_idx: usize, stage: Option<BindingTime>) -> Vec<Guard> {
    let b = crate::late_bound::breakable_at(elements, cfg_idx, stage);
    if b.is_empty() {
        return Vec::new();
    }
    let ids = crate::guards::feature_ids(elements);
    let id_of = |q: &str| ids.get(q).cloned().unwrap_or_else(|| q.to_string());
    b.iter().filter_map(|b| serde_json::from_value(b.guard_json(&id_of)).ok()).collect()
}

/// The wire form of a resolved contract.
pub fn from_resolved(r: &Resolved) -> Variability {
    let stages = crate::binding_time::active()
        .stages()
        .iter()
        .map(|s| StageInfo { name: s.name.clone(), description: s.description.clone(), binder: s.binder.clone() })
        .collect();
    let state = |s: FeatureState| match s {
        FeatureState::Selected => State::Selected,
        FeatureState::Deselected => State::Deselected,
        FeatureState::Undecided => State::Undecided,
    };
    let features = r
        .features
        .iter()
        .map(|f| VariabilityFeature {
            id: f.id.clone(),
            qualified_name: f.qname.clone(),
            name: f.name.clone(),
            description: f.description.clone(),
            ext_ref: f.ext_ref.clone(),
            parent: f.parent.clone(),
            group_kind: f.group_kind.clone(),
            mandatory: f.mandatory,
            is_abstract: f.is_abstract,
            requires: f.requires.clone(),
            excludes: f.excludes.clone(),
            window: window(&f.window),
            state: state(f.state),
            open: f.open,
            source: f.decision.as_ref().and_then(|d| SourceKind::parse(&d.source)),
            decided_by: f.decision.as_ref().and_then(|d| d.by.clone()),
            stage: f.decision.as_ref().and_then(|d| d.stage.clone()),
            overrides: f.decision.as_ref().and_then(overridden),
            gates: f.gates.clone(),
            latest_accepted: None,
            lifecycle: f.lifecycle.as_ref().map(|(status, replaced_by)| FeatureLifecycle { status: status.clone(), replaced_by: replaced_by.clone() }),
        })
        .collect();
    let parameters = r
        .params
        .iter()
        .map(|p| VariabilityParameter {
            feature: p.feature.clone(),
            feature_qualified_name: p.feature_qname.clone(),
            name: p.name.clone(),
            ty: p.ty.clone(),
            unit: p.unit.clone(),
            range: p.range.map(|(min, max)| Range { min, max }),
            enum_values: p.enum_values.clone(),
            is_array: p.is_array,
            default: p.default.as_ref().map(json),
            fallback: p.fallback.as_ref().map(json),
            required: p.required,
            fixed: p.fixed,
            derived_from: p.derived_from.clone(),
            window: window(&p.window),
            value: p.value.as_ref().map(json),
            open: p.open,
            source: p.decision.as_ref().and_then(|d| SourceKind::parse(&d.source)),
            decided_by: p.decision.as_ref().and_then(|d| d.by.clone()),
            stage: p.decision.as_ref().and_then(|d| d.stage.clone()),
            overrides: p.decision.as_ref().and_then(overridden),
            consumed_by: p.consumed_by.clone(),
            consumed_by_entries: p.consumed_by_entries.clone(),
            latest_accepted: None,
        })
        .collect();
    let constraints = r
        .constraints
        .iter()
        .map(|c| VariabilityConstraint {
            id: c.id.clone(),
            expression: c.expression.clone(),
            applies_when: c.applies_when.clone(),
            applies: c.applies,
            severity: if c.warning { Severity::Warning } else { Severity::Error },
            state: match c.state {
                Tri::Satisfied => ConstraintStateName::Satisfied,
                Tri::Violated => ConstraintStateName::Violated,
                Tri::Undetermined => ConstraintStateName::Undetermined,
            },
            open: c.open.clone(),
        })
        .collect();
    let mut v = Variability {
        configuration: r.configuration.clone(),
        derived_from: r.derived_from.clone(),
        stage: r.stage.map(|s| s.name()),
        stages,
        contract_hash: String::new(),
        features,
        parameters,
        constraints,
        guards: Vec::new(),
    };
    v.contract_hash = contract_hash(&v);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schemas_are_2020_12_and_describe_every_variability_field() {
        let req: serde_json::Value = serde_json::from_str(&request_schema()).unwrap();
        assert_eq!(req["$schema"], "https://json-schema.org/draft/2020-12/schema");
        let defs = req["$defs"].as_object().unwrap();
        for def in ["Variability", "VariabilityFeature", "VariabilityParameter", "VariabilityConstraint", "Guard"] {
            let props = defs[def]["properties"].as_object().unwrap_or_else(|| panic!("{def}"));
            assert!(!props.is_empty());
            for (k, p) in props {
                let described = p.get("description").is_some() || p.get("$ref").is_some() || p.get("anyOf").is_some();
                assert!(described, "{def}.{k} has no description: {p}");
            }
        }
        let resp: serde_json::Value = serde_json::from_str(&response_schema()).unwrap();
        assert_eq!(resp["required"], serde_json::json!(["files"]));
        assert_eq!(resp["additionalProperties"], false);
    }

    #[test]
    fn diagnostics_stay_lenient() {
        let r: GeneratorResponse = serde_json::from_str(r#"{"files":[],"diagnostics":["a",{"message":"b","x":1},{"no":"message"},3]}"#).unwrap();
        assert_eq!(r.diagnostics.iter().map(Diagnostic::text).collect::<Vec<_>>(), ["a", "b", r#"{"no":"message"}"#, "3"]);
    }
}
