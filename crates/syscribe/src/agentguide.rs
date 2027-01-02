//! The project-specific agent guide (GH #441) and the MCP server instructions (GH #440),
//! generated from one [`Guide`] built from the loaded model and `.syscribe.toml`, so the two
//! cannot disagree with each other or with the model.
//!
//! Output is deterministic (sorted, no timestamps, no tool version) so `agent-guide --check`
//! only fails when something the guide states has actually changed.

use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use syscribe_model::element::RawElement;
use syscribe_model::resolver::STABLE_ID_KINDS;

pub const BEGIN: &str = "<!-- syscribe:agent-guide -->";
pub const END: &str = "<!-- /syscribe:agent-guide -->";

/// Sections of the guide, in output order.
pub const SECTIONS: &[&str] = &["ids", "types", "gates", "rules", "policy"];

/// Types always described (the ones agents author and move through a lifecycle).
const CORE_TYPES: &[&str] = &["Requirement", "TestCase", "TestPlan", "ADR", "PlanningItem"];
/// Id-identified types always listed in the id table.
const CORE_ID_TYPES: &[&str] = &["Requirement", "TestCase", "ADR", "PlanningItem"];

/// The commands worth naming for each lifecycle type: the ones that create, change or evidence it.
/// (`help <Type>` lists every command that mentions a type; a short guide wants the working set.)
/// A test checks every name here is a real command.
pub(crate) fn type_commands(ty: &str) -> &'static [&'static str] {
    match ty {
        "Requirement" => &["next-id", "set", "trace", "who-verifies", "requirement-coverage"],
        "TestCase" => &["next-id", "set", "scaffold-gherkin", "ingest-results", "who-verifies"],
        "TestPlan" => &["next-id", "set", "testplan"],
        "ADR" => &["next-id", "set"],
        "PlanningItem" => &["next-id", "set", "claim", "release", "steps", "questions", "next", "done"],
        "ReviewRecord" => &["reviews", "set"],
        "ResidualRisk" => &["residual", "set"],
        _ => &[],
    }
}

pub struct IdRow {
    pub ty: String,
    pub prefix: String,
    pub extras: Vec<String>,
    pub next_id: String,
}

pub struct TypeRow {
    pub ty: String,
    pub statuses: Vec<String>,
    pub required: Vec<String>,
    pub commands: Vec<String>,
}

pub struct Guide {
    /// The model root as a command line should spell it (relative to the git root when inside one).
    pub root: String,
    pub ids: Vec<IdRow>,
    pub types: Vec<TypeRow>,
    /// Commands to run, and what each checks, before declaring work finished.
    pub validate: Vec<(String, String)>,
    pub gates: Vec<String>,
    /// The `[agents]` policy in plain words (empty when none is configured).
    pub policy: Vec<String>,
    /// The `importedFrom:` labels of the model's imported packages (ADR-SYS-OVERLAY-001), sorted; empty when
    /// there are none, and then the guide says nothing about overlays.
    pub imported: Vec<String>,
    /// `[results] transfer` when it is on (`report`/`credit`, ADR-SYS-EVXFER-001); `None` when off, and then the
    /// guide says nothing about evidence transfer.
    pub transfer: Option<String>,
    /// The `[reqLint]` table when the model has one (GH #586); `None` without, and then the guide says
    /// nothing about the requirement lint.
    pub req_lint: Option<syscribe_model::req_lint::ReqLintConfig>,
    /// `[syscribe] requires` when the model declares it (GH #629); `None` without, and then the guide says nothing
    /// about model-format capabilities.
    pub requires: Option<Vec<String>>,
    /// The packages whose design is SysML v2 text (`sysmlSubmodel: true`, GH #646), by qualified name, sorted;
    /// empty when there are none, and then the guide says nothing about SysML text.
    pub sysml: Vec<String>,
}

/// How a command line should name the model root: relative to the git root when the model is
/// inside a repository (so the guide does not depend on the caller's working directory).
fn display_root(model_root: &Path) -> String {
    let abs = std::fs::canonicalize(model_root).unwrap_or_else(|_| model_root.to_path_buf());
    if let Some(git) = syscribe_model::config::detect_git_root(&abs) {
        if let Ok(rel) = abs.strip_prefix(&git) {
            let r = rel.to_string_lossy().replace('\\', "/");
            return if r.is_empty() { ".".into() } else { format!("{r}/") };
        }
    }
    format!("{}/", model_root.to_string_lossy().trim_end_matches('/'))
}

pub fn build(model_root: &Path, elements: &[RawElement]) -> Guide {
    let root = display_root(model_root);
    let extras = syscribe_model::config::load_id_prefixes(model_root);
    let present: BTreeSet<String> = elements
        .iter()
        .filter_map(|e| e.frontmatter.element_type.as_ref().map(syscribe_model::baseline::element_type_name))
        .collect();

    let mut ids = Vec::new();
    for (ty, prefix, _) in STABLE_ID_KINDS {
        let configured = extras.get(*ty).map(|v| !v.is_empty()).unwrap_or(false);
        if !(CORE_ID_TYPES.contains(ty) || present.contains(*ty) || configured) {
            continue;
        }
        let mut ex: Vec<String> = extras.get(*ty).cloned().unwrap_or_default();
        ex.sort();
        ids.push(IdRow {
            ty: (*ty).to_string(),
            prefix: (*prefix).to_string(),
            extras: ex,
            next_id: format!("syscribe -m {root} next-id {prefix}-<AREA>"),
        });
    }

    let mut type_names: Vec<&str> = CORE_TYPES.to_vec();
    for t in ["ReviewRecord", "ResidualRisk"] {
        if present.contains(t) {
            type_names.push(t);
        }
    }
    let mut types = Vec::new();
    for ty in type_names {
        let Ok(et) = serde_json::from_value::<syscribe_model::element::ElementType>(Value::String(ty.to_string())) else { continue };
        let statuses = syscribe_model::hints::status_vocabulary(&et)
            .map(|v| v.iter().map(|s| s.to_string()).collect())
            .unwrap_or_default();
        let required = crate::mcp::type_field_specs(ty)
            .iter()
            .filter(|f| f["required"].as_bool().unwrap_or(false))
            .filter_map(|f| f["name"].as_str().map(String::from))
            .collect();
        let commands = type_commands(ty).iter().map(|c| c.to_string()).collect();
        types.push(TypeRow { ty: ty.to_string(), statuses, required, commands });
    }

    // The project's declared element types (ADR-SYS-USERTYPE-001, REQ-TRS-USERTYPE-006).
    let declared = syscribe_model::user_types::UserTypeRegistry::load(model_root);
    for t in declared.types() {
        if let Some(prefix) = &t.id_prefix {
            let mut ex = t.extra_prefixes.clone();
            ex.sort();
            ids.push(IdRow { ty: t.name.clone(), prefix: prefix.clone(), extras: ex, next_id: format!("syscribe -m {root} next-id {prefix}-<AREA>") });
        }
        let mut required: Vec<String> = Vec::new();
        if t.is_id_identified() {
            required.extend(["id".to_string(), "name".to_string()]);
        }
        required.extend(t.fields.iter().filter(|f| f.required && f.default.is_none()).map(|f| format!("custom_fields.{}", f.name)));
        let mut commands = vec!["template".to_string(), "set".to_string(), "types".to_string()];
        if t.is_id_identified() {
            commands.insert(0, "next-id".to_string());
        }
        // An empty `statuses` declares no lifecycle (a `status:` there is E007), not free text.
        let statuses = if t.statuses.is_empty() { vec!["none (no lifecycle)".to_string()] } else { t.statuses.clone() };
        types.push(TypeRow { ty: t.name.clone(), statuses, required, commands });
    }

    // Gates: `validate` already trips on [gates] deny_meta and [[gates.coverage]] (exit 2), so the
    // one command covers them; profiles are checked separately by name.
    let mut gates: Vec<String> = Vec::new();
    for c in syscribe_model::tagged_values::load_gate_conditions(model_root) {
        gates.push(format!("deny-meta `{c}` — no element may satisfy it"));
    }
    if let Ok(cov) = syscribe_model::tagged_values::load_coverage_gates(model_root) {
        for g in cov {
            gates.push(format!("coverage `{}` — at least {}% complete", g.text, g.min_complete));
        }
    }
    // `[planning]` gates (GH #455/#456): warnings, so `validate` alone does not fail on them.
    let planning = syscribe_model::config::PlanningPolicy::load(model_root);
    if planning.require_testcase_evidence {
        gates.push(format!("planning `require_testcase_evidence` — record every active TestCase you deliver as evidence on its PlanningItem (`syscribe -m {root} set <PI-id> evidence.add ref=<TC-id>`), or `W319` is raised"));
    }
    if planning.require_commit_evidence {
        gates.push(format!("planning `require_commit_evidence` — before a leaf PlanningItem is done, record the commit that delivered it (`syscribe -m {root} set <PI-id> evidence.add commit=<sha>`), or `W321` is raised"));
    }
    if planning.check_commit_paths {
        gates.push("planning `check_commit_paths` — a commit named as evidence must touch a path the item names (its `path:` evidence, or the file, `implementedBy:` or `sourceFile:` of its `ref:` evidence), or `W320` is raised".to_string());
    }
    // `[traceability] require_amendments` (GH #454): a warning, so `validate` alone does not fail on it.
    if syscribe_model::config::require_amendments(model_root) {
        gates.push(format!("traceability `require_amendments` — when you change an accepted ADR or an approved Requirement, record it (`syscribe -m {root} set <id> amendment.add kind=clarification|scope-change reason=\"…\" --by <you>`), or `W324` is raised"));
    }
    // `[traceability] require_reviewed_links` (ADR-SYS-LINKPROV-001).
    let (reviewed_links, uncounted) = syscribe_model::config::reviewed_links(model_root);
    if reviewed_links {
        let also = if uncounted { " A link with no recorded provenance does not count either." } else { "" };
        gates.push(format!("traceability `require_reviewed_links` — a trace link you add gives no coverage credit until a person reviews it: add it with `syscribe -m {root} set <id> satisfies.add <REQ-id> --by <you>` (recorded as `method: agent`), or record a hand-written one with `link-review record <source> <target> --method agent --by <you>`; never write `reviewedBy`.{also}"));
    }
    // `[reqLint] validate` (GH #586): W110–W118, warnings, past draft.
    if syscribe_model::req_lint::ReqLintConfig::load(model_root).validate {
        gates.push(format!("reqLint `validate` — a requirement past draft must state each obligation with `shall` and a measurable property: no vague term, escape clause, placeholder or unitless bound, or `W110`–`W118` are raised; `syscribe -m {root} req-lint <REQ-id>` lists them on the word"));
    }
    // `[references] copied_values` (GH #452): a warning, so `validate` alone does not fail on it.
    if syscribe_model::req_items::ReferencesConfig::load(model_root).copied_values {
        gates.push("references `copied_values` — write a design value as `{{Elem.attr}}`, not as the number, in the body of an element that links to it, or `W095` is raised".to_string());
    }
    // `[references] knockout` (GH #585): W333, a warning.
    if syscribe_model::req_items::ReferencesConfig::load(model_root).knockout {
        gates.push(format!("references `knockout` — a value you cite as `{{{{Elem.attr}}}}` in a Requirement or TestCase, or a parameter a Configuration binds, must be read by a check (a constraint, a `budgetChecks:` entry, a `parameterConstraints:` entry or an executable scenario), or `W333` is raised; `syscribe -m {root} knockout <Elem>.<attr>` shows what notices it, and `knockout --config <C> --record` records a scenario kill"));
    }
    // `[traceCode]` (GH #451): code no element names. `validate = true` makes it W326/W327 (warnings).
    let trace_code = syscribe_model::trace_code::TraceCodeConfig::load(model_root);
    if trace_code.as_ref().is_some_and(|c| c.validate) {
        gates.push(format!("traceCode `validate` — design before code: new code (a crate, build directory or file under the `[traceCode]` roots) must be named by a design element's `implementedBy:` or a TestCase's `sourceFile:`, or `W326` is raised; a baseline entry that is now traced must be dropped (`syscribe -m {root} trace-code --write-baseline`), or `W327` is raised"));
    }
    // Generators (GH #373): `validate = true` on a `kind = "generator"` entry makes drift W554 (a warning).
    let generators: Vec<String> = syscribe_model::plugins::config::load_plugins(model_root).into_iter().filter(|(_, e)| e.is_generator()).map(|(a, _)| a).collect();
    for alias in &generators {
        gates.push(format!("generator `{alias}` — never edit its generated files: change the model (or the generator) and run `syscribe -m {root} generate {alias}`; a generated file edited by hand or older than its source elements is `W554` (with `validate = true` on the entry) and fails `generate {alias} --check`"));
    }
    let mut validate = vec![(
        format!("syscribe -m {root} validate"),
        if gates.is_empty() { "the model's own checks".to_string() } else { "the model's own checks and the gates above".to_string() },
    )];
    for alias in &generators {
        validate.push((format!("syscribe -m {root} generate {alias} --check"), format!("the files generated by `{alias}` match the model and were not edited by hand")));
    }
    if trace_code.is_some() {
        validate.push((format!("syscribe -m {root} trace-code"), "every code unit under the `[traceCode]` roots is named by an `implementedBy:`/`sourceFile:` or listed in the trace-code baseline".to_string()));
    }
    let mut profiles: Vec<(String, syscribe_model::config::Profile)> =
        syscribe_model::config::load_profiles(model_root).into_iter().collect();
    profiles.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, p) in profiles {
        let mut scope: Vec<String> = Vec::new();
        if let Some(s) = &p.sil {
            scope.push(format!("integrity {s}"));
        }
        if let Some(s) = &p.status {
            scope.push(format!("status {s}"));
        }
        if let Some(s) = &p.tag {
            scope.push(format!("tag {s}"));
        }
        let mut promote = p.promote.clone();
        promote.sort();
        let what = format!(
            "promotes {}{}",
            if promote.is_empty() { "no codes".to_string() } else { promote.join(", ") },
            if scope.is_empty() { String::new() } else { format!(" for {}", scope.join(", ")) }
        );
        validate.push((format!("syscribe -m {root} validate --profile {name}"), what));
    }
    let policy = syscribe_model::agent_policy::load(model_root).map(|p| p.describe()).unwrap_or_default();
    let imported: Vec<String> = elements
        .iter()
        .filter_map(syscribe_model::overlay::label)
        .map(str::to_string)
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect();
    let xfer = syscribe_model::evidence_transfer::TransferSettings::load(model_root);
    let transfer = xfer.on().then(|| xfer.mode.name().to_string());
    let rl = syscribe_model::req_lint::ReqLintConfig::load(model_root);
    let req_lint = rl.present.then_some(rl);
    let requires = syscribe_model::min_version::load_requires(model_root).ok().flatten();
    let mut sysml: Vec<String> = elements.iter().filter(|e| e.frontmatter.sysml_submodel == Some(true)).map(|e| e.qualified_name.clone()).collect();
    sysml.sort();
    sysml.dedup();
    Guide { root, ids, types, validate, gates, policy, imported, transfer, req_lint, requires, sysml }
}

/// The rule for a model with imported packages (ADR-SYS-OVERLAY-001); `None` without one.
fn imported_rule(g: &Guide) -> Option<String> {
    if g.imported.is_empty() {
        return None;
    }
    let root = &g.root;
    let labels = g.imported.iter().map(|l| format!("`{l}`")).collect::<Vec<_>>().join(", ");
    Some(format!(
        "Never edit a file under an `importedFrom:` package (here: {labels}): its files are read-only base files owned by the source tool. \
         Annotate an imported requirement with `syscribe -m {root} set <id> <field>=<value>` or `applies-when <id> --set <expr>`, which write its overlay \
         (`syscribe help Overlay`); change its text or name in the source and re-import. A stale overlay (`W570`) means the source text changed: \
         re-review the local fields against `syscribe -m {root} overlay show <id>`, then run `overlay accept <id>`."
    ))
}

/// The requirement-lint rule, only with a `[reqLint]` table (GH #586, ADR-SYS-REQLINT-001).
fn req_lint_rule(g: &Guide) -> Option<String> {
    let cfg = g.req_lint.as_ref()?;
    let root = &g.root;
    let human = if cfg.human_waivers {
        " Here a lint waiver is a person's decision (`[reqLint] human_waivers`): never write `lintWaivers:`; leave the finding for a person."
    } else {
        " Waive a finding that is right where it is with `set <REQ-id> lintWaiver.add code=<W1xx> match=<word> reason=\"…\" --by <you>`, never to silence the tool."
    };
    Some(format!(
        "Check the wording of a requirement you write with `syscribe -m {root} req-lint <REQ-id>`: `shall`, a measurable property, no vague term, escape clause, \
         placeholder or unitless bound. When a word is precise in this project, define it once as a `Term` (`syscribe template Term`; \
         `glossary candidates` lists what to define) instead of rewording it everywhere.{human}"
    ))
}

/// The model-format capability rule, only when the model declares `[syscribe] requires` (GH #629, ADR-SYS-CAPS-001).
fn requires_rule(g: &Guide) -> Option<String> {
    let listed = g.requires.as_ref()?;
    let root = &g.root;
    let now = if listed.is_empty() { "nothing yet".to_string() } else { listed.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ") };
    Some(format!(
        "This model names the Syscribe capabilities it needs in `[syscribe] requires` (now {now}). Before writing a field, element type, \
         `.syscribe.toml` key or value form a release added, check that `syscribe capabilities --json` lists it under `modelFormat`, \
         and add its name to `requires` in `.syscribe.toml`; `syscribe -m {root} validate` raises `W329` for a capability the model uses \
         and does not list. Never edit `requires` to silence a refusal: a syscribe that lacks a listed capability must be upgraded."
    ))
}

/// The rule for a model with a SysML v2 submodel (GH #646, `REQ-TRS-SYSMLV2-119`); `None` without one.
fn sysml_rule(g: &Guide) -> Option<String> {
    if g.sysml.is_empty() {
        return None;
    }
    let root = &g.root;
    let pkgs = g.sysml.iter().map(|q| format!("`{q}`")).collect::<Vec<_>>().join(", ");
    Some(format!(
        "The design under {pkgs} is SysML v2 text (`sysmlSubmodel: true`): its elements are read from the `.sysml` files of that package, so change one by editing its declaration there and add one by writing SysML, never a `.md` file; `set`, `move` and the MCP write tools refuse an element that has no file of its own. Link it to the rest of the model in the text: `satisfy 'REQ-X';` or `verify 'REQ-X';` in a part's body (`satisfy 'REQ-X' by Elem;` at package level for any other element), and the annotations `@SyscribeFeature {{ featureId = '<feature>'; }}` (`appliesWhen:`), `@SyscribeDomain {{ value = 'software'; }}`, `@SyscribeIntegrity`, `@SyscribeImplementedBy` in the body of the element they describe. After each edit run `syscribe -m {root} validate`: `W541` is a parse error with its line, `W543` counts what was read and not kept. `syscribe help sysml` lists what maps to what."
    ))
}

/// The evidence-transfer rule, only when `[results] transfer` is on (ADR-SYS-EVXFER-001).
fn transfer_rule(g: &Guide) -> Option<String> {
    let mode = g.transfer.as_ref()?;
    let root = &g.root;
    Some(format!(
        "Evidence transfer is on here (`[results] transfer = \"{mode}\"`): a verdict marked `transferred from CONF-A` was recorded on another product \
         whose verification slice is identical, never run on this one. Ingest results with `--config <CONF>` so they carry a slice; \
         `syscribe -m {root} results transfer --config <CONF>` explains why each record does or does not transfer. Set `transferable: false` on a TestCase \
         whose outcome depends on something the model does not capture; treat `W618` (slice-identical records disagree) as a model gap or a flaky test, never silence it. \
         A result ingested without `--config` counts for a product only when the TestCase's slice is the same in every product (`W620` when it is withheld): \
         ingest per product with `--config`, or move stored global evidence with `syscribe -m {root} results attach --config <CONF> --dry-run` first."
    ))
}

/// The safe-mutation rules. Every command named here exists (a test checks that).
fn rules(g: &Guide) -> Vec<String> {
    let root = g.root.as_str();
    let mut out = vec![
        format!("Never invent an id: `syscribe -m {root} next-id <PREFIX>-<AREA>` returns the next free one; when other agents may allocate ids at the same time, reserve it with `next-id <PREFIX>-<AREA> --reserve --by <you>` so no one else is handed it (`--release <id>` if you do not use it). Start a new element from `syscribe template <Type>` (no model needed)."),
        format!("Change an existing field with `syscribe -m {root} set <id> status=<value>` (also `evidence.add`, `achieves.add`, `<list>.add`) rather than editing YAML: the value is checked before anything is written."),
        format!("When blocked on a decision, record it instead of guessing: `syscribe -m {root} set <PI> question.add text=\"…\" [recommended=…]`; list the open ones with `questions --open` and see a breakdown with `steps <PI>`. A question with `answerBy: human` (shown in `questions --json`, marked *(for a person)* in `questions`) is a person's to answer, never yours."),
        format!("Attribute and record a change: add `--by <you> --reason \"<why>\" --commit` to a writing command and it commits just the files it changed, you as author; `syscribe -m {root} log <element>` shows who changed what. `--expect-hash <contentHash>` (from `show`) refuses an edit based on a stale read."),
        format!("Rename or move with `syscribe -m {root} move <src> <dest>`, which rewrites every reference."),
        format!("Own shared work with `syscribe -m {root} claim <PI-id> --by <agent>` and `release <PI-id>`; never hand-edit `claimedBy`/`claimedAt`. A claim expires `[agents] claim_ttl` (default 24h) after `claimedAt`: re-run `claim` to keep a longer task, and expect `next` to offer, and another agent's `claim` to take over, an expired one."),
        format!("Take work in the order `syscribe -m {root} next` gives it: the most pressing item first (its effective `priority:`, raised by the items that wait on it). Set a priority on the item that matters, never copy it onto its blockers."),
        format!("State what a PlanningItem must deliver as `acceptance:` criteria before starting it (`syscribe -m {root} set <PI> acceptance.add text=…`), and record each piece of evidence against the criterion it proves (`set <PI> evidence.add ref=…|path=…|commit=… criterion=A1`). Never remove or reword a criterion you could not meet; record a question (`question.add`) or a waived evidence entry naming it instead, and let a person decide. A product obligation belongs in a Requirement the item achieves, not in a criterion."),
        "Preview before writing where the command allows it: `--dry-run` on `set`, `move`, `claim`, `release` and `applies-when`.".to_string(),
        format!("Amend, never silently edit, an accepted ADR or an approved Requirement: change the text and record why with `syscribe -m {root} set <id> amendment.add kind=clarification|scope-change reason=\"…\" [ref=…] --by <you>`; a scope-change needs `ref=` to the owner's decision (an answered question `PI-X#Qn` or a ReviewRecord). To replace a decision, write a new ADR with `supersedes:`."),
        "Cite one item of a requirement by its anchor, not its number: write `{#slug}` after the item's number in the requirement body and cite it as `REQ-X#slug` (a number such as `REQ-X#5` shifts when an item is inserted); cite a PlanningItem question as `PI-X#Q3`. `check-ref REQ-X#slug` confirms it resolves; a dangling citation is `W092`.".to_string(),
        format!("Write a design value as a value reference, never a copied number: `{{{{Elem.attr}}}}` (an element id or qualified name, then an attribute such as a `features:` entry with a `value:`) in prose or a gherkin scenario renders the current value and unit; `syscribe -m {root} refs <Elem>.<attr>` lists every use and every copy. An unresolvable reference is `E331`; a literal equal to a previous value of a linked attribute is `W096` (a stale copy)."),
        format!("Design before code: before adding a crate, module, script or test file, add the design element whose `implementedBy:` names it or the TestCase whose `sourceFile:` names it; `syscribe -m {root} trace-code` lists the code nothing names (with a `[traceCode]` table in `.syscribe.toml`)."),
        format!("Before changing code, run `syscribe -m {root} owners <path>` (also a directory or `path#symbol`): it lists the design elements whose `implementedBy:` names the code, the requirements they satisfy and the tests to run afterwards. `syscribe -m {root} guard <path>` says whether `[agents] protected_paths` lets you write a file; an agent's commit of a protected path is refused by the commit-msg hook (`check-staged --install-hook`), so leave such a change for a person."),
        format!("Start a PlanningItem with `syscribe -m {root} context <PI-id>`: it gives the full text of the requirements it achieves with their ancestors and `breakdownAdr`, why they exist (the safety or cybersecurity goal with its safe state, the hazardous events or threats behind it, and the decision text of the `breakdownAdr`), the design elements that satisfy them with their `implementedBy:` paths, and the hazards (claim lease, protected paths, suspect links). After a context reset, re-read it."),
        "Check a reference with `check-ref <ref>`; an unfamiliar finding with `syscribe explain <code>`; a type with `syscribe help <Type>`.".to_string(),
        "A task is not finished until every command under \"Before declaring work done\" exits 0.".to_string(),
    ];
    for r in [imported_rule(g), sysml_rule(g), transfer_rule(g), req_lint_rule(g), requires_rule(g)].into_iter().flatten() {
        // Before the closing "a task is not finished" rule.
        out.insert(out.len() - 1, r);
    }
    out
}

fn want(sections: &[String], name: &str) -> bool {
    sections.is_empty() || sections.iter().any(|s| s == name)
}

/// The guide as Markdown, wrapped in the region markers.
pub fn markdown(g: &Guide, sections: &[String]) -> String {
    let mut o = String::new();
    o.push_str(BEGIN);
    o.push('\n');
    o.push_str("<!-- Generated by `syscribe agent-guide` from the model and .syscribe.toml. Edit those, then regenerate; do not edit this block. -->\n\n");
    o.push_str(&format!("## Syscribe model guide (`{}`)\n\n", g.root));
    o.push_str("Discover with `syscribe help <Type>`, `syscribe help --search <keyword>`, `syscribe help tasks` and `syscribe explain <code>`.\n");
    if want(sections, "ids") {
        o.push_str("\n### Ids\n\n| Type | Prefix | Also accepted | Next free id |\n|---|---|---|---|\n");
        for r in &g.ids {
            let extra = if r.extras.is_empty() { "—".to_string() } else { r.extras.join(", ") };
            o.push_str(&format!("| {} | `{}` | {} | `{}` |\n", r.ty, r.prefix, extra, r.next_id));
        }
    }
    if want(sections, "types") {
        o.push_str("\n### Types\n\n");
        for t in &g.types {
            let statuses = if t.statuses.is_empty() { "free text".to_string() } else { t.statuses.join(" · ") };
            o.push_str(&format!(
                "- **{}** — status: {}; required: {}; commands: {}\n",
                t.ty,
                statuses,
                if t.required.is_empty() { "—".to_string() } else { t.required.iter().map(|r| format!("`{r}`")).collect::<Vec<_>>().join(", ") },
                t.commands.iter().map(|c| format!("`{c}`")).collect::<Vec<_>>().join(", ")
            ));
        }
    }
    if want(sections, "gates") {
        o.push_str("\n### Before declaring work done\n\nRun these; each must exit 0 (`1` errors, `2` a tripped gate).\n\n");
        for (cmd, what) in &g.validate {
            o.push_str(&format!("- `{cmd}` — {what}\n"));
        }
        if !g.gates.is_empty() {
            o.push_str("\nGates in `.syscribe.toml`:\n\n");
            for gate in &g.gates {
                o.push_str(&format!("- {gate}\n"));
            }
        }
    }
    if !g.policy.is_empty() && want(sections, "policy") {
        o.push_str("\n### Project policy\n\nThese rules apply to a change that names an actor (`--by`); a person edits the file or passes `--as-human`. A refused change exits 1 and says which rule.\n\n");
        for r in &g.policy {
            o.push_str(&format!("- {r}\n"));
        }
    }
    if want(sections, "rules") {
        o.push_str("\n### Safe mutation\n\n");
        for r in rules(g) {
            o.push_str(&format!("- {r}\n"));
        }
    }
    o.push('\n');
    o.push_str(END);
    o.push('\n');
    o
}

pub fn json(g: &Guide, sections: &[String]) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("schemaVersion".into(), json!("1.0"));
    o.insert("root".into(), json!(g.root));
    if want(sections, "ids") {
        o.insert(
            "ids".into(),
            json!(g.ids.iter().map(|r| json!({"type": r.ty, "prefix": r.prefix, "extraPrefixes": r.extras, "nextId": r.next_id})).collect::<Vec<_>>()),
        );
    }
    if want(sections, "types") {
        o.insert(
            "types".into(),
            json!(g.types.iter().map(|t| json!({"type": t.ty, "statuses": t.statuses, "required": t.required, "commands": t.commands})).collect::<Vec<_>>()),
        );
    }
    if want(sections, "gates") {
        o.insert("validate".into(), json!(g.validate.iter().map(|(c, w)| json!({"command": c, "checks": w})).collect::<Vec<_>>()));
        o.insert("gates".into(), json!(g.gates));
    }
    if want(sections, "rules") {
        o.insert("rules".into(), json!(rules(g)));
    }
    if want(sections, "policy") {
        o.insert("policy".into(), json!(g.policy));
    }
    Value::Object(o)
}

/// Replace (or append) the marked region of `existing` with `block`; text outside it is untouched.
/// `Err` when the markers are unbalanced or repeated, so a damaged file is never guessed at.
pub fn splice(existing: &str, block: &str) -> Result<String, String> {
    match region(existing)? {
        Some((s, e)) => Ok(format!("{}{}{}", &existing[..s], block, &existing[e..])),
        None => {
            let mut out = existing.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(block);
            Ok(out)
        }
    }
}

/// Byte range of the marked region in `text`, including both marker lines and the newline after the end marker.
pub fn region(text: &str) -> Result<Option<(usize, usize)>, String> {
    let begins: Vec<usize> = text.match_indices(BEGIN).map(|(i, _)| i).collect();
    let ends: Vec<usize> = text.match_indices(END).map(|(i, _)| i).collect();
    match (begins.as_slice(), ends.as_slice()) {
        ([], []) => Ok(None),
        ([b], [e]) if b < e => {
            let mut stop = e + END.len();
            if text[stop..].starts_with('\n') {
                stop += 1;
            }
            Ok(Some((*b, stop)))
        }
        _ => Err(format!("expected exactly one `{BEGIN}` … `{END}` pair, in that order")),
    }
}

/// The MCP `initialize` instructions: a short, model-specific orientation (GH #440).
/// The MCP `initialize` instructions. `has(tool)` says whether the session advertises `tool`: a
/// sentence that names a tool is left out when the tool is not advertised (ADR-SYS-MCP-003).
/// `profile` is the `--tools` spec when it is not `all`.
pub fn mcp_instructions(g: &Guide, read_only: bool, has: &dyn Fn(&str) -> bool, profile: Option<&str>) -> String {
    let mut o = String::new();
    o.push_str("Query and guard-write a Syscribe systems model over MCP. Read tools are token-efficient");
    if read_only {
        o.push_str(". ");
    } else {
        o.push_str("; write tools default to dry_run and refuse commits that leave a dangling reference or link-type error; ");
        o.push_str("every other new error is listed in the delta with gating:false, so read newErrors. ");
    }
    if has("link_types") {
        o.push_str("Relationship vocabulary is per-project: call the `link_types` tool to discover the project's declared link types before authoring a `links:` field, and never invent an undeclared one (E630)");
    } else {
        o.push_str("Relationship vocabulary is per-project: never invent an undeclared link type in a `links:` field (E630)");
    }
    o.push_str(if has("follow") { "; use `follow` to traverse any link. " } else { ". " });
    o.push_str("The server watches the model files and reloads automatically when they change on disk (unless started with --no-watch); call `reload` only to force a re-read.\n");
    o.push_str("`tool_help` gives any tool's full help and input schema");
    match profile {
        Some(spec) => o.push_str(&format!(
            "; this session advertises the tool profile `{spec}`, and `tool_help` with no argument also lists the tools it leaves out (enable them with `syscribe mcp --tools <profile|group|tool,...>` or `[mcp] tools` in .syscribe.toml).\n\n"
        )),
        None => o.push_str(".\n\n"),
    }
    if read_only {
        o.push_str("This server is READ-ONLY: it exposes no tool that writes.\n\n");
    }
    let named = |list: &[&str]| list.iter().filter(|t| has(t)).map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", ");
    o.push_str(&format!("Orient first: {}.\n", named(&["describe_type", "gates", "link_types", "explain_finding"])));
    if has("create_element") {
        o.push_str("Add an element: `next_id` → `template` → `create_element` (dry_run, read the delta, then dry_run:false) → `validate_element`. ");
    }
    if has("update_element") {
        o.push_str("Change one: `update_element` (dry_run first). ");
    }
    if has("owners") {
        o.push_str("Before changing code, `owners` lists the design elements, requirements and tests a source path serves.\n");
    }
    if has("context") {
        o.push_str("Brief a PlanningItem with `context` (requirement text and ancestry, why: goals, hazards behind them and the decision, satisfying design and its code paths, hazards).");
    }
    if has("next_item") {
        o.push_str(" Pick work with `next_item`.");
    }
    if has("done_check") {
        o.push_str(" Before calling it done run `done_check` for the item (it covers steps, questions, blockers, evidence, validate, gates and trace-code); `ready` must be true.");
    }
    o.push('\n');
    if has("validate") && has("gates") {
        o.push_str("Before calling work done run `validate` and `gates`; neither may report an error or a tripped gate.\n");
    }
    o.push_str(if has("next_id") { "Rules: never invent an id (`next_id`); never" } else { "Rules: never invent an id; never" });
    o.push_str(" set `claimedBy`/`claimedAt` through a tool — ownership is the CLI `syscribe claim`/`release`; ");
    let browse = match (has("questions"), has("steps")) {
        (true, true) => "`questions` lists the open ones, `steps` shows a PlanningItem's breakdown",
        (true, false) => "`questions` lists the open ones",
        (false, true) => "`steps` shows a PlanningItem's breakdown",
        (false, false) => "",
    };
    if !read_only && has("question") {
        o.push_str("when blocked on a decision record it with the `question` tool instead of guessing");
        if !browse.is_empty() {
            o.push_str(&format!(" ({browse})"));
        }
        o.push_str("; ");
    } else if !read_only {
        o.push_str("when blocked on a decision record it as a question on the PlanningItem instead of guessing; ");
    } else if !browse.is_empty() {
        o.push_str(&format!("{}; ", browse.replace("the open ones", "the PlanningItems' open decisions")));
    }
    o.push_str("cite one requirement item by its anchor (`{#slug}` after the item's number, cited as `REQ-X#slug`), not by number, and a question as `PI-X#Q3` (W092 flags a dangling one); ");
    o.push_str("write a design value as a value reference `{{Elem.attr}}` instead of copying the number (E331 flags an unresolvable one, W096 a stale copy of a previous value); ");
    if !g.imported.is_empty() {
        o.push_str("never edit a file under an `importedFrom:` package — its base files belong to the source tool; ");
        o.push_str(if has("update_element") { "`update_element`" } else { "an update" });
        o.push_str(" on an imported requirement writes its overlay, and a source-owned field (`name`, the text) is changed in the source and re-imported; a stale overlay (W570) is re-reviewed, then accepted with the CLI `syscribe overlay accept <id>`; ");
    }
    o.push_str("a trace link you add is your assertion, not a reviewed one — record it on the source as `linkProvenance: {<target>: {method: agent, by, date}}` and leave `reviewedBy` to a person");
    o.push_str(if has("link_review_list") { " (`link_review_list`); " } else { "; " });
    o.push_str("amend, never silently edit, an accepted ADR or approved Requirement — append an `amendments:` entry `{date, by, reason, kind: clarification|scope-change, ref?}` (a scope-change needs `ref` to the owner's answered question or ReviewRecord); ");
    o.push_str("a `status` outside the type's vocabulary is refused");
    if !read_only {
        o.push_str("; pass `by`, `reason`, `commit` and `expect_hash` to a write tool to attribute it, commit just that change and refuse a stale edit");
        if has("log") {
            o.push_str(" (`log` reads the history)");
        }
    }
    o.push_str(".\n\n");
    o.push_str("Id prefixes: ");
    o.push_str(
        &g.ids
            .iter()
            .map(|r| {
                if r.extras.is_empty() {
                    format!("{} {}", r.ty, r.prefix)
                } else {
                    format!("{} {} (also {})", r.ty, r.prefix, r.extras.join(", "))
                }
            })
            .collect::<Vec<_>>()
            .join("; "),
    );
    o.push_str(".\nStatus vocabularies: ");
    o.push_str(
        &g.types
            .iter()
            .filter(|t| !t.statuses.is_empty())
            .map(|t| format!("{} {}", t.ty, t.statuses.join("|")))
            .collect::<Vec<_>>()
            .join("; "),
    );
    o.push_str(".\n");
    if !g.gates.is_empty() || g.validate.len() > 1 {
        o.push_str("Gates: ");
        let mut parts: Vec<String> = g.gates.clone();
        parts.extend(g.validate.iter().skip(1).map(|(c, _)| match c.split_once(" validate ") {
            Some((_, p)) => format!("profile run `validate {p}`"),
            // Not a profile: another command that must exit 0 (`trace-code`, GH #451).
            None => format!("run `{}`", c.split_once(&format!("-m {} ", g.root)).map_or(c.as_str(), |(_, rest)| rest)),
        }));
        o.push_str(&parts.join("; "));
        o.push_str(".\n");
    }
    if !g.policy.is_empty() {
        o.push_str("Project policy (every MCP write is held to it; a refusal names the rule): ");
        o.push_str(&g.policy.join(" "));
        o.push('\n');
    }
    o.push_str("Workflow prompts: `add-requirement-with-test`, `record-test-evidence`, `review-change-set`, `close-planning-item`, `check-variant`.");
    o
}

/// `agent-guide --harness <h>… [--write | --check]`, and `init --harness` (GH #485): the files each harness reads,
/// under `project`.
pub fn run_harnesses(model_root: &Path, elements: &[RawElement], sections: &[String], project: &Path, harnesses: &[String], mode: crate::harness::Mode) -> i32 {
    let g = build(model_root, elements);
    let block = markdown(&g, sections);
    let gen = crate::harness::Gen { block: &block, model_abs: std::fs::canonicalize(model_root).unwrap_or_else(|_| syscribe_model::fsio::lenient_abs(model_root)) };
    crate::harness::run(&gen, &g.root, project, harnesses, mode)
}

/// `agent-guide [--format markdown|json] [--sections a,b] [--write <file> | --check <file>] [--harness <h>… [--write | --check]]`.
/// Returns the process exit code: `0` ok / up to date, `1` usage error, unwritable file, or a stale region.
pub fn cmd_agent_guide(model_root: &Path, elements: &[RawElement], args: &[String]) -> i32 {
    let value = |flag: &str| args.windows(2).find(|w| w[0] == flag).map(|w| w[1].as_str());
    let format = match crate::cliargs::enum_value("agent-guide", args, "--format", &["markdown", "json"], "markdown") {
        Ok(f) => f,
        Err(m) => {
            eprintln!("{m}");
            return 1;
        }
    };
    let sections: Vec<String> = value("--sections")
        .map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    if let Some(bad) = sections.iter().find(|s| !SECTIONS.contains(&s.as_str())) {
        eprintln!(
            "agent-guide: unknown section '{bad}';{} valid sections: {}",
            crate::suggest::did_you_mean(bad, SECTIONS.iter().copied()),
            SECTIONS.join(", ")
        );
        return 1;
    }
    // `--write`/`--check` take a file, except with `--harness`, which names its own files (GH #485).
    let opt = |flag: &str| args.iter().position(|a| a == flag).map(|i| args.get(i + 1).filter(|v| !v.starts_with('-')).map(String::as_str));
    let (write_opt, check_opt) = (opt("--write"), opt("--check"));
    if write_opt.is_some() && check_opt.is_some() {
        eprintln!("agent-guide: --write and --check are mutually exclusive");
        return 1;
    }
    if (write_opt.is_some() || check_opt.is_some()) && format == "json" {
        eprintln!("agent-guide: --write and --check work on the Markdown block; omit --format json");
        return 1;
    }
    let harnesses: Vec<String> = args.windows(2).filter(|w| w[0] == "--harness").map(|w| w[1].clone()).collect();
    if args.last().is_some_and(|a| a == "--harness") {
        eprintln!("agent-guide: --harness expects one of {}", crate::harness::HARNESSES.join(", "));
        return 1;
    }
    if !harnesses.is_empty() {
        if let Some(bad) = harnesses.iter().find(|h| !crate::harness::HARNESSES.contains(&h.as_str())) {
            eprintln!(
                "agent-guide: unknown harness '{bad}';{} supported: {}",
                crate::suggest::did_you_mean(bad, crate::harness::HARNESSES.iter().copied()),
                crate::harness::HARNESSES.join(", ")
            );
            return 1;
        }
        if format == "json" {
            eprintln!("agent-guide: --harness generates files; omit --format json");
            return 1;
        }
        if let Some(Some(f)) = write_opt.or(check_opt) {
            eprintln!("agent-guide: --harness writes and checks its own files; drop '{f}', or name one file with --write <file> / --check <file> without --harness");
            return 1;
        }
        let project = match crate::harness::project_dir(model_root) {
            Ok(p) => p,
            Err(m) => {
                eprintln!("agent-guide: {m}");
                return 1;
            }
        };
        let mode = if write_opt.is_some() {
            crate::harness::Mode::Write
        } else if check_opt.is_some() {
            crate::harness::Mode::Check
        } else {
            crate::harness::Mode::Print
        };
        return run_harnesses(model_root, elements, &sections, &project, &harnesses, mode);
    }
    let (write, check) = match (write_opt, check_opt) {
        (Some(None), _) | (_, Some(None)) => {
            eprintln!("agent-guide: --write and --check expect a file (or pass --harness {} to use its files)", crate::harness::HARNESSES.join("|"));
            return 1;
        }
        (w, c) => (w.flatten(), c.flatten()),
    };
    let g = build(model_root, elements);
    if format == "json" {
        println!("{}", serde_json::to_string_pretty(&json(&g, &sections)).unwrap());
        return 0;
    }
    let block = markdown(&g, &sections);
    // A Claude Code settings.json or a Cursor rule named directly (GH #485): merged or generated by kind.
    if let Some(path) = write.or(check).filter(|p| crate::harness::kind_of(Path::new(p)) != crate::harness::Kind::Region) {
        let gen = crate::harness::Gen { block: &block, model_abs: std::fs::canonicalize(model_root).unwrap_or_else(|_| model_root.to_path_buf()) };
        let p = Path::new(path);
        if check.is_some() {
            return match crate::harness::check(&gen, p) {
                Ok(()) => {
                    println!("{path} is up to date.");
                    0
                }
                Err(m) => {
                    eprintln!("{path}: {m}. Regenerate it with `syscribe -m <root> agent-guide --write {path}`.");
                    1
                }
            };
        }
        let text = match crate::harness::plan(&gen, p) {
            Ok(Some(t)) => t,
            Ok(None) => {
                println!("{path} is already up to date.");
                return 0;
            }
            Err(m) => {
                eprintln!("agent-guide: refusing to write {path}: {m}. Nothing was written.");
                return 1;
            }
        };
        if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
            if let Err(e) = syscribe_model::fsio::create_dir_all(dir) {
                eprintln!("agent-guide: cannot create {}: {e}", dir.display());
                return 1;
            }
        }
        if let Err(e) = syscribe_model::fsio::write(p, text) {
            eprintln!("agent-guide: cannot write {path}: {e}");
            return 1;
        }
        println!("{} {path}.", syscribe_model::fsio::verb("Wrote", "Would write"));
        return 0;
    }
    if let Some(path) = write {
        let existing = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                eprintln!("agent-guide: cannot read {path}: {e}");
                return 1;
            }
        };
        let updated = match splice(&existing, &block) {
            Ok(u) => u,
            Err(m) => {
                eprintln!("agent-guide: {path}: {m}");
                return 1;
            }
        };
        if updated == existing {
            println!("{path} is already up to date.");
            return 0;
        }
        if let Err(e) = syscribe_model::fsio::write(path, updated) {
            eprintln!("agent-guide: cannot write {path}: {e}");
            return 1;
        }
        println!("{} the agent-guide region of {path}.", syscribe_model::fsio::verb("Updated", "Would update"));
        return 0;
    }
    if let Some(path) = check {
        let existing = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("agent-guide: cannot read {path}: {e}");
                return 1;
            }
        };
        let current = match region(&existing) {
            Ok(Some((s, e))) => existing[s..e].to_string(),
            Ok(None) => {
                eprintln!("{path} has no `{BEGIN}` region. Run `syscribe -m <root> agent-guide --write {path}`.");
                return 1;
            }
            Err(m) => {
                eprintln!("agent-guide: {path}: {m}");
                return 1;
            }
        };
        if current.trim_end() == block.trim_end() {
            println!("{path} is up to date.");
            return 0;
        }
        eprintln!("{path}: the agent-guide region is out of date. Regenerate it with `syscribe -m <root> agent-guide --write {path}`.");
        return 1;
    }
    print!("{block}");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_the_guide_names_exists() {
        for ty in ["Requirement", "TestCase", "TestPlan", "ADR", "PlanningItem", "ReviewRecord", "ResidualRisk"] {
            for c in type_commands(ty) {
                assert!(crate::help::is_command(c), "{ty}: `{c}` is not a command");
            }
        }
    }

    #[test]
    fn splice_replaces_only_the_region() {
        let old = format!("# Title\n\nhand written\n\n{BEGIN}\nold\n{END}\n\nmore hand written\n");
        let out = splice(&old, &format!("{BEGIN}\nnew\n{END}\n")).unwrap();
        assert_eq!(out, format!("# Title\n\nhand written\n\n{BEGIN}\nnew\n{END}\n\nmore hand written\n"));
    }

    #[test]
    fn splice_appends_when_there_is_no_region_and_keeps_existing_text() {
        let out = splice("# Title\n", &format!("{BEGIN}\nx\n{END}\n")).unwrap();
        assert!(out.starts_with("# Title\n\n") && out.ends_with(&format!("{END}\n")));
        assert_eq!(splice("", &format!("{BEGIN}\nx\n{END}\n")).unwrap(), format!("{BEGIN}\nx\n{END}\n"));
    }

    #[test]
    fn damaged_markers_are_refused() {
        assert!(splice(&format!("{BEGIN}\nonly begin\n"), "x").is_err());
        assert!(splice(&format!("{END}\n{BEGIN}\n"), "x").is_err());
        assert!(splice(&format!("{BEGIN}\n{END}\n{BEGIN}\n{END}\n"), "x").is_err());
    }
}
