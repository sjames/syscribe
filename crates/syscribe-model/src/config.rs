//! Validation configuration.
//!
//! [`ValidateConfig`] carries everything the validator needs beyond the raw
//! element list: the model-root directory and repo root (so `sourceFile:` paths
//! resolve correctly), language-aware function matchers (`W009`), and ingested
//! test results (`W010`).
//!
//! The bare [`crate::validator::validate`] entry point passes
//! [`ValidateConfig::default()`], preserving the historical behaviour for the
//! web server and other callers that do not need on-disk resolution.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::matchers::MatcherConfig;
use crate::remote::RemoteHook;
use crate::results::ResultsData;

/// Where a `sourceFile:` value points, after classifying its semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceLocation {
    /// A path on the local filesystem (to be checked for existence / read).
    Local(PathBuf),
    /// A remote location addressed by URI — not resolved or read locally.
    Remote(String),
}

/// Configuration threaded into [`crate::validator::validate_with_config`].
#[derive(Debug, Clone, Default)]
pub struct ValidateConfig {
    /// The stored Configuration (qualified name) whose bindings state-machine placeholders take when the machines are
    /// checked (GH #328). Set by the `--config` lens; `None` checks the base model at fixed values and defaults.
    pub machine_config: Option<String>,

    /// Set by `projection::validate_projected`: the elements are one product's, so an `appliesWhen:` still written on
    /// a retained element or entry no longer makes it optional (GH #627, `W685`/`W686` count it as present).
    pub projected: bool,

    /// Model root directory (the `-m` path). Bare relative `sourceFile:` values
    /// and `model:`-prefixed values resolve against it.
    pub model_root: Option<PathBuf>,

    /// Repository root. `repo:`-prefixed `sourceFile:` values resolve against it.
    /// Detected by walking up from the model root for a `.git` entry, overridable
    /// via `repo_root` in `<model_root>/.syscribe.toml`.
    pub repo_root: Option<PathBuf>,

    /// Language-aware function-definition matchers for function-level
    /// traceability (`W009`). Defaults cover Rust, Java, C, C++, Kotlin and
    /// shell; a `[matchers]` table in `<model_root>/.syscribe.toml` overrides
    /// per-extension.
    pub matchers: MatcherConfig,

    /// Ingested test-run results (`W010`). Loaded from
    /// `<model_root>/.syscribe/results.json`.
    pub results: Option<ResultsData>,

    /// Opt-in download hook for remote `sourceFile:` URIs. `None` (the default)
    /// means remote sources are accepted but not fetched — defining a hook in
    /// `.syscribe.toml` does **not** enable it; the CLI sets this only when
    /// `validate --fetch-remote` is passed, so validation never runs configured
    /// commands implicitly.
    pub remote_hook: Option<RemoteHook>,

    /// Maximum number of digits allowed in a stable-ID numeric suffix (REQ-TRS-ID-005,
    /// GH #41). `None` means the default of 8. The minimum is fixed at 3. Read from
    /// `[ids] max_digits` in `<model_root>/.syscribe.toml`; use [`Self::id_digit_max`].
    pub id_max_digits: Option<usize>,

    /// `[ids] check_file_names = true` turns on `W065` (an id-identified element's
    /// file stem differs from its `id`). Off by default (GH #185).
    pub id_check_file_names: bool,

    /// REQ-TRS-MG-* — run the gated MagicGrid validation pass (actors, mg_cell,
    /// MoE, logical/physical layering). Off by default; set from a resolved
    /// `[profiles.<name>] magicgrid = true` profile by the CLI. The base-format
    /// `refines`/`E316`/`W307` checks run regardless of this flag.
    pub magicgrid: bool,

    /// `validate --hints` (GH #439): also report the informational workflow hints `I910`–`I912`,
    /// which name the dedicated command when a file looks hand-edited. Off by default.
    pub hints: bool,

    /// REQ-TRS-LINK-001 — hosted-source link configuration from the `[links]`
    /// table of `<model_root>/.syscribe.toml`. `None` means the feature is inert
    /// (no element resolves to a URL; diagrams/reports are exactly as before).
    pub links: Option<LinkConfig>,

    /// REQ-TRS-SCRIPT-001 — resolved Rhai extension-scripts directory. Read from
    /// `[scripts] path` in `<model_root>/.syscribe.toml` (default `.syscribe/scripts/`),
    /// resolved against the model root. Always `Some` when there is a model root
    /// (the directory may or may not exist on disk — an absent dir is not an error;
    /// the model simply has no extensions). Scripts are tooling, never model content.
    pub scripts_dir: Option<PathBuf>,

    /// REQ-TRS-TYPE-021 (§14) — peer repositories loaded for multi-repo
    /// composition, from the `[repos]` table of `<model_root>/.syscribe.toml`.
    /// Empty (the default) means single-repo: the `E510`–`E515`/`W510` block and
    /// all cross-repo resolution are inert, so single-repo models are unaffected.
    pub repos: Vec<LoadedRepo>,

    /// REQ-TRS-TYPE-021 (§14.3/§14.4) — the `repoImports:` mount points of the
    /// local model: each maps a local `<package>::<as>` prefix onto a peer
    /// repo's imported qname. Not read from `.syscribe.toml` (the declarations
    /// live on package `_index.md` files): the validator fills it from the
    /// loaded elements via [`repo_mounts`] whenever `[repos]` is configured.
    pub repo_mounts: Vec<RepoMount>,

    /// REQ-TRS-ID-007 — additional stable-ID prefixes accepted per element type,
    /// from the `[ids.prefixes]` table of `<model_root>/.syscribe.toml`. Keyed by
    /// element-type name (`type:`), each value a list of extra prefixes added to the
    /// built-in (which always stays valid). Empty (the default) means built-in
    /// prefixes only. The validator reports unknown keys / malformed prefixes as
    /// `W046`; [`Self::with_model_root`] also installs the well-formed entries into
    /// the resolver so every `is_*_id` check recognises them.
    pub id_extra_prefixes: HashMap<String, Vec<String>>,

    /// `ADR-SYS-PLUGIN-002` — the `[plugins.<alias>]` table of
    /// `<model_root>/.syscribe.toml`, keyed by alias. Empty (the default)
    /// means no stdio-subprocess plugins are configured; a `foreignFormat:`
    /// package with no matching entry here is `E551`. The walker hook
    /// (`crate::plugins::apply_foreign_plugins`) reads `.syscribe.toml`
    /// directly and doesn't need this field — it exists so CLI commands that
    /// already hold a `&ValidateConfig` (e.g. `plugins run`) don't have to
    /// re-parse the TOML themselves.
    pub plugins: std::collections::BTreeMap<String, crate::plugins::config::PluginEntry>,

    /// REQ-TRS-PLANITEM-008 — declared users for `PlanningItem.assignedTo:`,
    /// from the `[users]` table of `<model_root>/.syscribe.toml`: `<username> =
    /// "<display name>"`. Raw and unfiltered, exactly like
    /// [`Self::id_extra_prefixes`] — the validator reports a key that isn't a
    /// well-formed username (`crate::resolver::is_valid_username`) as `W309`
    /// and excludes it from the effective roster used by `E722`/`E723`. Empty
    /// (the default) means the feature is dormant: `assignedTo:` is accepted
    /// but never checked against a roster — same opt-in posture as
    /// `[repos]`/`[ids.prefixes]`/every other config-gated table.
    pub users: HashMap<String, String>,

    /// REQ-TRS-FMT-002 — project unit symbols from the `[units]` table of
    /// `<model_root>/.syscribe.toml` (`<symbol> = "<description>"`), known to `W057` beside the
    /// built-in table. Empty by default.
    pub units: HashMap<String, String>,

    /// REQ-TRS-LINKTYPE-001 — the user-defined link-type vocabulary, from the
    /// `[linkTypes.<name>]` tables of `<model_root>/.syscribe.toml`. Holds the
    /// valid declarations plus the `W630` defect messages for the rest, which the
    /// validator reports against `.syscribe.toml` (same posture as `W046`/`W309`).
    /// Empty (the default) means the feature is dormant: no `[linkTypes]` table
    /// and no `links:` field ⇒ no new finding. [`Self::with_model_root`] also
    /// installs it as the process-wide active vocabulary
    /// (`crate::link_types::install`) for graph building and suspect scanning.
    pub link_types: crate::link_types::LinkTypeRegistry,
    /// ADR-SYS-USERTYPE-001 — the declared project element types (`[types]` of
    /// `.syscribe.toml`), also installed process-wide (`crate::user_types::install`) for
    /// parsing outside a walk; empty (the feature dormant) without a `[types]` table.
    pub user_types: crate::user_types::UserTypeRegistry,

    /// REQ-TRS-BT-002 — the binding-time stage vocabulary: the built-in
    /// `compile < load < runtime`, refined by the `[bindingTimes.<name>]` tables of
    /// `<model_root>/.syscribe.toml`. Holds the `W750` defect messages for ignored
    /// entries. The default is the built-in vocabulary, so a project without the
    /// table behaves exactly as before. [`Self::with_model_root`] also installs it as
    /// the process-wide active vocabulary (`crate::binding_time::install`).
    pub binding_times: crate::binding_time::BindingTimeVocab,

    /// GH #216 — the `[audit]` table of `<model_root>/.syscribe.toml`: which
    /// finding codes fail the `audit` readiness verdict. Defaults to
    /// [`AuditConfig::default`] (W306 always; W033/W805 at ASIL C/D).
    pub audit: AuditConfig,

    /// `[coverage]` parent-requirement policy (GH #253, REQ-TRS-COVVAL-001): which rule judges W305.
    pub coverage: CoveragePolicy,

    /// `[traceability] require_breakdown_adr = false` switches `E310` off (REQ-TRS-BADR-001). Stored inverted so
    /// the derived default (`false`) keeps the rule in force.
    pub breakdown_adr_optional: bool,

    /// `[traceability] require_amendments = true` (GH #454, `REQ-TRS-AMEND-002`): an accepted ADR or a
    /// confirmed Requirement whose normative content changed since the commit that set that status needs
    /// an `amendments:` entry dated on or after the change, else `W324`. Off by default.
    pub require_amendments: bool,
    /// `[traceability] require_reviewed_links = true` (`ADR-SYS-LINKPROV-001`): a link asserted by an
    /// agent, inferred, or rejected by a check gives no coverage credit until a person reviews it.
    pub require_reviewed_links: bool,
    /// `[traceability] unattributed_links = "uncounted"`: under `require_reviewed_links`, a link of
    /// unknown provenance gives no credit either.
    pub uncount_unattributed_links: bool,

    /// Problems with the `[traceability]` table, reported as `W632`.
    pub traceability_problems: Vec<String>,

    /// `[planning]` opt-in gates (GH #455/#456): `W319`, `W320`, `W321`; problems are `W322`.
    pub planning: PlanningPolicy,
    /// GH #632 — the `[variability]` table: `residual_constraints` turns on `W756`, `interaction_coverage` `W255` (GH #620);
    /// problems are `W757`.
    pub variability: VariabilityPolicy,
    /// GH #453 — the `[references]` table (`open_markers` for `W094`); malformed entries
    /// are reported as `W094` against `.syscribe.toml`.
    pub references: crate::req_items::ReferencesConfig,
    /// GH #586 — the `[reqLint]` table (`ADR-SYS-REQLINT-001`): the requirement quality lint in
    /// `validate` (opt-in), its rules, waivers policy; malformed entries are `W119`.
    pub req_lint: crate::req_lint::ReqLintConfig,

    /// GH #222 — ISO/SAE 21434 risk/CAL configuration from the `[cyber]` table of
    /// `<model_root>/.syscribe.toml`. The default (no table) is the historical
    /// `simple` rank-sum method, so existing models validate byte-identically.
    /// Malformed entries are dropped and reported as `W640`.
    pub cyber: crate::cyber_config::CyberConfig,

    /// GH #485 — `[agents] claim_ttl` in seconds: how long a PlanningItem claim holds (`W311` ignores an expired
    /// one). `None` (the default) is [`crate::claim_lease::DEFAULT_CLAIM_TTL_SECS`]; use [`Self::claim_ttl`].
    pub claim_ttl_secs: Option<i64>,

    /// `ADR-SYS-EVXFER-001` — evidence transfer across variants, from `[results] transfer` /
    /// `transfer_max_asil` / `transfer_max_sil` / `transfer_max_dal`. Off by default; problems are `W619`.
    /// [`Self::with_model_root`] also installs it process-wide (`crate::evidence_transfer::install`).
    pub transfer: crate::evidence_transfer::TransferSettings,

    /// `validate --as-of <date>` (`ADR-SYS-RECUR-001` D6): the calendar date the agenda codes `W780`–`W783`,
    /// `I780`, `I781` and `W943` are judged at. `None` (the default) computes no agenda finding, so the output of
    /// plain `validate` depends on the repository content alone.
    pub as_of: Option<crate::recurrence::Date>,
    /// The `[due]` table (`within`, `active_statuses`); problems are `E780` on `.syscribe.toml`.
    pub due: crate::recurrence::DueConfig,
}

/// GH #216 — `[audit]` policy: which non-error finding codes fail the
/// `syscribe audit` readiness verdict (error-severity findings always fail).
///
/// ```toml
/// [audit]
/// fail_on = ["W306", "W312"]              # codes that fail at any integrity level (defaults)
/// [audit.fail_on_asil]                     # codes that fail only on a goal at these ASILs
/// W033 = ["C", "D"]
/// W805 = ["C", "D"]
/// ```
///
/// A present key replaces the corresponding default wholesale, so
/// `fail_on_asil = {}` (or an empty table) opts out of the ASIL-gated defaults and
/// `fail_on = ["W306", "W800"]` extends the unconditional set. Malformed entries
/// are ignored and reported as `W934` by the validator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditConfig {
    /// Codes that fail the verdict wherever they occur.
    pub fail_on: Vec<String>,
    /// Code → ASIL levels (`A`..`D`) at which the finding fails the verdict. The
    /// finding's element must carry a matching `asilLevel`.
    pub fail_on_asil: std::collections::BTreeMap<String, Vec<String>>,
    /// Human-readable defects found while loading (`W934`).
    pub problems: Vec<String>,
}

impl Default for AuditConfig {
    fn default() -> Self {
        let mut fail_on_asil = std::collections::BTreeMap::new();
        for c in ["W033", "W805"] {
            fail_on_asil.insert(c.to_string(), vec!["C".to_string(), "D".to_string()]);
        }
        Self { fail_on: vec!["W306".to_string(), "W312".to_string()], fail_on_asil, problems: Vec::new() }
    }
}

impl AuditConfig {
    /// Load `[audit]` from `<model_root>/.syscribe.toml`; defaults when absent.
    pub fn load(model_root: &Path) -> Self {
        let mut cfg = Self::default();
        let Some(text) = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok() else {
            return cfg;
        };
        let Ok(root) = toml::from_str::<toml::Value>(&text) else { return cfg };
        let Some(tbl) = root.get("audit").and_then(|v| v.as_table()) else { return cfg };
        let code_ok = |c: &str| {
            c.len() == 4
                && c.starts_with(['E', 'W', 'I'])
                && c[1..].chars().all(|ch| ch.is_ascii_digit())
        };
        for (k, v) in tbl {
            match k.as_str() {
                "fail_on" | "failOn" => match v.as_array() {
                    Some(arr) => {
                        let mut out = Vec::new();
                        for item in arr {
                            match item.as_str() {
                                Some(c) if code_ok(c) => out.push(c.to_string()),
                                _ => cfg.problems.push(format!(
                                    "[audit] fail_on entry {item} is not a finding code (e.g. \"W306\") — ignored"
                                )),
                            }
                        }
                        cfg.fail_on = out;
                    }
                    None => cfg.problems.push("[audit] fail_on must be an array of finding codes — ignored".into()),
                },
                "fail_on_asil" | "failOnAsil" => match v.as_table() {
                    Some(t) => {
                        let mut out = std::collections::BTreeMap::new();
                        for (code, levels) in t {
                            let lv: Option<Vec<String>> = levels.as_array().map(|a| {
                                a.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_ascii_uppercase()).collect()
                            });
                            match lv {
                                Some(lv) if code_ok(code) && lv.iter().all(|l| ["A", "B", "C", "D"].contains(&l.as_str())) => {
                                    out.insert(code.clone(), lv);
                                }
                                _ => cfg.problems.push(format!(
                                    "[audit.fail_on_asil] entry '{code}' must map a finding code to a list of ASIL levels A-D — ignored"
                                )),
                            }
                        }
                        cfg.fail_on_asil = out;
                    }
                    None => cfg.problems.push("[audit] fail_on_asil must be a table of code = [levels] — ignored".into()),
                },
                other => cfg.problems.push(format!("[audit] unknown key '{other}' — ignored")),
            }
        }
        cfg
    }
}

/// One entry in the `[repos]` table of `.syscribe.toml` (§14.2, REQ-TRS-TYPE-021).
#[derive(Debug, Clone, Deserialize)]
pub struct RepoEntry {
    /// File-system path to the repo root, relative to this model's `.syscribe.toml`.
    pub path: String,
    /// Path within the repo where the Syscribe model root lives (default `model/`).
    #[serde(default = "default_repo_model_root")]
    pub root: String,
    /// Git ref (tag, branch, or SHA) to pin via `repos sync`; absent ⇒ "use disk".
    #[serde(default, rename = "ref")]
    pub git_ref: Option<String>,
}

fn default_repo_model_root() -> String {
    "model/".to_string()
}

/// REQ-TRS-TYPE-022 (§14) — a peer repo's on-disk state relative to its
/// configured `ref:`. Computed once at load time via `git rev-parse`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefState {
    /// No `ref:` configured for this repo (composition is not pinned — `W510`).
    NoRef,
    /// The peer path is absent on disk.
    Missing,
    /// git is unavailable, the repo is not a git work tree, or the configured
    /// `ref:` could not be resolved — drift cannot be determined.
    Unknown,
    /// The peer work tree's `HEAD` matches the configured `ref:`.
    InSync,
    /// The peer work tree's `HEAD` differs from the configured `ref:` (`W511`).
    Drift,
}

/// A peer repository loaded for cross-repo composition (§14, REQ-TRS-TYPE-021).
/// Carries the configured entry plus the resolved peer model root and the index
/// needed by validation: the peer's element qnames and exported stable IDs.
#[derive(Debug, Clone)]
pub struct LoadedRepo {
    /// The `[repos]` table key — the repo alias used in `repoImports[].repo`.
    pub alias: String,
    /// The raw configuration (`path` / `root` / `ref`).
    pub config: RepoEntry,
    /// Resolved `<.syscribe.toml dir>/<path>/<root>` — the peer model root.
    pub model_root: PathBuf,
    /// Whether `model_root` exists on disk.
    pub exists: bool,
    /// Following this repo's import chain leads back to the local model (`E510`).
    pub circular: bool,
    /// On-disk state vs the configured `ref:` (REQ-TRS-TYPE-022, `W511`).
    pub ref_state: RefState,
    /// The peer work tree's resolved `HEAD` sha, when known (for the `W511` message).
    pub head_sha: Option<String>,
    /// The commit the configured `ref:` resolves to in the peer repo, when known
    /// (REQ-TRS-TYPE-023, used for the `W512` gitlink comparison).
    pub ref_commit: Option<String>,
    /// The git submodule gitlink commit the parent repo records for this repo's
    /// `path`, when `path` is a submodule (REQ-TRS-TYPE-023, `W512`). `None` when
    /// `path` is not a submodule of the composing model's repo.
    pub gitlink_sha: Option<String>,
    /// Qualified names of every element in the peer model.
    pub qnames: HashSet<String>,
    /// Stable IDs (`REQ-*`, `TC-*`, …) exported by the peer model.
    pub stable_ids: HashSet<String>,
    /// ADR-SYS-REPO-001 / REQ-TRS-REPO-001 — the walked peer elements and a
    /// resolver over them, kept read-only so a cross-repo reference can be
    /// looked up to the element it names ([`ValidateConfig::peer_element`]).
    /// Shared behind an `Arc` so cloning a `ValidateConfig` stays cheap.
    pub model: std::sync::Arc<PeerModel>,
}

impl LoadedRepo {
    /// A peer repo held in memory only (no path on disk, no git state) — for
    /// tests and tools that build a composition without a `.syscribe.toml`.
    pub fn in_memory(alias: impl Into<String>, elements: Vec<crate::element::RawElement>) -> Self {
        let qnames = elements.iter().map(|e| e.qualified_name.clone()).collect();
        let stable_ids = elements
            .iter()
            .filter_map(|e| e.frontmatter.id.clone())
            .filter(|id| crate::resolver::is_stable_id(id))
            .collect();
        Self {
            alias: alias.into(),
            config: RepoEntry { path: String::new(), root: default_repo_model_root(), git_ref: None },
            model_root: PathBuf::new(),
            exists: true,
            circular: false,
            ref_state: RefState::NoRef,
            head_sha: None,
            ref_commit: None,
            gitlink_sha: None,
            qnames,
            stable_ids,
            model: std::sync::Arc::new(PeerModel::new(elements)),
        }
    }
}

/// ADR-SYS-REPO-001 — a peer model kept for lookup: its elements, a resolver in
/// the peer's own namespace, and the peer-internal facts validation rules need
/// about a peer target. Never re-validated, never written.
pub struct PeerModel {
    /// Every element of the peer model, as the walker produced it.
    pub elements: Vec<crate::element::RawElement>,
    /// Resolver over [`Self::elements`] — a peer element's own references
    /// resolve here, never against the composing model.
    pub resolver: crate::resolver::Resolver,
    /// Qualified names of the peer's native Requirements that have derived
    /// children inside the peer (`derivedFrom:` resolved in the peer) — `E312`.
    derived_parents: HashSet<String>,
    /// The peer's SysMLv2 / plugin / annotation provenance sets, for `E104`'s
    /// `Resolver::is_verify_target` on a peer target.
    verify_provenance: [HashSet<String>; 3],
}

impl std::fmt::Debug for PeerModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PeerModel").field("elements", &self.elements.len()).finish_non_exhaustive()
    }
}

impl Default for PeerModel {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl PeerModel {
    /// Index a walked peer model.
    pub fn new(elements: Vec<crate::element::RawElement>) -> Self {
        use crate::element::ElementType;
        use crate::resolver::Resolver;
        let resolver = Resolver::new(&elements);
        let mut derived_parents = HashSet::new();
        for e in &elements {
            if matches!(e.frontmatter.element_type, Some(ElementType::Configuration)) || e.frontmatter.id.is_none() {
                continue;
            }
            for df in e.frontmatter.derived_from.iter().flatten() {
                if let Some(t) = resolver.resolve_ref(&elements, df) {
                    if Resolver::is_native_requirement(t) {
                        derived_parents.insert(t.qualified_name.clone());
                    }
                }
            }
        }
        let verify_provenance = [
            crate::sysmlv2::synthesized_qnames(&elements),
            crate::plugins::synthesized_qnames(&elements),
            crate::annotations::synthesized_qnames(&elements),
        ];
        Self { elements, resolver, derived_parents, verify_provenance }
    }

    /// Resolve `r` as written on the peer element `from_qname`, in the peer's
    /// own namespace (enclosing-package scope chain, then id / qname / name).
    pub fn resolve_scoped(&self, from_qname: &str, r: &str) -> Option<&crate::element::RawElement> {
        self.resolver.resolve_scoped_ref(&self.elements, from_qname, r)
    }

    /// The peer element with qualified name `qname`.
    pub fn get(&self, qname: &str) -> Option<&crate::element::RawElement> {
        self.resolver.get(&self.elements, qname)
    }

    /// `E312` across a mount: `elem` (a peer element) is a native Requirement
    /// with derived children inside its own model.
    pub fn has_derived_children(&self, elem: &crate::element::RawElement) -> bool {
        self.derived_parents.contains(&elem.qualified_name)
    }

    /// `E104` on a peer target: [`crate::resolver::Resolver::is_verify_target`]
    /// with the peer's own provenance sets.
    pub fn is_verify_target(&self, elem: &crate::element::RawElement) -> bool {
        let [s, p, a] = &self.verify_provenance;
        crate::resolver::Resolver::is_verify_target(elem, s, p, a)
    }
}

/// ADR-SYS-REPO-001 — a peer element a cross-repo reference resolves to, with
/// the repo it belongs to. Read-only: findings never go on `elem.file_path`.
#[derive(Debug, Clone, Copy)]
pub struct PeerElement<'a> {
    pub repo: &'a LoadedRepo,
    pub elem: &'a crate::element::RawElement,
}

/// A `repoImports:` mount point (§14.3/§14.4, REQ-TRS-TYPE-021): the peer
/// subtree rooted at `peer_qname` in repo `alias` is mounted in the local
/// namespace at `mount` (`<package-qname>::<as>`, or just `<as>` on the model
/// root package), so a reference `<mount>::X` denotes the peer's
/// `<peer_qname>::X`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoMount {
    /// The `[repos]` alias the subtree is imported from.
    pub alias: String,
    /// The local qualified-name prefix the subtree is mounted at.
    pub mount: String,
    /// The peer-native qualified name of the imported element/package.
    pub peer_qname: String,
}

/// Collect the `repoImports:` mount points declared by `elements` (§14.3).
/// `as` defaults to the last `::` segment of `qname`. The imported `qname` is
/// taken as the peer's exact qualified name, or else as the unique trailing
/// `::`-segment match of one (the same tolerance `E514` applies); an entry that
/// names an unknown alias or an unresolved `qname` (`E513`/`E514`) mounts
/// nothing. Sorted longest mount first so the most specific mount wins.
pub fn repo_mounts(elements: &[crate::element::RawElement], repos: &[LoadedRepo]) -> Vec<RepoMount> {
    let mut out: Vec<RepoMount> = Vec::new();
    for elem in elements {
        let Some(imports) = &elem.frontmatter.repo_imports else { continue };
        for imp in imports {
            let get = |k: &str| {
                imp.get(serde_yaml::Value::String(k.to_string()))
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            };
            let (Some(alias), Some(qname)) = (get("repo"), get("qname")) else { continue };
            let Some(repo) = repos.iter().find(|r| r.alias == alias) else { continue };
            let peer_qname = if repo.qnames.contains(&qname) {
                qname.clone()
            } else {
                let suffix = format!("::{qname}");
                let mut hits: Vec<&String> = repo.qnames.iter().filter(|q| q.ends_with(&suffix)).collect();
                hits.sort();
                match hits.first() {
                    Some(q) => (*q).clone(),
                    None => continue,
                }
            };
            let local_as = get("as").unwrap_or_else(|| {
                qname.rsplit("::").next().unwrap_or(&qname).to_string()
            });
            let mount = if elem.qualified_name.is_empty() {
                local_as
            } else {
                format!("{}::{}", elem.qualified_name, local_as)
            };
            out.push(RepoMount { alias, mount, peer_qname });
        }
    }
    out.sort_by(|a, b| b.mount.len().cmp(&a.mount.len()).then_with(|| a.mount.cmp(&b.mount)));
    out.dedup();
    out
}

/// View of `.syscribe.toml` carrying only the `[repos]` table.
#[derive(Debug, Default, Deserialize)]
struct ReposRootToml {
    #[serde(default)]
    repos: std::collections::BTreeMap<String, RepoEntry>,
}

/// REQ-TRS-LINK-001 — resolved `[links]` configuration. Carries the hosted-URL
/// template/base and the `ref` substitution. Constructed only when at least one
/// of `base_url`/`url_template` is set, so its presence means the feature is on.
#[derive(Debug, Clone)]
pub struct LinkConfig {
    /// `base_url` — the 90% case. A file's URL is `base_url`/`<path>`.
    base_url: Option<String>,
    /// `url_template` — escape hatch with `{path}`/`{qname}`/`{id}`/`{ref}`.
    url_template: Option<String>,
    /// `ref` — substituted for `{ref}` in the template (empty when unset).
    git_ref: String,
}

/// The `[links]` table of `.syscribe.toml` (REQ-TRS-LINK-001). Unknown keys are
/// ignored so this parses alongside `[profiles]`/`[matchers]`/`[remote]`.
#[derive(Debug, Default, Deserialize)]
struct LinksToml {
    #[serde(default, alias = "baseUrl")]
    base_url: Option<String>,
    #[serde(default, alias = "urlTemplate")]
    url_template: Option<String>,
    #[serde(default, rename = "ref")]
    git_ref: Option<String>,
}

/// View of `.syscribe.toml` carrying only the `[links]` table.
#[derive(Debug, Default, Deserialize)]
struct LinksRootToml {
    #[serde(default)]
    links: LinksToml,
}

/// Resolved `[baselines]` output-location config (REQ-TRS-BL-010). Absent keys keep
/// the built-in defaults (`Baselines` under the model root, `baselines` under the git
/// root), so models without the table are unaffected.
#[derive(Debug, Clone, Default)]
pub struct BaselineConfig {
    /// Directory for the `Baseline` element (relative to the model root, or absolute).
    pub element_dir: Option<String>,
    /// Directory for the JSON manifest (relative to the git root, or absolute).
    pub manifest_dir: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct BaselinesToml {
    #[serde(default, alias = "elementDir")]
    element_dir: Option<String>,
    #[serde(default, alias = "manifestDir")]
    manifest_dir: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct BaselinesRootToml {
    #[serde(default)]
    baselines: BaselinesToml,
}

/// Load the `[baselines]` table from `<model_root>/.syscribe.toml` (REQ-TRS-BL-010).
/// Returns defaults (both `None`) when the file is absent, unparseable, or has no table.
pub fn load_baseline_config(model_root: &Path) -> BaselineConfig {
    let cfg = std::fs::read_to_string(model_root.join(".syscribe.toml"))
        .ok()
        .and_then(|text| toml::from_str::<BaselinesRootToml>(&text).ok())
        .map(|r| r.baselines)
        .unwrap_or_default();
    BaselineConfig { element_dir: cfg.element_dir, manifest_dir: cfg.manifest_dir }
}

#[derive(Debug, Default, Deserialize)]
struct UnitsRootToml {
    #[serde(default)]
    units: HashMap<String, String>,
}

/// Load the `[units]` table (REQ-TRS-FMT-002); empty when absent or unparseable.
pub fn load_units(model_root: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(model_root.join(".syscribe.toml"))
        .ok()
        .and_then(|text| toml::from_str::<UnitsRootToml>(&text).ok())
        .map(|r| r.units)
        .unwrap_or_default()
}

#[derive(Debug, Default, Deserialize)]
struct UsersRootToml {
    #[serde(default)]
    users: HashMap<String, String>,
}

/// Load the `[users]` table (`<username> = "<display name>"`) from
/// `<model_root>/.syscribe.toml` (REQ-TRS-PLANITEM-008). Returns an empty map
/// when the file is absent, unparseable, or has no `[users]` table — the
/// feature stays dormant. Raw and unfiltered — the validator reports a
/// malformed key as `W309` (mirroring `[ids.prefixes]`/`W046`'s split between
/// "load raw here" and "validate + filter in `validator.rs`").
pub fn load_users(model_root: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(model_root.join(".syscribe.toml"))
        .ok()
        .and_then(|text| toml::from_str::<UsersRootToml>(&text).ok())
        .map(|r| r.users)
        .unwrap_or_default()
}

impl LinkConfig {
    /// Resolve `model_relative_path` (always forward-slashed, relative to the
    /// model root) to a hosted URL, applying the REQ-TRS-LINK-001 rules. `qname`
    /// and `id` feed the `{qname}`/`{id}` template placeholders (`id` may be empty).
    pub fn resolve(&self, model_relative_path: &str, qname: &str, id: &str) -> String {
        let encoded_path = encode_path(model_relative_path);
        if let Some(tpl) = &self.url_template {
            tpl.replace("{path}", &encoded_path)
                .replace("{qname}", qname)
                .replace("{id}", id)
                .replace("{ref}", &self.git_ref)
        } else if let Some(base) = &self.base_url {
            format!("{}/{}", base.trim_end_matches('/'), encoded_path)
        } else {
            // Unreachable: a LinkConfig is only built when one of these is set.
            encoded_path
        }
    }
}

/// Percent-encode each path segment (a space → `%20`) while preserving the `/`
/// separators (REQ-TRS-LINK-001).
fn encode_path(path: &str) -> String {
    path.split('/').map(encode_segment).collect::<Vec<_>>().join("/")
}

/// Percent-encode a single path segment. Keeps the unreserved set
/// (`A–Z a–z 0–9 - _ . ~`) verbatim and `%`-encodes everything else.
fn encode_segment(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    for b in seg.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Default stable-ID suffix digit cap and fixed minimum (REQ-TRS-ID-005).
pub const ID_SUFFIX_DEFAULT_MAX: usize = 8;
pub const ID_SUFFIX_MIN: usize = 3;

/// Minimal view of `.syscribe.toml` for the path settings (matchers are loaded
/// separately by [`MatcherConfig`]). Unknown keys/tables are ignored.
#[derive(Debug, Default, Deserialize)]
struct PathsToml {
    #[serde(default, alias = "repoRoot")]
    repo_root: Option<String>,
    #[serde(default)]
    ids: IdsToml,
    #[serde(default)]
    scripts: ScriptsToml,
    #[serde(default)]
    #[allow(dead_code)]
    plantuml: PlantumlToml,
}

/// The `[ids]` table of `.syscribe.toml`.
#[derive(Debug, Default, Deserialize)]
struct IdsToml {
    #[serde(default, alias = "maxDigits")]
    max_digits: Option<usize>,
    #[serde(default, alias = "checkFileNames")]
    check_file_names: bool,
    /// REQ-TRS-ID-007 — `[ids.prefixes]`: additional stable-ID prefixes per element
    /// type, keyed by type name (`Requirement`, `TestCase`, …).
    #[serde(default)]
    prefixes: HashMap<String, Vec<String>>,
}

/// The `[scripts]` table of `.syscribe.toml` (REQ-TRS-SCRIPT-001). `path` is the
/// extension-scripts directory, resolved relative to the model root; the default
/// when unset is `.syscribe/scripts/`.
#[derive(Debug, Default, Deserialize)]
struct ScriptsToml {
    #[serde(default)]
    path: Option<String>,
}

/// The `[plantuml]` table of `.syscribe.toml` (REQ-TRS-PUML-040).
#[derive(Debug, Default, Deserialize)]
struct PlantumlToml {
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    style_file: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    jar: Option<String>,
}

/// Resolved styling config for PlantUML generation (REQ-TRS-PUML-040).
#[derive(Debug, Default, Clone)]
pub struct PlantumlConfig {
    /// Emit `!theme <name>` (ignored when `style_file` is also set).
    pub theme: Option<String>,
    /// Emit `!include <absolute-path>` (takes precedence over `theme`).
    pub style_file: Option<PathBuf>,
    /// Base URL for clickable element links (REQ-TRS-PUML-043).
    /// `None` means use the default (`http://localhost:3000`).
    /// `Some("")` suppresses links entirely.
    pub base_url: Option<String>,
    /// Path to a PlantUML `.jar` file for `plantuml render` (REQ-TRS-PUML-051).
    pub jar: Option<PathBuf>,
}

/// Load `[plantuml]` config from `<model_root>/.syscribe.toml`.
/// Returns `PlantumlConfig::default()` when the section is absent or the file
/// is missing/unparseable (REQ-TRS-PUML-040).
pub fn load_plantuml_config(model_root: &Path) -> PlantumlConfig {
    #[derive(Debug, Default, Deserialize)]
    struct Root {
        #[serde(default)]
        plantuml: PlantumlToml,
    }
    let Ok(text) = std::fs::read_to_string(model_root.join(".syscribe.toml")) else {
        return PlantumlConfig::default();
    };
    let Ok(root) = toml::from_str::<Root>(&text) else {
        return PlantumlConfig::default();
    };
    let p = root.plantuml;
    // Resolve the model root to an absolute path so that relative style_file /
    // jar references embedded in generated .puml files work regardless of the
    // caller's working directory.
    let abs_root = model_root
        .canonicalize()
        .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default().join(model_root));

    // Resolve + canonicalize a path relative to the model root (collapse `..`).
    // `canonicalize` requires the file to exist; fall back to the unnormalized path.
    let resolve_abs = |s: String| -> PathBuf {
        let p = PathBuf::from(&s);
        let joined = if p.is_absolute() { p } else { abs_root.join(p) };
        joined.canonicalize().unwrap_or(joined)
    };

    PlantumlConfig {
        theme: p.theme,
        style_file: p.style_file.map(resolve_abs),
        base_url: p.base_url,
        jar: p.jar.map(|s| {
            let path = PathBuf::from(&s);
            if path.is_absolute() { path } else { abs_root.join(path) }
        }),
    }
}

/// A named validation severity profile (issue #18 / REQ-TRS-OUT-012).
///
/// Declared as `[profiles.<name>]` in `<model_root>/.syscribe.toml`. The
/// `promote` list names warning codes to treat as gating failures (like
/// `--deny`). The optional `sil`/`status`/`tag` fields scope promotion to
/// findings whose element matches **all** of the provided fields.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Profile {
    /// Warning codes promoted to gating failures.
    #[serde(default)]
    pub promote: Vec<String>,
    /// Scope by integrity level: element's `silLevel` stringifies to this OR
    /// `asilLevel` equals it (same matching as `list --sil`).
    #[serde(default)]
    pub sil: Option<String>,
    /// Scope by exact `status:` match.
    #[serde(default)]
    pub status: Option<String>,
    /// Scope by `tags:` membership (the element's tags contain this value).
    #[serde(default)]
    pub tag: Option<String>,
    /// REQ-TRS-MG-* — when `true`, `validate --profile <name>` runs the gated
    /// MagicGrid validation pass (sets [`ValidateConfig::magicgrid`]).
    #[serde(default)]
    pub magicgrid: bool,
}

impl Profile {
    /// True when this profile declares no scope fields (so every finding of a
    /// promoted code is promoted regardless of the element it concerns).
    pub fn is_unscoped(&self) -> bool {
        self.sil.is_none() && self.status.is_none() && self.tag.is_none()
    }
}

/// View of `.syscribe.toml` carrying only the `[profiles.*]` tables. Unknown
/// keys/tables (`[matchers]`, `[remote]`, `repo_root`) are ignored so this parses
/// alongside the existing config.
#[derive(Debug, Default, Deserialize)]
struct ProfilesToml {
    #[serde(default)]
    profiles: HashMap<String, Profile>,
}

/// Load the named severity profiles declared in `<model_root>/.syscribe.toml`.
///
/// Returns an empty map when the file is absent or cannot be parsed (the caller
/// reports "unknown profile" when a requested name is missing).
pub fn load_profiles(model_root: &Path) -> HashMap<String, Profile> {
    match std::fs::read_to_string(model_root.join(".syscribe.toml")) {
        Ok(text) => toml::from_str::<ProfilesToml>(&text)
            .map(|c| c.profiles)
            .unwrap_or_default(),
        Err(_) => HashMap::new(),
    }
}

impl ValidateConfig {
    /// Construct a config rooted at `model_root`, loading matcher overrides and
    /// the repo root from `<model_root>/.syscribe.toml` (with `.git` auto-detection).
    pub fn with_model_root(model_root: impl Into<PathBuf>) -> Self {
        let root = model_root.into();
        let (matchers, _warn) = MatcherConfig::load_from_model_root(&root);
        let results = ResultsData::load_sidecar(&root);
        let repo_root = resolve_repo_root(&root);
        let id_max_digits = resolve_id_max_digits(&root);
        let id_check_file_names = resolve_id_check_file_names(&root);
        let id_extra_prefixes = resolve_id_prefixes(&root);
        // REQ-TRS-ID-007 — install the well-formed additional prefixes into the
        // resolver so every `is_*_id` / `is_stable_id` check recognises them. An empty
        // map clears any previously installed set, keeping built-in-only behaviour.
        crate::resolver::set_extra_id_prefixes_by_type(&id_extra_prefixes);
        let links = load_links(&root);
        let scripts_dir = Some(resolve_scripts_dir(&root));
        let repos = load_repos(&root);
        let plugins = crate::plugins::config::load_plugins(&root);
        let users = load_users(&root);
        let units = load_units(&root);
        // REQ-TRS-LINKTYPE-001 — load `[linkTypes]` and install it as the active
        // vocabulary (an absent table installs the empty one, clearing any prior).
        let link_types = crate::link_types::LinkTypeRegistry::load(&root);
        crate::link_types::install(&link_types);
        // ADR-SYS-USERTYPE-001 — the declared element types, and their id prefixes for every
        // `is_stable_id` check (an absent table installs the empty set).
        let user_types = crate::user_types::UserTypeRegistry::load(&root);
        crate::user_types::install(&user_types);
        crate::resolver::set_user_id_prefixes(user_types.types().iter().flat_map(|t| t.prefixes()).map(str::to_string).collect());
        // REQ-TRS-BT-002 — likewise the binding-time vocabulary (an absent table
        // installs the built-in one, clearing any prior).
        let binding_times = crate::binding_time::BindingTimeVocab::load(&root);
        crate::binding_time::install(&binding_times);
        let audit = AuditConfig::load(&root);
        let root_for_cyber = root.clone();
        let Traceability { breakdown_adr_optional, require_amendments, require_reviewed_links, uncount_unattributed_links, problems: traceability_problems } = load_traceability(&root);
        let planning = PlanningPolicy::load(&root);
        let variability = VariabilityPolicy::load(&root);
        // GH #616 — the build stage of build variables, for consumers that carry no config (an absent key installs
        // the default, clearing any prior).
        crate::realisation::install_build_stage(variability.build_stage.as_deref());
        let references = crate::req_items::ReferencesConfig::load(&root);
        let req_lint = crate::req_lint::ReqLintConfig::load(&root);
        let transfer = crate::evidence_transfer::TransferSettings::load(&root);
        crate::evidence_transfer::install(&transfer);
        let due = crate::recurrence::DueConfig::load(&root);
        Self {
            transfer,
            as_of: None,
            due,
            machine_config: None,
            projected: false,
            breakdown_adr_optional,
            require_amendments,
            require_reviewed_links,
            uncount_unattributed_links,
            traceability_problems,
            planning,
            variability,
            references,
            req_lint,
            model_root: Some(root),
            repo_root,
            matchers,
            results,
            // Remote fetching is opt-in (CLI `--fetch-remote`); never enabled here.
            remote_hook: None,
            id_max_digits,
            id_check_file_names,
            magicgrid: false,
            hints: false,
            links,
            scripts_dir,
            repos,
            // Filled by the validator from the loaded `repoImports:` (GH #138).
            repo_mounts: Vec::new(),
            plugins,
            id_extra_prefixes,
            users,
            units,
            link_types,
            user_types,
            binding_times,
            audit,
            coverage: CoveragePolicy::load(&root_for_cyber),
            cyber: crate::cyber_config::CyberConfig::load(&root_for_cyber),
            claim_ttl_secs: Some(crate::claim_lease::ttl_config(&root_for_cyber)),
        }
    }

    /// The claim lease in seconds (`[agents] claim_ttl`, default 24h; GH #485).
    pub fn claim_ttl(&self) -> i64 {
        self.claim_ttl_secs.unwrap_or(crate::claim_lease::DEFAULT_CLAIM_TTL_SECS)
    }

    /// Just the two roots path classification needs ([`Self::classify_source`]): the model root and
    /// the repository root (`repo_root` in `.syscribe.toml`, else the enclosing git work tree). Unlike
    /// [`Self::with_model_root`] it installs no process-wide vocabulary, so it is safe for reading a
    /// `[repos]` peer's paths while the composing model's configuration stays active (GH #451).
    pub fn paths_only(model_root: impl Into<PathBuf>) -> Self {
        let root = model_root.into();
        let repo_root = resolve_repo_root(&root);
        Self { model_root: Some(root), repo_root, ..Default::default() }
    }

    /// REQ-TRS-TYPE-021 — true when any peer repo is configured (`[repos]`).
    /// The cross-repo validation block and resolution are inert when this is false.
    pub fn has_repos(&self) -> bool {
        !self.repos.is_empty()
    }

    /// REQ-TRS-TYPE-021 (§14.4) — true when `reference` resolves to an element
    /// exported by any loaded peer repo, by global stable ID or by qualified name
    /// (exact, or as the trailing `::`-segment of a peer qname). Used to recognise
    /// valid cross-repo `verifies:`/`derivedFrom:`/`satisfies:`/`allocatedTo:`
    /// references so they are neither flagged locally nor reported as `E512`.
    pub fn peer_resolves(&self, reference: &str) -> bool {
        let r = reference.trim();
        self.peer_element(r).is_some() || (!r.is_empty() && self.peer_suffix_exists(r))
    }

    /// ADR-SYS-REPO-001 / REQ-TRS-REPO-001 — the peer element `reference`
    /// names, trying in order: a `repoImports:` mount path (most specific
    /// mount first), a global stable id, an exact peer-native qualified name,
    /// and the trailing `::` segments of a peer qualified name (only when exactly
    /// one peer element across all repos ends with them). Accepts exactly what
    /// [`Self::peer_resolves`] has always accepted. The caller tries the local
    /// model first: a reference that resolves locally names the local element.
    pub fn peer_element(&self, reference: &str) -> Option<PeerElement<'_>> {
        let r = reference.trim();
        if r.is_empty() {
            return None;
        }
        if let Some((repo, native)) = self.unmount(r) {
            if let Some(elem) = repo.model.get(&native) {
                return Some(PeerElement { repo, elem });
            }
        }
        for repo in &self.repos {
            if let Some(elem) = repo.model.resolver.get_by_id(&repo.model.elements, r) {
                return Some(PeerElement { repo, elem });
            }
        }
        for repo in &self.repos {
            if let Some(elem) = repo.model.get(r) {
                return Some(PeerElement { repo, elem });
            }
        }
        // Trailing `::` segments name a peer element only when exactly one
        // element across all peers ends with them: checking an ambiguous
        // reference against an arbitrary pick would raise findings about an
        // element the author may not mean (an ambiguous one still counts as
        // resolved — see `peer_resolves`).
        let suffix = format!("::{r}");
        let mut hits = self
            .repos
            .iter()
            .flat_map(|repo| repo.qnames.iter().filter(|q| q.ends_with(&suffix)).map(move |q| (repo, q)));
        let (repo, q) = hits.next()?;
        if hits.next().is_some() {
            return None;
        }
        repo.model.get(q).map(|elem| PeerElement { repo, elem })
    }

    /// GH #541 / REQ-TRS-REPO-006 — the peer elements whose qualified name the
    /// trailing `::` segments `r` end, as `(alias, peer qname)`, sorted. Empty
    /// when `r` is a mount path, a stable id or an exact peer qname (those name
    /// one element and are never ambiguous).
    pub fn peer_suffix_candidates(&self, reference: &str) -> Vec<(String, String)> {
        let r = reference.trim();
        if r.is_empty()
            || self.unmount(r).is_some_and(|(repo, native)| repo.model.get(&native).is_some())
            || self.repos.iter().any(|repo| repo.stable_ids.contains(r) || repo.qnames.contains(r))
        {
            return Vec::new();
        }
        let suffix = format!("::{r}");
        let mut out: Vec<(String, String)> = self
            .repos
            .iter()
            .flat_map(|repo| {
                repo.qnames.iter().filter(|q| q.ends_with(&suffix)).map(move |q| (repo.alias.clone(), q.clone()))
            })
            .collect();
        out.sort();
        out
    }

    /// Whether the trailing `::` segments `r` end the qualified name of any
    /// peer element (unique or not).
    fn peer_suffix_exists(&self, r: &str) -> bool {
        let suffix = format!("::{r}");
        self.repos.iter().any(|repo| repo.qnames.iter().any(|q| q.ends_with(&suffix)))
    }

    /// ADR-SYS-REPO-001 §6 — how a peer element is shown to the composing
    /// model: under its mount path when it lies under a `repoImports:` mount
    /// of its repo, else under its peer-native qualified name.
    pub fn peer_display_name(&self, pe: &PeerElement<'_>) -> String {
        let q = pe.elem.qualified_name.as_str();
        for m in self.repo_mounts.iter().filter(|m| m.alias == pe.repo.alias) {
            if q == m.peer_qname {
                return m.mount.clone();
            }
            if let Some(rest) = q.strip_prefix(m.peer_qname.as_str()).and_then(|t| t.strip_prefix("::")) {
                return format!("{}::{}", m.mount, rest);
            }
        }
        q.to_string()
    }

    /// §14.4 rule 1 — translate a reference written against a `repoImports:`
    /// mount point (`<package>::<as>[::X]`) into the peer repo and its
    /// peer-native qualified name (`<qname>[::X]`). The most specific
    /// (longest) mount wins. `None` when `reference` lies under no mount.
    pub fn unmount(&self, reference: &str) -> Option<(&LoadedRepo, String)> {
        let r = reference.trim();
        for m in &self.repo_mounts {
            let native = if r == m.mount {
                m.peer_qname.clone()
            } else if let Some(rest) = r.strip_prefix(m.mount.as_str()).and_then(|t| t.strip_prefix("::")) {
                format!("{}::{}", m.peer_qname, rest)
            } else {
                continue;
            };
            if let Some(repo) = self.repos.iter().find(|x| x.alias == m.alias) {
                return Some((repo, native));
            }
        }
        None
    }

    /// REQ-TRS-LINK-001 — resolve a file-backed element's hosted source URL.
    ///
    /// `file_path` is the element's on-disk path as recorded on the `RawElement`
    /// (`-m`-relative, e.g. `UAV/Avionics/FlightController.md`). Returns `None`
    /// when `[links]` is not configured, when the path is not under the model
    /// root, or when there is no model root. A package resolves to its
    /// `_index.md` only because that is the file recorded for it; YAML-key
    /// attributes have no file and never reach this method.
    pub fn hosted_url(&self, file_path: &str) -> Option<String> {
        self.hosted_url_for(file_path, "", "")
    }

    /// Like [`Self::hosted_url`] but supplies `{qname}`/`{id}` for the template.
    pub fn hosted_url_for(&self, file_path: &str, qname: &str, id: &str) -> Option<String> {
        let links = self.links.as_ref()?;
        let rel = self.model_relative(file_path)?;
        Some(links.resolve(&rel, qname, id))
    }

    /// Express `file_path` relative to the model root, forward-slashed. The path
    /// may already be relative (the common `RawElement::file_path` form) or
    /// absolute under the model root.
    fn model_relative(&self, file_path: &str) -> Option<String> {
        let p = Path::new(file_path);
        let root = self.model_root.as_ref()?;
        // The recorded `file_path` is `<model_root-as-passed>/<rel>` (walker uses
        // `path.display()`), so the model root is its prefix verbatim. Fall back
        // to stripping just the root's final component for hand-built paths.
        let rel: PathBuf = if let Ok(stripped) = p.strip_prefix(root) {
            stripped.to_path_buf()
        } else if let Some(name) = root.file_name() {
            p.strip_prefix(name).map(|s| s.to_path_buf()).unwrap_or_else(|_| p.to_path_buf())
        } else {
            p.to_path_buf()
        };
        // Forward-slash, dropping any `.` components.
        let parts: Vec<String> = rel
            .components()
            .filter_map(|c| match c {
                std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("/"))
        }
    }

    /// The effective stable-ID suffix digit cap: the configured `[ids] max_digits`
    /// (clamped to the fixed minimum of 3), or the default of 8 when unset
    /// (REQ-TRS-ID-005).
    pub fn id_digit_max(&self) -> usize {
        self.id_max_digits.unwrap_or(ID_SUFFIX_DEFAULT_MAX).max(ID_SUFFIX_MIN)
    }

    /// Resolve a `sourceFile:` value to a local path for checking/reading.
    ///
    /// Local forms return their path. A remote URI returns a downloaded cache
    /// path **only** when a [`RemoteHook`] is enabled and the fetch succeeds;
    /// otherwise `None` (the file is treated as unverifiable external).
    pub fn resolve_source_local(&self, value: &str) -> Option<PathBuf> {
        match self.classify_source(value) {
            SourceLocation::Local(p) => Some(p),
            SourceLocation::Remote(uri) => self.remote_hook.as_ref().and_then(|h| h.fetch(&uri)),
        }
    }

    /// Classify a `sourceFile:` value into a [`SourceLocation`], applying these
    /// semantics (so a model can choose how each path is interpreted):
    ///
    /// | Form | Meaning |
    /// |---|---|
    /// | `scheme://…` (not `file`) | remote URI — not resolved locally |
    /// | `<registry>:<pkg>@<ver>` | package-registry reference ([`PACKAGE_REGISTRIES`]) — remote |
    /// | `file://…` | local path from the file URI |
    /// | `repo:<path>` | relative to the repository root |
    /// | `model:<path>` | relative to the model root |
    /// | `/abs/path` | absolute path |
    /// | `path` (bare) | relative to the model root (default) |
    pub fn classify_source(&self, value: &str) -> SourceLocation {
        let v = value.trim();

        // URI with a scheme.
        if let Some(scheme_end) = v.find("://") {
            if is_remote_uri_scheme(&v[..scheme_end]) {
                if v[..scheme_end].eq_ignore_ascii_case("file") {
                    return SourceLocation::Local(file_uri_to_path(&v[scheme_end + 3..]));
                }
                return SourceLocation::Remote(v.to_string());
            }
        }

        // Package-registry reference (`crates.io:tokio@1.38.0`, `npm:lodash@4.17.21`,
        // `github:org/repo@v1`, …) — external, exactly as `sbom` recognises it (GH #134).
        if parse_package_ref(v).is_some() {
            return SourceLocation::Remote(v.to_string());
        }

        // Explicit `repo:` / `model:` prefixes.
        if let Some(rest) = v.strip_prefix("repo:") {
            let base = self
                .repo_root
                .clone()
                .or_else(|| self.model_root.clone())
                .unwrap_or_default();
            return SourceLocation::Local(base.join(rest));
        }
        if let Some(rest) = v.strip_prefix("model:") {
            let base = self.model_root.clone().unwrap_or_default();
            return SourceLocation::Local(base.join(rest));
        }

        // Absolute path.
        let p = PathBuf::from(v);
        if p.is_absolute() {
            return SourceLocation::Local(p);
        }

        // Bare relative → model root (default), or CWD when no root is set.
        match &self.model_root {
            Some(root) => SourceLocation::Local(root.join(p)),
            None => SourceLocation::Local(p),
        }
    }
}

/// Package-registry prefixes recognised in `implementedBy:`/`sourceFile:`
/// values, with the Package URL (purl) ecosystem each maps to. The single
/// source of truth shared by [`ValidateConfig::classify_source`] (these are
/// external, never local paths — GH #134) and the `sbom` command (§18).
pub const PACKAGE_REGISTRIES: &[(&str, &str)] = &[
    ("crates.io", "cargo"),
    ("npm", "npm"),
    ("pypi", "pypi"),
    ("maven", "maven"),
    ("nuget", "nuget"),
    ("github", "github"),
];

/// A parsed `<registry>:<package>@<version>[#<path>]` package reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRef<'a> {
    /// The registry prefix as written (`crates.io`, `npm`, …).
    pub registry: &'a str,
    /// The purl ecosystem the registry maps to (`cargo`, `npm`, …).
    pub ecosystem: &'static str,
    /// Package name (may itself contain `/`, e.g. `org/repo` or `@scope/pkg`).
    pub package: &'a str,
    /// Version (non-empty).
    pub version: &'a str,
}

impl PackageRef<'_> {
    /// The Package URL for this reference, e.g. `pkg:cargo/tokio@1.38.0`.
    pub fn purl(&self) -> String {
        format!("pkg:{}/{}@{}", self.ecosystem, self.package, self.version)
    }
}

/// Whether `scheme` (the text before `://`) is a syntactically valid URI scheme.
fn is_remote_uri_scheme(scheme: &str) -> bool {
    !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// Whether an `implementedBy`-style value names something outside the repository: a
/// non-`file` URI or a package-registry reference. The same test `classify_source`
/// applies (see `ValidateConfig::classify_source`), exposed so reports can say `external` rather than `(unresolved)` (GH #231).
pub fn is_external_source_ref(value: &str) -> bool {
    let v = value.trim();
    if let Some(i) = v.find("://") {
        if is_remote_uri_scheme(&v[..i]) {
            return !v[..i].eq_ignore_ascii_case("file");
        }
    }
    parse_package_ref(v).is_some()
}

/// Parse a package-registry reference `<registry>:<package>@<version>[#<path>]`
/// whose registry is one of [`PACKAGE_REGISTRIES`] and whose package and
/// version are both non-empty. Anything else — a local path, `repo:`/`model:`
/// prefixes, a Windows drive (`C:\…`), an unknown prefix, a missing version —
/// is `None`.
pub fn parse_package_ref(value: &str) -> Option<PackageRef<'_>> {
    let (registry, rest) = value.trim().split_once(':')?;
    let ecosystem = PACKAGE_REGISTRIES
        .iter()
        .find(|(r, _)| *r == registry)
        .map(|(_, eco)| *eco)?;
    let rest = rest.split('#').next().unwrap_or(rest);
    let (package, version) = rest.rsplit_once('@')?;
    if package.is_empty() || version.is_empty() {
        return None;
    }
    Some(PackageRef { registry, ecosystem, package, version })
}

/// Convert the part of a `file://` URI after the scheme into a local path.
/// Handles `file:///abs` (empty host) and `file://host/abs`.
fn file_uri_to_path(after_scheme: &str) -> PathBuf {
    if after_scheme.starts_with('/') {
        PathBuf::from(after_scheme)
    } else {
        // Strip an authority component up to the next '/'.
        match after_scheme.find('/') {
            Some(i) => PathBuf::from(&after_scheme[i..]),
            None => PathBuf::from(after_scheme),
        }
    }
}

/// Determine the repo root: `repo_root` in `.syscribe.toml` (resolved against the
/// model root if relative), else the nearest ancestor containing `.git`.
fn resolve_repo_root(model_root: &Path) -> Option<PathBuf> {
    if let Ok(text) = std::fs::read_to_string(model_root.join(".syscribe.toml")) {
        if let Ok(cfg) = toml::from_str::<PathsToml>(&text) {
            if let Some(rr) = cfg.repo_root {
                let p = PathBuf::from(&rr);
                return Some(if p.is_absolute() { p } else { model_root.join(p) });
            }
        }
    }
    detect_git_root(model_root)
}

/// Resolve the Rhai extension-scripts directory (REQ-TRS-SCRIPT-001). Reads
/// `[scripts] path` from `<model_root>/.syscribe.toml`; the default when unset
/// (or the file is absent/unparseable) is `.syscribe/scripts/`. A relative path
/// is resolved against the model root; an absolute path is used verbatim.
fn resolve_scripts_dir(model_root: &Path) -> PathBuf {
    let configured = std::fs::read_to_string(model_root.join(".syscribe.toml"))
        .ok()
        .and_then(|text| toml::from_str::<PathsToml>(&text).ok())
        .and_then(|cfg| cfg.scripts.path);
    let rel = configured.unwrap_or_else(|| ".syscribe/scripts".to_string());
    let p = PathBuf::from(rel);
    if p.is_absolute() {
        p
    } else {
        model_root.join(p)
    }
}

/// Read `[ids] max_digits` from `<model_root>/.syscribe.toml` (REQ-TRS-ID-005).
/// `None` when unset; the caller applies the default of 8 and the minimum of 3.
fn resolve_id_max_digits(model_root: &Path) -> Option<usize> {
    let text = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok()?;
    toml::from_str::<PathsToml>(&text).ok()?.ids.max_digits
}

/// Whether `[traceability] require_amendments = true` is set (GH #454) — `W324` is on.
pub fn require_amendments(model_root: &Path) -> bool {
    load_traceability(model_root).require_amendments
}

/// `[traceability] require_reviewed_links` and whether unattributed links are uncounted too.
pub fn reviewed_links(model_root: &Path) -> (bool, bool) {
    let t = load_traceability(model_root);
    (t.require_reviewed_links, t.uncount_unattributed_links)
}

/// The `[traceability]` table.
#[derive(Debug, Default)]
struct Traceability {
    breakdown_adr_optional: bool,
    require_amendments: bool,
    require_reviewed_links: bool,
    uncount_unattributed_links: bool,
    problems: Vec<String>,
}

/// Read `[traceability]` (REQ-TRS-BADR-001, GH #454, REQ-TRS-EVCODE-003).
fn load_traceability(model_root: &Path) -> Traceability {
    let mut t = Traceability::default();
    let Some(root) = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok()) else {
        return t;
    };
    let Some(tbl) = root.get("traceability") else { return t };
    let Some(tbl) = tbl.as_table() else {
        t.problems.push("[traceability] must be a table".into());
        return t;
    };
    for (k, v) in tbl {
        let flag = |problems: &mut Vec<String>| {
            let b = v.as_bool();
            if b.is_none() {
                problems.push(format!("[traceability] {k} must be true or false, got {v}"));
            }
            b
        };
        match k.as_str() {
            "require_breakdown_adr" | "requireBreakdownAdr" => {
                if let Some(b) = flag(&mut t.problems) {
                    t.breakdown_adr_optional = !b;
                }
            }
            "require_amendments" | "requireAmendments" => {
                if let Some(b) = flag(&mut t.problems) {
                    t.require_amendments = b;
                }
            }
            "require_reviewed_links" | "requireReviewedLinks" => {
                if let Some(b) = flag(&mut t.problems) {
                    t.require_reviewed_links = b;
                }
            }
            "unattributed_links" | "unattributedLinks" => match v.as_str() {
                Some("counted") => t.uncount_unattributed_links = false,
                Some("uncounted") => t.uncount_unattributed_links = true,
                _ => t.problems.push(format!("[traceability] {k} must be \"counted\" or \"uncounted\", got {v}")),
            },
            other => t.problems.push(format!(
                "[traceability] unknown key '{other}' (known: require_breakdown_adr, require_amendments, require_reviewed_links, unattributed_links)"
            )),
        }
    }
    if t.uncount_unattributed_links && !t.require_reviewed_links {
        t.problems.push("[traceability] unattributed_links = \"uncounted\" has no effect without require_reviewed_links = true".into());
    }
    t
}

/// `[variability]` (GH #632, `REQ-TRS-BT-041`): opt-in variability gates. `residual_constraints = true`
/// makes `validate` raise `W756` for a staged, non-draft `Configuration` whose open choices can break a
/// feature rule or a `parameterConstraints:` entry (what `residual` lists under "constraints the open
/// choices can break"). Keys are accepted in snake_case or camelCase. A malformed value or unknown key
/// is ignored and reported as `W757`.
///
/// `build_stage` (GH #616, `ADR-SYS-BT-003` decision 4, `REQ-TRS-BT-046 #build`) names the stage at which the build
/// consumes `buildExports:`/`buildVar:` — the derived mechanism stage of a build variable. A name the binding-time
/// vocabulary lacks, or a value that is not a string, is `W757` and the default (`compile`) applies.
///
/// `interaction_coverage = <t>` (GH #620, `ADR-SYS-SAMPLE-001` question 7, `REQ-TRS-SAMPLE-007`), `t` from 1 to 3,
/// makes `validate` warn `W255` once when the non-draft complete Configurations leave valid t-tuples of feature
/// decisions uncovered. Another value is `W757` and the gate stays off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariabilityPolicy {
    pub residual_constraints: bool,
    /// The declared `build_stage`, when it names a stage of the vocabulary; `None` means `compile`.
    pub build_stage: Option<String>,
    /// The interaction strength `t` of the opt-in coverage gate (`W255`); `None` when off.
    pub interaction_coverage: Option<usize>,
    pub problems: Vec<String>,
}

impl VariabilityPolicy {
    /// Read `[variability]` from `<model_root>/.syscribe.toml`; the default (off) when absent.
    pub fn load(model_root: &Path) -> Self {
        let mut p = Self::default();
        let Some(root) = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok()) else {
            return p;
        };
        let Some(tbl) = root.get("variability") else { return p };
        let Some(tbl) = tbl.as_table() else {
            p.problems.push("[variability] must be a table".into());
            return p;
        };
        for (k, v) in tbl {
            match k.as_str() {
                "residual_constraints" | "residualConstraints" => match v.as_bool() {
                    Some(b) => p.residual_constraints = b,
                    None => p.problems.push(format!("[variability] {k} must be true or false, got {v}")),
                },
                "build_stage" | "buildStage" => {
                    let vocab = crate::binding_time::BindingTimeVocab::load(model_root);
                    match v.as_str() {
                        Some(name) if vocab.rank_of(name).is_some() => p.build_stage = Some(name.to_string()),
                        Some(name) => p.problems.push(format!(
                            "[variability] {k} '{name}' is not a stage of the binding-time vocabulary ({}) — the build stage stays compile",
                            vocab.names_hint()
                        )),
                        None => p.problems.push(format!("[variability] {k} must be a string naming a stage, got {v} — the build stage stays compile")),
                    }
                }
                "interaction_coverage" | "interactionCoverage" => match v.as_integer() {
                    Some(t @ 1..=3) => p.interaction_coverage = Some(t as usize),
                    _ => p.problems.push(format!("[variability] {k} must be 1, 2 or 3 (the interaction strength t), got {v} — the gate stays off")),
                },
                other => p.problems.push(format!("[variability] unknown key '{other}' (known: residual_constraints, build_stage, interaction_coverage)")),
            }
        }
        p
    }
}

/// `[planning]` (GH #455/#456, `REQ-TRS-PIEV-001`, `REQ-TRS-PICOMMIT-001`): opt-in PlanningItem
/// evidence gates. Every key defaults to `false`, so a model without the table behaves as before.
///
/// ```toml
/// [planning]
/// require_testcase_evidence = true   # W319: an active TestCase no PlanningItem's evidence names
/// check_commit_paths = true          # W320: commit evidence touches none of the item's paths
/// require_commit_evidence = true     # W321: a done leaf item without commit evidence
/// ```
///
/// Keys are accepted in snake_case or camelCase. A malformed value or unknown key is ignored and
/// reported as `W322`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanningPolicy {
    pub require_testcase_evidence: bool,
    pub check_commit_paths: bool,
    pub require_commit_evidence: bool,
    /// Human-readable defects found while loading (`W322`).
    pub problems: Vec<String>,
}

impl PlanningPolicy {
    /// Read `[planning]` from `<model_root>/.syscribe.toml`; the default when absent or unparseable.
    pub fn load(model_root: &Path) -> Self {
        let mut p = PlanningPolicy::default();
        let Some(root) = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok()) else {
            return p;
        };
        let Some(tbl) = root.get("planning") else { return p };
        let Some(tbl) = tbl.as_table() else {
            p.problems.push("[planning] must be a table".into());
            return p;
        };
        for (k, v) in tbl {
            let slot = match k.as_str() {
                "require_testcase_evidence" | "requireTestcaseEvidence" | "requireTestCaseEvidence" => &mut p.require_testcase_evidence,
                "check_commit_paths" | "checkCommitPaths" => &mut p.check_commit_paths,
                "require_commit_evidence" | "requireCommitEvidence" => &mut p.require_commit_evidence,
                other => {
                    p.problems.push(format!("[planning] unknown key '{other}' (expected require_testcase_evidence, check_commit_paths or require_commit_evidence)"));
                    continue;
                }
            };
            match v.as_bool() {
                Some(b) => *slot = b,
                None => p.problems.push(format!("[planning] {k} must be true or false, got {v}")),
            }
        }
        p
    }
}

/// Read `[ids] check_file_names` (GH #185); `false` when unset.
fn resolve_id_check_file_names(model_root: &Path) -> bool {
    std::fs::read_to_string(model_root.join(".syscribe.toml")).ok()
        .and_then(|t| toml::from_str::<PathsToml>(&t).ok())
        .is_some_and(|c| c.ids.check_file_names)
}

/// Read `[ids.prefixes]` from `<model_root>/.syscribe.toml` (REQ-TRS-ID-007). Returns
/// the raw type-name → extra-prefix map (empty when unset or unparseable); the
/// validator reports malformed entries as `W046` and the resolver compiles the
/// well-formed ones.
fn resolve_id_prefixes(model_root: &Path) -> HashMap<String, Vec<String>> {
    std::fs::read_to_string(model_root.join(".syscribe.toml"))
        .ok()
        .and_then(|text| toml::from_str::<PathsToml>(&text).ok())
        .map(|cfg| cfg.ids.prefixes)
        .unwrap_or_default()
}

/// The `[ids.prefixes]` table of `<model_root>/.syscribe.toml`, keyed by element-type
/// name (REQ-TRS-ID-007). Empty when the file or table is absent.
pub fn load_id_prefixes(model_root: &Path) -> HashMap<String, Vec<String>> {
    resolve_id_prefixes(model_root)
}

/// Load the `[links]` table from `<model_root>/.syscribe.toml` (REQ-TRS-LINK-001).
/// Returns `Some` only when at least one of `base_url`/`url_template` is set;
/// `None` (the feature inert) otherwise, including when the file is absent.
fn load_links(model_root: &Path) -> Option<LinkConfig> {
    let text = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok()?;
    let links = toml::from_str::<LinksRootToml>(&text).ok()?.links;
    if links.base_url.is_none() && links.url_template.is_none() {
        return None;
    }
    Some(LinkConfig {
        base_url: links.base_url,
        url_template: links.url_template,
        git_ref: links.git_ref.unwrap_or_default(),
    })
}

/// Load the `[repos]` table from `<model_root>/.syscribe.toml` (§14, REQ-TRS-TYPE-021).
///
/// For each declared repo, resolve `<model_root>/<path>/<root>` to the peer model
/// root, record whether it exists, walk it to index the peer's element qnames and
/// exported stable IDs (so cross-repo references and `E514`/`E515` can be checked),
/// and detect whether following its import chain leads back to this model (`E510`).
/// Returns an empty vector when the file is absent, unparseable, or has no `[repos]`.
pub fn load_repos(model_root: &Path) -> Vec<LoadedRepo> {
    let text = match std::fs::read_to_string(model_root.join(".syscribe.toml")) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let cfg = match toml::from_str::<ReposRootToml>(&text) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let start = canon(model_root);
    cfg.repos
        .into_iter()
        .map(|(alias, entry)| {
            let peer_base = resolve_repo_base(model_root, &entry);
            // Lexically normalised (GH #547): the peer file paths a user sees read
            // `<…>/sensing/model/X.md`, not `<model>/../../sensing/model/X.md`.
            let peer_root = crate::run_history::normalize(&join_repo_root(&peer_base, &entry));
            let exists = peer_root.exists();
            let (qnames, stable_ids, model) = if exists {
                index_repo(&peer_root)
            } else {
                (HashSet::new(), HashSet::new(), PeerModel::default())
            };
            // E510: does this peer's import chain reach back to the local model?
            let mut seen = HashSet::new();
            let circular = exists && chain_reaches(&peer_root, &start, &mut seen);
            // W511: is the peer work tree at its configured ref?
            let (ref_state, head_sha, ref_commit) = compute_ref_state(&peer_root, &entry, exists);
            // W512: does the parent's submodule gitlink for `path` match the ref?
            let gitlink_sha = compute_gitlink(model_root, &peer_base);
            LoadedRepo {
                alias,
                config: entry,
                model_root: peer_root,
                exists,
                circular,
                ref_state,
                head_sha,
                ref_commit,
                gitlink_sha,
                qnames,
                stable_ids,
                model: std::sync::Arc::new(model),
            }
        })
        .collect()
}

/// Resolve a repo entry's peer model root: `<model_root>/<path>/<root>`, with an
/// absolute `path` used verbatim. `root` defaults to `model/`.
fn resolve_repo_model_root(model_root: &Path, entry: &RepoEntry) -> PathBuf {
    crate::run_history::normalize(&join_repo_root(&resolve_repo_base(model_root, entry), entry))
}

/// The peer **repo root** (`path`) — `<model_root>/<path>`, absolute used verbatim.
/// This is the git work-tree root (the submodule directory), not the model subdir.
fn resolve_repo_base(model_root: &Path, entry: &RepoEntry) -> PathBuf {
    let base = PathBuf::from(&entry.path);
    if base.is_absolute() {
        base
    } else {
        model_root.join(base)
    }
}

/// Join the model `root` subdir onto a peer repo base (default `model/`).
fn join_repo_root(base: &Path, entry: &RepoEntry) -> PathBuf {
    let root = entry.root.trim_start_matches("./");
    if root.is_empty() {
        base.to_path_buf()
    } else {
        base.join(root)
    }
}

/// Walk a peer model root, returning its element qnames, exported stable IDs
/// and the kept peer model (ADR-SYS-REPO-001: walked once, never dropped).
fn index_repo(peer_root: &Path) -> (HashSet<String>, HashSet<String>, PeerModel) {
    let mut qnames = HashSet::new();
    let mut stable_ids = HashSet::new();
    let elems = crate::walker::walk_model(peer_root).unwrap_or_default();
    for e in &elems {
        qnames.insert(e.qualified_name.clone());
        if let Some(id) = e.frontmatter.id.as_deref() {
            if crate::resolver::is_stable_id(id) {
                stable_ids.insert(id.to_string());
            }
        }
    }
    (qnames, stable_ids, PeerModel::new(elems))
}

/// Detect whether the `[repos]` import chain rooted at peer model `dir` reaches
/// `target` (the local model root) — the `E510` circular-import condition.
/// Follows each repo's own `[repos]` transitively over canonicalised model roots.
fn chain_reaches(dir: &Path, target: &Path, seen: &mut HashSet<PathBuf>) -> bool {
    let text = match std::fs::read_to_string(dir.join(".syscribe.toml")) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let cfg = match toml::from_str::<ReposRootToml>(&text) {
        Ok(c) => c,
        Err(_) => return false,
    };
    for entry in cfg.repos.values() {
        let child = canon(&resolve_repo_model_root(dir, entry));
        if child == *target {
            return true;
        }
        if seen.insert(child.clone()) && chain_reaches(&child, target, seen) {
            return true;
        }
    }
    false
}

/// Canonicalise a path, falling back to the path itself when it does not exist.
fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// REQ-TRS-TYPE-022 — determine a peer repo's state vs its configured `ref:` by
/// comparing the work tree's `HEAD` commit with the commit the `ref:` resolves to.
/// Returns `(state, head_sha, ref_commit)` — the latter feeds the `W512` gitlink
/// check. Any uncertainty (no git, not a work tree, ref not found) yields
/// [`RefState::Unknown`] so drift is never falsely reported.
fn compute_ref_state(
    model_root: &Path,
    entry: &RepoEntry,
    exists: bool,
) -> (RefState, Option<String>, Option<String>) {
    let Some(want) = entry.git_ref.as_deref() else {
        return (RefState::NoRef, None, None);
    };
    if !exists {
        return (RefState::Missing, None, None);
    }
    let head = git_rev_parse(model_root, "HEAD");
    let want_commit = git_rev_parse(model_root, &format!("{want}^{{commit}}"));
    let state = match (&head, &want_commit) {
        (Some(h), Some(w)) if h == w => RefState::InSync,
        (Some(_), Some(_)) => RefState::Drift,
        _ => RefState::Unknown,
    };
    let head_sha = if matches!(state, RefState::InSync | RefState::Drift) {
        head
    } else {
        None
    };
    (state, head_sha, want_commit)
}

/// REQ-TRS-TYPE-023 — the git submodule gitlink commit the **parent** repository
/// (the one containing the composing model) records for `peer_base`, or `None`
/// when `peer_base` is not a submodule of that repo / cannot be determined.
fn compute_gitlink(model_root: &Path, peer_base: &Path) -> Option<String> {
    // The parent repo work tree containing the composing model.
    let toplevel = git_output(model_root, &["rev-parse", "--show-toplevel"])?;
    let top_canon = std::fs::canonicalize(toplevel.trim()).ok()?;
    let peer_canon = std::fs::canonicalize(peer_base).ok()?;
    // The submodule path is `peer_base` relative to the parent work tree.
    let sub = peer_canon.strip_prefix(&top_canon).ok()?;
    let sub = sub.to_string_lossy().replace('\\', "/");
    if sub.is_empty() {
        return None;
    }
    // `git ls-tree HEAD <sub>` ⇒ "160000 commit <sha>\t<path>" for a submodule.
    let line = git_output(&top_canon, &["ls-tree", "HEAD", &sub])?;
    let mut parts = line.split_whitespace();
    let mode = parts.next()?;
    let _ty = parts.next()?;
    let sha = parts.next()?;
    (mode == "160000").then(|| sha.to_string())
}

/// Resolve a git revision to its object id in `dir`, or `None` when git is
/// unavailable, `dir` is not a work tree, or the revision does not resolve.
fn git_rev_parse(dir: &Path, rev: &str) -> Option<String> {
    git_output(dir, &["rev-parse", "--verify", "--quiet", rev])
}

/// Run `git -C <dir> <args>` and return trimmed stdout on success, else `None`.
pub fn git_output(dir: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// `p` made absolute (against the working directory) with `.`/`..` removed, and the longest existing
/// prefix canonicalised, so a path that no longer exists (a deleted file) still compares equal to the
/// canonical form of a path under the same directory. Shared by `impact --files` and `trace-code`.
pub fn lenient_canonical(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) };
    let mut clean = PathBuf::new();
    for c in abs.components() {
        match c {
            std::path::Component::ParentDir => {
                clean.pop();
            }
            std::path::Component::CurDir => {}
            other => clean.push(other.as_os_str()),
        }
    }
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut base = clean.clone();
    while !base.exists() {
        match (base.file_name().map(|n| n.to_os_string()), base.parent().map(Path::to_path_buf)) {
            (Some(n), Some(parent)) => {
                rest.push(n);
                base = parent;
            }
            _ => break,
        }
    }
    let mut out = std::fs::canonicalize(&base).unwrap_or(base);
    for n in rest.into_iter().rev() {
        out.push(n);
    }
    out
}

/// Walk up from `start` looking for a `.git` entry; return the directory holding it.
pub fn detect_git_root(start: &Path) -> Option<PathBuf> {
    let mut dir = std::fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
    loop {
        if dir.join(".git").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> ValidateConfig {
        ValidateConfig {
            model_root: Some(PathBuf::from("/models/uav")),
            repo_root: Some(PathBuf::from("/work/repo")),
            ..ValidateConfig::default()
        }
    }

    #[test]
    fn bare_relative_uses_model_root() {
        assert_eq!(
            cfg().classify_source("tests/foo.rs"),
            SourceLocation::Local(PathBuf::from("/models/uav/tests/foo.rs"))
        );
    }

    #[test]
    fn model_prefix() {
        assert_eq!(
            cfg().classify_source("model:tests/foo.rs"),
            SourceLocation::Local(PathBuf::from("/models/uav/tests/foo.rs"))
        );
    }

    #[test]
    fn repo_prefix_uses_repo_root() {
        assert_eq!(
            cfg().classify_source("repo:crates/foo/src/lib.rs"),
            SourceLocation::Local(PathBuf::from("/work/repo/crates/foo/src/lib.rs"))
        );
    }

    #[test]
    fn absolute_path() {
        assert_eq!(
            cfg().classify_source("/opt/src/lib.rs"),
            SourceLocation::Local(PathBuf::from("/opt/src/lib.rs"))
        );
    }

    #[test]
    fn package_registry_refs_are_remote() {
        for v in [
            "crates.io:tokio@1.38.0",
            "npm:lodash@4.17.21",
            "github:org/repo@v1",
            "pypi:requests@2.32.0",
            "maven:org.slf4j/slf4j-api@2.0.13",
            "nuget:Newtonsoft.Json@13.0.3",
            "crates.io:serde@1.0.200#src/lib.rs",
        ] {
            assert_eq!(cfg().classify_source(v), SourceLocation::Remote(v.to_string()), "{v}");
        }
    }

    #[test]
    fn non_registry_prefixes_stay_local() {
        for v in [
            "C:\\src\\lib.rs",
            "C:/src/lib.rs",
            "crates.io:tokio",   // no version
            "npm:@1.0",          // empty package
            "npm:lodash@",       // empty version
            "foo:bar@1",         // unknown registry
            "src/crates.io:x@1", // prefix not at the start
        ] {
            assert!(matches!(cfg().classify_source(v), SourceLocation::Local(_)), "{v} must stay local");
        }
        // repo:/model: are unaffected.
        assert_eq!(
            cfg().classify_source("repo:npm@1/lib.rs"),
            SourceLocation::Local(PathBuf::from("/work/repo/npm@1/lib.rs"))
        );
        assert_eq!(
            cfg().classify_source("model:npm:x@1"),
            SourceLocation::Local(PathBuf::from("/models/uav/npm:x@1"))
        );
    }

    #[test]
    fn parse_package_ref_builds_purls() {
        let r = parse_package_ref("github:org/repo@v1").expect("parses");
        assert_eq!((r.registry, r.package, r.version), ("github", "org/repo", "v1"));
        assert_eq!(r.purl(), "pkg:github/org/repo@v1");
        assert_eq!(parse_package_ref("crates.io:tokio@1.38.0").map(|r| r.purl()).as_deref(), Some("pkg:cargo/tokio@1.38.0"));
        assert!(parse_package_ref("C:\\x").is_none());
    }

    #[test]
    fn remote_uris() {
        assert_eq!(
            cfg().classify_source("https://example.com/a/lib.rs"),
            SourceLocation::Remote("https://example.com/a/lib.rs".to_string())
        );
        assert_eq!(
            cfg().classify_source("git+ssh://git@host/repo.git#lib.rs"),
            SourceLocation::Remote("git+ssh://git@host/repo.git#lib.rs".to_string())
        );
    }

    fn links_cfg(base: Option<&str>, tpl: Option<&str>, git_ref: &str) -> ValidateConfig {
        ValidateConfig {
            model_root: Some(PathBuf::from("model")),
            links: Some(LinkConfig {
                base_url: base.map(|s| s.to_string()),
                url_template: tpl.map(|s| s.to_string()),
                git_ref: git_ref.to_string(),
            }),
            ..ValidateConfig::default()
        }
    }

    #[test]
    fn base_url_appends_relative_path() {
        let c = links_cfg(Some("https://h/x/blob/main/model"), None, "");
        assert_eq!(
            c.hosted_url("model/UAV/Avionics/FlightController.md").as_deref(),
            Some("https://h/x/blob/main/model/UAV/Avionics/FlightController.md")
        );
    }

    #[test]
    fn base_url_trims_one_trailing_slash() {
        let c = links_cfg(Some("https://h/x/blob/main/model/"), None, "");
        assert_eq!(
            c.hosted_url("model/A.md").as_deref(),
            Some("https://h/x/blob/main/model/A.md")
        );
    }

    #[test]
    fn template_substitutes_placeholders_and_encodes_path() {
        let c = links_cfg(
            None,
            Some("https://h/x/blob/{ref}/model/{path}?q={qname}&i={id}"),
            "main",
        );
        let url = c
            .hosted_url_for("model/UAV/Flight Controller.md", "UAV::FC", "REQ-1")
            .unwrap();
        assert_eq!(
            url,
            "https://h/x/blob/main/model/UAV/Flight%20Controller.md?q=UAV::FC&i=REQ-1"
        );
    }

    #[test]
    fn no_links_config_yields_no_url() {
        let c = ValidateConfig {
            model_root: Some(PathBuf::from("model")),
            ..ValidateConfig::default()
        };
        assert_eq!(c.hosted_url("model/A.md"), None);
    }

    #[test]
    fn slash_separators_preserved_segments_encoded() {
        let c = links_cfg(Some("https://h"), None, "");
        assert_eq!(
            c.hosted_url("model/Sub Dir/My File.md").as_deref(),
            Some("https://h/Sub%20Dir/My%20File.md")
        );
    }

    #[test]
    fn file_uri_is_local() {
        assert_eq!(
            cfg().classify_source("file:///abs/src/lib.rs"),
            SourceLocation::Local(PathBuf::from("/abs/src/lib.rs"))
        );
        assert_eq!(
            cfg().classify_source("file://localhost/abs/src/lib.rs"),
            SourceLocation::Local(PathBuf::from("/abs/src/lib.rs"))
        );
    }

    // REQ-TRS-SCRIPT-001 — `[scripts] path` resolution against the model root.
    #[test]
    fn scripts_dir_default_when_unset() {
        let dir = tempdir();
        std::fs::write(dir.join(".syscribe.toml"), "").unwrap();
        assert_eq!(resolve_scripts_dir(&dir), dir.join(".syscribe/scripts"));
        // Absent file behaves the same.
        let empty = tempdir();
        assert_eq!(resolve_scripts_dir(&empty), empty.join(".syscribe/scripts"));
    }

    #[test]
    fn scripts_dir_relative_configured() {
        let dir = tempdir();
        std::fs::write(dir.join(".syscribe.toml"), "[scripts]\npath = \"ext/rhai\"\n").unwrap();
        assert_eq!(resolve_scripts_dir(&dir), dir.join("ext/rhai"));
    }

    #[test]
    fn scripts_dir_absolute_configured() {
        let dir = tempdir();
        std::fs::write(
            dir.join(".syscribe.toml"),
            "[scripts]\npath = \"/opt/syscribe/scripts\"\n",
        )
        .unwrap();
        assert_eq!(resolve_scripts_dir(&dir), PathBuf::from("/opt/syscribe/scripts"));
    }

    /// A unique throwaway directory under the OS temp dir.
    fn tempdir() -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "syscribe-cfg-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}

/// How a parent requirement is judged complete by `coverage tree` (GH #253).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentRule {
    /// A direct active test.
    Direct,
    /// Every leaf below verified.
    Rollup,
    /// Both (the strict default).
    Both,
}

impl ParentRule {
    pub fn as_str(self) -> &'static str {
        match self {
            ParentRule::Direct => "direct",
            ParentRule::Rollup => "rollup",
            ParentRule::Both => "both",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "direct" => Some(ParentRule::Direct),
            "rollup" => Some(ParentRule::Rollup),
            "both" => Some(ParentRule::Both),
            _ => None,
        }
    }
}

/// The `requirementKind` vocabulary (E022) and the Requirement lifecycle, as accepted by rule selectors.
const COVERAGE_REQUIREMENT_KINDS: &[&str] = &["stakeholder", "system", "software", "hardware", "process", "regulatory", "deliverable"];
const COVERAGE_REQUIREMENT_STATUSES: &[&str] = &["draft", "review", "approved", "implemented", "verified"];

/// One `[[coverage.rule]]`; every given selector must match.
#[derive(Debug, Clone)]
pub struct CoverageRule {
    pub req_class: Option<Vec<String>>,
    /// `requirementKind` (any of); a requirement without one never matches.
    pub requirement_kind: Option<Vec<String>>,
    /// Lifecycle `status` (any of).
    pub status: Option<Vec<String>>,
    pub tag: Option<Vec<String>>,
    pub asil: Option<Vec<String>>,
    pub cal: Option<Vec<String>>,
    /// `"QM"` (not integrity-rated) and/or integers.
    pub sil: Option<Vec<String>>,
    /// Stereotype selectors (any of): the requirement applies one, or a specialisation, under its `where`
    /// (REQ-TRS-META-053). Needs the model to evaluate, so only [`CoveragePolicy::rule_for_element`] matches it.
    pub stereotype: Option<Vec<crate::tagged_values::Selector>>,
    pub rule: ParentRule,
}

/// `[coverage]` from `.syscribe.toml` (REQ-TRS-COVPOL-001).
#[derive(Debug, Clone)]
pub struct CoveragePolicy {
    pub default: ParentRule,
    pub rules: Vec<CoverageRule>,
    /// Configuration defects; any entry makes the policy unusable.
    pub problems: Vec<String>,
}

impl Default for CoveragePolicy {
    fn default() -> Self {
        Self { default: ParentRule::Both, rules: Vec::new(), problems: Vec::new() }
    }
}

/// Integrity rating of a requirement: an ASIL A–D, a CAL1–4 or a SIL ≥ 1.
pub fn is_integrity_rated(fm: &crate::element::RawFrontmatter) -> bool {
    let asil = fm.asil_level.as_deref().map(|a| a.trim().to_ascii_uppercase());
    asil.is_some_and(|a| matches!(a.chars().next(), Some('A'..='D')))
        || fm.cal_level.as_deref().is_some_and(|c| c.trim().to_ascii_uppercase().starts_with("CAL"))
        || fm.sil_level.is_some_and(|s| s >= 1)
}

impl CoveragePolicy {
    pub fn load(model_root: &Path) -> Self {
        let mut p = Self::default();
        let Some(text) = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok() else { return p };
        let root = match toml::from_str::<toml::Value>(&text) {
            Ok(r) => r,
            Err(e) => {
                // A syntax error must not silently drop the policy.
                if text.contains("coverage") {
                    p.problems.push(format!("[coverage] .syscribe.toml does not parse: {}", e.message()));
                }
                return p;
            }
        };
        let Some(cov) = root.get("coverage") else { return p };
        let Some(tbl) = cov.as_table() else {
            p.problems.push("[coverage] must be a table".into());
            return p;
        };
        let strings = |v: &toml::Value| -> Option<Vec<String>> {
            match v {
                toml::Value::String(s) => Some(vec![s.clone()]),
                toml::Value::Integer(i) => Some(vec![i.to_string()]),
                toml::Value::Array(a) => a
                    .iter()
                    .map(|x| match x {
                        toml::Value::String(s) => Some(s.clone()),
                        toml::Value::Integer(i) => Some(i.to_string()),
                        _ => None,
                    })
                    .collect(),
                _ => None,
            }
        };
        for (k, v) in tbl {
            match k.as_str() {
                "default" => match v.as_str().and_then(ParentRule::parse) {
                    Some(r) => p.default = r,
                    None => p.problems.push(format!("[coverage] default {v} must be \"direct\", \"rollup\" or \"both\"")),
                },
                "rule" => {
                    let Some(arr) = v.as_array() else {
                        p.problems.push("[coverage] rule must be an array of tables ([[coverage.rule]])".into());
                        continue;
                    };
                    for (i, r) in arr.iter().enumerate() {
                        let at = format!("[[coverage.rule]] #{}", i + 1);
                        let Some(t) = r.as_table() else {
                            p.problems.push(format!("{at} must be a table"));
                            continue;
                        };
                        let mut rule = CoverageRule { req_class: None, requirement_kind: None, status: None, tag: None, asil: None, cal: None, sil: None, stereotype: None, rule: ParentRule::Both };
                        let mut have_rule = false;
                        for (rk, rv) in t {
                            let list = strings(rv);
                            if rk != "parent_rule" && list.as_ref().is_some_and(|l| l.is_empty()) {
                                p.problems.push(format!("{at}: selector '{rk}' is empty and would never match"));
                                continue;
                            }
                            match (rk.as_str(), list) {
                                ("parent_rule", _) => match rv.as_str().and_then(ParentRule::parse) {
                                    Some(x) => {
                                        rule.rule = x;
                                        have_rule = true;
                                    }
                                    None => p.problems.push(format!("{at}: parent_rule {rv} must be \"direct\", \"rollup\" or \"both\"")),
                                },
                                ("reqClass", Some(l)) => rule.req_class = Some(l),
                                ("requirementKind", Some(l)) => {
                                    let l: Vec<String> = l.iter().map(|x| x.trim().to_ascii_lowercase()).collect();
                                    if l.iter().all(|x| COVERAGE_REQUIREMENT_KINDS.contains(&x.as_str())) {
                                        rule.requirement_kind = Some(l);
                                    } else {
                                        p.problems.push(format!("{at}: requirementKind entries must be one of {}", COVERAGE_REQUIREMENT_KINDS.join(", ")));
                                    }
                                }
                                ("status", Some(l)) => {
                                    let l: Vec<String> = l.iter().map(|x| x.trim().to_ascii_lowercase()).collect();
                                    if l.iter().all(|x| COVERAGE_REQUIREMENT_STATUSES.contains(&x.as_str())) {
                                        rule.status = Some(l);
                                    } else {
                                        p.problems.push(format!("{at}: status entries must be one of {}", COVERAGE_REQUIREMENT_STATUSES.join(", ")));
                                    }
                                }
                                ("tag", Some(l)) => rule.tag = Some(l),
                                ("stereotype", Some(l)) => {
                                    let all_strings = rv.as_array().map_or(rv.is_str(), |a| a.iter().all(|x| x.is_str()));
                                    let parsed: Result<Vec<_>, String> = l.iter().map(|s| crate::tagged_values::parse_selector(&serde_yaml::Value::String(s.clone())).map_err(|e| format!("stereotype '{s}': {e}"))).collect();
                                    match (all_strings, parsed) {
                                        (true, Ok(sels)) => rule.stereotype = Some(sels),
                                        (false, _) => p.problems.push(format!("{at}: stereotype entries must be strings such as \"Safety\" or \"Safety where integrity >= 2\"")),
                                        (_, Err(e)) => p.problems.push(format!("{at}: {e}")),
                                    }
                                }
                                ("asil", Some(l)) => {
                                    let l: Vec<String> = l.iter().map(|x| x.trim().to_ascii_uppercase()).collect();
                                    if l.iter().all(|x| ["A", "B", "C", "D"].contains(&x.as_str())) {
                                        rule.asil = Some(l);
                                    } else {
                                        p.problems.push(format!("{at}: asil entries must be A-D"));
                                    }
                                }
                                ("cal", Some(l)) => {
                                    let l: Vec<String> = l.iter().map(|x| x.trim().to_ascii_uppercase()).collect();
                                    if l.iter().all(|x| ["CAL1", "CAL2", "CAL3", "CAL4"].contains(&x.as_str())) {
                                        rule.cal = Some(l);
                                    } else {
                                        p.problems.push(format!("{at}: cal entries must be CAL1-CAL4"));
                                    }
                                }
                                ("sil", Some(l)) => {
                                    let l: Vec<String> = l.iter().map(|x| x.trim().to_ascii_uppercase()).collect();
                                    if l.iter().all(|x| x == "QM" || x.parse::<u8>().is_ok()) {
                                        // normalise "007" -> "7" so it can match
                                        rule.sil = Some(l.into_iter().map(|x| x.parse::<u8>().map(|n| n.to_string()).unwrap_or(x)).collect());
                                    } else {
                                        p.problems.push(format!("{at}: sil entries must be \"QM\" or integers"));
                                    }
                                }
                                (other, _) => p.problems.push(format!("{at}: unknown or malformed selector '{other}'")),
                            }
                        }
                        if !have_rule {
                            p.problems.push(format!("{at}: parent_rule is required"));
                        }
                        p.rules.push(rule);
                    }
                }
                other => p.problems.push(format!("[coverage] unknown key '{other}'")),
            }
        }
        p
    }

    /// The rule applying to a requirement and its source (`"default"` or `"rule #N"`).
    pub fn rule_for(&self, fm: &crate::element::RawFrontmatter) -> (ParentRule, String) {
        self.rule_for_with(fm, &|_| false)
    }

    /// [`Self::rule_for`] for an element of `elements`: a `stereotype` selector is matched against the
    /// element's stereotype applications, specialisations included (REQ-TRS-META-053).
    pub fn rule_for_element(&self, elements: &[crate::element::RawElement], resolver: &crate::resolver::Resolver, elem: &crate::element::RawElement) -> (ParentRule, String) {
        self.rule_for_with(&elem.frontmatter, &|s| crate::tagged_values::selector_matches(elements, resolver, elem, s))
    }

    fn rule_for_with(&self, fm: &crate::element::RawFrontmatter, stereo: &dyn Fn(&crate::tagged_values::Selector) -> bool) -> (ParentRule, String) {
        let any = |sel: &Option<Vec<String>>, have: &[String]| sel.as_ref().is_none_or(|s| s.iter().any(|x| have.iter().any(|h| h.eq_ignore_ascii_case(x))));
        let tags = fm.tags.clone().unwrap_or_default();
        let kind: Vec<String> = fm.requirement_kind.iter().cloned().collect();
        let status: Vec<String> = fm.status.iter().cloned().collect();
        let class: Vec<String> = fm.req_class.iter().cloned().collect();
        let asil: Vec<String> = fm.asil_level.as_deref().map(|a| a.trim().chars().take(1).collect::<String>().to_ascii_uppercase()).into_iter().collect();
        let cal: Vec<String> = fm.cal_level.iter().map(|c| c.trim().to_string()).collect();
        let mut sil: Vec<String> = Vec::new();
        if !is_integrity_rated(fm) {
            sil.push("QM".into());
        }
        if let Some(s) = fm.sil_level {
            sil.push(s.to_string());
        }
        for (i, r) in self.rules.iter().enumerate() {
            if any(&r.req_class, &class) && any(&r.requirement_kind, &kind) && any(&r.status, &status) && any(&r.tag, &tags) && any(&r.asil, &asil) && any(&r.cal, &cal) && any(&r.sil, &sil) && r.stereotype.as_ref().is_none_or(|sels| sels.iter().any(stereo)) {
                return (r.rule, format!("rule #{}", i + 1));
            }
        }
        (self.default, "default".into())
    }
}
