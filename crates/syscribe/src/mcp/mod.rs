//! `syscribe mcp` — a Model Context Protocol server over stdio.
//!
//! Exposes a curated set of read tools and guarded-write tools over an in-memory
//! [`McpStore`], plus the format spec as resources and the authoring prompt.

mod lifecycle;
mod memory;
mod store;
mod toolset;
pub(crate) mod util;
pub(crate) mod variability;
mod watch;
mod write;

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use petgraph::graph::NodeIndex;
use petgraph::visit::EdgeRef;
use petgraph::Direction;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    AnnotateAble, CallToolRequestParams, CallToolResult, CompleteRequestParams, CompleteResult,
    CompletionInfo, Content, GetPromptRequestParams, GetPromptResult, Implementation,
    ListPromptsResult, ListResourceTemplatesResult, ListResourcesResult, ListToolsResult,
    LoggingLevel, LoggingMessageNotificationParam, PaginatedRequestParams, Prompt, PromptArgument,
    PromptMessage, PromptMessageRole, RawResource, RawResourceTemplate, ReadResourceRequestParams,
    ReadResourceResult, Reference, ResourceContents, ServerCapabilities, ServerInfo,
    SetLevelRequestParams,
};
use rmcp::service::RequestContext;
use rmcp::{
    tool, tool_handler, tool_router, ErrorData, Peer, RoleServer, ServerHandler, ServiceExt,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tokio::sync::RwLock;

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::graph::{children_of, EdgeKind};
use syscribe_model::mutate::{plan_create_in, write_confined};
use syscribe_model::resolver::{Resolver, STABLE_ID_KINDS};
use syscribe_model::validator::validate_with_config;
use syscribe_model::walker::walk_model;

use crate::lint_docs::lint_docs_findings;
use crate::matrix::matrix_json;
use crate::mv;
use crate::query::{fuzzy_score, next_id_value, tc_verdict, type_label, TcVerdict};
use crate::spec;
use syscribe_model::results::{FnVerdict, ResultsData};
use store::McpStore;
use util::{elem_detail, elem_summary, finding_json, rel_file, severity_str, with_imported};
use write::{guarded_write, refuse};

/// Schema for a free-form frontmatter map. `serde_json::Value` makes schemars
/// emit the boolean schema `true` ("any"), which strict MCP clients (zod) reject
/// as an invalid property schema; emit a plain `{"type":"object"}` instead.
fn fields_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "object",
        "description": "Frontmatter fields, key -> value."
    })
}

/// Schema for a free-form object argument (REQ-TRS-MCP-043): `{"type":"object"}`, not the
/// boolean schema `serde_json::Value` would get.
fn object_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "object" })
}

fn default_true() -> bool {
    true
}

// ── Tool parameter structs ──────────────────────────────────────────────────

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct GetElementArgs {
    r#ref: String,
    #[serde(default)]
    detail: bool,
    #[serde(default)]
    #[allow(dead_code)]
    fields: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SearchArgs {
    query: Option<String>,
    r#type: Option<String>,
    status: Option<String>,
    domain: Option<String>,
    /// Custom-field or stereotype predicate: `custom.k=v`, `meta.Def.key>=2` (CLI --where).
    r#where: Option<String>,
    /// Stereotype clauses (CLI --metadata): all must hold; `A,B` is either; `!A` negates.
    metadata: Option<Vec<String>>,
    limit: Option<u32>,
    offset: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ListByTypeArgs {
    r#type: String,
    /// Predicate, as for `search`.
    r#where: Option<String>,
    /// Stereotype clauses, as for `search`.
    metadata: Option<Vec<String>>,
    limit: Option<u32>,
    offset: Option<u32>,
    #[schemars(description = toolset::D_REPOS)]
    repos: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct MetaArgs {
    /// Stereotype (qualified name or last segment); omit for every stereotype.
    def: Option<String>,
    /// Group the elements by this tagged value.
    group_by: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct GatesArgs {}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TreeArgs {
    r#ref: Option<String>,
    depth: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct NeighborsArgs {
    r#ref: String,
    edges: Option<Vec<String>>,
    direction: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct GraphQueryArgs {
    from: String,
    #[allow(dead_code)]
    to: Option<String>,
    edges: Option<Vec<String>>,
    direction: Option<String>,
    depth: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TraceArgs {
    r#ref: String,
    /// "verification" (default) | "derivation" | "all".
    kind: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ImpactArgs {
    /// Element to start from; omit with `files`/`since`.
    r#ref: Option<String>,
    /// downstream (default) | upstream | both (default with files/since).
    direction: Option<String>,
    /// Hops (default 2 with files/since).
    depth: Option<u32>,
    edges: Option<Vec<String>>,
    /// Start from these changed files (repository- or cwd-relative) instead of `ref`.
    files: Option<Vec<String>>,
    /// Start from the files changed since this git revision.
    since: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ValidateArgs {
    file: Option<String>,
    severity: Option<String>,
    limit: Option<u32>,
    /// Git revision: only findings absent there (the rest counted as `preexisting`).
    new_since: Option<String>,
    /// YYYY-MM-DD: adds due-date codes.
    #[serde(rename = "asOf")]
    as_of: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct QuestionsArgs {
    /// Only `open` questions.
    open: Option<bool>,
    /// `open` | `answered` | `deferred`.
    status: Option<String>,
    /// Only this PlanningItem's questions.
    item: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ContextArgs {
    /// The element (id or qualified name).
    element: String,
    /// Link hops in each direction (default 1).
    depth: Option<u32>,
    /// Upper bound on the result in bytes (default 16000, min 1024).
    max_bytes: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct PropagateArgs {
    /// Seed the choices from this Configuration.
    from: Option<String>,
    /// Explicit choices, feature -> selected; overrides `from`.
    select: Option<std::collections::BTreeMap<String, bool>>,
    /// Only the choices still open at this binding stage.
    stage: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ExplainFeatureArgs {
    /// Feature (qualified name or FEAT id).
    feature: String,
    /// Seed the choices from this Configuration.
    from: Option<String>,
    /// Explicit choices, feature -> selected; overrides `from`.
    select: Option<std::collections::BTreeMap<String, bool>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ChildrenArgs {
    /// The node to expand (qualified name or id); omit for the root of the view.
    of: Option<String>,
    /// `containment` (default) or `configurations` (derivedFrom/subConfigurations tree).
    view: Option<String>,
    offset: Option<u32>,
    limit: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ChangeImpactArgs {
    /// Element to edit (qualified name or id).
    element: String,
    /// Frontmatter fields to set (null removes a key).
    #[serde(default)]
    #[schemars(schema_with = "object_schema")]
    set: Option<serde_json::Value>,
    /// Edit one entry of the element's `parameters:` list.
    parameter: Option<ChangeImpactParameter>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ChangeImpactParameter {
    /// Parameter name.
    name: String,
    /// Fields to set on that parameter entry.
    #[schemars(schema_with = "object_schema")]
    set: serde_json::Value,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ScaffoldArgs {
    /// `feature`, `configuration` or `parameter`.
    kind: String,
    /// The new feature's name, CONF-* id or parameter name.
    name: String,
    /// feature: parent package or group feature; configuration: package; parameter: its feature.
    under: Option<String>,
    /// feature: groupKind of its children (optional | alternative | or).
    group: Option<String>,
    mandatory: Option<bool>,
    /// feature: an explicit FEAT-* id (else derived).
    id: Option<String>,
    /// configuration: the base Configuration it derives from.
    from: Option<String>,
    /// configuration: its bindingStage; parameter: its earliest binding stage.
    stage: Option<String>,
    /// configuration: the feature-model package (inferred when there is one).
    feature_model: Option<String>,
    /// configuration: a display name.
    display_name: Option<String>,
    /// configuration: initial selections, feature -> selected.
    select: Option<std::collections::BTreeMap<String, bool>>,
    /// Older spelling of `under` for kind=parameter; still accepted.
    #[schemars(skip)]
    feature: Option<String>,
    #[serde(rename = "type")]
    ty: Option<String>,
    unit: Option<String>,
    range: Option<String>,
    enum_values: Option<Vec<String>>,
    default: Option<String>,
    required: Option<bool>,
    /// Older spelling of `stage` for kind=parameter; still accepted.
    #[schemars(skip)]
    param_stage: Option<String>,
    /// parameter: latest binding stage.
    latest: Option<String>,
    #[schemars(description = toolset::D_DRY_RUN)]
    #[serde(default = "default_true")]
    dry_run: bool,
    #[serde(flatten)]
    prov: ProvArgs,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TimelineArgs {
    /// Configuration id or qualified name.
    configuration: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct BindArgs {
    /// Configuration to write into (id or qualified name).
    configuration: String,
    /// `<feature>` (selection) or `<feature>.<parameter>` (binding), by qname or FEAT id.
    target: String,
    /// true/false for a selection; a number or text for a parameter.
    value: serde_json::Value,
    /// Overriding an inherited value on purpose: also add the key to overrides: (else W234).
    #[serde(default, rename = "override")]
    declare_override: bool,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
    #[serde(flatten)]
    prov: ProvArgs,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct StepsArgs {
    /// The PlanningItem (id or qualified name).
    item: String,
    /// Hide subtrees that are entirely done.
    open: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct NextItemArgs {
    /// How many candidates to list (default 5).
    limit: Option<u32>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct DueArgs {
    /// Default today.
    #[serde(rename = "asOf")]
    as_of: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DoneCheckArgs {
    /// The PlanningItem (id or qualified name).
    item: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct QuestionArgs {
    /// The PlanningItem (id or qualified name).
    item: String,
    /// `add` | `answer` | `defer`.
    op: String,
    /// add: the question; answer: the answer.
    text: Option<String>,
    /// add: your proposed answer.
    recommended: Option<String>,
    /// answer/defer: the question id (Q1).
    id: Option<String>,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
    // `by` here is both the commit author (with `commit`) and, for `answer`, the recorded `answeredBy`.
    #[serde(flatten)]
    prov: ProvArgs,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct LogArgs {
    /// One element: what each commit changed in its file. Omit for the whole model.
    element: Option<String>,
    /// Only commits by this author or `Syscribe-Actor`.
    by: Option<String>,
    /// Only commits after this date (as `git log --since`).
    since: Option<String>,
    /// Only commits without syscribe's trailers (hand edits).
    #[serde(default)]
    unattributed: bool,
    /// At most this many commits (default 50).
    limit: Option<u32>,
    /// Only commits this PlanningItem's evidence names.
    item: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ChangesArgs {
    /// Git revision to compare from.
    from: String,
    /// Git revision to compare to (default: the working tree).
    to: Option<String>,
    /// Only these element types.
    types: Option<Vec<String>>,
    /// Only elements under this package.
    package: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ValidateElementArgs {
    r#ref: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DescribeTypeArgs {
    r#type: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TemplateArgs {
    r#type: String,
    /// Requirement only: id prefix (`REQ` or an [ids.prefixes] one).
    #[serde(default)]
    prefix: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ExplainFindingArgs {
    code: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CheckRefArgs {
    r#ref: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct NextIdArgs {
    prefix: String,
    /// Reserve the ids so no other caller gets them until used, released or expired.
    #[serde(default)]
    reserve: bool,
    /// With `reserve`: how many consecutive ids (1-1000, default 1).
    #[serde(default)]
    count: Option<u32>,
    /// With `reserve`: who it is for (your agent id).
    #[serde(default)]
    by: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct CoverageArgs {
    #[schemars(description = toolset::D_REPOS)]
    repos: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct LinkTypesArgs {}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ElementTypesArgs {}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct OverlayListArgs {}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct OwnersArgs {
    /// Source path, directory or path#symbol: repo-relative, absolute, or `repo:`/`model:`.
    path: String,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct TraceCodeArgs {
    /// Also the traced code units and what names them.
    all: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct KnockoutArgs {
    /// `Elem.attr` design values or `Feature.param` parameters; empty screens the whole lens.
    subjects: Option<Vec<String>>,
    /// Whole-lens screen: only holders under this package.
    under: Option<String>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    /// Screen every Configuration (staged ones with open features skipped).
    all_configs: Option<bool>,
    /// Comma list of constraints,budgets,params,scenarios (default all).
    detectors: Option<String>,
    /// Also judge by validation findings (slower).
    findings: Option<bool>,
    /// Outermost ring: near, far or all (default).
    rings: Option<String>,
    /// Bisect each bracket to the value where a check first flips.
    slack: Option<bool>,
    /// Most subjects per lens (default 200); the rest are not-screened.
    max_subjects: Option<usize>,
    /// Time budget in seconds (default 60).
    timeout_s: Option<u64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ReqLintArgs {
    /// Requirement ids, qnames or packages; empty: every native Requirement.
    targets: Option<Vec<String>>,
    /// Only these statuses (default every status).
    statuses: Option<Vec<String>>,
    /// Opt-in rules to add (W114, W116).
    enable: Option<Vec<String>>,
    /// Run only these rules.
    only: Option<Vec<String>>,
    /// Include waived findings with the waiver's reason.
    show_waived: Option<bool>,
    /// Also return each obligation sentence's EARS class.
    ears: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct GlossaryArgs {
    /// Word to look up (name, synonym, acronym or id). Omit for every term.
    word: Option<String>,
    /// With `word`: also the requirements that use the term.
    uses: Option<bool>,
    /// Instead: undefined acronyms and vague words, with counts.
    candidates: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ResultsTransferArgs {
    #[schemars(description = toolset::D_CONFIG)]
    config: String,
    /// Only this TestCase's candidates (id, qname or extRef).
    test: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct BindingTimesArgs {}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ResidualArgs {
    /// Configuration id or qualified name.
    configuration: String,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ExecEvidenceArgs {
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    /// Only these requirements (ids or qualified names).
    only: Option<Vec<String>>,
    /// Thresholds (percent) below which executable evidence is weak.
    min_states: Option<f64>,
    min_transitions: Option<f64>,
    min_guards: Option<f64>,
    min_score: Option<f64>,
    /// Compute mutation scores now (slower) instead of reading recorded ones.
    mutate: Option<bool>,
    #[schemars(description = toolset::D_REPOS)]
    repos: Option<bool>,
}

/// `exec_coverage`'s arguments: those of `requirement_coverage` but `repos`, which it does not take.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ExecCoverageArgs {
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    /// Only these elements (qualified names).
    only: Option<Vec<String>>,
    /// Thresholds (percent) below which executable evidence is weak.
    min_states: Option<f64>,
    min_transitions: Option<f64>,
    min_guards: Option<f64>,
    min_score: Option<f64>,
    /// Compute mutation scores now (slower) instead of reading recorded ones.
    mutate: Option<bool>,
}

impl From<ExecCoverageArgs> for ExecEvidenceArgs {
    fn from(a: ExecCoverageArgs) -> Self {
        Self {
            config: a.config,
            only: a.only,
            min_states: a.min_states,
            min_transitions: a.min_transitions,
            min_guards: a.min_guards,
            min_score: a.min_score,
            mutate: a.mutate,
            repos: None,
        }
    }
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct SysmlSubmodelsArgs {}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ServerStatsArgs {}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ExportSysmlArgs {
    /// Only this package's (or element's) subtree.
    #[serde(default)]
    package: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct FollowArgs {
    /// Start element (id or qualified name).
    element: String,
    /// A declared link type, its inverse, or a built-in link or reverse-index name.
    link: String,
    /// Flip the direction.
    #[serde(default)]
    reverse: bool,
    /// Follow to a fixed point instead of one hop.
    #[serde(default)]
    transitive: bool,
    /// At most this many hops (implies transitive).
    depth: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct FeaturesArgs {
    feature: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct FeatureCheckArgs {
    #[serde(default)]
    deep: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ConfigureArgs {
    #[schemars(description = toolset::D_CONFIG)]
    config: String,
    /// Read every feature the Configuration does not name as open (default: as `validate` does).
    #[serde(default)]
    open: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ProjectArgs {
    #[schemars(description = toolset::D_CONFIG)]
    config: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DiffConfigsArgs {
    a: String,
    b: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct WhyActiveArgs {
    r#ref: String,
    #[schemars(description = toolset::D_CONFIG)]
    config: String,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ToolHelpArgs {
    /// A tool name; omit for the index of every tool.
    tool: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct RunReportArgs {
    command: String,
    #[serde(default)]
    args: Option<Vec<String>>,
    /// "text" (default) | "json".
    format: Option<String>,
}

/// Provenance for a write (GH #443/#444), shared by the write tools.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ProvArgs {
    #[schemars(description = toolset::D_BY)]
    by: Option<String>,
    #[schemars(description = toolset::D_REASON)]
    reason: Option<String>,
    #[schemars(description = toolset::D_COMMIT)]
    commit: Option<bool>,
    #[schemars(description = toolset::D_EXPECT_HASH)]
    expect_hash: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CreateElementArgs {
    /// Qualified name; may end in the id for id-identified types. Optional with `parent`.
    qname: Option<String>,
    /// Parent package of an id-identified type ("" = model root): writes <parent>/<id>.md.
    parent: Option<String>,
    r#type: String,
    #[serde(default)]
    #[schemars(schema_with = "fields_schema")]
    fields: Option<Value>,
    doc: Option<String>,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
    #[serde(flatten)]
    prov: ProvArgs,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct UpdateElementArgs {
    r#ref: String,
    #[serde(default)]
    #[schemars(schema_with = "fields_schema")]
    fields: Option<Value>,
    doc: Option<String>,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
    #[serde(flatten)]
    prov: ProvArgs,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EditFeatureArgs {
    /// One edit: {op, ...that op's fields}; the ops and their fields are in tool_help.
    #[schemars(schema_with = "edit_schema")]
    edit: Value,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
    /// Write even if the edit makes the model worse (dead/forced feature, void, invalid config).
    #[serde(default)]
    accept_worse: bool,
}

fn edit_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "object"
    })
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct MoveElementArgs {
    r#ref: String,
    dest: String,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
    #[serde(flatten)]
    prov: ProvArgs,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DeleteElementArgs {
    r#ref: String,
    #[serde(default)]
    force: bool,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
    #[serde(flatten)]
    prov: ProvArgs,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SuspectListArgs {
    /// Also links with no baseline yet (default true).
    #[serde(default = "default_true")]
    include_unbaselined: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct LinkReviewListArgs {
    /// Every link, not only rejected and unreviewed ones.
    #[serde(default)]
    all: bool,
    /// Only this state: rejected, unreviewed, unattributed, asserted, reviewed.
    state: Option<String>,
    /// Only this method: manual, agent, imported, inferred, unknown.
    method: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SuspectAcceptArgs {
    /// Element holding the link (id or qualified name).
    source: String,
    /// Link target: id, qname, REQ-X#slug item or path#symbol.
    target: String,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct BaselineListArgs {}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct TraceExportArgs {
    #[serde(default)]
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    /// `directory` (default, file order), `asc` or `desc` by qualified name.
    #[serde(default)]
    sort: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct BaselineDiffArgs {
    /// The earlier baseline id.
    from: String,
    /// The later baseline id.
    to: String,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct BaselineVerifyArgs {
    /// A baseline id to verify; omit (or "all") to verify every baseline.
    #[serde(default)]
    r#ref: Option<String>,
}

// One operation in an `apply_changes` batch. Carries the union of the single
// write tools' arguments; `op` selects which are read.
/// One operation: `op` (create, update, move, delete) and its arguments, as in the single tools.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct BatchOp {
    op: String,
    qname: Option<String>,
    /// create: parent package of an id-identified type, as in create_element.
    parent: Option<String>,
    r#type: Option<String>,
    #[serde(default)]
    #[schemars(schema_with = "fields_schema")]
    fields: Option<Value>,
    doc: Option<String>,
    r#ref: Option<String>,
    dest: Option<String>,
    #[allow(dead_code)]
    force: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct ApplyChangesArgs {
    operations: Vec<BatchOp>,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct IngestResultsArgs {
    format: Option<String>,
    path: Option<String>,
    content: Option<String>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    #[serde(default = "default_true")]
    #[schemars(description = toolset::D_DRY_RUN)]
    dry_run: bool,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct CoverageMatrixArgs {
    /// `environment`: the Requirement x TestEnvironment matrix instead.
    by: Option<String>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    status: Option<String>,
    tag: Option<String>,
    gaps_only: Option<bool>,
    linked_only: Option<bool>,
    limit: Option<u32>,
    offset: Option<u32>,
    #[schemars(description = toolset::D_REPOS)]
    repos: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct CoverageGapsArgs {
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    status: Option<String>,
    class: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct StatsArgs {
    /// Facet crossed with package: status | reqDomain | silLevel | asilLevel | tags.
    group_by: Option<String>,
    /// Custom-field predicate (e.g. `custom.k=v`).
    r#where: Option<String>,
    /// Only requirements with this status.
    status: Option<String>,
    /// Only requirements with this tag.
    tag: Option<String>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    #[schemars(description = toolset::D_REPOS)]
    repos: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct DigestArgs {
    /// Custom-field predicate (e.g. `custom.k=v`).
    r#where: Option<String>,
    status: Option<String>,
    tag: Option<String>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    /// At most this many rows.
    limit: Option<u32>,
    /// Skip the first N rows.
    offset: Option<u32>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct SearchTextArgs {
    /// Full-text query.
    query: String,
    /// Only this element type.
    r#type: Option<String>,
    status: Option<String>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    /// At most this many results (default 10).
    limit: Option<u32>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct SummarizeArgs {
    /// Only the subtree of this package.
    scope: Option<String>,
    /// Deepest nesting reported.
    depth: Option<u32>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
    /// Recompute; neither read nor write the cache.
    no_cache: Option<bool>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct TopicsArgs {
    /// Element type (default `Requirement`).
    r#type: Option<String>,
    /// Terms per package (default 10).
    top: Option<u32>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct ClustersArgs {
    /// Number of clusters (default min(8, element count)).
    k: Option<u32>,
    /// Element type (default `Requirement`).
    r#type: Option<String>,
    #[schemars(description = toolset::D_CONFIG)]
    config: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct EvidenceArgs {
    r#ref: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct LintDocsArgs {
    paths: Vec<String>,
    codes: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct RenderDiagramArgs {
    r#ref: String,
    format: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
struct DiagramCoverageArgs {
    root: Option<String>,
    types: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct GenerateViewArgs {
    kind: String,
    root: Option<String>,
    format: Option<String>,
}

// ── Small result helpers ────────────────────────────────────────────────────

/// Extract the inner source of the first ```mermaid fenced block in `doc`.
fn extract_mermaid(doc: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    let mut in_block = false;
    for line in doc.lines() {
        let t = line.trim_start();
        if t.starts_with("```") {
            if in_block {
                return Some(out.join("\n"));
            }
            if t.contains("mermaid") {
                in_block = true;
            }
            continue;
        }
        if in_block {
            out.push(line);
        }
    }
    (!out.is_empty()).then(|| out.join("\n"))
}

fn tc_verdict_str(v: TcVerdict) -> &'static str {
    match v {
        TcVerdict::Pass => "pass",
        TcVerdict::Fail => "fail",
        TcVerdict::Waived => "waived",
        TcVerdict::Unknown => "unknown",
    }
}

fn fn_verdict_str(v: FnVerdict) -> &'static str {
    match v {
        FnVerdict::Pass => "pass",
        FnVerdict::Fail => "fail",
        FnVerdict::Ignored => "ignored",
        FnVerdict::Flaky => "flaky",
        FnVerdict::Waived => "waived",
        FnVerdict::Missing => "missing",
    }
}

fn ok(v: Value) -> Result<CallToolResult, ErrorData> {
    // A write the agent policy refused in the guarded-write backstop (`refusedBy`, GH #457) is an error, as the
    // tools' own up-front policy checks are, but keeps its structured body (diff, reason).
    if v.get("refusedBy").is_some() {
        return Ok(CallToolResult::error(vec![Content::json(v)?]));
    }
    Ok(CallToolResult::success(vec![Content::json(v)?]))
}

/// `only` names resolved to qualified names (ids and qnames alike), unresolved ones kept as written.
fn resolve_only(store: &store::McpStore, only: Option<&[String]>) -> Vec<String> {
    only.unwrap_or_default().iter().map(|o| store.resolver.resolve_ref(&store.elements, o).map(|e| e.qualified_name.clone()).unwrap_or_else(|| o.clone())).collect()
}

/// The executable evidence of `requirement_coverage`/`exec_coverage`, on the model projected onto `config` if given.
fn exec_evidence_of(store: &store::McpStore, args: &ExecEvidenceArgs) -> Result<syscribe_model::exec_evidence::Evidence, ErrorData> {
    exec_evidence_composed(store, args, false).map(|(ev, _)| ev)
}

/// [`exec_evidence_of`], over the `--repos` composed view when `repos` (GH #543, REQ-TRS-REPO-011).
fn exec_evidence_composed(
    store: &store::McpStore,
    args: &ExecEvidenceArgs,
    repos: bool,
) -> Result<(syscribe_model::exec_evidence::Evidence, Option<crate::peercov::Composed>), ErrorData> {
    for (name, v) in [("min_states", args.min_states), ("min_transitions", args.min_transitions), ("min_guards", args.min_guards), ("min_score", args.min_score)] {
        if v.is_some_and(|p| !(0.0..=100.0).contains(&p)) {
            return Err(ErrorData::invalid_params(format!("{name} must be a percentage between 0 and 100"), None));
        }
    }
    use syscribe_model::projection::{project, resolve_config_flag, SelectionOutcome};
    let projected = match args.config.as_deref() {
        None => None,
        Some(c) => match resolve_config_flag(&store.elements, c) {
            SelectionOutcome::Dormant => None,
            SelectionOutcome::Resolved(sel) => Some(project(&store.elements, &sel)),
            SelectionOutcome::Error(m) => return Err(ErrorData::invalid_params(m, None)),
        },
    };
    let view = projected.as_deref().unwrap_or(&store.elements);
    let thresholds = syscribe_model::exec_evidence::Thresholds { min_states: args.min_states, min_transitions: args.min_transitions, min_guards: args.min_guards, min_score: args.min_score };
    let req = syscribe_model::exec_evidence::Request { model_root: &store.model_root, configuration: args.config.clone(), mutate: args.mutate.unwrap_or(false), thresholds };
    if repos {
        let composed = crate::peercov::compose(view, &store.config);
        let ev = syscribe_model::exec_evidence::compute(&composed.elements, &req);
        return Ok((ev, Some(composed)));
    }
    Ok((syscribe_model::exec_evidence::compute(view, &req), None))
}

fn tool_error(msg: impl Into<String>) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::error(vec![Content::text(msg.into())]))
}

/// The same finding can be raised by two checks: keep each (code, message) once in a result's `validationDelta`.
fn dedupe_delta(res: &mut Value) {
    if let Some(d) = res.get_mut("validationDelta").and_then(Value::as_object_mut) {
        for list in d.values_mut().filter_map(Value::as_array_mut) {
            let mut seen = std::collections::HashSet::new();
            list.retain(|e| seen.insert((e["code"].to_string(), e["message"].to_string())));
        }
    }
}

fn extra_map(pairs: Value) -> Map<String, Value> {
    pairs.as_object().cloned().unwrap_or_default()
}

// ── Graph / element JSON helpers ────────────────────────────────────────────

fn node_json(store: &McpStore, qname: &str) -> Value {
    let e = store.resolver.get(&store.elements, qname);
    json!({
        "qname": qname,
        "id": e.and_then(|e| e.frontmatter.id.clone()),
        "type": e.and_then(|e| e.frontmatter.element_type.as_ref().map(|t| type_label(t).to_string())),
    })
}

fn tree_json(store: &McpStore, qname: &str, depth: usize) -> Value {
    let e = store.resolver.get(&store.elements, qname);
    let children: Vec<Value> = if depth > 0 {
        children_of(&store.graph, &store.node_idx, qname)
            .iter()
            .map(|c| tree_json(store, c, depth - 1))
            .collect()
    } else {
        Vec::new()
    };
    json!({
        "qname": qname,
        "id": e.and_then(|e| e.frontmatter.id.clone()),
        "type": e.and_then(|e| e.frontmatter.element_type.as_ref().map(|t| type_label(t).to_string())),
        "name": e.and_then(|e| e.frontmatter.name.clone()),
        "children": children,
    })
}

/// BFS over the model graph honouring an edge-kind filter, a direction, and an
/// optional hop limit. Returns discovered nodes as `(qname, distance)` pairs in
/// BFS order (the start node at distance 0) and the traversed `(from, to, edge)`
/// triples.
#[allow(clippy::type_complexity)]
fn graph_bfs(
    store: &McpStore,
    start: &str,
    edges: &Option<HashSet<String>>,
    direction: &str,
    depth: Option<usize>,
) -> (Vec<(String, usize)>, Vec<(String, String, &'static str)>) {
    use std::collections::VecDeque;
    let Some(&start_ni) = store.node_idx.get(start) else {
        return (Vec::new(), Vec::new());
    };
    let want = |k: &EdgeKind| edges.as_ref().is_none_or(|set| set.contains(k.name()));
    let do_out = direction == "out" || direction == "both";
    let do_in = direction == "in" || direction == "both";

    let mut visited: HashSet<NodeIndex> = HashSet::from([start_ni]);
    let mut order: Vec<(NodeIndex, usize)> = vec![(start_ni, 0usize)];
    let mut queue: VecDeque<(NodeIndex, usize)> = VecDeque::from([(start_ni, 0usize)]);
    let mut edge_acc: Vec<(NodeIndex, NodeIndex, &'static str)> = Vec::new();

    while let Some((n, d)) = queue.pop_front() {
        if depth.is_some_and(|m| d >= m) {
            continue;
        }
        if do_out {
            for e in store.graph.edges_directed(n, Direction::Outgoing) {
                if !want(e.weight()) {
                    continue;
                }
                edge_acc.push((e.source(), e.target(), e.weight().name()));
                if visited.insert(e.target()) {
                    order.push((e.target(), d + 1));
                    queue.push_back((e.target(), d + 1));
                }
            }
        }
        if do_in {
            for e in store.graph.edges_directed(n, Direction::Incoming) {
                if !want(e.weight()) {
                    continue;
                }
                edge_acc.push((e.source(), e.target(), e.weight().name()));
                if visited.insert(e.source()) {
                    order.push((e.source(), d + 1));
                    queue.push_back((e.source(), d + 1));
                }
            }
        }
    }

    let nodes = order
        .iter()
        .map(|&(n, dist)| (store.graph[n].clone(), dist))
        .collect();
    let edges_str = edge_acc
        .iter()
        .map(|(s, t, k)| (store.graph[*s].clone(), store.graph[*t].clone(), *k))
        .collect();
    (nodes, edges_str)
}

/// `{id, qname, name}` for a reference, resolved through the resolver. Falls back
/// to the raw key when it does not resolve (so a dangling id is still legible).
fn ref_entry(store: &McpStore, key: &str) -> Value {
    match store.resolver.resolve_ref(&store.elements, key) {
        Some(e) => json!({
            "id": e.frontmatter.id,
            "qname": e.qualified_name,
            "name": e.frontmatter.name,
        }),
        None => json!({ "id": key, "qname": key, "name": Value::Null }),
    }
}

// ── Peer elements of a `[repos]` composition (ADR-SYS-REPO-001 §6, REQ-TRS-REPO-008) ──

/// The peer element `r` names when it resolves only in a peer. `None` without `[repos]`.
fn peer_of<'a>(store: &'a McpStore, r: &str) -> Option<syscribe_model::config::PeerElement<'a>> {
    syscribe_model::peer_view::peer_lookup(&store.elements, &store.resolver, &store.config, r)
}

/// The error a write tool gives for a reference that does not resolve locally: a
/// read-only refusal when it names a peer element, else `unresolved reference`.
fn unresolved_for_write(store: &McpStore, r: &str) -> String {
    syscribe_model::peer_view::read_only_refusal(&store.elements, &store.resolver, &store.config, r)
        .unwrap_or_else(|| format!("unresolved reference: {r}"))
}

/// The local elements that link to the peer element `pe`, as
/// `(source, relationship)` pairs, optionally only those of one
/// relationship (`verifies`, `derivedFrom`, …). Links inside the peer are never followed.
fn peer_referrers<'e>(
    store: &'e McpStore,
    pe: &syscribe_model::config::PeerElement<'_>,
    only: Option<&str>,
) -> Vec<(&'e RawElement, String)> {
    crate::peerview::local_referrers(&store.elements, &store.resolver, &store.config, pe)
        .into_iter()
        .filter(|(_, rel)| only.is_none_or(|o| o == rel))
        .collect()
}

/// `impact` rooted at a peer element: downstream, the local elements linking to it
/// (distance 1) and everything downstream of those in the local graph; upstream,
/// nothing — links inside the peer are not followed.
fn peer_impact(store: &McpStore, pe: &syscribe_model::config::PeerElement<'_>, args: &ImpactArgs) -> Value {
    let root = syscribe_model::peer_view::summary_json(&store.config, pe);
    let direction = args.direction.as_deref().unwrap_or("downstream");
    let depth = args.depth.map(|d| d as usize);
    let mut affected: Vec<Value> = Vec::new();
    if direction != "upstream" && depth != Some(0) {
        let filter: Option<HashSet<String>> = args.edges.clone().map(|v| v.into_iter().collect());
        let mut seen: HashSet<String> = HashSet::new();
        let mut rows: Vec<(String, usize)> = Vec::new();
        let first: Vec<String> = peer_referrers(store, pe, None).into_iter().map(|(e, _)| e.qualified_name.clone()).collect();
        for q in &first {
            if seen.insert(q.clone()) {
                rows.push((q.clone(), 1));
            }
        }
        for q in &first {
            let (nodes, _) = graph_bfs(store, q, &filter, "in", depth.map(|d| d - 1));
            for (n, d) in nodes {
                if seen.insert(n.clone()) {
                    rows.push((n, d + 1));
                }
            }
        }
        rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        affected = rows
            .into_iter()
            .map(|(q, dist)| {
                let e = store.resolver.get(&store.elements, &q);
                json!({
                    "qname": q,
                    "id": e.and_then(|e| e.frontmatter.id.clone()),
                    "type": e.and_then(|e| e.frontmatter.element_type.as_ref().map(|t| type_label(t).to_string())),
                    "distance": dist,
                })
            })
            .collect();
    }
    let total = affected.len();
    json!({ "root": root, "affected": affected, "total": total })
}

/// `neighbors` of a peer element: `out`, its own references typed in the peer's
/// namespace (not followed further), each carrying `"repo"`; `in`, the local
/// elements linking to it.
fn peer_neighbors(store: &McpStore, pe: &syscribe_model::config::PeerElement<'_>, direction: &str) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let mut inb: Vec<Value> = Vec::new();
    if direction == "out" || direction == "both" {
        for (rel, target) in crate::query::outbound_refs(pe.elem) {
            let t = pe.repo.model.resolve_scoped(&pe.elem.qualified_name, &target);
            let qname = match t {
                Some(t) => store.config.peer_display_name(&syscribe_model::config::PeerElement { repo: pe.repo, elem: t }),
                None => target.clone(),
            };
            out.push(json!({
                "edge": rel,
                "qname": qname,
                "id": t.and_then(|t| t.frontmatter.id.clone()),
                "repo": pe.repo.alias,
                "resolved": t.is_some(),
            }));
        }
    }
    if direction == "in" || direction == "both" {
        for (e, rel) in peer_referrers(store, pe, None) {
            inb.push(json!({ "edge": rel, "qname": e.qualified_name, "id": e.frontmatter.id }));
        }
    }
    json!({ "ref": syscribe_model::peer_view::summary_json(&store.config, pe), "out": out, "in": inb })
}

/// Replace every string `from` in `v` by `to` (the stand-in qualified name of a peer
/// element by its display name, REQ-TRS-REPO-011).
fn relabel(v: &mut Value, from: &str, to: &str) {
    match v {
        Value::String(s) if s == from => *s = to.to_string(),
        Value::Array(a) => a.iter_mut().for_each(|x| relabel(x, from, to)),
        Value::Object(m) => m.values_mut().for_each(|x| relabel(x, from, to)),
        _ => {}
    }
}

/// The local elements linking to a peer element, as `linkedFrom` rows.
fn peer_linked_from(store: &McpStore, pe: &syscribe_model::config::PeerElement<'_>) -> Vec<Value> {
    syscribe_model::peer_view::referrers_json(&store.elements, &store.resolver, &store.config, pe)
}

/// `follow` starting at a peer element (REQ-TRS-REPO-011): walked over the local
/// elements plus a link-less stand-in for it, so the peer element is a leaf — a
/// reverse link (`verifiedBy`, an inverse, `reverse: true`) reaches the local
/// elements linking to it, a forward one reaches nothing.
fn peer_follow(store: &McpStore, pe: &syscribe_model::config::PeerElement<'_>, args: &FollowArgs, max_depth: Option<usize>) -> Result<Value, String> {
    let view = syscribe_model::peer_view::stand_in_view(&store.elements, &store.resolver, &store.config, pe);
    let resolver = Resolver::new(&view.elements);
    let start = resolver.get(&view.elements, &view.qname).ok_or_else(|| format!("peer element: {} could not be staged", args.element))?;
    let r = syscribe_model::link_types::follow(&view.elements, &resolver, &store.config.link_types, start, &args.link, args.reverse, max_depth)?;
    let mut v = syscribe_model::link_types::follow_json(&r);
    relabel(&mut v, &view.qname, &store.config.peer_display_name(pe));
    if let Some(o) = v.as_object_mut() {
        o.insert("repo".into(), json!(pe.repo.alias));
        o.insert("readOnly".into(), json!(true));
    }
    Ok(v)
}

/// `graph_query` from a peer element (REQ-TRS-REPO-011): the peer element is a leaf
/// (links inside the peer are not followed); inbound, the local elements linking to
/// it (distance 1, edge = the relationship) and the local graph walked from those.
fn peer_graph_query(store: &McpStore, pe: &syscribe_model::config::PeerElement<'_>, args: &GraphQueryArgs) -> Value {
    let shown = store.config.peer_display_name(pe);
    let direction = args.direction.as_deref().unwrap_or("both");
    let filter: Option<HashSet<String>> = args.edges.clone().map(|v| v.into_iter().collect());
    let depth = args.depth.map(|d| d as usize);
    let mut nodes: Vec<Value> = vec![json!({
        "qname": shown,
        "id": pe.elem.frontmatter.id,
        "type": syscribe_model::peer_view::type_name(pe),
        "repo": pe.repo.alias,
        "readOnly": true,
    })];
    let mut edges: Vec<Value> = Vec::new();
    if direction != "out" && depth != Some(0) {
        let mut seen: HashSet<String> = HashSet::new();
        let mut first: Vec<String> = Vec::new();
        for (e, rel) in peer_referrers(store, pe, None) {
            let edge = rel.strip_prefix("feature.").unwrap_or(&rel).to_string();
            if filter.as_ref().is_some_and(|f| !f.contains(&edge)) {
                continue;
            }
            edges.push(json!({ "from": e.qualified_name, "to": shown, "edge": edge }));
            if seen.insert(e.qualified_name.clone()) {
                first.push(e.qualified_name.clone());
                nodes.push(node_json(store, &e.qualified_name));
            }
        }
        for q in &first {
            let (ns, es) = graph_bfs(store, q, &filter, direction, depth.map(|d| d - 1));
            for (n, _) in ns {
                if seen.insert(n.clone()) {
                    nodes.push(node_json(store, &n));
                }
            }
            edges.extend(es.into_iter().map(|(f, t, k)| json!({ "from": f, "to": t, "edge": k })));
        }
    }
    json!({ "nodes": nodes, "edges": edges })
}

/// A peer element as a containment node (`tree`, `children`): a leaf (its members
/// live in its own repository), tagged with its repo, with the local elements linking
/// to it under `linkedFrom` (REQ-TRS-REPO-011).
fn peer_leaf_json(store: &McpStore, pe: &syscribe_model::config::PeerElement<'_>) -> Value {
    let mut v = syscribe_model::peer_view::summary_json(&store.config, pe);
    if let Some(o) = v.as_object_mut() {
        o.insert("children".into(), json!([]));
        o.insert("linkedFrom".into(), Value::Array(peer_linked_from(store, pe)));
    }
    v
}


/// One field descriptor for `describe_type`.
fn field_spec(name: &str, required: bool, ty: &str, domain: Option<&[&str]>) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("name".into(), Value::String(name.into()));
    o.insert("required".into(), Value::Bool(required));
    o.insert("type".into(), Value::String(ty.into()));
    if let Some(vals) = domain {
        o.insert(
            "enum".into(),
            Value::Array(vals.iter().map(|v| Value::String((*v).into())).collect()),
        );
    }
    Value::Object(o)
}

/// The field schema for a type. Enum domains mirror the validator (E007 etc.).
/// Known id-identified types report their `id`/`name`/`status` triplet; the
/// Requirement schema is the most detailed (its `status` enum is contract-tested).
pub(crate) fn type_field_specs(type_name: &str) -> Vec<Value> {
    let req_status: &[&str] = &["draft", "review", "approved", "implemented", "verified"];
    let domain: &[&str] = &["system", "hardware", "software"];
    let req_class: &[&str] = &["stakeholder", "system", "derived"];
    let tc_status: &[&str] = &["draft", "review", "approved", "active", "retired"];
    let tc_level: &[&str] = &["L1", "L2", "L3", "L4", "L5"];
    match type_name {
        "Requirement" => vec![
            field_spec("id", true, "string", None),
            field_spec("name", true, "string", None),
            field_spec("status", true, "enum", Some(req_status)),
            field_spec("reqDomain", false, "enum", Some(domain)),
            field_spec("reqClass", false, "enum", Some(req_class)),
            field_spec("derivedFrom", false, "list<ref>", None),
            field_spec("breakdownAdr", false, "ref", None),
            field_spec("verificationMethod", false, "string", None),
            field_spec("budgetChecks", false, "list<{element: ref (hardware part), resource: ram|flash|nvm|cpu, maxUtilisation?: percent}> (with verificationMethod: analysis, all passing verifies it by the budget roll-up)", None),
            field_spec("amendments", false, "list<{date: YYYY-MM-DD, by, reason, ref?, kind: clarification|scope-change}> (record each change after acceptance; add with `set <id> amendment.add`)", None),
            field_spec("earsPattern", false, "enum (every obligation sentence must have this EARS class, W118)", Some(syscribe_model::req_lint::EARS_PATTERNS)),
            field_spec("lintWaivers", false, "list<{code: W110–W118, reason, match?, item?, by?}> (a requirement-lint finding judged acceptable; add with `set <id> lintWaiver.add`)", None),
        ],
        "Term" => vec![
            field_spec("id", true, "string (TERM-*)", None),
            field_spec("name", true, "string (the term as written, free prose)", None),
            field_spec("synonyms", false, "list<string>", None),
            field_spec("acronym", false, "string (one word)", None),
            field_spec("avoid", false, "list<string> (words not to use for this concept, W117)", None),
            field_spec("status", false, "enum (default approved)", Some(syscribe_model::glossary::STATUSES)),
            field_spec("replacedBy", false, "ref (a Term)", None),
        ],
        "Glossary" => vec![
            field_spec("type", true, "string", Some(&["Glossary"])),
            field_spec("name", true, "string", None),
            field_spec("terms", true, "list<{name, definition, id?, synonyms?, acronym?, avoid?, status?, replacedBy?}> (each entry becomes a Term)", None),
        ],
        "PlanningItem" => vec![
            field_spec("id", true, "string", None),
            field_spec("name", true, "string", None),
            field_spec("status", true, "enum", Some(&["todo", "in_progress", "blocked", "done"])),
            field_spec("itemType", false, "enum", Some(&["bug", "task", "feature"])),
            field_spec("priority", false, "enum (absent = medium; `next` orders by the effective priority, GH #622)", Some(syscribe_model::priority::LEVELS)),
            field_spec("parent", false, "ref", None),
            field_spec("achieves", false, "list<ref>", None),
            field_spec("evidence", false, "list<{ref|path|commit, repo? (with commit), criterion? (A<n> or list: the acceptance criteria it proves), rationale?}>", None),
            field_spec("acceptance", false, "list<{id: A<n>, text}> (what the item must deliver; a done item meets each through an evidence entry naming it with criterion:, E737; an agent may add a criterion but not remove or reword one under the [agents] policy)", None),
            field_spec("blockedBy", false, "list<ref | PI-X#Qn question>", None),
            field_spec("assignedTo", false, "string", None),
            field_spec("questions", false, "list<{id, text, recommended?, status: open|answered|deferred, answer?, answeredBy?, answeredAt?, answerBy?: human|any}> (edit with `question`; answerBy human = only a person answers it — an agent's answer is refused)", None),
            field_spec("claimedBy", false, "string (set by `claim`)", None),
            field_spec("claimedAt", false, "timestamp (set by `claim`)", None),
            field_spec("recurs", false, "period | {every, on?, since?, grace?, lead?, until?} (P1Y, P6M, monthly, every 2 weeks; E780). The `due` tool lists the next due date — never compute it yourself", None),
            field_spec("completions", false, "list<{date, outcome?: done|skipped|failed, by?, evidence?, note?}> (the occurrence log of a recurring item, E781; add with `set <PI> completion.add`; never set a recurring item done for an occurrence)", None),
        ],
        "ADR" => vec![
            field_spec("id", true, "string", None),
            field_spec("name", true, "string", None),
            field_spec("status", true, "enum", Some(&["proposed", "accepted", "deprecated", "superseded"])),
            field_spec("supersedes", false, "list<ref>", None),
            field_spec("amendments", false, "list<{date: YYYY-MM-DD, by, reason, ref?, kind: clarification|scope-change}> (record each change after acceptance; add with `set <id> amendment.add`)", None),
        ],
        "TestCase" => vec![
            field_spec("id", true, "string", None),
            field_spec("name", true, "string", None),
            field_spec("status", true, "enum", Some(tc_status)),
            field_spec("testLevel", true, "enum", Some(tc_level)),
            field_spec("verifies", false, "list<ref>", None),
            field_spec("sourceFile", false, "string", None),
            field_spec("recurs", false, "period | {every, on?, since?, grace?, lead?, until?} (P1Y, P6M, monthly, every 2 weeks; E780). The `due` tool lists the next due date (a period after the latest pass) — never compute it yourself", None),
        ],
        // Not an element: the local half of an imported requirement or package (ADR-SYS-OVERLAY-001).
        // Any other local field of the target type may follow; source-owned fields are E572.
        "Overlay" => vec![
            field_spec("type", true, "string", Some(&["Overlay"])),
            field_spec("overlays", true, "ref (an imported requirement's stable id, or an imported package's qualified name)", None),
            field_spec("baseHash", false, "string (blake3:<hex>, written by Syscribe on create and by `overlay accept`; never hand-edit)", None),
            field_spec("status", false, "enum (the target's lifecycle; draft when absent)", Some(req_status)),
            field_spec("reqClass", false, "enum", Some(req_class)),
            field_spec("reqDomain", false, "enum", Some(domain)),
            field_spec("appliesWhen", false, "expr", None),
            field_spec("derivedFrom", false, "list<ref>", None),
            field_spec("breakdownAdr", false, "ref", None),
        ],
        other => {
            // Generic shape: id-identified types carry an id; everything carries
            // a type + name. Sufficient for type introspection of the long tail.
            let id_identified = is_stable_id_type(other);
            let mut v = vec![field_spec("type", true, "string", None)];
            if id_identified {
                v.push(field_spec("id", true, "string", None));
            }
            // `name` is the label on every type; id-identified types (whose identity is the id) require it.
            v.push(field_spec("name", true, "string", None));
            v
        }
    }
}

/// True when `type_name` is an id-identified element type (carries a stable id).
fn is_stable_id_type(type_name: &str) -> bool {
    STABLE_ID_KINDS.iter().any(|(ty, _, _)| *ty == type_name)
}

/// The set of recognised element-type names (for `describe_type` enumeration).
pub(crate) fn known_type_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = vec![
        "PartDef", "Part", "ItemDef", "Item", "PortDef", "Port", "ConnectionDef",
        "Connection", "InterfaceDef", "Interface", "ActionDef", "Action", "ConstraintDef",
        "Constraint", "CalculationDef", "Calculation", "StateDef", "State", "PlantDef", "FlowDef",
        "EnumerationDef", "Enumeration", "AttributeDef", "RequirementDef", "UseCaseDef",
        "UseCase", "ViewDef", "View", "ViewpointDef", "MetadataDef", "Metadata",
        "VerificationCaseDef", "VerificationCase", "AnalysisCaseDef", "AnalysisCase",
        "AllocationDef", "Allocation", "Diagram", "Document", "Package", "LibraryPackage", "Namespace",
        "Dependency", "FeatureDef", "FeatureModel", "Configuration", "Requirement", "TestCase", "TestPlan",
        "ADR", "Glossary",
    ];
    for (ty, _, _) in STABLE_ID_KINDS {
        if !names.contains(ty) {
            names.push(ty);
        }
    }
    names
}

/// Look up a finding code's human explanation from the embedded `validation` spec
/// section (GH #128). See [`explain_code_in`].
pub(crate) fn explain_code(code: &str) -> Option<String> {
    let (_, text) = spec::SECTIONS.iter().find(|(n, _)| *n == "validation")?;
    explain_code_in(text, code)
}

/// `true` for a cell that holds only a severity word (`error`, `Warning`, …) —
/// never an acceptable explanation.
fn is_severity_word(cell: &str) -> bool {
    matches!(
        cell.trim().trim_matches('*').to_ascii_lowercase().as_str(),
        "error" | "warning" | "info" | "information" | "informational"
    )
}

/// Find `code`'s explanation in a Markdown catalogue whose tables look like
/// `| Code | Condition |` or `| Code | Severity | Condition |`. The explanation
/// column is chosen by the most recent header row (`Condition`/`Description`/
/// `Meaning`/`Explanation`), falling back to the last column; a bare severity
/// word is never returned.
pub(crate) fn explain_code_in(text: &str, code: &str) -> Option<String> {
    let split = |line: &str| -> Vec<String> {
        line.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()
    };
    let mut expl_col: Option<usize> = None;
    let mut prev_was_table = false;
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('|') {
            prev_was_table = false;
            continue;
        }
        let cells = split(line);
        // A header row is the first row of a table: remember its explanation column.
        if !prev_was_table {
            prev_was_table = true;
            expl_col = cells.iter().position(|c| {
                matches!(
                    c.to_ascii_lowercase().as_str(),
                    "condition" | "description" | "meaning" | "explanation"
                )
            });
            continue;
        }
        if cells.len() < 2 {
            continue;
        }
        let cell_code = cells[0].trim_matches('`').trim();
        if !cell_code.eq_ignore_ascii_case(code) {
            continue;
        }
        let pick = expl_col
            .filter(|&i| i > 0 && i < cells.len())
            .unwrap_or(cells.len() - 1);
        let mut candidate = cells[pick].as_str();
        if candidate.is_empty() || is_severity_word(candidate) {
            // Header didn't help: take the first non-empty, non-severity cell.
            candidate = cells[1..]
                .iter()
                .map(String::as_str)
                .find(|c| !c.is_empty() && !is_severity_word(c))
                .unwrap_or("");
        }
        if !candidate.is_empty() {
            return Some(candidate.to_string());
        }
    }
    None
}

/// Apply a frontmatter-only / body update to a single file (preserve unknown
/// keys + body). Delegates the merge/split/reassemble mechanics to the shared
/// `syscribe_model::mutate::apply_update_fields` (also used by
/// `syscribe-server`'s `PUT /api/elements/{*qname}` handler) — this function
/// is now just the file I/O wrapper around it.
/// `out` with the element's resolved stereotype applications as `stereotypes` (REQ-TRS-META-060): the written
/// values plus declared defaults, specialisations and derived applications; absent when it applies none.
fn with_stereotypes(store: &McpStore, e: &syscribe_model::element::RawElement, mut out: Value) -> Value {
    if let (Some(apps), Some(obj)) = (syscribe_model::tagged_values::applications_json(&store.elements, &store.resolver, e), out.as_object_mut()) {
        obj.insert("stereotypes".into(), apps);
    }
    out
}

/// A stereotype name in a `metadata` clause that is no `MetadataDef` and that no element applies is an error,
/// not a silently empty result (REQ-TRS-META-061).
fn check_metadata_clauses(elements: &[syscribe_model::element::RawElement], clauses: &[&str]) -> Result<(), String> {
    let unknown = crate::query::unknown_metadata_names(elements, clauses);
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(format!("metadata names no MetadataDef of the model: {}", unknown.join(", ")))
    }
}

/// The message for a write to an element built into the tool (REQ-TRS-META-064).
/// Refuse a write whose provenance arguments are unusable: a bad actor id, or a stale `expect_hash`.
fn prov_precheck(p: &ProvArgs, target: Option<&Path>) -> Result<(), String> {
    if let Some(by) = &p.by {
        if !crate::provenance::valid_actor(by) {
            return Err(format!("`by` '{by}' is not a valid actor id (letters, digits, '.', '_' and '-', at most 64)"));
        }
    }
    if let (Some(want), Some(path)) = (&p.expect_hash, target) {
        let have = syscribe_model::fsio::file_hash(path).unwrap_or_else(|| "(unreadable)".to_string());
        if &have != want {
            return Err(format!("{} has changed since it was read (expected {want}, found {have}); re-read it and retry", path.display()));
        }
    }
    Ok(())
}

/// [`prov_precheck`] against an element: `expect_hash` is compared with its `contentHash` as `get_element`
/// returns it — for an overlaid imported element the hash of its base and overlay together.
fn prov_precheck_elem(p: &ProvArgs, e: &syscribe_model::element::RawElement) -> Result<(), String> {
    if p.expect_hash.is_none() {
        return prov_precheck(p, None);
    }
    if let Some(by) = &p.by {
        if !crate::provenance::valid_actor(by) {
            return Err(format!("`by` '{by}' is not a valid actor id (letters, digits, '.', '_' and '-', at most 64)"));
        }
    }
    if let Some(want) = &p.expect_hash {
        let have = syscribe_model::overlay::content_hash(e).unwrap_or_else(|| "(unreadable)".to_string());
        if &have != want {
            return Err(format!("{} has changed since it was read (expected {want}, found {have}); re-read it and retry", e.file_path));
        }
    }
    Ok(())
}

/// The project's agent policy as it applies to an MCP write (GH #442). Every MCP client is an agent, so the
/// rules always apply; there is no `--as-human` here — a person edits the file or uses the CLI.
struct PolicyCtx {
    policy: syscribe_model::agent_policy::Policy,
    /// The model root relative to the git root, with a trailing `/` (empty when they coincide).
    prefix: String,
}

impl PolicyCtx {
    fn load(model_root: &Path) -> Option<PolicyCtx> {
        let policy = syscribe_model::agent_policy::load(model_root)?;
        let prefix = std::fs::canonicalize(model_root)
            .ok()
            .and_then(|a| syscribe_model::config::detect_git_root(&a).and_then(|g| a.strip_prefix(&g).ok().map(|r| r.to_string_lossy().replace('\\', "/"))))
            .filter(|r| !r.is_empty())
            .map(|r| format!("{r}/"))
            .unwrap_or_default();
        Some(PolicyCtx { policy, prefix })
    }

    /// A write to `rel` (relative to the model root) may not touch a protected path.
    fn check_rel(&self, rel: &str) -> Result<(), String> {
        self.policy.check_path(&[format!("{}{}", self.prefix, rel), rel.to_string()]).map_err(|r| r.to_string())
    }

    fn check_status(&self, element_type: &str, status: &str) -> Result<(), String> {
        self.policy.check_status(element_type, status).map_err(|r| r.to_string())
    }

    /// `require_before_done` for a write that sets `status: done` on the element `qname` by leaving `path` with
    /// `content` (an update, or a new element created `done`): judged on the model as the write leaves it, so the
    /// evidence the same write supplies counts and waived evidence does not (GH #597). A write to an item already
    /// `done` that sets no status (or another one that keeps it done) is judged by `check_done_kept` (GH #603).
    #[allow(clippy::too_many_arguments)]
    fn check_done_write(
        &self,
        root: &Path,
        elements: &[syscribe_model::element::RawElement],
        config: &syscribe_model::config::ValidateConfig,
        qname: &str,
        status: Option<&str>,
        path: std::path::PathBuf,
        content: String,
    ) -> Result<(), String> {
        if self.policy.require_before_done.is_empty() {
            return Ok(());
        }
        // GH #603: a write to an item already `done` (that does not set the status again) may not remove or
        // waive its proof.
        let was_done = elements.iter().any(|e| {
            e.qualified_name == qname
                && e.frontmatter.element_type == Some(syscribe_model::element::ElementType::PlanningItem)
                && e.frontmatter.status.as_deref() == Some("done")
        });
        if status != Some("done") && !was_done {
            return Ok(());
        }
        let after = syscribe_model::mutate::elements_with(root, elements, &[(path, content)]);
        if status == Some("done") {
            self.policy.check_done_after(elements, &after, config, qname).map_err(|r| r.to_string())
        } else {
            self.policy.check_done_kept(elements, &after, config, qname).map_err(|r| r.to_string())
        }
    }
}

fn rel_in(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// The `status` a `fields` object sets, if any.
fn fields_status(fields: Option<&Value>) -> Option<String> {
    fields.and_then(|f| f.get("status")).and_then(|s| s.as_str()).map(String::from)
}

/// The git-dirty files under the model root and a hash of each one's content (`None`: deleted), keyed by
/// path relative to the repository root. Taken before and after a write to find the files it changed.
type Dirty = std::collections::BTreeMap<String, Option<String>>;

fn dirty_snapshot(model_root: &Path) -> Dirty {
    let mut out = Dirty::new();
    let Ok(abs) = std::fs::canonicalize(model_root) else { return out };
    let Some(root) = syscribe_model::config::detect_git_root(&abs) else { return out };
    let rel = abs.strip_prefix(&root).unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/");
    let mut cmd = std::process::Command::new("git");
    cmd.arg("-C").arg(&root).args(["status", "--porcelain=v1", "-z", "--untracked-files=all", "--"]).arg(if rel.is_empty() { "." } else { rel.as_str() });
    let Ok(o) = cmd.output() else { return out };
    for entry in String::from_utf8_lossy(&o.stdout).split('\0').filter(|e| e.len() > 3) {
        let path = entry[3..].to_string();
        let hash = syscribe_model::fsio::file_hash(&root.join(&path));
        out.insert(path, hash);
    }
    out
}

/// The snapshot to compare against, only when this write is going to be committed.
fn prov_snapshot(model_root: &Path, p: &ProvArgs) -> Option<Dirty> {
    (p.commit == Some(true) || crate::provenance::config_commit(model_root)).then(|| dirty_snapshot(model_root))
}

/// After a committed write: when asked (or configured), commit exactly the files it changed — those whose
/// content differs from before the write, byte for byte — with the actor as author and `Syscribe-*`
/// trailers. The result gains `commit` (the short id) or `commitError`.
fn prov_commit(model_root: &Path, res: &mut Value, p: &ProvArgs, tool: &str, summary: &str, before: Option<Dirty>) {
    if res.get("written").and_then(|w| w.as_bool()) != Some(true) {
        return;
    }
    let Some(before) = before else { return };
    let after = dirty_snapshot(model_root);
    let Some(root) = std::fs::canonicalize(model_root).ok().and_then(|a| syscribe_model::config::detect_git_root(&a)) else { return };
    let changed: Vec<std::path::PathBuf> = before
        .keys()
        .chain(after.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|k| before.get(*k) != after.get(*k))
        .map(|k| root.join(k))
        .collect();
    let g = crate::provenance::Globals { by: p.by.clone(), reason: p.reason.clone(), ..Default::default() };
    match crate::provenance::commit_paths(&changed, &[tool.to_string(), summary.to_string()], &g) {
        Ok(Some(sha)) => res["commit"] = json!(sha),
        Ok(None) => {}
        Err(m) => res["commitError"] = json!(format!("the change was written, but committing it failed: {m}")),
    }
}

fn builtin_refusal(e: &syscribe_model::element::RawElement) -> Option<String> {
    e.file_path.starts_with(syscribe_model::tagged_values::BUILTIN_PREFIX).then(|| {
        format!("'{}' is built into the tool and read-only; specialise it in a package of your own project instead", e.qualified_name)
    })
}

fn apply_update(path: &Path, fields: Option<&Value>, doc: Option<&str>) -> Result<(), String> {
    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let new_content = syscribe_model::mutate::apply_update_fields(&content, fields, doc)
        .map_err(|e| e.to_string())?;
    std::fs::write(path, new_content).map_err(|e| e.to_string())?;
    Ok(())
}

/// GH #578 (REQ-TRS-SETGEN-004): an element without a file of its own. `Err` with the refusal naming where its
/// fields are authored (a plugin's, annotated-source or SysML element; a `featureTree:` entry for a move or
/// delete, or for an edit of its `name` or body); `Ok(Some(entry))` for an edit of a `featureTree:` entry, made in
/// place in its sheet; `Ok(None)` for an element with a file of its own.
fn file_less(
    elements: &[syscribe_model::element::RawElement],
    target: &syscribe_model::element::RawElement,
    root: &Path,
    action: syscribe_model::fileless::WriteAction,
    fields: Option<&Value>,
    doc: Option<&str>,
) -> Result<Option<String>, String> {
    use syscribe_model::fileless::{self, Authored};
    if let Some(m) = fileless::write_refusal(elements, target, root, action) {
        return Err(m);
    }
    let Some(Authored::FeatureTreeEntry { sheet, entry }) = fileless::authored(elements, target, root) else { return Ok(None) };
    let at = format!("the entry `name: {entry}` of the `featureTree:` of {}", rel_file(&sheet.file_path, root));
    if fields.and_then(|f| f.get("name")).is_some() {
        return Err(format!(
            "'{}' is {at}: its name is its place in the feature tree; rename it with `edit_feature` (`rename`) instead. Nothing was written.",
            target.qualified_name
        ));
    }
    if doc.is_some() {
        return Err(format!("'{}' is {at}, which has no body; set its `doc` field instead. Nothing was written.", target.qualified_name));
    }
    Ok(Some(entry))
}

/// Apply `fields` to the `featureTree:` entry `entry` of the sheet at `path`, in place.
fn apply_entry_update(path: &Path, entry: &str, fields: Option<&Value>) -> Result<(), String> {
    let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let new_content = syscribe_model::fileless::edit_feature_entry(&content, entry, |d| {
        syscribe_model::mutate::apply_update_fields(d, fields, None).map_err(|e| e.to_string())
    })?;
    std::fs::write(path, new_content).map_err(|e| e.to_string())
}

/// The batch path must refuse what `update_element`/`delete_element` refuse: an entry synthesized
/// from a shared sheet file has no file of its own, so writing "it" writes the whole sheet.
fn refuse_synthesized(root: &Path, target: &syscribe_model::element::RawElement, r: &str, why: &str) -> Result<(), String> {
    if let Some(m) = builtin_refusal(target) {
        return Err(m);
    }
    let rel = Path::new(&target.file_path).strip_prefix(root).unwrap_or(Path::new(&target.file_path)).to_path_buf();
    if syscribe_model::walker::is_synthesized(target, &rel) {
        return Err(format!("'{r}' is synthesized from a shared sheet file ({}) — {why}; edit the sheet directly instead", target.file_path));
    }
    Ok(())
}

/// Apply one batch operation against the working model root `root`, re-reading
/// the current on-disk state so a later op can depend on an earlier one.
fn apply_op(root: &Path, op: &BatchOp, policy: Option<&PolicyCtx>) -> Result<(), String> {
    match op.op.as_str() {
        "create" => {
            if op.qname.is_none() && op.parent.is_none() {
                return Err("create op needs `qname` or `parent`".to_string());
            }
            let ty = op.r#type.as_deref().ok_or("create op missing `type`")?;
            let elems = walk_model(root).map_err(|e| e.to_string())?;
            let plan = plan_create_in(&elems, op.parent.as_deref(), op.qname.as_deref(), ty, op.fields.as_ref(), op.doc.as_deref())
                .map_err(|e| e.to_string())?;
            if let Some(m) = syscribe_model::overlay::create_refusal(&elems, root, &plan.rel) {
                return Err(m);
            }
            if let Some(ctx) = policy {
                ctx.check_rel(&plan.rel)?;
                if let Some(st) = fields_status(op.fields.as_ref()) {
                    ctx.check_status(ty, &st)?;
                    let config = syscribe_model::config::ValidateConfig::with_model_root(root);
                    ctx.check_done_write(root, &elems, &config, &plan.qname, Some(&st), root.join(&plan.rel), plan.content.clone())?;
                }
            }
            write_confined(root, &plan.rel, &plan.content).map_err(|e| e.to_string())
        }
        "update" => {
            let r = op.r#ref.as_deref().ok_or("update op missing `ref`")?;
            let elems = walk_model(root).map_err(|e| e.to_string())?;
            let resolver = Resolver::new(&elems);
            let target = resolver.resolve_ref(&elems, r).ok_or_else(|| format!("unresolved reference: {r}"))?;
            if let Some(entry) = file_less(&elems, target, root, syscribe_model::fileless::WriteAction::Edit, op.fields.as_ref(), op.doc.as_deref())? {
                let file = target.file_path.clone();
                if let Some(ctx) = policy {
                    ctx.check_rel(&rel_in(root, Path::new(&file)))?;
                }
                return apply_entry_update(Path::new(&file), &entry, op.fields.as_ref());
            }
            refuse_synthesized(root, target, r, "a field update here would patch the sheet's own top-level frontmatter, not this entry")?;
            // ADR-SYS-OVERLAY-001 point 6: an imported element's local fields go to its overlay.
            let file = syscribe_model::overlay::write_view(target, root)?.file_path.clone();
            if let Some(ctx) = policy {
                ctx.check_rel(&rel_in(root, Path::new(&file)))?;
                let st = fields_status(op.fields.as_ref());
                if let Some(st) = &st {
                    let ty = target.frontmatter.element_type.as_ref().map(syscribe_model::baseline::element_type_name).unwrap_or_default();
                    ctx.check_status(&ty, st)?;
                }
                // GH #597: judged with every field this operation sets, not only its status; GH #603: also a
                // write that leaves an item already done without its proof.
                if st.is_some() || target.frontmatter.status.as_deref() == Some("done") {
                    let (path, content) = syscribe_model::overlay::update_preview(target, root, op.fields.as_ref(), op.doc.as_deref())?;
                    let config = syscribe_model::config::ValidateConfig::with_model_root(root);
                    ctx.check_done_write(root, &elems, &config, &target.qualified_name, st.as_deref(), path, content)?;
                }
            }
            if target.imported.is_some() {
                return syscribe_model::overlay::apply_update_to(target, root, op.fields.as_ref(), op.doc.as_deref()).map(|_| ());
            }
            apply_update(Path::new(&file), op.fields.as_ref(), op.doc.as_deref())
        }
        "move" => {
            let r = op.r#ref.as_deref().ok_or("move op missing `ref`")?;
            let dest = op.dest.as_deref().ok_or("move op missing `dest`")?;
            let dest_n = dest.replace('/', "::");
            if !mv::valid_move_dest(&dest_n) {
                return Err(format!("invalid destination qualified name: {dest}"));
            }
            let elems = walk_model(root).map_err(|e| e.to_string())?;
            let resolver = Resolver::new(&elems);
            if let Some(ctx) = policy {
                if let Ok(plan) = mv::move_element(root, &elems, &resolver, r, &dest_n, true) {
                    for f in [plan.from_path.clone(), plan.to_path.clone()].into_iter().chain(plan.rewritten_files.iter().cloned()) {
                        ctx.check_rel(&rel_in(root, &f))?;
                    }
                }
            }
            mv::move_element(root, &elems, &resolver, r, &dest_n, false).map(|_| ())
        }
        "delete" => {
            let r = op.r#ref.as_deref().ok_or("delete op missing `ref`")?;
            let elems = walk_model(root).map_err(|e| e.to_string())?;
            let resolver = Resolver::new(&elems);
            let target = resolver.resolve_ref(&elems, r).ok_or_else(|| format!("unresolved reference: {r}"))?;
            file_less(&elems, target, root, syscribe_model::fileless::WriteAction::Delete, None, None)?;
            refuse_synthesized(root, target, r, "deleting it would delete every sibling entry in that file")?;
            if let Some(m) = syscribe_model::overlay::imported_refusal(target, "delete") {
                return Err(m);
            }
            let file = target.file_path.clone();
            if let Some(ctx) = policy {
                ctx.check_rel(&rel_in(root, Path::new(&file)))?;
            }
            std::fs::remove_file(&file).map_err(|e| e.to_string())
        }
        other => Err(format!("unknown op: {other}")),
    }
}

/// The write tools, hidden and rejected under `--read-only`.
const WRITE_TOOLS: &[&str] = &[
    "create_element",
    "update_element",
    "question",
    "move_element",
    "delete_element",
    "apply_changes",
    "ingest_results",
    "suspect_accept",
    "edit_feature",
    "bind",
    "scaffold",
];

fn is_write_tool(name: &str) -> bool {
    WRITE_TOOLS.contains(&name)
}

/// Read-only CLI report/analysis commands `run_report` may invoke. Anything else
/// (notably write commands like `move`) is refused.
const REPORT_ALLOWLIST: &[&str] = &[
    "audit",
    "stats",
    "digest",
    "summarize",
    "matrix",
    "magicgrid",
    "trade-study",
    "verification-depth",
    "testplan",
    "metrics",
    "cyber-risk",
    "co-analysis",
    "safety-case",
    "behavioral-coverage",
    "sbom",
    "zones",
    "conduits",
    "n2",
    "fmea",
    "hara",
    "fault-tree",
    "impact",
    "lint-docs",
];

/// Reject a caller-supplied `run_report` argument that would redirect the model
/// root, redirect output, use an absolute path, or escape via `..`. The model
/// root is fixed to the server's own `store.model_root`.
fn check_report_arg(a: &str) -> Result<(), String> {
    let bad = a == "-m"
        || a == "--model"
        || a.starts_with("-m")
        || a.starts_with("--model=")
        || a == "-o"
        || a == "--output"
        || a == "--out"
        || a.starts_with("--output=")
        || a.starts_with("--out=")
        || a.starts_with('/')
        || a.contains("..");
    if bad {
        return Err(format!(
            "argument '{a}' is not permitted (model/output redirection or path escape)"
        ));
    }
    Ok(())
}

/// After a committed write (or reload), tell the client the resource list changed
/// so it can re-fetch. Best-effort: a transport error is ignored.
async fn notify_committed(peer: &Peer<RoleServer>, res: &Value) {
    if res.get("written").and_then(|w| w.as_bool()) == Some(true) {
        let _ = peer.notify_resource_list_changed().await;
    }
}

// ── The handler ─────────────────────────────────────────────────────────────

pub struct SyscribeMcp {
    store: Arc<RwLock<McpStore>>,
    read_only: bool,
    /// The tools `tools/list` advertises (`--tools` / `[mcp] tools`, ADR-SYS-MCP-003).
    profile: toolset::Profile,
    /// The `health` answer for one model version (its file fingerprint).
    health_cache: std::sync::Mutex<Option<(u64, serde_json::Value)>>,
}

/// The names of every MCP tool (for the capabilities document).
pub fn tool_names() -> Vec<String> {
    let mut v: Vec<String> = SyscribeMcp::tool_router().list_all().iter().map(|t| t.name.to_string()).collect();
    v.sort();
    v
}

/// The tool profile of `syscribe mcp <args>`: `--tools`, else `[mcp] tools`, else every tool
/// (REQ-TRS-MCP-054). `Err` for an unknown name in `--tools`.
pub fn profile_from_args(args: &[String], model_root: &Path) -> Result<toolset::Profile, String> {
    toolset::profile_from(args, model_root, &tool_names())
}

/// The `initialize` instructions for `profile` (also `mcp --print-instructions`): they name only
/// the tools the profile advertises (REQ-TRS-MCP-054).
pub fn instructions_for(guide: &crate::agentguide::Guide, read_only: bool, profile: &toolset::Profile) -> String {
    let has = |t: &str| profile.selects(t) && !(read_only && is_write_tool(t));
    let note = (!profile.is_all()).then(|| profile.spec().to_string());
    crate::agentguide::mcp_instructions(guide, read_only, &has, note.as_deref())
}

/// The tools `tools/list` advertises under `profile`, with compacted schemas (REQ-TRS-MCP-052/-054).
pub(crate) fn listed_tools(read_only: bool, profile: &toolset::Profile) -> Vec<rmcp::model::Tool> {
    SyscribeMcp::tool_router()
        .list_all()
        .into_iter()
        .filter(|t| profile.selects(&t.name) && !(read_only && is_write_tool(&t.name)))
        .map(toolset::compact_tool)
        .collect()
}

#[tool_router]
impl SyscribeMcp {
    fn new(store: Arc<RwLock<McpStore>>, read_only: bool, profile: toolset::Profile) -> Self {
        Self { store, read_only, profile, health_cache: Default::default() }
    }

    #[tool(
        description = "Help on this server's tools: with no `tool`, every tool with its group, whether it is advertised and \
        a summary; with `tool`, its full help and input schema. Use before an unusual call.",
        annotations(read_only_hint = true)
    )]
    async fn tool_help(
        &self,
        Parameters(args): Parameters<ToolHelpArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let all = Self::tool_router().list_all();
        let advertised = |n: &str| self.profile.selects(n) && !(self.read_only && is_write_tool(n));
        let Some(name) = args.tool else {
            let tools: Vec<Value> = all
                .iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "group": toolset::group_of(&t.name),
                        "advertised": advertised(&t.name),
                        "summary": toolset::summary(t.description.as_deref().unwrap_or("")),
                    })
                })
                .collect();
            return ok(json!({
                "profile": self.profile.spec(),
                "readOnly": self.read_only,
                "profiles": {"core": ["core"], "standard": ["core", "planning"], "all": "every tool"},
                "groups": toolset::GROUPS.iter().map(|(g, _)| *g).collect::<Vec<_>>(),
                "enable": "start the server with `--tools <profile|group|tool,...>` or set `[mcp] tools` in .syscribe.toml",
                "tools": tools,
            }));
        };
        let Some(t) = all.into_iter().find(|t| t.name == name) else {
            let names = tool_names();
            let near = crate::suggest::nearest(&name, names.iter().map(String::as_str), 3);
            return tool_error(format!(
                "no tool named `{name}`{}; call tool_help with no `tool` for the list",
                if near.is_empty() { String::new() } else { format!(" (closest: {})", near.join(", ")) }
            ));
        };
        let mut help = toolset::help_entry(&name);
        if is_write_tool(&name) {
            help.push_str("\n\n");
            help.push_str(toolset::WRITE_NOTE);
        }
        let t = toolset::compact_tool(t);
        ok(json!({
            "name": t.name,
            "group": toolset::group_of(&t.name),
            "advertised": advertised(&t.name),
            "write": is_write_tool(&t.name),
            "description": t.description,
            "help": help,
            "inputSchema": Value::Object((*t.input_schema).clone()),
        }))
    }

    #[tool(
        description = "Fetch one element by id, qualified name or name. Summary by default; detail=true adds body, \
        frontmatter and docRendered (value references filled in); fields=[..] picks keys; config projects it \
        onto a Configuration.",
        annotations(read_only_hint = true)
    )]
    async fn get_element(
        &self,
        Parameters(args): Parameters<GetElementArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(base) => {
                // `config` (GH #601, REQ-TRS-VARVAL-005 #mcp): read the element as projected onto a Configuration.
                let projected: Option<(Vec<syscribe_model::element::RawElement>, String)> = match args.config.as_deref() {
                    None => None,
                    Some(c) => match syscribe_model::projection::resolve_config_flag(&store.elements, c) {
                        syscribe_model::projection::SelectionOutcome::Dormant => None,
                        syscribe_model::projection::SelectionOutcome::Error(m) => return tool_error(m),
                        syscribe_model::projection::SelectionOutcome::Resolved(sel) => Some((syscribe_model::projection::project(&store.elements, &sel), c.to_string())),
                    },
                };
                let view_resolver = projected.as_ref().map(|(v, _)| syscribe_model::resolver::Resolver::new(v));
                let (elements, resolver): (&[syscribe_model::element::RawElement], &syscribe_model::resolver::Resolver) = match (&projected, &view_resolver) {
                    (Some((v, _)), Some(r)) => (v, r),
                    _ => (&store.elements, &store.resolver),
                };
                let Some(e) = elements.iter().find(|x| x.qualified_name == base.qualified_name) else {
                    return tool_error(format!(
                        "'{}' is not active in configuration '{}' — its appliesWhen does not hold for that selection",
                        args.r#ref,
                        args.config.as_deref().unwrap_or_default()
                    ));
                };
                // GH #612 (REQ-TRS-BT-044 #json): the binding each variant-dependent entry derives in that Configuration.
                let entry_bindings = projected.as_ref().map(|(_, c)| crate::query::entry_bindings(&store.elements, c, &base.qualified_name)).unwrap_or_default();
                let lens = |mut v: Value| -> Value {
                    if let (Some((_, c)), Some(obj)) = (&projected, v.as_object_mut()) {
                        obj.insert("config".into(), Value::String(c.clone()));
                        if !entry_bindings.is_empty() {
                            obj.insert("entryBindings".into(), Value::Array(entry_bindings.iter().map(|b| b.to_json()).collect()));
                        }
                    }
                    v
                };
                // A `fields` projection wins: return only the requested frontmatter
                // keys, and no doc body (the most token-frugal view).
                if let Some(fields) = args.fields.as_ref().filter(|f| !f.is_empty()) {
                    let full = serde_json::to_value(&e.frontmatter).unwrap_or(Value::Null);
                    let mut fm = serde_json::Map::new();
                    for k in fields {
                        if let Some(v) = full.get(k) {
                            fm.insert(k.clone(), v.clone());
                        }
                    }
                    let mut out = elem_summary(e);
                    if let Some(obj) = out.as_object_mut() {
                        obj.insert("frontmatter".into(), Value::Object(fm));
                    }
                    ok(lens(with_stereotypes(&store, base, with_imported(base, out))))
                } else if args.detail {
                    let mut d = with_imported(base, elem_detail(e));
                    // Value references `{{Elem.attr}}` (GH #452): `doc` stays raw; the body with
                    // each reference replaced by its value and unit is added when it differs. Under
                    // `config` it is the projected body (feature placeholders substituted too).
                    let rendered = syscribe_model::value_refs::render(elements, resolver, &e.doc);
                    if let Some(obj) = d.as_object_mut() {
                        obj.insert("doc".into(), Value::String(base.doc.clone()));
                        if rendered != base.doc {
                            obj.insert("docRendered".into(), Value::String(rendered));
                        }
                    }
                    ok(lens(with_stereotypes(&store, base, d)))
                } else {
                    ok(lens(with_stereotypes(&store, base, with_imported(base, elem_summary(e)))))
                }
            }
            // A reference only a peer element matches (REQ-TRS-REPO-008): that element,
            // tagged with its repo and peer file, read-only.
            None => match peer_of(&store, &args.r#ref) {
                Some(pe) => {
                    use syscribe_model::peer_view::{detail_json, summary_json};
                    if let Some(fields) = args.fields.as_ref().filter(|f| !f.is_empty()) {
                        let full = serde_json::to_value(&pe.elem.frontmatter).unwrap_or(Value::Null);
                        let fm: Map<String, Value> =
                            fields.iter().filter_map(|k| full.get(k).map(|v| (k.clone(), v.clone()))).collect();
                        let mut out = summary_json(&store.config, &pe);
                        if let Some(obj) = out.as_object_mut() {
                            obj.insert("frontmatter".into(), Value::Object(fm));
                        }
                        ok(out)
                    } else if args.detail {
                        ok(detail_json(&store.config, &pe))
                    } else {
                        ok(summary_json(&store.config, &pe))
                    }
                }
                None => tool_error(format!("unresolved reference: {}", args.r#ref)),
            },
        }
    }

    #[tool(
        description = "Ranked element search over id, qualified name, display name, and body.",
        annotations(read_only_hint = true)
    )]
    async fn search(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let limit = args.limit.unwrap_or(20) as usize;
        let offset = args.offset.unwrap_or(0) as usize;
        let type_filter = args.r#type.as_deref();
        let status_filter = args.status.as_deref();
        let domain_filter = args.domain.as_deref();
        let query = args.query.as_deref().filter(|q| !q.is_empty());
        let query_lc = query.map(|q| q.to_lowercase());

        // Parse the optional custom-field `where` predicate up front.
        let where_pred = match args.r#where.as_deref() {
            Some(w) => match crate::query::parse_custom_where(w) {
                Ok(p) => Some(p),
                Err(e) => return tool_error(e),
            },
            None => None,
        };

        let clauses: Vec<&str> = args.metadata.iter().flatten().map(String::as_str).collect();
        if let Err(m) = check_metadata_clauses(&store.elements, &clauses) {
            return tool_error(m);
        }

        let mut scored: Vec<(u32, &RawElement, Option<syscribe_model::config::PeerElement<'_>>)> = Vec::new();
        for e in &store.elements {
            // ── query match: fuzzy score, else case-insensitive body match ──
            let score = match (&query, &query_lc) {
                (None, _) => 0,
                (Some(q), Some(q_lc)) => {
                    let fs = fuzzy_score(e, q);
                    if fs > 0 {
                        fs
                    } else if e.doc.to_lowercase().contains(q_lc.as_str()) {
                        0
                    } else {
                        continue; // query supplied but neither name/id/qname nor body matches
                    }
                }
                _ => 0,
            };
            // ── filters (logical AND) ──
            let fm = &e.frontmatter;
            if let Some(t) = type_filter {
                if fm.element_type.as_ref().map(type_label) != Some(t) {
                    continue;
                }
            }
            if let Some(s) = status_filter {
                if fm.status.as_deref() != Some(s) {
                    continue;
                }
            }
            if let Some(d) = domain_filter {
                let hit = fm.req_domain.as_deref() == Some(d) || fm.domain.as_deref() == Some(d);
                if !hit {
                    continue;
                }
            }
            if let Some(pred) = &where_pred {
                if !crate::query::where_matches(&store.elements, e, pred, true) {
                    continue;
                }
            }
            if !clauses.is_empty() && !crate::query::metadata_clauses_hold(&store.elements, e, &clauses) {
                continue;
            }
            scored.push((score, e, None));
        }
        // Peer elements of a `[repos]` composition matching the query (REQ-TRS-REPO-008),
        // each carrying `"repo"`. Only for a query: a filter-only listing stays local.
        // Metadata clauses name local profiles, so a peer element never matches one.
        if let (Some(q), Some(q_lc)) = (&query, &query_lc) {
            if clauses.is_empty() {
                for pe in syscribe_model::peer_view::all_peer_elements(&store.config) {
                    let e = pe.elem;
                    let fs = fuzzy_score(e, q);
                    if fs == 0 && !e.doc.to_lowercase().contains(q_lc.as_str()) {
                        continue;
                    }
                    let fm = &e.frontmatter;
                    if type_filter.is_some_and(|t| fm.element_type.as_ref().map(type_label) != Some(t))
                        || status_filter.is_some_and(|st| fm.status.as_deref() != Some(st))
                        || domain_filter.is_some_and(|d| fm.req_domain.as_deref() != Some(d) && fm.domain.as_deref() != Some(d))
                        || where_pred.as_ref().is_some_and(|p| !crate::query::where_matches(&pe.repo.model.elements, e, p, true))
                    {
                        continue;
                    }
                    scored.push((fs, e, Some(pe)));
                }
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        let total = scored.len();
        let results: Vec<Value> = scored
            .iter()
            .skip(offset)
            .take(limit)
            .map(|(s, e, peer)| match peer {
                Some(pe) => {
                    let mut v = syscribe_model::peer_view::summary_json(&store.config, pe);
                    if let Some(obj) = v.as_object_mut() {
                        obj.insert("score".into(), json!(s));
                    }
                    v
                }
                None => json!({
                    "qname": e.qualified_name,
                    "id": e.frontmatter.id,
                    "type": e.frontmatter.element_type.as_ref().map(type_label),
                    "name": e.frontmatter.name,
                    "score": s,
                }),
            })
            .collect();
        ok(json!({ "results": results, "total": total }))
    }

    #[tool(
        description = "List every element of a type, filtered like `search`.",
        annotations(read_only_hint = true)
    )]
    async fn list_by_type(
        &self,
        Parameters(args): Parameters<ListByTypeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let limit = args.limit.unwrap_or(100) as usize;
        let offset = args.offset.unwrap_or(0) as usize;
        let where_pred = match args.r#where.as_deref() {
            Some(w) => match crate::query::parse_custom_where(w) {
                Ok(p) => Some(p),
                Err(e) => return tool_error(e),
            },
            None => None,
        };
        let clauses: Vec<&str> = args.metadata.iter().flatten().map(String::as_str).collect();
        if let Err(m) = check_metadata_clauses(&store.elements, &clauses) {
            return tool_error(m);
        }
        let matching: Vec<&RawElement> = store
            .elements
            .iter()
            .filter(|e| e.frontmatter.element_type.as_ref().map(type_label) == Some(args.r#type.as_str()))
            .filter(|e| where_pred.as_ref().is_none_or(|p| crate::query::where_matches(&store.elements, e, p, true)))
            .filter(|e| clauses.is_empty() || crate::query::metadata_clauses_hold(&store.elements, e, &clauses))
            .collect();
        // `repos: true` (REQ-TRS-REPO-011, the CLI `list --repos`): the peer elements of the
        // type follow the local ones, each with `"repo"`. Metadata clauses name local profiles,
        // so a peer element never matches one.
        let peers: Vec<syscribe_model::config::PeerElement<'_>> = if args.repos == Some(true) && clauses.is_empty() {
            syscribe_model::peer_view::all_peer_elements(&store.config)
                .filter(|pe| pe.elem.frontmatter.element_type.as_ref().map(type_label) == Some(args.r#type.as_str()))
                .filter(|pe| where_pred.as_ref().is_none_or(|p| crate::query::where_matches(&pe.repo.model.elements, pe.elem, p, true)))
                .collect()
        } else {
            Vec::new()
        };
        let total = matching.len() + peers.len();
        let local_rows = matching.iter().map(|e| {
            json!({
                "qname": e.qualified_name,
                "id": e.frontmatter.id,
                "name": e.frontmatter.name,
            })
        });
        let peer_rows = peers.iter().map(|pe| {
            json!({
                "qname": store.config.peer_display_name(pe),
                "id": pe.elem.frontmatter.id,
                "name": pe.elem.frontmatter.name,
                "peerQualifiedName": pe.elem.qualified_name,
                "file": pe.elem.file_path,
                "repo": pe.repo.alias,
                "readOnly": true,
            })
        });
        let items: Vec<Value> = local_rows.chain(peer_rows).skip(offset).take(limit).collect();
        ok(json!({ "items": items, "total": total }))
    }

    #[tool(
        description = "Containment subtree rooted at an element (or the model root).",
        annotations(read_only_hint = true)
    )]
    async fn tree(
        &self,
        Parameters(args): Parameters<TreeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let depth = args.depth.unwrap_or(2) as usize;
        let root = match &args.r#ref {
            Some(r) => match store.resolver.resolve_ref(&store.elements, r) {
                Some(e) => e.qualified_name.clone(),
                // A peer element (REQ-TRS-REPO-011): a leaf, with the local elements linking to it.
                None => match peer_of(&store, r) {
                    Some(pe) => return ok(peer_leaf_json(&store, &pe)),
                    None => return tool_error(format!("unresolved reference: {r}")),
                },
            },
            None => String::new(),
        };
        ok(tree_json(&store, &root, depth))
    }

    #[tool(
        description = "Adjacent graph nodes of an element, by edge kind and direction.",
        annotations(read_only_hint = true)
    )]
    async fn neighbors(
        &self,
        Parameters(args): Parameters<NeighborsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let qname = match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(e) => e.qualified_name.clone(),
            None => {
                // A peer element (REQ-TRS-REPO-008): its own references, typed in the peer's
                // namespace and not followed, and the local elements linking to it.
                let Some(pe) = peer_of(&store, &args.r#ref) else {
                    return tool_error(format!("unresolved reference: {}", args.r#ref));
                };
                return ok(peer_neighbors(&store, &pe, args.direction.as_deref().unwrap_or("both")));
            }
        };
        let direction = args.direction.as_deref().unwrap_or("both");
        let filter: Option<HashSet<String>> = args.edges.map(|v| v.into_iter().collect());
        let want = |k: &EdgeKind| filter.as_ref().is_none_or(|set| set.contains(k.name()));
        let Some(&ni) = store.node_idx.get(&qname) else {
            return ok(json!({ "out": [], "in": [] }));
        };
        let mut out = Vec::new();
        let mut inb = Vec::new();
        if direction == "out" || direction == "both" {
            for e in store.graph.edges_directed(ni, Direction::Outgoing) {
                if !want(e.weight()) {
                    continue;
                }
                let tq = store.graph[e.target()].clone();
                let id = store.resolver.get(&store.elements, &tq).and_then(|x| x.frontmatter.id.clone());
                out.push(json!({ "edge": e.weight().name(), "qname": tq, "id": id }));
            }
        }
        if direction == "in" || direction == "both" {
            for e in store.graph.edges_directed(ni, Direction::Incoming) {
                if !want(e.weight()) {
                    continue;
                }
                let sq = store.graph[e.source()].clone();
                let id = store.resolver.get(&store.elements, &sq).and_then(|x| x.frontmatter.id.clone());
                inb.push(json!({ "edge": e.weight().name(), "qname": sq, "id": id }));
            }
        }
        ok(json!({ "out": out, "in": inb }))
    }

    #[tool(
        description = "Walk the typed-edge model graph from a node, returning nodes and edges.",
        annotations(read_only_hint = true)
    )]
    async fn graph_query(
        &self,
        Parameters(args): Parameters<GraphQueryArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let from = match store.resolver.resolve_ref(&store.elements, &args.from) {
            Some(e) => e.qualified_name.clone(),
            None => match peer_of(&store, &args.from) {
                // A peer element (REQ-TRS-REPO-011): a leaf; inbound, the local elements linking to it.
                Some(pe) => return ok(peer_graph_query(&store, &pe, &args)),
                None => return tool_error(format!("unresolved reference: {}", args.from)),
            },
        };
        let direction = args.direction.as_deref().unwrap_or("both");
        let filter: Option<HashSet<String>> = args.edges.map(|v| v.into_iter().collect());
        let depth = args.depth.map(|d| d as usize);
        let (nodes, edges) = graph_bfs(&store, &from, &filter, direction, depth);
        let nodes_json: Vec<Value> = nodes.iter().map(|(q, _)| node_json(&store, q)).collect();
        let edges_json: Vec<Value> = edges
            .iter()
            .map(|(f, t, k)| json!({ "from": f, "to": t, "edge": k }))
            .collect();
        ok(json!({ "nodes": nodes_json, "edges": edges_json }))
    }

    #[tool(
        description = "Verification/derivation trace for a requirement: who verifies it, its derived children, and what it \
        derives from.",
        annotations(read_only_hint = true)
    )]
    async fn trace(
        &self,
        Parameters(args): Parameters<TraceArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let elem = match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(e) => e,
            None => {
                // A peer element (REQ-TRS-REPO-008): the local elements tracing to it; links
                // inside the peer (its own `derivedFrom:`) are not followed.
                let Some(pe) = peer_of(&store, &args.r#ref) else {
                    return tool_error(format!("unresolved reference: {}", args.r#ref));
                };
                let kind = args.kind.as_deref().unwrap_or("verification");
                let pick = |on: bool, rel: &str| -> Vec<Value> {
                    if !on {
                        return Vec::new();
                    }
                    peer_referrers(&store, &pe, Some(rel)).iter().map(|(e, _)| ref_entry(&store, &e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone()))).collect()
                };
                return ok(json!({
                    "ref": syscribe_model::peer_view::summary_json(&store.config, &pe),
                    "verifiedBy": pick(kind == "verification" || kind == "all", "verifies"),
                    "derivedChildren": pick(kind == "derivation" || kind == "all", "derivedFrom"),
                    "derivedFrom": [],
                }));
            }
        };
        let key = elem
            .frontmatter
            .id
            .clone()
            .unwrap_or_else(|| elem.qualified_name.clone());
        let ref_node = json!({
            "qname": elem.qualified_name,
            "id": elem.frontmatter.id,
            "type": elem.frontmatter.element_type.as_ref().map(type_label),
            "name": elem.frontmatter.name,
        });
        // REQ-TRS-LINKTYPE-006 — a `coverage = true` user-defined link extending
        // derivedFrom counts as a parent here (reporting view, as `trace`).
        let cov = syscribe_model::link_types::coverage_view(&store.elements, &store.config.link_types);
        let derived_from_keys = store
            .resolver
            .by_qname
            .get(&elem.qualified_name)
            .and_then(|&i| cov.get(i))
            .unwrap_or(elem)
            .frontmatter
            .derived_from
            .clone()
            .unwrap_or_default();

        let kind = args.kind.as_deref().unwrap_or("verification");
        let include_ver = kind == "verification" || kind == "all";
        let include_der = kind == "derivation" || kind == "all";

        let result = store.validation();
        let verified_by: Vec<Value> = if include_ver {
            result
                .verified_by
                .get(&key)
                .map(|ids| ids.iter().map(|id| ref_entry(&store, id)).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let derived_children: Vec<Value> = if include_der {
            result
                .derived_children
                .get(&key)
                .map(|ids| ids.iter().map(|id| ref_entry(&store, id)).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let derived_from: Vec<Value> = if include_der {
            derived_from_keys
                .iter()
                .map(|k| ref_entry(&store, k))
                .collect()
        } else {
            Vec::new()
        };

        ok(json!({
            "ref": ref_node,
            "verifiedBy": verified_by,
            "derivedChildren": derived_children,
            "derivedFrom": derived_from,
        }))
    }

    #[tool(
        description = "Change impact: what an element reaches downstream (dependents) or upstream (dependencies), or what \
        changed `files` / a git `since` revision touch, with the requirements and tests left unreviewed.",
        annotations(read_only_hint = true)
    )]
    async fn impact(
        &self,
        Parameters(args): Parameters<ImpactArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        if args.files.is_some() || args.since.is_some() {
            if args.r#ref.is_some() {
                return tool_error("give either `ref` or `files`/`since`, not both".to_string());
            }
            let Some(git_root) = syscribe_model::config::detect_git_root(&store.model_root) else {
                return tool_error("the model is not inside a git repository, which `files`/`since` need".to_string());
            };
            let mut changed: Vec<String> = args
                .files
                .iter()
                .flatten()
                .map(|f| crate::impactfiles::to_git_rel(&git_root, Path::new(f)).unwrap_or_else(|| f.clone()))
                .collect();
            if let Some(rev) = &args.since {
                match crate::impactfiles::changed_since(&git_root, rev) {
                    Ok(mut more) => changed.append(&mut more),
                    Err(m) => return tool_error(m),
                }
            }
            changed.sort();
            changed.dedup();
            let direction = match args.direction.as_deref().unwrap_or("both") {
                "upstream" => crate::impact::Direction::Upstream,
                "downstream" => crate::impact::Direction::Downstream,
                _ => crate::impact::Direction::Both,
            };
            let depth = Some(args.depth.map(|d| d as usize).unwrap_or(crate::impactfiles::DEFAULT_DEPTH));
            let report = crate::impactfiles::analyse(&store.elements, &store.config, &git_root, &changed, direction, depth);
            return ok(json!({ "schemaVersion": "1.0", "report": report }));
        }
        let Some(root_ref) = args.r#ref.as_deref() else {
            return tool_error("`ref` is required unless `files` or `since` is given".to_string());
        };
        let from = match store.resolver.resolve_ref(&store.elements, root_ref) {
            Some(e) => e.qualified_name.clone(),
            None => {
                let Some(pe) = peer_of(&store, root_ref) else {
                    return tool_error(format!("unresolved reference: {root_ref}"));
                };
                return ok(peer_impact(&store, &pe, &args));
            }
        };
        // Edges point from the referencing element to its referent (e.g. Derived
        // --supertype--> Base), so a node's *dependents* are reached by walking
        // incoming edges. "downstream" therefore traverses inbound edges.
        let direction = match args.direction.as_deref().unwrap_or("downstream") {
            "upstream" => "out",
            "both" => "both",
            _ => "in",
        };
        let filter: Option<HashSet<String>> = args.edges.map(|v| v.into_iter().collect());
        let depth = args.depth.map(|d| d as usize);
        let (nodes, _edges) = graph_bfs(&store, &from, &filter, direction, depth);
        let affected: Vec<Value> = nodes
            .iter()
            .filter(|(_, dist)| *dist > 0)
            .map(|(q, dist)| {
                let e = store.resolver.get(&store.elements, q);
                json!({
                    "qname": q,
                    "id": e.and_then(|e| e.frontmatter.id.clone()),
                    "type": e.and_then(|e| e.frontmatter.element_type.as_ref().map(|t| type_label(t).to_string())),
                    "distance": dist,
                })
            })
            .collect();
        let total = affected.len();
        ok(json!({ "affected": affected, "total": total }))
    }

    #[tool(
        description = "Validation findings for the whole model, filtered by severity.",
        annotations(read_only_hint = true)
    )]
    async fn validate(
        &self,
        Parameters(args): Parameters<ValidateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        // `new_since` re-validates the model at another revision, which installs that model's
        // process-wide vocabularies for a moment; take the write lock so no other tool runs meanwhile.
        let write_guard;
        let read_guard;
        let store: &McpStore = if args.new_since.is_some() {
            write_guard = self.store.write().await;
            &write_guard
        } else {
            read_guard = self.store.read().await;
            &read_guard
        };
        // ADR-SYS-RECUR-001 D6: the agenda codes only as of an explicit date (never cached: they depend on it).
        let result = match args.as_of.as_deref() {
            Some(d) => match syscribe_model::recurrence::parse_as_of(d) {
                Ok(date) => {
                    let mut cfg = store.config.clone();
                    cfg.as_of = Some(date);
                    std::sync::Arc::new(validate_with_config(&store.elements, &cfg))
                }
                Err(m) => return tool_error(format!("asOf {m}")),
            },
            None => store.validation(),
        };
        let mut is_new: Vec<bool> = vec![true; result.findings.len()];
        let mut preexisting = 0u64;
        if let Some(rev) = &args.new_since {
            let source = syscribe_model::finding_baseline::Source::Rev(rev.clone());
            match syscribe_model::finding_baseline::mark_new(&source, &result.findings, &store.elements, &store.config, &|e, c| {
                validate_with_config(e, c).findings
            }) {
                Ok(marks) => is_new = marks,
                Err(m) => return tool_error(m),
            }
        }
        let rank = |s: &str| match s {
            "error" => 2,
            "warning" => 1,
            _ => 0,
        };
        let threshold = rank(args.severity.as_deref().unwrap_or("warning"));
        let root = &store.model_root;
        let file_filter = args.file.as_deref();
        let mut included: Vec<Value> = Vec::new();
        let (mut ce, mut cw, mut ci) = (0u64, 0u64, 0u64);
        for (f, new) in result.findings.iter().zip(&is_new) {
            let sev = severity_str(&f.severity);
            if rank(sev) < threshold {
                continue;
            }
            if !*new {
                preexisting += 1;
                continue;
            }
            if let Some(target) = file_filter {
                if rel_file(&f.file, root) != *target && !f.file.ends_with(target) {
                    continue;
                }
            }
            match sev {
                "error" => ce += 1,
                "warning" => cw += 1,
                _ => ci += 1,
            }
            included.push(finding_json(f, root));
        }
        if let Some(limit) = args.limit {
            included.truncate(limit as usize);
        }
        let mut out = json!({
            "findings": included,
            "counts": { "error": ce, "warning": cw, "info": ci },
        });
        if args.new_since.is_some() {
            out["preexisting"] = json!(preexisting);
        }
        ok(out)
    }

    #[tool(
        description = "The PlanningItems' inline questions (decisions awaiting an answer), model-wide or for one item, with \
        status, recommendation, answer and answerBy (human: never answer it).",
        annotations(read_only_hint = true)
    )]
    async fn questions(&self, Parameters(args): Parameters<QuestionsArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let status = if args.open.unwrap_or(false) { Some("open".to_string()) } else { args.status };
        match crate::questions::select(&store.elements, &crate::questions::Filter { status, item: args.item }) {
            Ok(qs) => ok(json!({ "schemaVersion": "1.0", "questions": crate::questions::json_rows(&store.model_root, &store.elements, &qs) })),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "Create a feature, Configuration or parameter that is right the first time (kind = feature | \
        configuration | parameter): derived FEAT id, valid CONF id and stage. Refuses a change adding an \
        error.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn scaffold(&self, Parameters(args): Parameters<ScaffoldArgs>, peer: Peer<RoleServer>) -> Result<CallToolResult, ErrorData> {
        use crate::newcmd::Request;
        let mut store = self.store.write().await;
        let req = match args.kind.as_str() {
            "feature" => match args.under.clone() {
                Some(under) => Request::Feature { name: args.name.clone(), under, group: args.group.clone(), mandatory: args.mandatory.unwrap_or(false), id: args.id.clone() },
                None => return tool_error("kind=feature needs `under`".to_string()),
            },
            "configuration" => Request::Configuration {
                id: args.name.clone(),
                name: args.display_name.clone(),
                from: args.from.clone(),
                stage: args.stage.clone(),
                feature_model: args.feature_model.clone(),
                under: args.under.clone(),
                select: args.select.clone().unwrap_or_default().into_iter().collect(),
            },
            // `under` names a parameter's feature; the older `feature` is still read (GH #621).
            "parameter" => match args.feature.clone().or_else(|| args.under.clone()) {
                Some(feature) => Request::Parameter {
                    feature,
                    name: args.name.clone(),
                    ty: args.ty.clone(),
                    unit: args.unit.clone(),
                    range: args.range.clone(),
                    enum_values: args.enum_values.clone().unwrap_or_default(),
                    default: args.default.clone(),
                    required: args.required.unwrap_or(false),
                    // `stage` is a parameter's earliest stage; the older `param_stage` is still read.
                    stage: args.param_stage.clone().or_else(|| args.stage.clone()),
                    latest: args.latest.clone(),
                },
                None => return tool_error("kind=parameter needs `under` (the feature it belongs to)".to_string()),
            },
            other => return tool_error(format!("unknown kind '{other}' (feature, configuration, parameter)")),
        };
        let plan = match crate::newcmd::plan(&store.model_root, &store.elements, &req) {
            Ok(p) => p,
            Err((_, m)) => return tool_error(m),
        };
        let root = store.model_root.clone();
        let files: Vec<(String, String)> = plan.files.iter().map(|f| (rel_file(&f.path.to_string_lossy(), &root), f.content.clone())).collect();
        for (rel, _) in &files {
            if let Some(Err(m)) = PolicyCtx::load(&root).map(|ctx| ctx.check_rel(rel)) {
                return tool_error(m);
            }
        }
        if let Some(f) = plan.files.iter().find(|f| !f.creates) {
            if let Err(m) = prov_precheck(&args.prov, Some(f.path.as_path())) {
                return tool_error(m);
            }
        }
        let summary_line = format!("new {} {}", plan.kind, plan.target);
        let extra = extra_map(json!({ "kind": plan.kind, "target": plan.target, "files": files.iter().map(|(r, _)| r.clone()).collect::<Vec<_>>() }));
        let apply = move |root: &Path| -> Result<(), String> {
            for (rel, content) in &files {
                let p = root.join(rel);
                if let Some(d) = p.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                std::fs::write(&p, content).map_err(|e| e.to_string())?;
            }
            Ok(())
        };
        let snapshot = prov_snapshot(&store.model_root, &args.prov);
        let mut preview = guarded_write(&mut store, true, true, extra.clone(), &apply);
        dedupe_delta(&mut preview);
        let new_errors = refusing_new_errors(&preview);
        let mut res = if args.dry_run {
            preview
        } else if new_errors > 0 {
            preview["reason"] = json!(format!("refused: it would introduce {new_errors} error(s)"));
            preview
        } else {
            guarded_write(&mut store, false, true, extra, &apply)
        };
        prov_commit(&store.model_root.clone(), &mut res, &args.prov, "scaffold", &summary_line, snapshot);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "One cheap project summary for a status bar: error/warning counts and top codes, orphan and \
        unverified requirements, stale evidence, failing Configurations, overall status.",
        annotations(read_only_hint = true)
    )]
    async fn health(&self) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(crate::health::cached(&self.health_cache, store.fingerprint, || crate::health::compute(&store.elements, &store.config, store.config.results.as_ref())))
    }

    #[tool(
        description = "What each stage of a Configuration's derivedFrom chain decided (selections, bindings, stage), the \
        effective values with provenance, and what is still open by stage.",
        annotations(read_only_hint = true)
    )]
    async fn timeline(&self, Parameters(args): Parameters<TimelineArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::timeline::compute(&store.elements, &args.configuration) {
            Ok(v) => ok(v),
            Err((_, m)) => tool_error(m),
        }
    }

    #[tool(
        description = "Write one parameter binding or feature selection into a Configuration, checked first (range, \
        unit, stage). A new error refuses it, except E216-E220/E244 (written and listed). Returns the value \
        replaced.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn bind(&self, Parameters(args): Parameters<BindArgs>, peer: Peer<RoleServer>) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;
        let req = crate::bind::Request { configuration: args.configuration.clone(), target: args.target.clone(), value: args.value.clone(), declare_override: args.declare_override };
        let plan = match crate::bind::plan(&store.elements, &req) {
            Ok(p) => p,
            Err((_, m)) => return tool_error(m),
        };
        if let Err(m) = prov_precheck(&args.prov, Some(Path::new(&plan.file))) {
            return tool_error(m);
        }
        let rel = rel_file(&plan.file, &store.model_root);
        if let Some(Err(m)) = PolicyCtx::load(&store.model_root).map(|ctx| ctx.check_rel(&rel)) {
            return tool_error(m);
        }
        let summary_line = format!("bind {} {} {}", plan.configuration, plan.key, args.value);
        let extra = extra_map(json!({ "target": { "kind": plan.kind, "key": plan.key }, "previous": plan.previous, "stage": plan.stage, "configuration": plan.configuration, "override": plan.overrides.as_ref().map(|o| json!({ "from": o.from, "was": o.was, "declared": o.declared, "closed": o.closed })) }));
        let content = plan.new_content.clone();
        let apply = move |root: &Path| -> Result<(), String> { std::fs::write(root.join(&rel), &content).map_err(|e| e.to_string()) };
        let snapshot = prov_snapshot(&store.model_root, &args.prov);
        // The guarded write only gates unresolved references; a binding must also not add *any* error (a range, a unit,
        // a stage window, a narrowing), so preview first and commit only a clean one.
        let mut preview = guarded_write(&mut store, true, true, extra.clone(), &apply);
        dedupe_delta(&mut preview);
        let new_errors = refusing_new_errors(&preview);
        let mut res = if args.dry_run {
            preview
        } else if new_errors > 0 {
            preview["reason"] = json!(format!("refused: the binding would introduce {new_errors} error(s)"));
            preview
        } else {
            guarded_write(&mut store, false, true, extra, &apply)
        };
        prov_commit(&store.model_root.clone(), &mut res, &args.prov, "bind", &summary_line, snapshot);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Which Configurations change validity or projection if an element (feature, constraint, parameter) \
        were edited as proposed. Evaluated on a candidate copy; nothing is written.",
        annotations(read_only_hint = true)
    )]
    async fn change_impact(&self, Parameters(args): Parameters<ChangeImpactArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let req = crate::changeimpact::Request { element: args.element, set: args.set, parameter: args.parameter.map(|p| (p.name, p.set)) };
        match crate::changeimpact::compute(&store.model_root, &store.elements, &store.config, &req) {
            Ok(v) => ok(v),
            Err((_, m)) => tool_error(m),
        }
    }

    #[tool(
        description = "One page of a tree node's direct children with id, type, status, file and counters (children, tests, \
        errors, warnings). view=configurations walks the Configuration tree.",
        annotations(read_only_hint = true)
    )]
    async fn children(&self, Parameters(args): Parameters<ChildrenArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        // A peer element (REQ-TRS-REPO-011) in the containment view: no children here (its
        // members live in its own repository), with the local elements linking to it.
        if let Some(of) = args.of.as_deref().filter(|_| args.view.as_deref().is_none_or(|v| v == "containment")) {
            if let Some(pe) = peer_of(&store, of) {
                let limit = args.limit.unwrap_or(crate::children::DEFAULT_LIMIT as u32);
                return ok(json!({
                    "schemaVersion": "1.0",
                    "view": "containment",
                    "of": of,
                    "total": 0,
                    "offset": args.offset.unwrap_or(0),
                    "limit": limit,
                    "nextOffset": Value::Null,
                    "children": [],
                    "element": syscribe_model::peer_view::summary_json(&store.config, &pe),
                    "linkedFrom": peer_linked_from(&store, &pe),
                }));
            }
        }
        let validation = store.validation();
        let findings = &validation.findings;
        let req = crate::children::Request { of: args.of, view: args.view, offset: args.offset.unwrap_or(0) as usize, limit: args.limit.map(|l| l as usize) };
        match crate::children::compute(&store.elements, &findings, &req) {
            Ok(v) => ok(v),
            Err((_, m)) => tool_error(m),
        }
    }

    #[tool(
        description = "Why a feature is forced on, forced off, free or in conflict for a partial selection: the choices and \
        constraints causing it, and what would have to change to select it.",
        annotations(read_only_hint = true)
    )]
    async fn explain_feature(&self, Parameters(args): Parameters<ExplainFeatureArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let req = crate::propagate::Request { from: args.from, select: args.select.unwrap_or_default(), stage: None };
        match crate::explainfeature::compute(&store.elements, &args.feature, &req) {
            Ok(v) => ok(v),
            Err((_, m)) => tool_error(m),
        }
    }

    #[tool(
        description = "What a partial feature selection forces: features forced on, off or free, whether it can be \
        completed (else the clash), the products left and one completion. Writes nothing.",
        annotations(read_only_hint = true)
    )]
    async fn propagate(&self, Parameters(args): Parameters<PropagateArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let req = crate::propagate::Request { from: args.from, select: args.select.unwrap_or_default(), stage: args.stage };
        match crate::propagate::compute(&store.elements, &req) {
            Ok(v) => ok(v),
            Err((_, m)) => tool_error(m),
        }
    }

    #[tool(
        description = "Bounded briefing bundle for an element or PlanningItem: body, neighbours, tests and verdicts, \
        findings; for a PlanningItem its requirements, design, code paths and hazards. Prefer it to several \
        reads.",
        annotations(read_only_hint = true)
    )]
    async fn context(&self, Parameters(args): Parameters<ContextArgs>) -> Result<CallToolResult, ErrorData> {
        let max = args.max_bytes.map(|m| m as usize).unwrap_or(crate::context::DEFAULT_MAX_BYTES);
        if max < crate::context::MIN_MAX_BYTES {
            return tool_error(format!("max_bytes must be at least {}", crate::context::MIN_MAX_BYTES));
        }
        let store = self.store.read().await;
        let result = store.validation();
        // A peer element (REQ-TRS-REPO-011): briefed over the local elements plus a link-less
        // stand-in for it — a leaf upstream, with the local elements linking to it downstream.
        if let Some(pe) = peer_of(&store, &args.element) {
            let view = syscribe_model::peer_view::stand_in_view(&store.elements, &store.resolver, &store.config, &pe);
            return match crate::context::build(&view.elements, store.config.results.as_ref(), &result.findings, &store.config, &view.qname, args.depth.unwrap_or(1) as usize) {
                Ok(mut b) => {
                    let shown = store.config.peer_display_name(&pe);
                    for list in [&mut b.upstream, &mut b.downstream, &mut b.verification] {
                        list.iter_mut().for_each(|v| relabel(v, &view.qname, &shown));
                    }
                    if let Some(o) = b.element.as_object_mut() {
                        o.insert("qualifiedName".into(), json!(shown));
                        o.insert("peerQualifiedName".into(), json!(pe.elem.qualified_name));
                        o.insert("repo".into(), json!(pe.repo.alias));
                        o.insert("readOnly".into(), json!(true));
                    }
                    relabel(&mut b.element, &view.qname, &shown);
                    Ok(CallToolResult::success(vec![Content::text(crate::context::render(b, crate::context::Format::Json, max))]))
                }
                Err(m) => tool_error(format!("peer element: {m}")),
            };
        }
        match crate::context::build(&store.elements, store.config.results.as_ref(), &result.findings, &store.config, &args.element, args.depth.unwrap_or(1) as usize) {
            Ok(b) => Ok(CallToolResult::success(vec![Content::text(crate::context::render(b, crate::context::Format::Json, max))])),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "A PlanningItem's breakdown: child items as a tree with status, owner, claim, blockers, open \
        questions and a roll-up of leaves done.",
        annotations(read_only_hint = true)
    )]
    async fn steps(&self, Parameters(args): Parameters<StepsArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::steps::tree(&store.elements, &store.config, &args.item) {
            Ok(full) => {
                let roll = crate::steps::rollup(&full);
                let notes = crate::steps::hints(&full);
                let shown = if args.open.unwrap_or(false) { crate::steps::prune_done(&full, true).unwrap_or_else(|| full.clone()) } else { full };
                ok(json!({ "schemaVersion": "1.0", "rollup": roll, "hints": notes, "tree": shown }))
            }
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "The PlanningItem to take next (unclaimed, unblocked leaf, most pressing first) with its hazards, \
        and every item not offered with the reason. Take it with the CLI `claim`, never a tool.",
        annotations(read_only_hint = true)
    )]
    async fn next_item(&self, Parameters(args): Parameters<NextItemArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        // Recurring items are judged as of today (the CLI `next --as-of` takes another date).
        let as_of = syscribe_model::recurrence::local_today();
        ok(crate::workflow_cmd::next_json(&store.model_root, &store.elements, &store.config, as_of, args.limit.unwrap_or(5).max(1) as usize))
    }

    #[tool(
        description = "Agenda of recurring checks and expiry dates. Never compute due dates.",
        annotations(read_only_hint = true)
    )]
    async fn due(&self, Parameters(args): Parameters<DueArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let as_of = match args.as_of.as_deref().map(syscribe_model::recurrence::parse_as_of) {
            Some(Ok(d)) => d,
            Some(Err(m)) => return tool_error(format!("asOf {m}")),
            None => syscribe_model::recurrence::local_today(),
        };
        let within = None;
        // Model-wide; the CLI `due` adds --type, --within and --config (kept off the tool to fit the tools/list budget).
        let opts = crate::due::DueOptions { as_of, within, types: Vec::new() };
        ok(crate::due::due_json(&store.elements, &store.config, &opts))
    }

    #[tool(
        description = "Whether a PlanningItem may be called done and exactly what is missing (steps, questions, blockers, \
        evidence, validate, gates, trace-code), each pass, fail, skip or handoff. Never sets the status.",
        annotations(read_only_hint = true)
    )]
    async fn done_check(&self, Parameters(args): Parameters<DoneCheckArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        // An MCP client is an agent: it is told when the policy reserves `done` for a person.
        let policy = syscribe_model::agent_policy::load(&store.model_root);
        let handoff = |item: &RawElement| {
            let ty = item.frontmatter.element_type.as_ref().map(syscribe_model::baseline::element_type_name).unwrap_or_default();
            policy.as_ref().and_then(|p| p.check_status(&ty, "done").err()).map(|r| r.to_string())
        };
        match crate::workflow_cmd::done_checks(&store.model_root, &store.elements, &store.config, &args.item, &handoff) {
            Ok((id, checks)) => ok(crate::workflow_cmd::done_json(&id, &checks)),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "Record (op=add), answer or defer a PlanningItem's inline question. Edits only that entry, unlike \
        update_element. When blocked on a decision, record a question instead of guessing.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn question(
        &self,
        Parameters(args): Parameters<QuestionArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;
        let target = match store.resolver.resolve_ref(&store.elements, &args.item) {
            Some(e) => e.clone(),
            None => return tool_error(format!("unresolved reference: {}", args.item)),
        };
        if let Some(m) = builtin_refusal(&target) {
            return tool_error(m);
        }
        let need = |v: &Option<String>, what: &str| v.clone().ok_or_else(|| format!("op={} needs `{what}`", args.op));
        let op = match args.op.as_str() {
            "add" => need(&args.text, "text").map(|text| crate::qset::Op::Add { text, recommended: args.recommended.clone() }),
            "answer" => need(&args.id, "id").and_then(|id| need(&args.text, "text").map(|text| crate::qset::Op::Answer { id, text, by: args.prov.by.clone() })),
            "defer" => need(&args.id, "id").map(|id| crate::qset::Op::Defer { id }),
            other => Err(format!("unknown op '{other}' (add, answer, defer)")),
        };
        let op = match op {
            Ok(o) => o,
            Err(m) => return tool_error(m),
        };
        let plan = match crate::qset::plan(&target, &op, &crate::claim::iso8601_now()) {
            Ok(p) => p,
            Err(m) => return tool_error(m),
        };
        if let Err(m) = prov_precheck_elem(&args.prov, &target) {
            return tool_error(m);
        }
        // ADR-SYS-OVERLAY-001 point 6: an imported element's questions go to its overlay.
        let (rel, initial) = match syscribe_model::overlay::write_view(&target, &store.model_root) {
            Ok(v) => {
                let initial = (v.imported.is_some() && !Path::new(&v.file_path).exists()).then(|| syscribe_model::overlay::overlay_skeleton(&v));
                (rel_file(&v.file_path, &store.model_root), initial)
            }
            Err(m) => return tool_error(m),
        };
        if let Some(Err(m)) = PolicyCtx::load(&store.model_root).map(|ctx| ctx.check_rel(&rel)) {
            return tool_error(m);
        }
        let summary_line = format!("question {} {} {}", args.op, args.item, plan.id);
        let extra = extra_map(json!({ "item": args.item, "question": plan.id, "summary": plan.summary }));
        let apply = move |root: &Path| -> Result<(), String> {
            let path = root.join(&rel);
            let content = match (std::fs::read_to_string(&path), &initial) {
                (Ok(c), _) => c,
                (Err(_), Some(i)) => {
                    if let Some(d) = path.parent() {
                        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                    }
                    i.clone()
                }
                (Err(e), None) => return Err(e.to_string()),
            };
            let new_content = crate::qset::edit_content(&content, &path.to_string_lossy(), &plan)?;
            std::fs::write(&path, new_content).map_err(|e| e.to_string())
        };
        let snapshot = prov_snapshot(&store.model_root, &args.prov);
        let mut res = guarded_write(&mut store, args.dry_run, true, extra, apply);
        prov_commit(&store.model_root.clone(), &mut res, &args.prov, "question", &summary_line, snapshot);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "The model's git history: commits with author, date, syscribe command, actor and reason, and for one \
        element what each commit changed in it. Also unattributed (hand) edits.",
        annotations(read_only_hint = true)
    )]
    async fn log(&self, Parameters(args): Parameters<LogArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let q = crate::logcmd::Query {
            element: args.element.as_deref(),
            by: args.by.as_deref(),
            since: args.since.as_deref(),
            unattributed: args.unattributed,
            item: args.item.as_deref(),
            limit: args.limit.map(|l| l as usize).unwrap_or(50),
        };
        match crate::logcmd::collect(&store.model_root, &store.elements, &q) {
            Ok(l) => ok(json!({ "schemaVersion": "1.0", "scope": l.scope, "uncommitted": l.uncommitted, "entries": l.entries })),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "Element-level difference between two git revisions (or one and the working tree): added, removed, \
        moved, modified, status moves, links, evidence and broken references.",
        annotations(read_only_hint = true)
    )]
    async fn changes(&self, Parameters(args): Parameters<ChangesArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let filter = syscribe_model::modeldiff::Filter { types: args.types.unwrap_or_default(), package: args.package };
        match crate::changes::compute(&store.model_root, &store.elements, &args.from, args.to.as_deref(), &filter) {
            Ok((set, to)) => ok(json!({
                "schemaVersion": "1.0",
                "from": args.from,
                "to": to,
                "changes": set.changes,
                "newlyBroken": set.newly_broken,
                "newlyResolved": set.newly_resolved,
            })),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "Validation findings scoped to a single element's file.",
        annotations(read_only_hint = true)
    )]
    async fn validate_element(
        &self,
        Parameters(args): Parameters<ValidateElementArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let file = match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(e) => e.file_path.clone(),
            None => return tool_error(format!("unresolved reference: {}", args.r#ref)),
        };
        let result = store.validation();
        let root = &store.model_root;
        let findings: Vec<Value> = result
            .findings
            .iter()
            .filter(|f| f.file == file)
            .map(|f| finding_json(f, root))
            .collect();
        ok(json!({ "findings": findings }))
    }

    #[tool(
        description = "Re-read the model from disk now. Returns the element count. Normally unnecessary: the server reloads \
        automatically when model files change (unless started with --no-watch).",
        annotations(read_only_hint = true)
    )]
    async fn reload(&self, peer: Peer<RoleServer>) -> Result<CallToolResult, ErrorData> {
        let count = {
            let mut store = self.store.write().await;
            if let Err(e) = store.reload() {
                return tool_error(format!("reload failed: {e}"));
            }
            store.elements.len()
        };
        // Significant event → a log message and a resource-list-changed signal.
        #[allow(deprecated)]
        let _ = peer
            .notify_logging_message(LoggingMessageNotificationParam {
                level: LoggingLevel::Info,
                logger: Some("syscribe".to_string()),
                data: json!({ "event": "reload", "count": count }),
            })
            .await;
        let _ = peer.notify_resource_list_changed().await;
        ok(json!({ "count": count }))
    }

    #[tool(
        description = "Describe a type's frontmatter schema (fields, required flags, enum domains); with no `type`, \
        enumerate the recognised element types.",
        annotations(read_only_hint = true)
    )]
    async fn describe_type(
        &self,
        Parameters(args): Parameters<DescribeTypeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let declared = self.store.read().await.config.user_types.clone();
        match args.r#type.as_deref().filter(|t| !t.is_empty()) {
            None if declared.is_empty() => ok(json!({ "types": known_type_names() })),
            // The project's declared types (ADR-SYS-USERTYPE-001) are listed apart, additively.
            None => ok(json!({ "types": known_type_names(), "declaredTypes": declared.types().iter().map(|t| t.name.clone()).collect::<Vec<_>>() })),
            Some(t) if crate::typehelp::resolve_type(t).is_none() && declared.get_ignore_case(t).is_some() => {
                let d = declared.get_ignore_case(t).expect("checked");
                ok(json!({ "type": d.name, "declared": syscribe_model::user_types::type_json(d, None) }))
            }
            Some(t) => {
                // The same discovery data `syscribe help <Type>` prints (GH #438).
                let canonical = crate::typehelp::resolve_type(t).unwrap_or(t);
                let commands: Vec<Value> = crate::typehelp::commands_for(canonical)
                    .into_iter()
                    .map(|(name, summary, specific)| json!({ "command": name, "summary": summary, "specific": specific }))
                    .collect();
                let codes: Vec<Value> = crate::typehelp::codes_for(canonical)
                    .into_iter()
                    .map(|(code, summary)| json!({ "code": code, "summary": summary }))
                    .collect();
                ok(json!({ "type": t, "fields": type_field_specs(canonical), "commands": commands, "codes": codes }))
            }
        }
    }

    #[tool(
        description = "Return a starter frontmatter+body skeleton for an element type. For Requirement the id uses the \
        first configured [ids.prefixes] prefix, or the optional `prefix`.",
        annotations(read_only_hint = true)
    )]
    async fn template(
        &self,
        Parameters(args): Parameters<TemplateArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let root = self.store.read().await.model_root.clone();
        match crate::query::template_for_model(&args.r#type, &root, args.prefix.as_deref()) {
            Ok(Some(content)) => ok(json!({ "content": content })),
            Ok(None) => tool_error(format!("unknown element type: {}", args.r#type)),
            Err(msg) => tool_error(msg),
        }
    }

    #[tool(
        description = "Explain a validation finding code (sourced from the format spec).",
        annotations(read_only_hint = true)
    )]
    async fn explain_finding(
        &self,
        Parameters(args): Parameters<ExplainFindingArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        match explain_code(&args.code) {
            Some(explanation) => ok(json!({ "code": args.code, "explanation": explanation })),
            None => tool_error(format!("unknown finding code: {}", args.code)),
        }
    }

    #[tool(
        description = "Check whether a reference resolves, reporting the target's identity.",
        annotations(read_only_hint = true)
    )]
    async fn check_ref(
        &self,
        Parameters(args): Parameters<CheckRefArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(e) => ok(json!({
                "resolved": true,
                "qname": e.qualified_name,
                "id": e.frontmatter.id,
                "type": e.frontmatter.element_type.as_ref().map(type_label),
            })),
            None => match peer_of(&store, &args.r#ref) {
                Some(pe) => {
                    let mut v = syscribe_model::peer_view::summary_json(&store.config, &pe);
                    if let Some(obj) = v.as_object_mut() {
                        obj.insert("resolved".into(), Value::Bool(true));
                    }
                    ok(v)
                }
                None => ok(json!({ "resolved": false })),
            },
        }
    }

    #[tool(
        description = "Next free stable id for a prefix (REQ-FX -> REQ-FX-004), skipping reserved ids. reserve=true holds \
        the ids for you when other agents allocate concurrently. Never writes the model.",
        annotations(read_only_hint = true)
    )]
    async fn next_id(
        &self,
        Parameters(args): Parameters<NextIdArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        if !args.reserve {
            if args.count.is_some() {
                return tool_error("`count` applies to `reserve: true`".to_string());
            }
            return match crate::nextid::next_free(&store.model_root, &store.elements, &args.prefix) {
                Ok(id) => ok(json!({ "id": id })),
                // An unreadable reservation store must not stop a plain lookup.
                Err(m) => ok(json!({ "id": next_id_value(&store.elements, &args.prefix), "warning": format!("reservations not read: {m}") })),
            };
        }
        if self.read_only {
            return tool_error("`reserve` writes the reservation store and is disabled in --read-only mode".to_string());
        }
        let count = args.count.unwrap_or(1);
        if !(1..=1000).contains(&count) {
            return tool_error("`count` must be from 1 to 1000".to_string());
        }
        if let Some(b) = args.by.as_deref().filter(|b| !crate::provenance::valid_actor(b)) {
            return tool_error(format!("`by` '{b}' is not a valid actor id (letters, digits, '.', '_', '-'; at most 64)"));
        }
        match crate::nextid::reserve(&store.model_root, &store.elements, &args.prefix, count, args.by.as_deref()) {
            Ok(r) => ok(json!({ "id": r.ids.first(), "ids": r.ids, "reserved": true })),
            Err(m) => tool_error(format!("cannot reserve: {m}")),
        }
    }

    #[tool(
        description = "Requirement verification coverage: counts, the unverified requirements, and the active TestCases no \
        PlanningItem's evidence names.",
        annotations(read_only_hint = true)
    )]
    async fn coverage(
        &self,
        Parameters(args): Parameters<CoverageArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        // `repos: true` (REQ-TRS-REPO-011): the CLI `coverage --repos` view — the summary over
        // the composed view, the referenced peer requirements graded on local evidence only.
        if args.repos == Some(true) {
            let composed = crate::peercov::compose(&store.elements, &store.config);
            let result = validate_with_config(&composed.elements, &store.config);
            let cov = syscribe_model::link_types::coverage_view(&composed.elements, &store.config.link_types);
            let summary = crate::coverage::coverage_summary_composed(&cov, &result, store.config.results.as_ref(), &composed);
            return ok(crate::coverage::summary_json(&summary));
        }
        let result = store.validation();
        // REQ-TRS-LINKTYPE-006 — coverage over the reporting view (a `coverage =
        // true` extending link counts as its base); validation stays on the
        // authored elements.
        let cov = syscribe_model::link_types::coverage_view(&store.elements, &store.config.link_types);
        let summary = crate::coverage::coverage_summary(&cov, &result, store.config.results.as_ref());
        ok(crate::coverage::summary_json(&summary))
    }

    #[tool(
        description = "Requirement-set histograms (status, domain, integrity level, package, tags) plus coverage and orphan \
        rollups in one call: the cheap first look at a large model.",
        annotations(read_only_hint = true)
    )]
    async fn stats(
        &self,
        Parameters(args): Parameters<StatsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        // A single `where` predicate mirrors the CLI (which also accepts repeats).
        let wheres = match args.r#where.as_deref() {
            Some(w) => match crate::query::parse_custom_where(w) {
                Ok(p) => vec![p],
                Err(msg) => return Err(ErrorData::invalid_params(msg, None)),
            },
            None => vec![],
        };
        let opts = crate::stats::StatsOptions {
            group_by: args.group_by.as_deref(),
            wheres: &wheres,
            status: args.status.as_deref(),
            tag: args.tag.as_deref(),
            package_top_n: None,
            repos: args.repos == Some(true),
        };
        match crate::stats::stats_document(
            &store.elements,
            &store.config,
            args.config.as_deref(),
            &opts,
        ) {
            Ok(doc) => ok(doc),
            Err(msg) => Err(ErrorData::invalid_params(msg, None)),
        }
    }

    #[tool(
        description = "One compact row per Requirement (id, name, status, domain, integrity level, text, verified), \
        paginated. Narrow with `stats` first, then page here.",
        annotations(read_only_hint = true)
    )]
    async fn digest(
        &self,
        Parameters(args): Parameters<DigestArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let wheres = match args.r#where.as_deref() {
            Some(w) => match crate::query::parse_custom_where(w) {
                Ok(p) => vec![p],
                Err(msg) => return Err(ErrorData::invalid_params(msg, None)),
            },
            None => vec![],
        };
        let opts = crate::digest::DigestOptions {
            wheres: &wheres,
            status: args.status.as_deref(),
            tag: args.tag.as_deref(),
            limit: args.limit.map(|l| l as usize),
            offset: args.offset.map(|o| o as usize),
        };
        match crate::digest::digest_document(&store.elements, args.config.as_deref(), &opts) {
            Ok(doc) => ok(doc),
            Err(msg) => Err(ErrorData::invalid_params(msg, None)),
        }
    }

    #[tool(
        description = "Full-text search (BM25 over body and name), best first with a snippet. Finds elements by what they \
        say; `search` matches identifiers.",
        annotations(read_only_hint = true)
    )]
    async fn search_text(
        &self,
        Parameters(args): Parameters<SearchTextArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let limit = args.limit.unwrap_or(10) as usize;
        // Apply the optional --config projection lens before searching.
        let projected = match args.config.as_deref() {
            None => None,
            Some(c) => match syscribe_model::projection::resolve_config_flag(&store.elements, c) {
                syscribe_model::projection::SelectionOutcome::Dormant => None,
                syscribe_model::projection::SelectionOutcome::Resolved(sel) => {
                    Some(syscribe_model::projection::project(&store.elements, &sel))
                }
                syscribe_model::projection::SelectionOutcome::Error(m) => {
                    return Err(ErrorData::invalid_params(m, None))
                }
            },
        };
        let view = projected.as_deref().unwrap_or(&store.elements);
        // With `[repos]` the matching peer elements are merged in, each ranked in its own
        // repository's corpus and tagged `"repo"` (REQ-TRS-REPO-011); local rows are unchanged.
        match crate::ftsearch::search_document_with_peers(
            view,
            &store.config,
            &args.query,
            args.r#type.as_deref(),
            args.status.as_deref(),
            limit,
        ) {
            Ok(doc) => ok(doc),
            Err(msg) => Err(ErrorData::invalid_params(msg, None)),
        }
    }

    #[tool(
        description = "Bottom-up per-package rollup: counts, status split, 'about' terms and extracts of representative \
        requirements. Deterministic and cached.",
        annotations(read_only_hint = true)
    )]
    async fn summarize(
        &self,
        Parameters(args): Parameters<SummarizeArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::summarize::summarize_document(
            &store.elements,
            &store.model_root,
            args.scope.as_deref(),
            args.depth.map(|d| d as usize),
            args.no_cache.unwrap_or(false),
            args.config.as_deref(),
        ) {
            Ok(doc) => ok(doc),
            Err(msg) => Err(ErrorData::invalid_params(msg, None)),
        }
    }

    #[tool(
        description = "Distinctive per-package keywords (TF-IDF): what each package is about, demoting vocabulary common to \
        all. Deterministic, offline.",
        annotations(read_only_hint = true)
    )]
    async fn topics(
        &self,
        Parameters(args): Parameters<TopicsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::topics::topics_document(
            &store.elements,
            args.r#type.as_deref(),
            args.top.unwrap_or(10) as usize,
            args.config.as_deref(),
        ) {
            Ok(doc) => ok(doc),
            Err(msg) => Err(ErrorData::invalid_params(msg, None)),
        }
    }

    #[tool(
        description = "Topical clusters of elements across packages (TF-IDF k-means, deterministic, offline). Finds \
        cross-package themes in large models.",
        annotations(read_only_hint = true)
    )]
    async fn clusters(
        &self,
        Parameters(args): Parameters<ClustersArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::clusters::clusters_document(
            &store.elements,
            args.r#type.as_deref(),
            args.k.unwrap_or(8) as usize,
            args.config.as_deref(),
        ) {
            Ok(doc) => ok(doc),
            Err(msg) => Err(ErrorData::invalid_params(msg, None)),
        }
    }

    #[tool(
        description = "Requirement x Configuration coverage grid with per-cell passing/covered/gap/na and a rollup, from \
        ingested results; by=environment gives the Requirement x TestEnvironment matrix.",
        annotations(read_only_hint = true)
    )]
    async fn coverage_matrix(
        &self,
        Parameters(args): Parameters<CoverageMatrixArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        if let Some(by) = args.by.as_deref() {
            if by != "environment" {
                return Err(ErrorData::invalid_params(format!("unknown `by` '{by}'; the only grouping is: environment"), None));
            }
            if args.repos == Some(true) {
                return Err(ErrorData::invalid_params("`repos` applies to the Configuration grid, not to `by`", None));
            }
            let m = crate::envmatrix::build(
                &store.elements,
                store.config.results.as_ref(),
                Some(&store.model_root),
                &crate::envmatrix::Options { status: args.status.as_deref(), tag: args.tag.as_deref(), gaps_only: args.gaps_only.unwrap_or(false) },
            );
            return Ok(CallToolResult::success(vec![Content::text(serde_json::to_string_pretty(&crate::envmatrix::to_json(&m)).unwrap())]));
        }
        // `repos: true` (REQ-TRS-REPO-011): the CLI `matrix --repos` view — rows for the peer
        // requirements local elements reference, graded on local evidence, tagged `"repo"`.
        let composed = (args.repos == Some(true)).then(|| crate::peercov::compose(&store.elements, &store.config));
        let base: &[RawElement] = composed.as_ref().map_or(&store.elements, |c| &c.elements);
        // REQ-TRS-LINKTYPE-006 — same reporting view as `matrix --json`.
        let cov = syscribe_model::link_types::coverage_view(base, &store.config.link_types);
        if let Some(c) = &composed {
            crate::matrix::set_peer_rows(c.tags_by_display_id());
        }
        let mut v = matrix_json(
            &cov,
            args.tag.as_deref(),
            args.status.as_deref(),
            args.gaps_only.unwrap_or(false),
            store.config.results.as_ref(),
            args.linked_only.unwrap_or(false),
        );
        if composed.is_some() {
            crate::matrix::set_peer_rows(Default::default());
        }
        // Optional single-Configuration projection: keep only that column/cell.
        if let Some(cfg) = args.config.as_deref() {
            if let Some(cols) = v.get_mut("columns").and_then(|c| c.as_array_mut()) {
                cols.retain(|c| c.as_str() == Some(cfg));
            }
            if let Some(rows) = v.get_mut("rows").and_then(|r| r.as_array_mut()) {
                for row in rows.iter_mut() {
                    if let Some(cells) = row.get_mut("cells").and_then(|c| c.as_object_mut()) {
                        cells.retain(|k, _| k == cfg);
                    }
                }
            }
            if let Some(gaps) = v.get_mut("gaps").and_then(|g| g.as_array_mut()) {
                gaps.retain(|g| g["configuration"].as_str() == Some(cfg));
            }
        }
        // Optional row paging.
        if let Some(rows) = v.get_mut("rows").and_then(|r| r.as_array_mut()) {
            let off = args.offset.unwrap_or(0) as usize;
            if off > 0 {
                rows.drain(..off.min(rows.len()));
            }
            if let Some(lim) = args.limit {
                rows.truncate(lim as usize);
            }
        }
        ok(v)
    }

    #[tool(
        description = "The actionable coverage subset: rows classed uncovered / failing / unverified-claim, each with the \
        governing finding code. Complements `coverage`.",
        annotations(read_only_hint = true)
    )]
    async fn coverage_gaps(
        &self,
        Parameters(args): Parameters<CoverageGapsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let results = store.config.results.as_ref();
        let class_filter = args.class.as_deref();
        let want = |c: &str| class_filter.is_none_or(|f| f == c);
        let status_ok = |e: &RawElement| {
            args.status.as_deref().is_none_or(|s| e.frontmatter.status.as_deref() == Some(s))
        };
        let mut gaps: Vec<Value> = Vec::new();

        // uncovered: requirement active in a configuration with no verifying TestCase (gap cell).
        if want("uncovered") {
            // REQ-TRS-LINKTYPE-006 — same reporting view as `matrix --json`.
            let cov = syscribe_model::link_types::coverage_view(&store.elements, &store.config.link_types);
            let mj = matrix_json(&cov, None, args.status.as_deref(), false, results, false);
            if let Some(rows) = mj.get("rows").and_then(|r| r.as_array()) {
                for row in rows {
                    let id = row.get("id").and_then(|i| i.as_str()).unwrap_or("").to_string();
                    let gap_cfgs: Vec<String> = match row.get("cells").and_then(|c| c.as_object()) {
                        Some(cells) => cells
                            .iter()
                            .filter(|(_, v)| v.as_str() == Some("gap"))
                            .map(|(k, _)| k.clone())
                            .collect(),
                        // flat fallback: `verified: false` is the gap.
                        None if row.get("verified").and_then(|b| b.as_bool()) == Some(false) => {
                            vec!["(flat)".to_string()]
                        }
                        None => Vec::new(),
                    };
                    if gap_cfgs.is_empty() {
                        continue;
                    }
                    if let Some(cfg) = args.config.as_deref() {
                        if !gap_cfgs.iter().any(|c| c == cfg) {
                            continue;
                        }
                    }
                    gaps.push(json!({ "ref": id, "configs": gap_cfgs, "class": "uncovered", "code": "W015" }));
                }
            }
        }

        // failing / unverified-claim: from the validator + verdicts.
        if want("failing") || want("unverified-claim") {
            let result = store.validation();
            if want("failing") {
                for e in store.elements.iter().filter(|e| {
                    e.frontmatter.element_type == Some(ElementType::Requirement) && status_ok(e)
                }) {
                    let key = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
                    let failing = result.verified_by.get(&key).is_some_and(|tcs| {
                        tcs.iter().any(|tid| {
                            store
                                .resolver
                                .resolve_ref(&store.elements, tid)
                                .is_some_and(|tc| tc_verdict(tc, results) == TcVerdict::Fail)
                        })
                    });
                    if failing {
                        gaps.push(json!({ "ref": key, "configs": [], "class": "failing", "code": "W010" }));
                    }
                }
            }
            if want("unverified-claim") {
                for f in result.findings.iter().filter(|f| f.code == "W029") {
                    if let Some(e) = store.elements.iter().find(|e| e.file_path == f.file) {
                        if !status_ok(e) {
                            continue;
                        }
                        let key = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
                        gaps.push(json!({ "ref": key, "configs": [], "class": "unverified-claim", "code": "W029" }));
                    }
                }
            }
        }
        ok(json!({ "gaps": gaps }))
    }

    #[tool(
        description = "A requirement's verification chain: each verifying TestCase, its test functions, and the latest \
        ingested verdict (unknown when no results are loaded).",
        annotations(read_only_hint = true)
    )]
    async fn evidence(
        &self,
        Parameters(args): Parameters<EvidenceArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        // A peer requirement (REQ-TRS-REPO-008): the local TestCases whose `verifies:` names it.
        let (ref_name, tc_ids, peer): (String, Vec<String>, Option<Value>) =
            match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
                Some(req) => {
                    let result = store.validation();
                    let key = req.frontmatter.id.clone().unwrap_or_else(|| req.qualified_name.clone());
                    let tc_ids = result
                        .verified_by
                        .get(&key)
                        .cloned()
                        .or_else(|| result.verified_by.get(&req.qualified_name).cloned())
                        .unwrap_or_default();
                    (req.qualified_name.clone(), tc_ids, None)
                }
                None => match peer_of(&store, &args.r#ref) {
                    Some(pe) => {
                        let tcs = peer_referrers(&store, &pe, Some("verifies"))
                            .into_iter()
                            .map(|(e, _)| e.qualified_name.clone())
                            .collect();
                        (store.config.peer_display_name(&pe), tcs, Some(Value::String(pe.repo.alias.clone())))
                    }
                    None => return tool_error(format!("unresolved reference: {}", args.r#ref)),
                },
            };
        let results = store.config.results.as_ref();
        let fkey = serde_yaml::Value::String("function".into());
        let skey = serde_yaml::Value::String("sourceFile".into());
        let mut chain: Vec<Value> = Vec::new();
        for tid in &tc_ids {
            let tc = match store.resolver.resolve_ref(&store.elements, tid) {
                Some(t) => t,
                None => continue,
            };
            let funcs: Vec<Value> = tc
                .frontmatter
                .test_functions
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .filter_map(|tf| {
                    let m = tf.as_mapping()?;
                    let function = m.get(&fkey).and_then(|v| v.as_str())?.to_string();
                    let source = m.get(&skey).and_then(|v| v.as_str()).map(String::from);
                    let verdict = match results {
                        Some(r) => fn_verdict_str(r.verdict_for(&function)),
                        None => "unknown",
                    };
                    Some(json!({ "function": function, "sourceFile": source, "verdict": verdict }))
                })
                .collect();
            let tc_v = match results {
                Some(r) => tc_verdict_str(tc_verdict(tc, Some(r))),
                None => "unknown",
            };
            chain.push(json!({
                "testCase": tc.frontmatter.id,
                "qname": tc.qualified_name,
                "functions": funcs,
                "verdict": tc_v,
            }));
        }
        let mut out = json!({ "ref": ref_name, "chain": chain });
        if let (Some(repo), Some(obj)) = (peer, out.as_object_mut()) {
            obj.insert("repo".into(), repo);
            obj.insert("readOnly".into(), Value::Bool(true));
        }
        ok(out)
    }

    #[tool(
        description = "Ingest a test report (cargo-json | junit) into the results sidecar, replacing function-level \
        verdicts and keeping session-log ones; `config` stores it as one Configuration's evidence.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn ingest_results(
        &self,
        Parameters(args): Parameters<IngestResultsArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let (text, source) = match (&args.path, &args.content) {
            (Some(p), None) => match std::fs::read_to_string(p) {
                Ok(t) => (t, p.clone()),
                Err(e) => return tool_error(format!("cannot read '{p}': {e}")),
            },
            (None, Some(c)) => (c.clone(), "<inline>".to_string()),
            _ => return tool_error("supply exactly one of `path` or `content`"),
        };
        let fmt = match args.format.as_deref() {
            Some("cargo-json") => "cargo-json",
            Some("junit") => "junit",
            Some(o) => return tool_error(format!("unknown format '{o}': expected cargo-json | junit")),
            None if source.ends_with(".xml") => "junit",
            None => "cargo-json",
        };
        let parsed = match fmt {
            "junit" => ResultsData::parse_junit(&text, &source),
            _ => ResultsData::parse_cargo_json(&text, &source),
        };
        if parsed.count == 0 {
            return tool_error("no test records parsed from report (malformed or unrecognised for the given format)");
        }
        let mut store = self.store.write().await;
        // `config` names a Configuration, stored by id (REQ-TRS-CFGRES-001, REQ-TRS-EVXFER-010).
        let config_key: Option<String> = match args.config.as_deref() {
            None => None,
            Some(c) => match store.elements.iter().find(|e| e.frontmatter.element_type == Some(ElementType::Configuration) && (e.frontmatter.id.as_deref() == Some(c) || e.qualified_name == c)) {
                Some(e) => Some(syscribe_model::result_join::canonical(e)),
                None => return tool_error(format!("config '{c}' is not a Configuration of this model; nothing was written")),
            },
        };
        let notice = match &config_key {
            None => syscribe_model::evidence_transfer::ingest_notice(&store.elements, &parsed),
            Some(_) => None,
        };
        // The sidecar is merged, not replaced (REQ-TRS-INGEST-001): the delta is
        // computed against what the merged sidecar will hold.
        let merged = match &config_key {
            Some(c) => parsed.merged_config_over(store.config.results.as_ref(), c),
            None => parsed.merged_over(store.config.results.as_ref()),
        };
        let mut delta: Vec<Value> = Vec::new();
        for e in &store.elements {
            if e.frontmatter.element_type != Some(ElementType::TestCase) {
                continue;
            }
            let from = tc_verdict(e, store.config.results.as_ref());
            let to = tc_verdict(e, Some(&merged));
            if from != to {
                delta.push(json!({
                    "testCase": e.frontmatter.id,
                    "qname": e.qualified_name,
                    "from": tc_verdict_str(from),
                    "to": tc_verdict_str(to),
                }));
            }
        }
        let mut extra_v = json!({ "format": fmt, "count": parsed.count, "delta": delta });
        if let Some(c) = &config_key {
            extra_v["config"] = json!(c);
        }
        if let Some(n) = &notice {
            extra_v["notice"] = json!(n);
        }
        let extra = extra_map(extra_v);
        let apply = move |root: &Path| -> Result<(), String> {
            match &config_key {
                Some(c) => parsed.merge_config_into_sidecar(root, c),
                None => parsed.merge_into_sidecar(root),
            }
            .map(|_| ())
            .map_err(|e| format!("cannot write results sidecar: {e}"))
        };
        let res = guarded_write(&mut store, args.dry_run, false, extra, apply);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Scan .md/.svg files or directories for unresolvable model references (W099-W102), plus the advisory \
        W103 (a package _index.md listing its own members).",
        annotations(read_only_hint = true)
    )]
    async fn lint_docs(
        &self,
        Parameters(args): Parameters<LintDocsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let paths: Vec<&str> = args.paths.iter().map(|s| s.as_str()).collect();
        // A nonexistent path is an error, not a clean scan (issue #130).
        let missing = crate::lint_docs::missing_paths(&paths);
        if !missing.is_empty() {
            return Err(ErrorData::invalid_params(
                format!("lint_docs: path(s) do not exist: {}", missing.join(", ")),
                None,
            ));
        }
        let findings = lint_docs_findings(&store.elements, Some(&store.model_root), &paths, args.codes.as_deref());
        ok(json!({ "findings": findings }))
    }

    #[tool(
        description = "Return a Diagram's source and its W400-W415 structural findings: format plantuml (default), mermaid \
        or svg. Does not render an image.",
        annotations(read_only_hint = true)
    )]
    async fn render_diagram(
        &self,
        Parameters(args): Parameters<RenderDiagramArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let elem = match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(e) => e,
            None => return tool_error(format!("unresolved reference: {}", args.r#ref)),
        };
        if elem.frontmatter.element_type != Some(ElementType::Diagram) {
            return tool_error(format!("{} is not a Diagram element", args.r#ref));
        }
        let result = store.validation();
        let root = &store.model_root;
        let findings: Vec<Value> = result
            .findings
            .iter()
            .filter(|f| f.file == elem.file_path && f.code.starts_with("W40"))
            .map(|f| finding_json(f, root))
            .collect();
        let (format, source) = if elem.frontmatter.diagram_kind.as_deref() == Some("Mermaid") {
            ("mermaid".to_string(), extract_mermaid(&elem.doc).unwrap_or_default())
        } else {
            // REQ-TRS-VIS-009/010/016: every format is a pure function of the
            // Diagram IR; `svg` lays an unpinned diagram out with the embedded
            // ELK, and fails with the CLI's exact message only for an empty one.
            let format = args.format.clone().unwrap_or_else(|| "plantuml".to_string());
            match crate::diagram_export::export_diagram(
                elem,
                &store.elements,
                &store.resolver,
                &store.model_root,
                &store.config,
                &format,
            ) {
                Ok(src) => (format, src),
                Err(msg) => return tool_error(msg),
            }
        };
        ok(json!({ "format": format, "source": source, "findings": findings }))
    }

    #[tool(
        description = "View-vs-model drift: in-scope elements referenced by no Diagram shape, and diagram shape refs that \
        resolve to no element (the W402 set).",
        annotations(read_only_hint = true)
    )]
    async fn diagram_coverage(
        &self,
        Parameters(args): Parameters<DiagramCoverageArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        // Qualified names referenced by any Diagram shape's `ref`.
        let ref_key = serde_yaml::Value::String("ref".into());
        let mut referenced: HashSet<String> = HashSet::new();
        for e in &store.elements {
            if e.frontmatter.element_type != Some(ElementType::Diagram) {
                continue;
            }
            if let Some(shapes) = e.frontmatter.shapes.as_ref().and_then(|v| v.as_mapping()) {
                for (_id, sv) in shapes {
                    if let Some(r) = sv
                        .as_mapping()
                        .and_then(|m| m.get(&ref_key))
                        .and_then(|v| v.as_str())
                    {
                        referenced.insert(r.to_string());
                    }
                }
            }
        }
        let root = args.root.as_deref();
        let types = args.types.as_ref();
        // Structural/container types are not expected to appear in diagrams.
        let skip = |e: &RawElement| {
            matches!(
                e.frontmatter.element_type.as_ref().map(type_label),
                Some("Package") | Some("LibraryPackage") | Some("Namespace") | Some("Diagram") | None
            )
        };
        let uncovered: Vec<Value> = store
            .elements
            .iter()
            .filter(|e| !skip(e))
            .filter(|e| root.is_none_or(|r| e.qualified_name.starts_with(r)))
            .filter(|e| {
                types.is_none_or(|ts| {
                    e.frontmatter
                        .element_type
                        .as_ref()
                        .map(type_label)
                        .is_some_and(|tl| ts.iter().any(|t| t == tl))
                })
            })
            .filter(|e| !referenced.contains(&e.qualified_name))
            .map(|e| {
                json!({
                    "qname": e.qualified_name,
                    "id": e.frontmatter.id,
                    "type": e.frontmatter.element_type.as_ref().map(type_label),
                })
            })
            .collect();
        let result = store.validation();
        let unresolved: Vec<Value> = result
            .findings
            .iter()
            .filter(|f| f.code == "W402")
            .map(|f| finding_json(f, &store.model_root))
            .collect();
        ok(json!({ "uncoveredElements": uncovered, "unresolvedRefs": unresolved }))
    }

    #[tool(
        description = "Synthesise Mermaid source from the model graph for a view kind: traceability | containment | feature \
        | allocation, with %% ref: annotations.",
        annotations(read_only_hint = true)
    )]
    async fn generate_view(
        &self,
        Parameters(args): Parameters<GenerateViewArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let result = store.validation();
        let root = args.root.as_deref();
        let in_scope = |q: &str| root.is_none_or(|r| q.starts_with(r));
        let san = |q: &str| q.replace("::", "_").replace(['-', ' ', '.'], "_");
        let label = |e: &RawElement| {
            e.frontmatter
                .id
                .clone()
                .or_else(|| e.frontmatter.name.clone())
                .unwrap_or_else(|| e.qualified_name.clone())
        };
        let mut s = String::from("graph TD\n");
        match args.kind.as_str() {
            "traceability" => {
                for e in store.elements.iter().filter(|e| {
                    e.frontmatter.element_type == Some(ElementType::Requirement)
                        && in_scope(&e.qualified_name)
                }) {
                    let rid = san(&e.qualified_name);
                    s.push_str(&format!("  {rid}[\"{}\"]\n", label(e)));
                    s.push_str(&format!("  %% ref: {}\n", e.qualified_name));
                    let key = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
                    if let Some(tcs) = result.verified_by.get(&key) {
                        for tid in tcs {
                            if let Some(tc) = store.resolver.resolve_ref(&store.elements, tid) {
                                let tcid = san(&tc.qualified_name);
                                s.push_str(&format!("  {tcid}[\"{}\"]\n", label(tc)));
                                s.push_str(&format!("  %% ref: {}\n", tc.qualified_name));
                                s.push_str(&format!("  {rid} --> {tcid}\n"));
                            }
                        }
                    }
                }
            }
            "containment" => {
                for e in store.elements.iter().filter(|e| in_scope(&e.qualified_name)) {
                    let nid = san(&e.qualified_name);
                    s.push_str(&format!("  {nid}[\"{}\"]\n", label(e)));
                    s.push_str(&format!("  %% ref: {}\n", e.qualified_name));
                    for child in children_of(&store.graph, &store.node_idx, &e.qualified_name) {
                        if in_scope(child) {
                            s.push_str(&format!("  {nid} --> {}\n", san(child)));
                        }
                    }
                }
            }
            "feature" => {
                for e in store.elements.iter().filter(|e| {
                    e.frontmatter.element_type == Some(ElementType::FeatureDef)
                        && in_scope(&e.qualified_name)
                }) {
                    let nid = san(&e.qualified_name);
                    s.push_str(&format!("  {nid}[\"{}\"]\n", label(e)));
                    s.push_str(&format!("  %% ref: {}\n", e.qualified_name));
                    for child in children_of(&store.graph, &store.node_idx, &e.qualified_name) {
                        s.push_str(&format!("  {nid} --> {}\n", san(child)));
                    }
                }
            }
            "allocation" => {
                for e in store.elements.iter().filter(|e| {
                    e.frontmatter.element_type == Some(ElementType::Allocation)
                        && in_scope(&e.qualified_name)
                }) {
                    let nid = san(&e.qualified_name);
                    s.push_str(&format!("  {nid}[\"{}\"]\n", label(e)));
                    s.push_str(&format!("  %% ref: {}\n", e.qualified_name));
                }
            }
            other => return tool_error(format!("unknown view kind: {other}")),
        }
        ok(json!({
            "kind": args.kind,
            "format": args.format.clone().unwrap_or_else(|| "mermaid".to_string()),
            "source": s,
        }))
    }

    #[tool(
        description = "List the feature model (or one feature's card).",
        annotations(read_only_hint = true)
    )]
    async fn features(
        &self,
        Parameters(args): Parameters<FeaturesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(variability::features(&store.elements, args.feature.as_deref()))
    }

    #[tool(
        description = "Validate the feature model; deep=true runs the SAT-backed analysis \
        (void/dead/core/false-optional/invalid-configs/diagnoses).",
        annotations(read_only_hint = true)
    )]
    async fn feature_check(
        &self,
        Parameters(args): Parameters<FeatureCheckArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(variability::feature_check(&store.elements, &store.config, args.deep, &store.model_root))
    }

    #[tool(
        description = "Assisted configuration: whether a Configuration is a valid product, and its forced/free open features (open=true: every unnamed feature open).",
        annotations(read_only_hint = true)
    )]
    async fn configure(
        &self,
        Parameters(args): Parameters<ConfigureArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(variability::configure_tool(&store.elements, &args.config, args.open))
    }

    #[tool(
        description = "Project the model onto a Configuration (or ad-hoc feature set): active elements + projected \
        validation findings.",
        annotations(read_only_hint = true)
    )]
    async fn project(
        &self,
        Parameters(args): Parameters<ProjectArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(variability::project_tool(
            &store.elements,
            &store.config,
            &args.config,
            &store.model_root,
        ))
    }

    #[tool(
        description = "Diff two projections' active element sets (a/b may be a Configuration or an ad-hoc feature set).",
        annotations(read_only_hint = true)
    )]
    async fn diff_configs(
        &self,
        Parameters(args): Parameters<DiffConfigsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(variability::diff_configs(&store.elements, &args.a, &args.b))
    }

    #[tool(
        description = "Explain whether an element is active under a configuration and why (effective appliesWhen, \
        referenced features).",
        annotations(read_only_hint = true)
    )]
    async fn why_active(
        &self,
        Parameters(args): Parameters<WhyActiveArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(elem) => ok(variability::why_active(&store.elements, elem, &args.config)),
            None => tool_error(format!("unresolved reference: {}", args.r#ref)),
        }
    }

    #[tool(
        description = "Run an allow-listed read-only report command (audit, matrix, metrics, ...) over this model and \
        return its output. Arguments that redirect the model or output are refused.",
        annotations(read_only_hint = true)
    )]
    async fn run_report(
        &self,
        Parameters(args): Parameters<RunReportArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        if !REPORT_ALLOWLIST.contains(&args.command.as_str()) {
            return tool_error(format!(
                "command '{}' is not an allowed report command",
                args.command
            ));
        }
        let caller_args = args.args.clone().unwrap_or_default();
        for a in &caller_args {
            if let Err(e) = check_report_arg(a) {
                return tool_error(e);
            }
        }

        let model_root = { self.store.read().await.model_root.clone() };
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => return tool_error(format!("cannot locate the syscribe executable: {e}")),
        };

        // argv: <command> -m <fixed model root> <sanitized caller args…> [--json]
        let mut argv: Vec<String> = vec![
            args.command.clone(),
            "-m".to_string(),
            model_root.to_string_lossy().into_owned(),
        ];
        argv.extend(caller_args.iter().cloned());
        if args.format.as_deref() == Some("json") {
            argv.push("--json".to_string());
        }

        let out = match std::process::Command::new(&exe).args(&argv).output() {
            Ok(o) => o,
            Err(e) => return tool_error(format!("failed to run report '{}': {e}", args.command)),
        };
        let output = String::from_utf8_lossy(&out.stdout).into_owned();
        let exit_code = out.status.code().unwrap_or(-1);
        ok(json!({
            "command": args.command,
            "args": caller_args,
            "output": output,
            "exitCode": exit_code,
        }))
    }

    #[tool(
        description = "Create an element file. Id-identified types (Requirement, TestCase, ADR, PlanningItem...) go to \
        <parent>/<id>.md: give `parent` (id from fields.id or allocated) or a `qname` ending in the id. \
        Others use `qname`.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn create_element(
        &self,
        Parameters(args): Parameters<CreateElementArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;
        if let Err(m) = prov_precheck(&args.prov, None) {
            return tool_error(m);
        }
        let policy = PolicyCtx::load(&store.model_root);
        let mut extra = extra_map(json!({
            "qname": args.qname.as_deref().map(|q| q.replace('/', "::")),
            "parent": args.parent,
        }));

        let plan = match plan_create_in(
            &store.elements,
            args.parent.as_deref(),
            args.qname.as_deref(),
            &args.r#type,
            args.fields.as_ref(),
            args.doc.as_deref(),
        ) {
            Ok(p) => p,
            Err(e) => return ok(refuse(extra, &e.to_string())),
        };
        // ADR-SYS-OVERLAY-001 point 6: only an importer creates files in an `importedFrom:` package.
        if let Some(m) = syscribe_model::overlay::create_refusal(&store.elements, &store.model_root, &plan.rel) {
            return ok(refuse(extra, &m));
        }
        if let Some(ctx) = &policy {
            let checked = ctx.check_rel(&plan.rel).and_then(|_| match fields_status(args.fields.as_ref()) {
                Some(st) => ctx.check_status(&args.r#type, &st).and_then(|_| {
                    ctx.check_done_write(&store.model_root, &store.elements, &store.config, &plan.qname, Some(&st), store.model_root.join(&plan.rel), plan.content.clone())
                }),
                None => Ok(()),
            });
            if let Err(m) = checked {
                return tool_error(m);
            }
        }
        extra.insert("id".into(), plan.id.clone());
        extra.insert("qname".into(), Value::String(plan.qname.clone()));
        extra.insert("path".into(), Value::String(plan.rel.clone()));

        let plan_id = plan.id.as_str().map(String::from).unwrap_or_else(|| plan.id.to_string());
        let rel = plan.rel.clone();
        let content = plan.content.clone();
        let apply = move |root: &Path| -> Result<(), String> {
            write_confined(root, &rel, &content).map_err(|e| e.to_string())
        };

        let snapshot = prov_snapshot(&store.model_root, &args.prov);
        let mut res = guarded_write(&mut store, args.dry_run, true, extra, apply);
        let summary = format!("create {} {}", args.r#type, plan_id);
        prov_commit(&store.model_root.clone(), &mut res, &args.prov, "create_element", &summary, snapshot);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Update an element's frontmatter and/or body. Each key in `fields` replaces that key's whole value \
        (null removes it); every other byte of the file is kept, and the body changes only with `doc`.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn update_element(
        &self,
        Parameters(args): Parameters<UpdateElementArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;
        let target = match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(e) => e.clone(),
            None => return tool_error(unresolved_for_write(&store, &args.r#ref)),
        };
        if let Some(m) = builtin_refusal(&target) {
            return tool_error(m);
        }
        let rel = rel_file(&target.file_path, &store.model_root);
        let entry = match file_less(&store.elements, &target, &store.model_root, syscribe_model::fileless::WriteAction::Edit, args.fields.as_ref(), args.doc.as_deref()) {
            Ok(e) => e,
            Err(m) => return tool_error(m),
        };
        if entry.is_none() && syscribe_model::walker::is_synthesized(&target, Path::new(&rel)) {
            return tool_error(format!(
                "'{}' is synthesized from a shared sheet file ({}) — a field update here would patch the sheet's own top-level frontmatter, not this entry; edit the sheet directly instead",
                args.r#ref, target.file_path
            ));
        }
        if let Err(m) = prov_precheck_elem(&args.prov, &target) {
            return tool_error(m);
        }
        // ADR-SYS-OVERLAY-001 point 6: an imported element's local fields go to its overlay; a change to a
        // source-owned field or to its body is refused.
        let imported = target.imported.is_some();
        if imported {
            if let Err(m) = syscribe_model::overlay::local_update_fields(&target, args.fields.as_ref(), args.doc.as_deref()) {
                return tool_error(m);
            }
        }
        let rel = match syscribe_model::overlay::write_view(&target, &store.model_root) {
            Ok(v) => rel_file(&v.file_path, &store.model_root),
            Err(m) => return tool_error(m),
        };
        if let Some(ctx) = PolicyCtx::load(&store.model_root) {
            let checked = ctx.check_rel(&rel).and_then(|_| {
                let st = fields_status(args.fields.as_ref());
                if let Some(st) = &st {
                    let ty = target.frontmatter.element_type.as_ref().map(syscribe_model::baseline::element_type_name).unwrap_or_default();
                    ctx.check_status(&ty, st)?;
                }
                // GH #597: judged on the element as this update leaves it (its evidence included); GH #603: a
                // write to an item already done may not take its proof away. A `featureTree:` entry is never a
                // PlanningItem, so it has nothing to check here.
                if entry.is_some() || (st.is_none() && target.frontmatter.status.as_deref() != Some("done")) {
                    return Ok(());
                }
                let (path, content) = syscribe_model::overlay::update_preview(&target, &store.model_root, args.fields.as_ref(), args.doc.as_deref())?;
                ctx.check_done_write(&store.model_root, &store.elements, &store.config, &target.qualified_name, st.as_deref(), path, content)
            });
            if let Err(m) = checked {
                return tool_error(m);
            }
        }
        let extra = if imported {
            extra_map(json!({ "ref": args.r#ref, "path": rel }))
        } else {
            extra_map(json!({ "ref": args.r#ref }))
        };
        let fields = args.fields.clone();
        let doc = args.doc.clone();
        let qname = target.qualified_name.clone();
        let apply = move |root: &Path| -> Result<(), String> {
            if let Some(entry) = &entry {
                return apply_entry_update(&root.join(&rel), entry, fields.as_ref());
            }
            if imported {
                let elems = walk_model(root).map_err(|e| e.to_string())?;
                let e = elems.iter().find(|e| e.qualified_name == qname).ok_or_else(|| format!("unresolved reference: {qname}"))?;
                return syscribe_model::overlay::apply_update_to(e, root, fields.as_ref(), doc.as_deref()).map(|_| ());
            }
            apply_update(&root.join(&rel), fields.as_ref(), doc.as_deref())
        };
        let snapshot = prov_snapshot(&store.model_root, &args.prov);
        let mut res = guarded_write(&mut store, args.dry_run, true, extra, apply);
        prov_commit(&store.model_root.clone(), &mut res, &args.prov, "update_element", &format!("update {}", args.r#ref), snapshot);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Edit the feature model with one semantic operation (add, remove, rename, move, setGroup, \
        constraints, parameters...); an edit that makes validity worse needs accept_worse. Returns `undo`.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn edit_feature(
        &self,
        Parameters(args): Parameters<EditFeatureArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let op: syscribe_model::feature_edit::EditOp = match serde_json::from_value(args.edit.clone()) {
            Ok(op) => op,
            Err(e) => return tool_error(format!("not a feature edit: {e}")),
        };
        let mut store = self.store.write().await;
        let extra = extra_map(json!({ "edit": args.edit }));
        let res = write::feature_edit(&mut store, op, args.dry_run, args.accept_worse, extra);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Move/rename an element, rewriting inbound references.",
        annotations(read_only_hint = false, destructive_hint = false)
    )]
    async fn move_element(
        &self,
        Parameters(args): Parameters<MoveElementArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;
        if let Some(m) = store.resolver.resolve_ref(&store.elements, &args.r#ref).and_then(|e| syscribe_model::overlay::imported_refusal(e, "move")) {
            return tool_error(m);
        }
        let src_file = store.resolver.resolve_ref(&store.elements, &args.r#ref).map(|e| e.file_path.clone());
        if src_file.is_none() {
            if let Some(m) = syscribe_model::peer_view::read_only_refusal(&store.elements, &store.resolver, &store.config, &args.r#ref) {
                return tool_error(m);
            }
        }
        if let Err(m) = prov_precheck(&args.prov, src_file.as_deref().map(Path::new)) {
            return tool_error(m);
        }
        let dest = args.dest.replace('/', "::");
        let extra = extra_map(json!({ "ref": args.r#ref, "dest": dest }));
        if !mv::valid_move_dest(&dest) {
            return ok(refuse(extra, "not a valid basic destination qualified name"));
        }
        // A move rewrites every file that refers to the element: the policy has to see all of them.
        if let Some(ctx) = PolicyCtx::load(&store.model_root) {
            if let Ok(plan) = mv::move_element(&store.model_root, &store.elements, &store.resolver, &args.r#ref, &dest, true) {
                let files = std::iter::once(plan.from_path.clone()).chain(std::iter::once(plan.to_path.clone())).chain(plan.rewritten_files.iter().cloned());
                for f in files {
                    if let Err(m) = ctx.check_rel(&rel_in(&store.model_root, &f)) {
                        return tool_error(m);
                    }
                }
            }
        }
        // `mv::move_element` itself refuses a synthesized source (an FMEA/TARA
        // entry or a FeatureModel sheet's featureTree: entry) — no separate
        // pre-check needed here, one authoritative place for both this tool
        // and the CLI `move` command.
        let source = args.r#ref.clone();
        let dest_c = dest.clone();
        let apply = move |root: &Path| -> Result<(), String> {
            let elems = walk_model(root).map_err(|e| e.to_string())?;
            let resolver = Resolver::new(&elems);
            mv::move_element(root, &elems, &resolver, &source, &dest_c, false).map(|_| ())
        };
        let snapshot = prov_snapshot(&store.model_root, &args.prov);
        let mut res = guarded_write(&mut store, args.dry_run, true, extra, apply);
        prov_commit(&store.model_root.clone(), &mut res, &args.prov, "move_element", &format!("move {} {}", args.r#ref, dest), snapshot);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Delete an element file. Refused (blockedBy) while other elements reference it, unless force=true.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn delete_element(
        &self,
        Parameters(args): Parameters<DeleteElementArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;
        let target = match store.resolver.resolve_ref(&store.elements, &args.r#ref) {
            Some(e) => e.clone(),
            None => return tool_error(unresolved_for_write(&store, &args.r#ref)),
        };
        if let Some(m) = builtin_refusal(&target) {
            return tool_error(m);
        }
        let target_qname = target.qualified_name.clone();
        let rel = rel_file(&target.file_path, &store.model_root);
        if let Err(m) = file_less(&store.elements, &target, &store.model_root, syscribe_model::fileless::WriteAction::Delete, None, None) {
            return tool_error(m);
        }
        if syscribe_model::walker::is_synthesized(&target, Path::new(&rel)) {
            return tool_error(format!(
                "'{}' is synthesized from a shared sheet file ({}) — deleting it would delete every sibling entry in that file; edit the sheet directly instead",
                args.r#ref, target.file_path
            ));
        }
        // ADR-SYS-OVERLAY-001 point 6: an imported element is removed by its importer (`--prune`), not here.
        if let Some(m) = syscribe_model::overlay::imported_refusal(&target, "delete") {
            return tool_error(m);
        }

        if !args.force {
            let refs = write::referrers(&store.elements, &target_qname);
            if !refs.is_empty() {
                let blocked: Vec<Value> = refs
                    .iter()
                    .map(|(q, id)| json!({ "qname": q, "id": id }))
                    .collect();
                let extra = extra_map(json!({ "ref": args.r#ref, "blockedBy": blocked }));
                return ok(refuse(
                    extra,
                    "delete blocked by inbound references; pass force:true to override",
                ));
            }
        }

        if let Err(m) = prov_precheck_elem(&args.prov, &target) {
            return tool_error(m);
        }
        if let Some(Err(m)) = PolicyCtx::load(&store.model_root).map(|ctx| ctx.check_rel(&rel)) {
            return tool_error(m);
        }
        let extra = extra_map(json!({ "ref": args.r#ref }));
        let rel_c = rel.clone();
        let apply = move |root: &Path| -> Result<(), String> {
            std::fs::remove_file(root.join(&rel_c)).map_err(|e| e.to_string())
        };
        // gate=false: deletion may legitimately orphan a reference (esp. under force);
        // the reference-impact guard above is delete's safety mechanism.
        let snapshot = prov_snapshot(&store.model_root, &args.prov);
        let mut res = guarded_write(&mut store, args.dry_run, false, extra, apply);
        prov_commit(&store.model_root.clone(), &mut res, &args.prov, "delete_element", &format!("delete {}", args.r#ref), snapshot);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Apply an ordered batch of create/update/move/delete operations atomically (all or nothing). A \
        refused batch returns written:false with a `reason`, not a tool error: always read `written`.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn apply_changes(
        &self,
        Parameters(args): Parameters<ApplyChangesArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;
        let extra = extra_map(json!({ "operations": args.operations.len() }));
        let ops = args.operations;
        // Each operation is checked against the candidate state it is applied to, so a later operation can
        // depend on an earlier one and still be judged on the file it really touches.
        let policy = PolicyCtx::load(&store.model_root);
        let apply = move |root: &Path| -> Result<(), String> {
            for op in &ops {
                apply_op(root, op, policy.as_ref())?;
            }
            Ok(())
        };
        let res = guarded_write(&mut store, args.dry_run, true, extra, apply);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "Code no design element or TestCase names: untraced code units under the [traceCode] roots, each with \
        inBaseline, and stale baseline entries; `all` adds the traced units and their names.",
        annotations(read_only_hint = true)
    )]
    async fn trace_code(&self, Parameters(args): Parameters<TraceCodeArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::tracecode::analyse_local(&store.model_root, &store.elements, &store.config, None) {
            Ok(local) => {
                let peers = crate::tracecode::analyse_peers(&store.config);
                ok(crate::tracecode::to_json(&local, &peers, args.all.unwrap_or(false)))
            }
            Err(e) => tool_error(e),
        }
    }

    #[tool(
        description = "Knockout screen of design values: perturb one value at a time in memory and grade it by which checks \
        notice (killed, loose, exported, mentioned-only, unnoticed). Read-only.",
        annotations(read_only_hint = true)
    )]
    async fn knockout(&self, Parameters(args): Parameters<KnockoutArgs>) -> Result<CallToolResult, ErrorData> {
        use syscribe_model::knockout as ko;
        let store = self.store.read().await;
        let mut req = ko::Request::new(&store.model_root);
        req.config = args.config.clone();
        req.subjects = args.subjects.clone().unwrap_or_default();
        req.under = args.under.clone();
        if let Some(d) = args.detectors.as_deref() {
            match ko::Detectors::parse(d) {
                Ok(d) => req.detectors = d,
                Err(e) => return tool_error(e),
            }
        }
        req.detectors.findings = args.findings.unwrap_or(false);
        if let Some(r) = args.rings.as_deref() {
            match ko::Ring::parse_outermost(r) {
                Ok(r) => req.rings = r,
                Err(e) => return tool_error(e),
            }
        }
        req.slack = args.slack.unwrap_or(false);
        req.near_only = syscribe_model::req_items::ReferencesConfig::load(&store.model_root).knockout_ring_near;
        req.max_subjects = Some(args.max_subjects.unwrap_or(200));
        req.deadline = Some(std::time::Instant::now() + std::time::Duration::from_secs(args.timeout_s.unwrap_or(60)));
        req.validate_config = Some(store.config.clone());
        if args.all_configs.unwrap_or(false) {
            if req.config.is_some() {
                return tool_error("config and all_configs are mutually exclusive".to_string());
            }
            let res = ko::screen_all_configs(&store.elements, &req);
            syscribe_model::projection::set_current_config(None);
            match res {
                Ok(all) => {
                    let overall: serde_json::Map<String, serde_json::Value> =
                        all.overall().into_iter().map(|(k, (g, c))| (k, serde_json::json!({"grade": g, "counted": c}))).collect();
                    let truncated = all.reports.iter().any(|r| r.truncated);
                    ok(serde_json::json!({"configurations": all.reports, "overall": overall, "skipped": all.skipped, "score": all.score(req.near_only).0, "truncated": truncated}))
                }
                Err(e) => tool_error(e),
            }
        } else {
            let res = ko::screen(&store.elements, &req);
            syscribe_model::projection::set_current_config(None);
            match res {
                Ok(r) => ok(serde_json::to_value(&r).unwrap_or_default()),
                Err(e) => tool_error(e),
            }
        }
    }

    #[tool(
        description = "Requirement quality lint (ISO/IEC/IEEE 29148) of shall-sentences: vague terms, escape clauses, \
        placeholders, unitless bounds, acronyms, EARS (W110-W119), with waivers.",
        annotations(read_only_hint = true)
    )]
    async fn req_lint(&self, Parameters(args): Parameters<ReqLintArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let codes = |v: Option<Vec<String>>| -> Result<Option<Vec<String>>, String> {
            let Some(v) = v else { return Ok(None) };
            let v: Vec<String> = v.into_iter().map(|c| c.trim().to_ascii_uppercase()).collect();
            match v.iter().find(|c| !syscribe_model::req_lint::RULES.contains(&c.as_str())) {
                Some(bad) => Err(format!("'{bad}' is not a lint rule (W110–W118)")),
                None => Ok(Some(v)),
            }
        };
        let (enable, only) = match (codes(args.enable), codes(args.only)) {
            (Ok(e), Ok(o)) => (e.unwrap_or_default(), o),
            (Err(m), _) | (_, Err(m)) => return tool_error(m),
        };
        let req = crate::reqlint::Request {
            targets: args.targets.unwrap_or_default(),
            statuses: args.statuses,
            enable,
            only,
            show_waived: args.show_waived.unwrap_or(false),
        };
        let run = crate::reqlint::run(&store.elements, &store.config, &store.model_root, &req);
        let mut out = serde_json::json!({
            "findings": crate::reqlint::rows(&run, req.show_waived),
            "enabled": run.enabled,
            "configProblems": run.config_problems,
            "requirements": run.total,
        });
        if args.ears.unwrap_or(false) {
            let e = crate::reqlint::ears_rows(&run);
            out["earsCounts"] = serde_json::json!(crate::reqlint::ears_counts(&e));
            out["sentences"] = serde_json::Value::Array(e);
        }
        ok(out)
    }

    #[tool(
        description = "The project glossary (Term elements): every term, the Term defining or avoiding `word` (`uses`: the \
        requirements using it), or `candidates`: undefined acronyms and vague words.",
        annotations(read_only_hint = true)
    )]
    async fn glossary(&self, Parameters(args): Parameters<GlossaryArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        if args.candidates.unwrap_or(false) {
            return ok(crate::reqlint::candidates(&store.elements, &store.config, &store.model_root));
        }
        let g = syscribe_model::glossary::Glossary::build(&store.elements, Some(&store.config));
        let Some(word) = args.word else {
            return ok(serde_json::json!({"terms": g.terms.iter().map(|t| t.to_json()).collect::<Vec<_>>()}));
        };
        let hits: Vec<serde_json::Value> = g
            .lookup(&word)
            .into_iter()
            .map(|(t, role)| {
                let mut v = serde_json::json!({"role": role.as_str(), "term": t.to_json()});
                if args.uses.unwrap_or(false) && role != syscribe_model::glossary::Role::Avoid {
                    if let Some(i) = g.terms.iter().position(|x| std::ptr::eq(x, t)) {
                        v["uses"] = serde_json::Value::Array(crate::reqlint::uses(&store.elements, &g, i, &store.model_root));
                    }
                }
                v
            })
            .collect();
        ok(serde_json::json!({"word": word, "matches": hits}))
    }

    #[tool(
        description = "Evidence transfer across variants: each result record of another Configuration judged for `config`, \
        transferred (credited or not) or refused with the reason; plus global evidence.",
        annotations(read_only_hint = true)
    )]
    async fn results_transfer(&self, Parameters(args): Parameters<ResultsTransferArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let Some(key) = crate::runhist::config_key(&store.elements, &args.config) else {
            return tool_error(format!("'{}' is not a Configuration of this model", args.config));
        };
        let test = match args.test.as_deref() {
            None => None,
            Some(t) => match syscribe_model::result_join::testcase_lookup(&store.elements)(t) {
                Some(e) => Some(syscribe_model::result_join::canonical(e)),
                None => return tool_error(format!("'{t}' is not a TestCase of this model")),
            },
        };
        let Some(data) = syscribe_model::results::ResultsData::load_sidecar(&store.model_root) else {
            return tool_error("no results sidecar: ingest results with `ingest-results --config <C>` first".to_string());
        };
        let settings = syscribe_model::evidence_transfer::TransferSettings::load(&store.model_root);
        let a = syscribe_model::evidence_transfer::Transfer::new(&store.elements, &settings).analyse(&data, &key);
        ok(syscribe_model::evidence_transfer::to_json(&a, &settings, test.as_deref()))
    }

    #[tool(
        description = "Which design elements, requirements and tests a piece of code serves, from a path, directory or \
        path#symbol. Call it before editing code to know what it touches and which tests to run.",
        annotations(read_only_hint = true)
    )]
    async fn owners(&self, Parameters(args): Parameters<OwnersArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::owners::report(&store.model_root, &store.elements, &store.config, &args.path, None) {
            Ok(r) => ok(crate::owners::to_json(std::slice::from_ref(&r))),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "List the project's user-defined link types ([linkTypes]) with their rules and instance counts. Call \
        before authoring a `links:` field; an undeclared type is E630.",
        annotations(read_only_hint = true)
    )]
    async fn link_types(
        &self,
        Parameters(_args): Parameters<LinkTypesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(syscribe_model::link_types::link_types_json(&store.elements, &store.config.link_types))
    }

    #[tool(
        description = "The project's declared element types ([types]): identity, statuses, fields, \
        links, counts. Call before authoring one; an undeclared type is E005.",
        annotations(read_only_hint = true)
    )]
    async fn element_types(
        &self,
        Parameters(_args): Parameters<ElementTypesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(syscribe_model::user_types::types_json(&store.elements, &store.config.user_types))
    }

    #[tool(
        description = "List the binding-time stages, earliest first (compile < load < runtime, refined by [bindingTimes]). \
        Call before authoring `bindingTime:`; any other value is E230.",
        annotations(read_only_hint = true)
    )]
    async fn binding_times(
        &self,
        Parameters(_args): Parameters<BindingTimesArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(store.config.binding_times.to_json())
    }

    #[tool(
        description = "What a Configuration leaves open: undecided features and parameters by the stage that can next \
        bind them, closed windows, constraint states, and constraints the open choices can break (`breakable`).",
        annotations(read_only_hint = true)
    )]
    async fn residual(&self, Parameters(args): Parameters<ResidualArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::residual::residual_for(&store.elements, &args.configuration) {
            Some(r) => ok(r.to_json()),
            None => Err(ErrorData::invalid_params(format!("Configuration not found: {}", args.configuration), None)),
        }
    }

    #[tool(
        description = "Stereotype report: the applications of every stereotype, or the elements applying one `def` \
        (specialisations too), optionally grouped by a tagged value.",
        annotations(read_only_hint = true)
    )]
    async fn meta(&self, Parameters(args): Parameters<MetaArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match crate::metacmd::report(&store.elements, args.def.as_deref(), args.group_by.as_deref()) {
            Ok(r) => ok(r.json()),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "Evaluate the project's gates (`[gates] deny_meta`, `[[gates.coverage]]`), the ones `validate` gates \
        on: {tripped, denyMeta, coverage}.",
        annotations(read_only_hint = true)
    )]
    async fn gates(&self, Parameters(_args): Parameters<GatesArgs>) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let conds = syscribe_model::tagged_values::load_gate_conditions(&store.model_root);
        let deny = match crate::query::meta_gate_hits(&store.elements, store.elements.iter(), &conds) {
            Ok(h) => h,
            Err(m) => return tool_error(m),
        };
        let coverage = match crate::covtree::coverage_gates(&store.elements, &store.config, &store.model_root) {
            Ok(l) => l,
            Err(m) => return tool_error(m),
        };
        ok(json!({
            "tripped": !deny.is_empty() || !coverage.is_empty(),
            "denyMeta": deny.iter().map(|(c, q)| json!({"condition": c, "element": q})).collect::<Vec<_>>(),
            "coverage": coverage,
        }))
    }

    #[tool(
        description = "Executable evidence per requirement: runs the active scenarios of state machines, actions and \
        composites in-process and grades each requirement (executable, executable-weak, descriptive-only, \
        unverified...).",
        annotations(read_only_hint = true)
    )]
    async fn requirement_coverage(
        &self,
        Parameters(args): Parameters<ExecEvidenceArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let (ev, composed) = exec_evidence_composed(&store, &args, args.repos == Some(true))?;
        let only = resolve_only(&store, args.only.as_deref());
        let reqs: Vec<_> = ev.requirements.iter().filter(|r| only.is_empty() || only.iter().any(|o| *o == r.id || *o == r.qualified_name)).collect();
        // A peer requirement (`repos: true`) is shown under its display name with `"repo"`, as in
        // `requirement-coverage --repos --json`; the local rows serialise unchanged.
        let rows: Vec<Value> = reqs
            .iter()
            .map(|r| {
                let mut v = serde_json::to_value(r).unwrap_or(Value::Null);
                if let (Some(p), Some(o)) = (composed.as_ref().and_then(|c| c.peer(&r.qualified_name)), v.as_object_mut()) {
                    o.insert("qualifiedName".into(), Value::String(p.display.clone()));
                    o.insert("repo".into(), Value::String(p.alias.clone()));
                }
                v
            })
            .collect();
        use syscribe_model::exec_evidence::ReqVerdict as V;
        let count = |v: V| reqs.iter().filter(|r| r.verdict == v).count();
        let applicable = reqs.len() - count(V::NotApplicable) - count(V::BudgetPass) - count(V::BudgetFail);
        let pct = if applicable == 0 { 100.0 } else { 100.0 * count(V::Executable) as f64 / applicable as f64 };
        ok(json!({
            "configuration": ev.configuration,
            "summary": {
                "requirements": reqs.len(),
                "executable": count(V::Executable),
                "executableWeak": count(V::ExecutableWeak),
                "descriptiveOnly": count(V::DescriptiveOnly),
                "unverified": count(V::Unverified),
                "notApplicable": count(V::NotApplicable),
                "budgetPass": count(V::BudgetPass),
                "budgetFail": count(V::BudgetFail),
                "executablePercent": pct,
            },
            "requirements": rows,
            "scenarios": ev.scenarios,
            "errors": ev.errors,
        }))
    }

    #[tool(
        description = "Executable evidence per software/hardware element: modelled or not, the scenarios exercising it, \
        mutation scores, and how the requirements it satisfies are verified.",
        annotations(read_only_hint = true)
    )]
    async fn exec_coverage(
        &self,
        Parameters(args): Parameters<ExecCoverageArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = ExecEvidenceArgs::from(args);
        let store = self.store.read().await;
        let ev = exec_evidence_of(&store, &args)?;
        let only = resolve_only(&store, args.only.as_deref());
        let elems: Vec<_> = ev.elements.iter().filter(|e| only.is_empty() || only.contains(&e.qualified_name)).collect();
        let modelled = elems.iter().filter(|e| e.modelled()).count();
        ok(json!({ "configuration": ev.configuration, "summary": { "elements": elems.len(), "modelled": modelled }, "elements": elems, "errors": ev.errors }))
    }

    #[tool(
        description = "Size and memory of the loaded model: element count, body bytes, bytes per element record, \
        resident/peak memory in KiB (Linux).",
        annotations(read_only_hint = true)
    )]
    async fn server_stats(
        &self,
        Parameters(_args): Parameters<ServerStatsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let usage = memory::usage_kb();
        ok(json!({
            "elements": store.elements.len(),
            "bodyBytes": store.elements.iter().map(|e| e.doc.len()).sum::<usize>(),
            "elementRecordBytes": std::mem::size_of::<syscribe_model::element::RawElement>(),
            "residentKb": usage.map(|u| u.0),
            "peakResidentKb": usage.map(|u| u.1),
        }))
    }

    #[tool(
        description = "Inspect the SysML v2 submodels (`sysmlSubmodel: true` packages): files parsed, element counts per \
        kind, unmapped constructs and the W540-W544 findings.",
        annotations(read_only_hint = true)
    )]
    async fn sysml_submodels(
        &self,
        Parameters(_args): Parameters<SysmlSubmodelsArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(syscribe_model::sysmlv2::report::submodels_json(&store.elements))
    }

    #[tool(
        description = "Export the model (or one package's subtree) as SysML v2 textual notation: one-way and lossy, \
        unsupported content as comments. Returns text; never writes to disk.",
        annotations(read_only_hint = true)
    )]
    async fn export_sysml(
        &self,
        Parameters(args): Parameters<ExportSysmlArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        match syscribe_model::sysmlv2::export::export_sysml(&store.elements, args.package.as_deref()) {
            Ok(e) => Ok(CallToolResult::success(vec![Content::text(e.text)])),
            Err(e) => tool_error(e.to_string()),
        }
    }

    #[tool(
        description = "Follow one named link from an element: a declared link type, its inverse, or a built-in link or \
        reverse-index name. One hop by default; transitive or depth for more.",
        annotations(read_only_hint = true)
    )]
    async fn follow(
        &self,
        Parameters(args): Parameters<FollowArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let max_depth = match (args.depth, args.transitive) {
            (Some(n), _) => Some(n as usize),
            (None, true) => None,
            (None, false) => Some(1),
        };
        let Some(start) =
            syscribe_model::suspect::resolve_target(&store.elements, &store.resolver, &args.element)
        else {
            // A peer element (REQ-TRS-REPO-011): a leaf; reverse links reach the local referrers.
            let Some(pe) = peer_of(&store, &args.element) else {
                return tool_error(format!("unresolved reference: {}", args.element));
            };
            return match peer_follow(&store, &pe, &args, max_depth) {
                Ok(v) => ok(v),
                Err(msg) => tool_error(msg),
            };
        };
        match syscribe_model::link_types::follow(
            &store.elements,
            &store.resolver,
            &store.config.link_types,
            start,
            &args.link,
            args.reverse,
            max_depth,
        ) {
            Ok(r) => ok(syscribe_model::link_types::follow_json(&r)),
            Err(msg) => tool_error(msg),
        }
    }

    #[tool(
        description = "List suspect trace links (target changed since review, W090) and, by default, links with no baseline \
        yet, code symbols included. Clear one with suspect_accept.",
        annotations(read_only_hint = true)
    )]
    async fn suspect_list(
        &self,
        Parameters(args): Parameters<SuspectListArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let links = crate::suspect::scan_all(&store.elements, &store.resolver, &store.model_root);
        let to_json = |l: &syscribe_model::suspect::SuspectLink| {
            json!({
                "source": l.source_label(),
                "sourceQname": l.source_qname,
                "target": l.target_ref,
                "kind": l.kind,
            })
        };
        let suspect: Vec<Value> = links
            .iter()
            .filter(|l| l.state == syscribe_model::suspect::LinkState::Suspect)
            .map(to_json)
            .collect();
        let mut out = json!({ "suspect": suspect });
        if args.include_unbaselined {
            let unbaselined: Vec<Value> = links
                .iter()
                .filter(|l| l.state == syscribe_model::suspect::LinkState::Unbaselined)
                .map(to_json)
                .collect();
            out["unbaselined"] = Value::Array(unbaselined);
        }
        ok(out)
    }

    #[tool(
        description = "List trace links by how they were asserted and whether a person reviewed them (linkProvenance); by \
        default the rejected and unreviewed ones. Reviewing is a person's action, refused here.",
        annotations(read_only_hint = true)
    )]
    async fn link_review_list(
        &self,
        Parameters(args): Parameters<LinkReviewListArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        if let Err(m) = crate::linkreview::check_filters(args.state.as_deref(), args.method.as_deref()) {
            return tool_error(m);
        }
        let store = self.store.read().await;
        let actors = syscribe_model::link_provenance::actors(Some(&store.model_root));
        let links = syscribe_model::link_provenance::scan(&store.elements, &store.resolver, &store.config.link_types, &actors);
        let picked = crate::linkreview::select(links, args.all, args.state.as_deref(), args.method.as_deref());
        ok(json!({ "links": picked.iter().map(crate::linkreview::link_json).collect::<Vec<_>>() }))
    }

    #[tool(
        description = "List the Overlay files of imported read-only requirements with target, path and state (current, \
        stale, unbaselined, dangling, invalid, duplicate). A stale overlay is W570.",
        annotations(read_only_hint = true)
    )]
    async fn overlay_list(
        &self,
        Parameters(_args): Parameters<OverlayListArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        ok(json!({ "overlays": syscribe_model::overlay::list(&store.elements) }))
    }

    #[tool(
        description = "Baseline one reviewed trace link: store the target's content hash on the source (traceBaselines), \
        clearing its suspect flag (W090). Target may be an element, an anchored item REQ-X#slug or a \
        path#symbol.",
        annotations(read_only_hint = false)
    )]
    async fn suspect_accept(
        &self,
        Parameters(args): Parameters<SuspectAcceptArgs>,
        peer: Peer<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        let mut store = self.store.write().await;

        // Resolve against the live model first so an unresolved source / non-referenced
        // target is a clean tool error (no candidate staging).
        if let Err(e) =
            crate::suspect::plan_accept(&store.elements, &store.resolver, &store.model_root, &args.source, &args.target)
        {
            return tool_error(e);
        }

        let extra = extra_map(json!({ "source": args.source, "target": args.target }));
        let (source_ref, target_ref) = (args.source.clone(), args.target.clone());
        // A code symbol's file is read from the live model's roots, not the candidate copy (GH #564).
        let code_root = store.model_root.clone();
        // The baseline is recomputed against whichever tree the guard applies to
        // (temp candidate, then the real model on commit), so hashes match the
        // model actually being written.
        let apply = move |root: &Path| -> Result<(), String> {
            let elems = syscribe_model::walker::walk_model(root).map_err(|e| e.to_string())?;
            let resolver = Resolver::new(&elems);
            let plan =
                crate::suspect::plan_accept(&elems, &resolver, &code_root, &source_ref, &target_ref)?;
            // plan.source_file is the absolute path under `root` produced by walk_model; an imported
            // source's baselines go to its overlay (ADR-SYS-OVERLAY-001 point 6).
            crate::suspect::write_plan(&elems, root, &plan).map(|_| ())
        };
        // gate=false: baselining never changes cross-references, so the referential-
        // integrity gate does not apply (like delete_element).
        let res = guarded_write(&mut store, args.dry_run, false, extra, apply);
        drop(store);
        notify_committed(&peer, &res).await;
        ok(res)
    }

    #[tool(
        description = "List every release Baseline (BL-*) with its status, date, scope, git tag/commit, element count and \
        aggregate hash. Sealing one is the CLI `baseline create`.",
        annotations(read_only_hint = true)
    )]
    async fn baseline_list(
        &self,
        Parameters(_args): Parameters<BaselineListArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let mut bs: Vec<&RawElement> = store
            .elements
            .iter()
            .filter(|e| syscribe_model::baseline::is_baseline(&e.frontmatter))
            .collect();
        bs.sort_by(|a, b| syscribe_model::baseline::element_key(b).cmp(&syscribe_model::baseline::element_key(a)));
        let list: Vec<Value> = bs
            .iter()
            .map(|b| {
                let fm = &b.frontmatter;
                json!({
                    "id": syscribe_model::baseline::element_key(b),
                    "name": fm.name,
                    "status": fm.status,
                    "date": fm.date,
                    "gitTag": fm.git_tag,
                    "gitCommit": fm.git_commit,
                    "scope": fm.frozen_scope,
                    "elementCount": fm.seal.as_ref().map(|s| s.element_count),
                    "aggregateHash": fm.seal.as_ref().map(|s| s.aggregate_hash.clone()),
                    "supersedes": fm.supersedes,
                })
            })
            .collect();
        ok(json!({ "baselines": list }))
    }

    #[tool(
        description = "Single-document traceability export: every requirement with derivation, breakdownAdr, satisfiedBy, \
        verifiedBy (with verdicts), refinedBy and a coverage block, plus a summary.",
        annotations(read_only_hint = true)
    )]
    async fn trace_export(
        &self,
        Parameters(args): Parameters<TraceExportArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let sort = match args.sort.as_deref() {
            None => crate::trace_export::Sort::Directory,
            Some(s) => match crate::trace_export::Sort::parse(s) {
                Some(sort) => sort,
                None => {
                    return tool_error(format!(
                        "invalid value '{s}' for sort; valid values: {}",
                        crate::trace_export::SORT_VALUES.join(", ")
                    ))
                }
            },
        };
        let store = self.store.read().await;
        match crate::trace_export::build_document(
            &store.model_root,
            &store.elements,
            &store.config,
            args.config.as_deref(),
            sort,
        ) {
            // Pre-serialised so the field order REQ-TRS-TREX-001 fixes survives
            // (a `Value` object would re-sort its keys).
            Ok(doc) => Ok(CallToolResult::success(vec![Content::text(crate::trace_export::to_json(&doc))])),
            Err(m) => tool_error(m),
        }
    }

    #[tool(
        description = "Diff two release baselines by id: elements added, removed and changed (by stable id, grouped by \
        type), and whether the aggregates match.",
        annotations(read_only_hint = true)
    )]
    async fn baseline_diff(
        &self,
        Parameters(args): Parameters<BaselineDiffArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let load = |id: &str| -> Option<syscribe_model::baseline::Manifest> {
            let b = store.resolver.resolve_ref(&store.elements, id)?;
            if !syscribe_model::baseline::is_baseline(&b.frontmatter) {
                return None;
            }
            let seal = b.frontmatter.seal.as_ref()?;
            syscribe_model::baseline::Manifest::from_file(&syscribe_model::baseline::manifest_path(
                &store.model_root,
                seal,
            ))
        };
        let (Some(a), Some(b)) = (load(&args.from), load(&args.to)) else {
            return tool_error(format!(
                "could not load manifests for `{}` and `{}` (both must be baselines with a manifest on disk)",
                args.from, args.to
            ));
        };
        ok(serde_json::to_value(syscribe_model::baseline::diff_manifests(&a, &b)).unwrap_or(Value::Null))
    }

    #[tool(
        description = "Verify release baselines (one `ref`, or all): recompute each seal against content and manifest and \
        check the git tag and commit; `passed` per baseline.",
        annotations(read_only_hint = true)
    )]
    async fn baseline_verify(
        &self,
        Parameters(args): Parameters<BaselineVerifyArgs>,
    ) -> Result<CallToolResult, ErrorData> {
        let store = self.store.read().await;
        let all = args.r#ref.as_deref().is_none_or(|r| r == "all");
        let targets: Vec<&RawElement> = if all {
            store.elements.iter().filter(|e| syscribe_model::baseline::is_baseline(&e.frontmatter)).collect()
        } else {
            match store.resolver.resolve_ref(&store.elements, args.r#ref.as_deref().unwrap()) {
                Some(e) if syscribe_model::baseline::is_baseline(&e.frontmatter) => vec![e],
                _ => return tool_error(format!("`{}` is not a baseline", args.r#ref.unwrap_or_default())),
            }
        };
        let results: Vec<Value> = targets
            .iter()
            .map(|b| {
                serde_json::to_value(syscribe_model::baseline::verify_baseline(
                    &store.elements,
                    b,
                    &store.model_root,
                ))
                .unwrap_or(Value::Null)
            })
            .collect();
        let passed = results.iter().all(|r| r.get("passed").and_then(|p| p.as_bool()).unwrap_or(false));
        ok(json!({ "passed": passed, "results": results }))
    }
}

impl SyscribeMcp {
    /// The `initialize` instructions: generated from the loaded model and `.syscribe.toml`
    /// (GH #440), so they name the project's real id prefixes, statuses and gates. If a reload
    /// holds the store, the model-independent part is still returned.
    fn instructions(&self) -> String {
        let guide = match self.store.try_read() {
            Ok(s) => crate::agentguide::build(&s.model_root, &s.elements),
            Err(_) => crate::agentguide::Guide { root: String::new(), ids: vec![], types: vec![], validate: vec![], gates: vec![], policy: vec![], imported: vec![], transfer: None, req_lint: None, requires: None, sysml: vec![] },
        };
        instructions_for(&guide, self.read_only, &self.profile)
    }
}

#[tool_handler]
impl ServerHandler for SyscribeMcp {
    #[allow(deprecated)] // `enable_logging` is soft-deprecated upstream but still the
                         // way to advertise the logging capability the tests require.
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_resources_list_changed()
                .enable_resources_subscribe()
                .enable_prompts()
                .enable_completions()
                .enable_logging()
                .build(),
        )
        .with_server_info(Implementation::new("syscribe-mcp", syscribe_model::build_info::FULL_VERSION))
        .with_instructions(self.instructions())
    }

    // Accept logging/setLevel (the level is advisory; we always emit at Info).
    async fn set_level(
        &self,
        _request: SetLevelRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), ErrorData> {
        Ok(())
    }

    // The tools of the active profile, minus the write tools under --read-only, with compacted
    // schemas (ADR-SYS-MCP-003).
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let tools = listed_tools(self.read_only, &self.profile);
        Ok(ListToolsResult {
            tools,
            next_cursor: None,
            meta: None,
        })
    }

    // Reject write tools under --read-only; otherwise dispatch via the router.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, ErrorData> {
        if self.read_only && is_write_tool(&request.name) {
            return Ok(CallToolResult::error(vec![Content::text(format!(
                "tool '{}' is disabled in --read-only mode",
                request.name
            ))]));
        }
        // A tool of the server outside the active profile is refused, not run: a client's
        // per-tool permissions only know the advertised tools (REQ-TRS-MCP-054).
        if !self.profile.selects(&request.name) {
            if let Some(group) = toolset::group_of(&request.name) {
                let spec = self.profile.spec();
                return Ok(CallToolResult::error(vec![Content::text(format!(
                    "tool '{name}' is not enabled: it is in the `{group}` group, which the active tool profile `{spec}` does not \
                     include. Enable it by starting the server with `--tools {spec},{group}` (or `--tools {spec},{name}`), or by adding \
                     `{group}` to `[mcp] tools` in .syscribe.toml; `tool_help` with tool=\"{name}\" describes it.",
                    name = request.name
                ))]));
            }
        }
        let tcc = ToolCallContext::new(self, request, context);
        Self::tool_router().call(tcc).await
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let mut resources: Vec<_> = spec::SECTIONS
            .iter()
            .map(|(name, _)| {
                RawResource::new(format!("syscribe://spec/{name}"), format!("spec: {name}"))
                    .no_annotation()
            })
            .collect();
        resources.push(
            RawResource::new("syscribe://config", "project configuration (.syscribe.toml)")
                .no_annotation(),
        );
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        let templates = vec![RawResourceTemplate::new(
            "syscribe://element/{qname}",
            "model element",
        )
        .no_annotation()];
        Ok(ListResourceTemplatesResult::with_all_items(templates))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResult, ErrorData> {
        let uri = request.uri;
        if let Some(section) = uri.strip_prefix("syscribe://spec/") {
            if let Some((_, text)) = spec::SECTIONS.iter().find(|(n, _)| *n == section) {
                return Ok(ReadResourceResult::new(vec![ResourceContents::text(
                    *text,
                    uri.clone(),
                )]));
            }
        }
        if let Some(qname) = uri.strip_prefix("syscribe://element/") {
            let store = self.store.read().await;
            if let Some(e) = store.resolver.resolve_ref(&store.elements, qname) {
                let text = serde_json::to_string(&with_imported(e, elem_detail(e)))
                    .unwrap_or_else(|_| "{}".to_string());
                return Ok(ReadResourceResult::new(vec![ResourceContents::text(
                    text,
                    uri.clone(),
                )]));
            }
        }
        if uri == "syscribe://config" {
            // The project config; absent file → empty string (not an error).
            let store = self.store.read().await;
            let text = std::fs::read_to_string(store.model_root.join(".syscribe.toml"))
                .unwrap_or_default();
            return Ok(ReadResourceResult::new(vec![ResourceContents::text(
                text,
                uri.clone(),
            )]));
        }
        Err(ErrorData::resource_not_found(
            format!("unknown resource: {uri}"),
            None,
        ))
    }

    async fn complete(
        &self,
        request: CompleteRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CompleteResult, ErrorData> {
        // Only element-resource references are completable; the completed argument
        // is a qname prefix, matched against element qnames and stable ids.
        let is_element_ref = match &request.r#ref {
            Reference::Resource(r) => r.uri.starts_with("syscribe://element/"),
            _ => false,
        };
        if !is_element_ref {
            return Ok(CompleteResult::default());
        }
        let prefix = request.argument.value.to_lowercase();
        let store = self.store.read().await;
        let mut values: Vec<String> = Vec::new();
        for e in &store.elements {
            let qn = &e.qualified_name;
            if qn.to_lowercase().contains(&prefix) {
                values.push(qn.clone());
            }
            if let Some(id) = e.frontmatter.id.as_deref() {
                if id.to_lowercase().contains(&prefix) && !values.iter().any(|v| v == id) {
                    values.push(id.to_string());
                }
            }
            if values.len() >= CompletionInfo::MAX_VALUES {
                break;
            }
        }
        let total = values.len() as u32;
        Ok(CompleteResult::new(CompletionInfo {
            values,
            total: Some(total),
            has_more: Some(false),
        }))
    }

    async fn list_prompts(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListPromptsResult, ErrorData> {
        let target_arg = || {
            vec![PromptArgument::new("target")
                .with_description("Stable id or qualified name of the target element")
                .with_required(true)]
        };
        let prompts = vec![
            Prompt::new(
                "create-model",
                Some("Full instructions for authoring a valid Syscribe model"),
                None,
            ),
            Prompt::new(
                "create-magicgrid-model",
                Some("Instructions for authoring a MagicGrid-profile Syscribe model"),
                None,
            ),
            Prompt::new(
                "add-requirement",
                Some("Author a new native Requirement following the project conventions"),
                None,
            ),
            Prompt::new(
                "break-down-requirement",
                Some("Decompose a requirement into derived child requirements"),
                Some(target_arg()),
            ),
            Prompt::new(
                "add-testcase-for",
                Some("Author a verifying TestCase for a requirement"),
                Some(target_arg()),
            ),
            Prompt::new(
                "traceability-review",
                Some("Review requirement→test→architecture traceability for gaps"),
                None,
            ),
            Prompt::new(
                "add-requirement-with-test",
                Some("Add a Requirement and the TestCase that verifies it, with the exact tool sequence"),
                Some(vec![
                    PromptArgument::new("statement")
                        .with_description("The requirement's normative statement (optional)")
                        .with_required(false),
                    PromptArgument::new("parent")
                        .with_description("Id of the requirement it is derived from (optional)")
                        .with_required(false),
                ]),
            ),
            Prompt::new(
                "record-test-evidence",
                Some("Record the results of a test run as evidence, previewing before committing"),
                Some(vec![
                    PromptArgument::new("results_path")
                        .with_description("Path of the results file to ingest")
                        .with_required(true),
                    PromptArgument::new("format")
                        .with_description("junit | cargo-json | session-log | records (default: inferred)")
                        .with_required(false),
                ]),
            ),
            Prompt::new(
                "review-change-set",
                Some("Review what a set of changes did to the model: changed elements, impact, new findings"),
                Some(vec![
                    PromptArgument::new("since")
                        .with_description("Git revision to compare against (e.g. main, a tag or a commit)")
                        .with_required(true),
                    PromptArgument::new("until")
                        .with_description("Git revision to compare to (default: the working tree)")
                        .with_required(false),
                ]),
            ),
            Prompt::new(
                "close-planning-item",
                Some("Close a PlanningItem: check its evidence, set it done, hand back the claim"),
                Some(vec![PromptArgument::new("item")
                    .with_description("Stable id of the PlanningItem")
                    .with_required(true)]),
            ),
            Prompt::new(
                "check-variant",
                Some("Open a variant check: configure, project and validate one Configuration"),
                Some(vec![PromptArgument::new("config")
                    .with_description("Configuration id (CONF-*) or qualified name")
                    .with_required(true)]),
            ),
        ];
        Ok(ListPromptsResult::with_all_items(prompts))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResult, ErrorData> {
        let target = request
            .arguments
            .as_ref()
            .and_then(|m| m.get("target"))
            .and_then(|v| v.as_str())
            .unwrap_or("<target>");
        let arg = |k: &str| {
            request.arguments.as_ref().and_then(|m| m.get(k)).and_then(|v| v.as_str()).filter(|v| !v.is_empty())
        };
        let req_arg = |k: &str| {
            arg(k).ok_or_else(|| ErrorData::invalid_params(format!("prompt `{}` requires the argument `{k}`", request.name), None))
        };
        let text: String = match request.name.as_str() {
            "create-model" => crate::AGENT_INSTRUCTIONS.to_string(),
            "create-magicgrid-model" => crate::MAGICGRID_INSTRUCTIONS.to_string(),
            "add-requirement" => "Author a new native Requirement (type: Requirement, stable \
                 REQ-* id via the `next_id` tool). Set `status` \
                 (draft|review|approved|implemented|verified), `reqDomain` \
                 (system|hardware|software), and `reqClass`. Write a single normative `shall` \
                 statement as the body. If this requirement is derived from a parent, set \
                 `derivedFrom:` to the parent and `breakdownAdr:` to the accepted ADR that records \
                 the breakdown (every requirement with `derivedFrom` must carry a `breakdownAdr`). \
                 Use the `template` tool with type=Requirement for a skeleton and `validate_element` \
                 to check the result."
                .to_string(),
            "break-down-requirement" => format!(
                "Decompose requirement '{target}' into derived child requirements. Each child sets \
                 `derivedFrom: [{target}]` and a `breakdownAdr:` pointing at the accepted ADR for \
                 this breakdown. Break down until each leaf can be satisfied by a single \
                 architecture element. Use `trace` on '{target}' to see existing children and \
                 `next_id` to allocate ids."
            ),
            "add-testcase-for" => format!(
                "Author a TestCase (type: TestCase, stable TC-* id) that verifies requirement \
                 '{target}'. Set `verifies: [{target}]`, a `testLevel` (L1–L5), and a Gherkin \
                 scenario body. Use the `template` tool with type=TestCase and `next_id` for the id."
            ),
            "traceability-review" => "Review the model's traceability. Use the `coverage` tool to \
                 find unverified requirements, `trace` to inspect each requirement's verifiedBy / \
                 derivedChildren / derivedFrom, and `validate` to surface W300/E310-class gaps. \
                 Report requirements lacking a verifying TestCase and any `derivedFrom` without a \
                 `breakdownAdr`."
                .to_string(),
            "add-requirement-with-test" => {
                let statement = arg("statement").unwrap_or("<one normative `shall` sentence>");
                let parent = match arg("parent") {
                    Some(p) => format!(
                        "It is derived from '{p}': set `derivedFrom: [{p}]` and `breakdownAdr:` to the accepted ADR that records the breakdown. "
                    ),
                    None => String::new(),
                };
                format!(
                    "Add a Requirement and the TestCase that verifies it. Follow this sequence:\n\
                     1. `next_id` with the project's requirement prefix (see the server instructions) for the requirement id, and again for the TestCase id.\n\
                     2. `template` with type=Requirement, then type=TestCase, for the skeletons.\n\
                     3. `create_element` type=Requirement with dry_run:true. Statement: \"{statement}\". {parent}Read the delta and `newErrors`; when clean, repeat with dry_run:false.\n\
                     4. `create_element` type=TestCase with `verifies: [<the requirement id>]`, a `testLevel` and a Gherkin body, dry_run:true then dry_run:false.\n\
                     5. `validate_element` on both new elements, then `validate`; fix every new error before finishing.\n\
                     6. `trace` on the requirement and confirm the test appears under verifiedBy."
                )
            }
            "record-test-evidence" => {
                let path = req_arg("results_path")?;
                let fmt = arg("format").map(|f| format!(" format={f}")).unwrap_or_default();
                format!(
                    "Record the results in '{path}' as evidence. Follow this sequence:\n\
                     1. `ingest_results` path={path}{fmt} dry_run:true. Read which TestCases and verdicts it would record and anything it could not match to a TestCase.\n\
                     2. If that is what you expect, repeat with dry_run:false; otherwise stop and report the mismatch.\n\
                     3. `evidence` for each requirement the tests verify, to see its executable and recorded evidence.\n\
                     4. `coverage` to see what is still unverified, then `validate`: a result recorded for an element that has since changed is flagged (W091).\n\
                     Results are recorded, not asserted: do not edit a TestCase's `status` to reflect a verdict."
                )
            }
            "review-change-set" => {
                let since = req_arg("since")?;
                let until = arg("until").map(|u| format!(" to={u}")).unwrap_or_default();
                format!(
                    "Review what the change set since '{since}' did to the model. Follow this sequence:\n\
                     1. `changes` from={since}{until}: added, removed, moved and modified elements, status transitions, links and evidence added or removed, and references that broke or were repaired.\n\
                     2. `validate` new_since={since}: only the findings the change introduced. Pre-existing ones are counted, not listed.\n\
                     3. For each changed requirement or architecture element, `impact` ref=<id> direction=both, and `trace` to check it is still verified.\n\
                     4. Report: status moves without evidence, new links to ADRs that are not accepted, newly broken references and every new finding."
                )
            }
            "close-planning-item" => {
                let item = req_arg("item")?;
                format!(
                    "Close PlanningItem '{item}'. Follow this sequence:\n\
                     0. `done_check` item={item}: each `fail` is something still missing (steps, open questions, blockers, evidence, validate, gates, trace-code); a `handoff` means a person sets the status. Repeat it after every change; stop only when `ready` is true.\n\
                     1. `get_element` ref={item} detail:true: its status, `achieves`, `evidence`, `blockedBy` and children.\n\
                     2. `evidence` on each requirement it achieves. A leaf item claiming done needs at least one non-waived, resolving `evidence` entry (E719), and the achieved requirement must meet the verification bar (W310).\n\
                     3. `update_element` ref={item} with fields {{evidence: [...]}} and dry_run:true. The field is replaced, so send every existing entry plus the new one.\n\
                     4. `update_element` ref={item} with fields {{status: done}}, dry_run:true; read `newErrors` and the warnings, then dry_run:false.\n\
                     5. `validate_element` ref={item}.\n\
                     Ownership is not a tool: hand the claim back with the CLI `syscribe release {item}`, and never set `claimedBy`/`claimedAt` through `update_element`."
                )
            }
            "check-variant" => {
                let cfg = req_arg("config")?;
                format!(
                    "Check variant '{cfg}'. Follow this sequence:\n\
                     1. `configure` config={cfg}: the features it forces, the ones still free and any parameter left open.\n\
                     2. `project` config={cfg}: the model as that variant sees it; read its findings.\n\
                     3. `feature_check` for problems in the feature model itself.\n\
                     4. `diff_configs` a={cfg} b=<another configuration> to see what differs, and `why_active` ref=<element> config={cfg} for any element that is unexpectedly present or absent."
                )
            }
            other => {
                return Err(ErrorData::invalid_params(
                    format!("unknown prompt: {other}"),
                    None,
                ))
            }
        };
        Ok(GetPromptResult::new(vec![PromptMessage::new_text(
            PromptMessageRole::User,
            text,
        )]))
    }
}

/// `syscribe mcp` entry point: build a runtime, load the store, serve over stdio.
/// `read_only` hides and rejects the write tools (`--read-only`); `watch`
/// enables the file-watch auto-reload (off with `--no-watch`, REQ-TRS-MCP-048).
pub fn cmd_mcp(model_root: &Path, read_only: bool, watch: bool, profile: toolset::Profile) -> anyhow::Result<()> {
    memory::tune_allocator();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(async move {
        let store = McpStore::load(model_root)?;
        // Register the file watches before serving so no edit made after the
        // client connects is missed (REQ-TRS-MCP-048).
        let armed = watch.then(|| watch::arm(&store.inputs.roots));
        let store = Arc::new(RwLock::new(store));
        let handler = SyscribeMcp::new(store.clone(), read_only, profile);
        // Requests a client sends before `initialize` are answered -32601
        // instead of ending the session (GH #615, REQ-TRS-MCP-051).
        let transport = lifecycle::PreInitGate::new(rmcp::transport::IntoTransport::<
            rmcp::RoleServer,
            std::io::Error,
            rmcp::transport::async_rw::TransportAdapterAsyncRW,
        >::into_transport(rmcp::transport::stdio()));
        let service = match handler.serve(transport).await {
            Ok(service) => service,
            // stdin closed before any `initialize`: the client went away, which
            // is a clean shutdown (REQ-TRS-MCP-001), not a server failure.
            Err(rmcp::service::ServerInitializeError::ConnectionClosed(_)) => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        if let Some(armed) = armed {
            // A background task: dropped with the runtime once stdin closes.
            watch::spawn(armed, store, service.peer().clone());
        }
        service.waiting().await?;
        Ok::<(), anyhow::Error>(())
    })
}

#[cfg(test)]
mod catalogue_tests {
    //! GH #128 — the validation-code catalogue (`prompts/spec/validation.md`)
    //! must explain every code the implementation can emit, and
    //! `explain_finding` must return that explanation, never a severity word.
    use super::{explain_code, explain_code_in, is_severity_word};
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Codes excluded from the completeness gate. Empty: every emitted code must
    /// carry an explanation (the derive/Allocation and structural-reference
    /// codes landed with #125/#127).
    const EXCLUDED: &[&str] = &[];

    /// `text` with every `#[cfg(test)]`-annotated item (the attribute through
    /// the item's matching closing brace) removed. Brace matching is naive —
    /// braces inside string literals are assumed balanced (`{}`/`{:?}`), which
    /// holds for this codebase's format strings.
    fn strip_test_items(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("#[cfg(test)]") {
            out.push_str(&rest[..at]);
            let after = &rest[at..];
            let Some(open) = after.find('{') else { return out };
            let mut depth = 0usize;
            let mut end = after.len();
            for (i, ch) in after[open..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = open + i + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            rest = &after[end..];
        }
        out.push_str(rest);
        out
    }

    /// Every `"E###"`/`"W###"`/`"I###"` string literal in non-test Rust source
    /// under `crates/` (files under a `tests/` directory and `#[cfg(test)]`
    /// items are skipped).
    fn emitted_codes() -> BTreeSet<String> {
        let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut out = BTreeSet::new();
        for entry in walkdir::WalkDir::new(&crates_dir).into_iter().filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("rs")
                || p.components()
                    .any(|c| matches!(c.as_os_str().to_str(), Some("tests") | Some("target")))
            {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(p) else { continue };
            let text = strip_test_items(&text);
            let b = text.as_bytes();
            for i in 0..b.len().saturating_sub(5) {
                if b[i] == b'"'
                    && matches!(b[i + 1], b'E' | b'W' | b'I')
                    && b[i + 2..i + 5].iter().all(u8::is_ascii_digit)
                    && b[i + 5] == b'"'
                {
                    out.insert(text[i + 1..i + 5].to_string());
                }
            }
        }
        out
    }

    #[test]
    fn source_scan_finds_codes() {
        let codes = emitted_codes();
        // Sanity: the scan must actually see the validator and the CLI.
        for c in ["E101", "W001", "W047", "I010", "W103"] {
            assert!(codes.contains(c), "source scan missed {c}; scanned {} codes", codes.len());
        }
    }

    #[test]
    fn every_emitted_code_has_a_catalogue_explanation() {
        let mut missing = Vec::new();
        for code in emitted_codes() {
            if EXCLUDED.contains(&code.as_str()) {
                continue;
            }
            match explain_code(&code) {
                Some(e) if !is_severity_word(&e) && !e.trim().is_empty() => {}
                other => missing.push(format!("{code} -> {other:?}")),
            }
        }
        assert!(
            missing.is_empty(),
            "prompts/spec/validation.md lacks a (non-severity) explanation for: {missing:#?}"
        );
    }

    #[test]
    fn three_column_tables_explain_the_condition_not_the_severity() {
        for code in ["E600", "W610", "W041", "W042", "E317", "E318", "W045"] {
            let e = explain_code(code).unwrap_or_default();
            assert!(!e.is_empty() && !is_severity_word(&e), "{code} -> {e:?}");
        }
    }

    #[test]
    fn header_selects_the_explanation_column() {
        let md = "| Code | Severity | Condition |\n|---|---|---|\n| `X001` | error | the thing broke |\n\n\
                  | Code | Condition |\n|---|---|\n| `X002` | two-col row |\n";
        assert_eq!(explain_code_in(md, "X001").as_deref(), Some("the thing broke"));
        assert_eq!(explain_code_in(md, "X002").as_deref(), Some("two-col row"));
        assert_eq!(explain_code_in(md, "X003"), None);
    }

    #[test]
    fn stale_rows_are_corrected() {
        let w7 = explain_code("W007").unwrap_or_default();
        assert!(w7.contains("supertype") && !w7.contains("Unrecognised frontmatter key ("), "{w7}");
        let w10 = explain_code("W010").unwrap_or_default();
        assert!(w10.contains("test results") && !w10.starts_with("`Configuration`"), "{w10}");
        let e3 = explain_code("E003").unwrap_or_default();
        assert!(e3.contains("RETIRED"), "{e3}");
    }
}

#[cfg(test)]
mod help_page_tests {
    //! `prompts/help/mcp.md` (`syscribe help mcp`) documents the live tool surface:
    //! every advertised tool, every write tool in the guarded-write section, and every
    //! `run_report` allowlisted command.
    use super::{SyscribeMcp, REPORT_ALLOWLIST, WRITE_TOOLS};

    const PAGE: &str = include_str!("../../../../prompts/help/mcp.md");

    #[test]
    fn every_advertised_tool_is_documented() {
        let tools = SyscribeMcp::tool_router().list_all();
        assert!(tools.len() > 40, "unexpectedly small tool surface: {}", tools.len());
        let missing: Vec<String> = tools
            .iter()
            .map(|t| t.name.to_string())
            .filter(|n| !PAGE.contains(&format!("`{n} {{")) && !PAGE.contains(&format!("`{n}`")))
            .collect();
        assert!(missing.is_empty(), "MCP tools missing from prompts/help/mcp.md: {missing:?}");
    }

    #[test]
    fn write_tools_are_listed_under_guarded_writes() {
        let section = PAGE.split("## Guarded-write tools").nth(1).expect("guarded-write section");
        let section = section.split("\n## ").next().unwrap_or("");
        for w in WRITE_TOOLS {
            assert!(section.contains(&format!("`{w} {{")), "write tool {w} not listed under Guarded-write tools");
        }
    }

    #[test]
    fn run_report_allowlist_is_documented() {
        let para = PAGE.split("`run_report {").nth(1).expect("run_report entry");
        let para = para.split("\n## ").next().unwrap_or("");
        for c in REPORT_ALLOWLIST {
            assert!(para.contains(&format!("`{c}`")), "run_report allowlist entry {c} not documented");
        }
    }
}

/// The new errors in a preview's validation delta that refuse a scaffold or a binding: every one except
/// configuration validity (`E216`–`E220`, `E244`), which is listed but never blocks (`ADR-SYS-CFGVAL-001`).
fn refusing_new_errors(preview: &Value) -> usize {
    preview["validationDelta"]["newErrors"].as_array().map_or(0, |a| {
        a.iter()
            .filter(|e| !e["code"].as_str().is_some_and(|c| syscribe_model::feature_model::CONFIG_VALIDITY_CODES.contains(&c)))
            .count()
    })
}
