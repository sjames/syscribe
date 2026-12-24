#![deny(warnings)]

mod annotations;
mod budgetcmd;
mod changes;
mod checkstaged;
mod localwrite;
mod nextid;
mod init;
mod designreportcmd;
mod metacmd;
mod audit;
mod aw;
mod baseline;
mod build_config;
mod cliargs;
mod clusters;
mod coanalysis;
mod coverage;
mod covtree;
mod runhist;
mod reqif_import;
mod compliance;
mod exec_cmd;
mod knockout_cmd;
mod reqlint;
mod evidence_cmd;
mod logcmd;
mod mechanisms;
mod cyberrisk;
mod connectivity;
mod diagram_export;
mod docrender;
mod doctemplate;
mod digest;
mod due;
mod discover;
mod export;
mod export_html;
mod generate;
mod fmea_report;
mod heat_cmd;
mod ftsearch;
mod health;
mod help;
mod ingest;
mod lint_docs;
mod bindingtimes;
mod newcmd;
mod paramdiff;
mod moe_measured;
mod params;
mod preview;
mod propagate;
mod residual;
mod sample;
mod linkreview;
mod linktypes;
mod usertypes;
mod lsp;
mod matrix;
mod mcp;
mod fta_cmd;
mod metrics_cmd;
mod mgreport;
mod mv;
mod bcov;
mod impact;
mod impactfiles;
mod tracecode;
mod guard;
mod harness;
mod owners;
mod n2;
mod peercov;
mod peerview;
mod plantuml;
mod query;
mod render;
mod reqif;
mod reviews;
mod safety_case;
mod sbom;
mod svgkit;
mod claim;
mod scaffold;
mod scripting;
mod set;
mod suggest;
mod typehelp;
mod bind;
mod changeimpact;
mod children;
mod context;
mod contract;
mod envmatrix;
mod explain;
mod explainfeature;
mod qset;
mod policy_gate;
mod provenance;
mod questions;
mod steps;
mod workflow_cmd;
mod agentguide;
mod stats;
mod summarize;
mod suspect;
mod overlaycmd;
mod sysml_export;
mod view_render;
mod testplan;
mod textstats;
mod timeline;
mod timing;
mod topics;
mod trace_export;
mod tradestudy;
mod repos;
mod plugins;
mod analysis_cmd;
mod zones;
mod vdepth;
mod spec;

use std::collections::{BTreeMap, HashMap};
use syscribe_model::{
    config::ValidateConfig,
    element::{ElementType, RawElement},
    resolver::{is_adr_id, is_req_id, is_tc_id, Resolver},
    validator,
    walker,
};

// ── helpers ───────────────────────────────────────────────────────────────────

fn is_native_req(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::Requirement))
        && e.frontmatter.id.as_deref().map(is_req_id).unwrap_or(false)
}

fn is_native_tc(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::TestCase))
        && e.frontmatter.id.as_deref().map(is_tc_id).unwrap_or(false)
}

fn is_native_adr(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::ADR))
        && e.frontmatter.id.as_deref().map(is_adr_id).unwrap_or(false)
}

fn is_arch_element(e: &RawElement) -> bool {
    matches!(
        e.frontmatter.element_type,
        Some(ElementType::PartDef) | Some(ElementType::Part)
    )
}

/// REQ-TRS-LINK-004 — render an element reference as a Markdown link to its
/// hosted source URL when `[links]` resolves one, else the plain `label`. The
/// URL is used verbatim (already encoded by REQ-TRS-LINK-001).
fn linked_label(label: &str, e: &RawElement, cfg: &ValidateConfig) -> String {
    match cfg.hosted_url_for(&e.file_path, &e.qualified_name, e.frontmatter.id.as_deref().unwrap_or("")) {
        Some(url) => format!("[{}]({})", label, url),
        None => label.to_string(),
    }
}

/// Count `Scenario:` lines across the doc body.
fn count_gherkin_scenarios(doc: &str) -> usize {
    doc.lines()
        .filter(|l| {
            let t = l.trim();
            t.starts_with("Scenario:") || t.starts_with("Scenario Outline:")
        })
        .count()
}

/// Auto-discover the model root (REQ-TRS-CLI-004): walk upward from the current
/// working directory and return the nearest ancestor that contains a
/// `.syscribe.toml` file. Tooling locator only — it never affects model
/// semantics. `None` when no ancestor carries the marker (callers fall through
/// to the `model` default).
fn discover_model_root() -> Option<String> {
    let cwd = std::env::current_dir().ok()?;
    let mut dir: &std::path::Path = cwd.as_path();
    loop {
        if dir.join(".syscribe.toml").is_file() {
            return Some(dir.to_string_lossy().into_owned());
        }
        dir = dir.parent()?;
    }
}

/// Resolve the `--config` lens for a read-only analysis command (GH #35): returns
/// the element set projected onto the configuration (only elements active per
/// `appliesWhen`), or the full set when `--config` is absent or names a stored
/// `Configuration` in a model with no feature model. Exits 1 on an unresolvable
/// argument, including one that names no stored `Configuration` in a model with
/// no feature model (REQ-TRS-PROJ-001).
fn projected_elements(elems: &[RawElement], config: Option<&str>) -> Vec<RawElement> {
    use syscribe_model::projection::{project, resolve_config_flag, SelectionOutcome};
    match config {
        None => elems.to_vec(),
        Some(c) => match resolve_config_flag(elems, c) {
            SelectionOutcome::Dormant => elems.to_vec(),
            SelectionOutcome::Resolved(sel) => project(elems, &sel),
            SelectionOutcome::Error(m) => {
                eprintln!("Error: {m}");
                std::process::exit(1);
            }
        },
    }
}

/// The `--config` lens for a single-element query command — `trace`, `why`,
/// `who-verifies`, `refs`, `links` (REQ-TRS-PROJ-001, GH #139). Returns the
/// projected element set (see [`projected_elements`], including its exit-1
/// usage errors). When `key` names — by exact qualified name or stable id — an
/// element of the full model that is **inactive** in the configuration, the
/// command cannot answer inside the lens: a message naming the element and the
/// configuration goes to stderr and the process exits 1 (the key is checked
/// against the full model first so the fuzzy fallback can never silently
/// substitute a different, active element). A key that is not an element at
/// all is left to the command's own not-found handling.
fn lensed_for_key(elems: &[RawElement], config: Option<&str>, key: &str) -> Vec<RawElement> {
    let view = projected_elements(elems, config);
    if let Some(c) = config {
        if !key.is_empty() {
            let full = Resolver::new(elems);
            let exact = full.get(elems, key).or_else(|| full.get_by_id(elems, key));
            if let Some(e) = exact {
                if !view.iter().any(|v| v.qualified_name == e.qualified_name) {
                    let named = if e.qualified_name == key {
                        format!("'{key}'")
                    } else {
                        format!("'{key}' ({})", e.qualified_name)
                    };
                    eprintln!(
                        "Error: {named} is not active in configuration '{c}' — its appliesWhen does not hold for that selection"
                    );
                    std::process::exit(1);
                }
            }
        }
    }
    view
}

/// Resolve the `--plan TP-X` lens (REQ-TRS-PLAN-006), composing with the
/// `--config` projection. The plan lens restricts the element set to the plan's
/// in-scope requirements ∪ effective TestCases ∪ their satisfying architecture
/// elements ∪ the plan's Configurations; `--config` then projects onto the
/// variant. Either lens may be absent. Exits 1 on an unresolvable plan id and on
/// an unresolvable configuration. Dormant-safe.
/// `--config <C>` on `compile`, `mutate` and `inject`: run on the model projected onto the Configuration, so feature
/// parameters used in a machine's expressions take its values (GH #311). Returns the other arguments.
fn with_config_lens(args: &[String], elems: &[syscribe_model::element::RawElement]) -> (Vec<String>, Option<Vec<syscribe_model::element::RawElement>>) {
    let Some(i) = args.iter().position(|a| a == "--config") else { return (args.to_vec(), None) };
    let Some(c) = args.get(i + 1) else { return (args.to_vec(), None) };
    let rest: Vec<String> = args.iter().enumerate().filter(|(j, _)| *j != i && *j != i + 1).map(|(_, a)| a.clone()).collect();
    (rest, Some(lensed_elements(elems, None, Some(c.as_str()))))
}

fn lensed_elements(
    elems: &[RawElement],
    plan: Option<&str>,
    config: Option<&str>,
) -> Vec<RawElement> {
    // Apply the plan lens first (it is the coarser scope), then project.
    let scoped: Vec<RawElement> = match plan {
        None => elems.to_vec(),
        Some(tp) => testplan::plan_lens(elems, tp),
    };
    projected_elements(&scoped, config)
}

/// Extract the top-level package name from `file_path`, given a model root prefix.
fn top_level_package(file_path: &str, model_root: &str) -> String {
    // Strip the model root prefix (with trailing slash) and split on '/'
    let rel = file_path
        .strip_prefix(model_root)
        .and_then(|s| s.strip_prefix('/'))
        .unwrap_or(file_path);
    let parts: Vec<&str> = rel.splitn(2, '/').collect();
    if parts.len() == 2 {
        // There is a subdirectory — the first segment is the top-level package.
        parts[0].to_string()
    } else {
        // File is directly in the model root (no subdirectory).
        "(root)".to_string()
    }
}

/// `template <type> [--prefix P]`. The skeleton does not depend on the model; the root is read only
/// for configured `[ids.prefixes]`, so a missing root is fine (GH #438).
fn run_template(model_root: &std::path::Path, subcommand_args: &[String]) {
    // The type is the first argument that is neither `--prefix` nor its value,
    // so `template --prefix SYS Requirement` works too.
    let mut ty = "";
    let mut it = subcommand_args.iter().skip(1);
    while let Some(a) = it.next() {
        if a == "--prefix" || a == "--stereotype" {
            it.next();
        } else if !a.starts_with("--") {
            ty = a.as_str();
            break;
        }
    }
    if ty.is_empty() {
        eprintln!("Usage: syscribe [--model <root>] template <type> [--prefix <id-prefix>] [--stereotype <MetadataDef>]");
        std::process::exit(1);
    }
    let prefix = subcommand_args
        .iter()
        .position(|a| a == "--prefix")
        .and_then(|i| subcommand_args.get(i + 1))
        .map(|s| s.as_str());
    // `--stereotype <Def>` (ADR-SYS-USERTYPE-001 owner decision 2): the skeleton with an application
    // of one of the model's MetadataDefs, its tagged values listed.
    if let Some(def) = subcommand_args.iter().position(|a| a == "--stereotype").and_then(|i| subcommand_args.get(i + 1)) {
        let base = match query::template_for_model(ty, model_root, prefix) {
            Ok(Some(b)) => b,
            Ok(None) => {
                eprintln!("Unknown type '{ty}'. `syscribe template` lists the known types.");
                std::process::exit(1);
            }
            Err(m) => {
                eprintln!("{m}");
                std::process::exit(1);
            }
        };
        let elements = match syscribe_model::walker::walk_model(model_root) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("--stereotype needs the model: {e}");
                std::process::exit(1);
            }
        };
        let canonical = crate::typehelp::resolve_type(ty).map(str::to_string).unwrap_or_else(|| ty.to_string());
        match usertypes::stereotype_template(&elements, &base, &canonical, def) {
            Ok(t) => print!("{t}"),
            Err(m) => {
                eprintln!("{m}");
                std::process::exit(1);
            }
        }
        return;
    }
    query::cmd_template(ty, model_root, prefix);
}

const AGENT_INSTRUCTIONS: &str = include_str!("../../../prompts/create-model.md");
// REQ-TRS-CLI-006: `--agent-instructions magicgrid` teaches MagicGrid modeling.
const MAGICGRID_INSTRUCTIONS: &str = include_str!("../../../prompts/create-magicgrid-model.md");

/// Parse CI severity-gating flags for the `validate` subcommand (issue #3):
///   --deny <CODES>          comma-separated warning codes to treat as gate failures
///   --max-warnings <N>      fail when warnings exceed N
///   --warnings-as-errors    promote every warning to a gate failure
fn parse_gate_options(args: &[String]) -> query::GateOptions {
    let mut gate = query::GateOptions::default();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--summary" {
            gate.summary = true;
        } else if a == "--warnings-as-errors" {
            gate.warnings_as_errors = true;
        } else if a == "--deny" {
            if let Some(val) = args.get(i + 1) {
                for code in val.split(',') {
                    let c = code.trim();
                    if !c.is_empty() {
                        gate.deny.insert(c.to_string());
                    }
                }
                i += 1;
            }
        } else if let Some(val) = a.strip_prefix("--deny=") {
            for code in val.split(',') {
                let c = code.trim();
                if !c.is_empty() {
                    gate.deny.insert(c.to_string());
                }
            }
        } else if a == "--max-warnings" {
            if let Some(val) = args.get(i + 1) {
                match val.parse::<usize>() {
                    Ok(n) => gate.max_warnings = Some(n),
                    Err(_) => {
                        eprintln!("Error: --max-warnings expects a non-negative integer, got '{}'", val);
                        std::process::exit(1);
                    }
                }
                i += 1;
            }
        } else if let Some((flag, val)) = ["--new-since", "--baseline-file", "--write-baseline"].iter().find_map(|f| {
            if a == f {
                args.get(i + 1).map(|v| (*f, v.as_str()))
            } else {
                a.strip_prefix(&format!("{f}=")).map(|v| (*f, v))
            }
        }) {
            match flag {
                "--new-since" => gate.new_since = Some(val.to_string()),
                "--baseline-file" => gate.baseline_file = Some(val.into()),
                _ => gate.write_baseline = Some(val.into()),
            }
            if a == flag {
                i += 1;
            }
        } else if let Some(val) = a.strip_prefix("--max-warnings=") {
            match val.parse::<usize>() {
                Ok(n) => gate.max_warnings = Some(n),
                Err(_) => {
                    eprintln!("Error: --max-warnings expects a non-negative integer, got '{}'", val);
                    std::process::exit(1);
                }
            }
        }
        i += 1;
    }
    gate
}

/// Collect and parse every `--where <pred>` / `--where=<pred>` occurrence (GH #39).
/// Multiple predicates are returned in order and ANDed by the caller. An unparseable
/// predicate prints a usage error to stderr and exits non-zero.
fn parse_where_options(args: &[String]) -> Vec<query::CustomWhere> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let raw = if a == "--where" {
            let v = args.get(i + 1).map(|s| s.as_str());
            i += 1;
            match v {
                Some(v) => Some(v),
                None => {
                    eprintln!("Error: --where expects a predicate (e.g. custom.supplier=Bosch)");
                    std::process::exit(1);
                }
            }
        } else {
            a.strip_prefix("--where=")
        };
        if let Some(raw) = raw {
            match query::parse_custom_where(raw) {
                Ok(p) => out.push(p),
                Err(msg) => {
                    eprintln!("Error: {msg}");
                    std::process::exit(1);
                }
            }
        }
        i += 1;
    }
    out
}

/// REQ-TRS-SCRIPT-005/006 — the `scripts` command family. Returns the process
/// exit code (0 clean, 1 on error/runtime failure, 2 on a tripped gate). Loads
/// the sandboxed script environment lazily; a load failure (e.g. duplicate name)
/// is reported and exits non-zero. Independent of the built-in `validate`.
fn cmd_scripts(
    elems: &[RawElement],
    vcfg: &ValidateConfig,
    sub: &str,
    rest: &[String],
) -> i32 {
    use scripting::{ScriptEnv, ScriptError};

    // `scripts` with no/unknown subcommand → usage.
    match sub {
        "list" | "run" | "validate" => {}
        "" => {
            eprintln!("Usage: syscribe -m <root> scripts <list|run|validate> [...]");
            return 1;
        }
        other => {
            eprintln!("Unknown scripts subcommand: {other}");
            eprintln!("Usage: syscribe -m <root> scripts <list|run|validate> [...]");
            return 1;
        }
    }

    let env = match ScriptEnv::load(vcfg) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("Error loading extension scripts: {}", err.message());
            return 1;
        }
    };

    let json = rest.iter().any(|a| a == "--json");

    match sub {
        "list" => {
            env.list(json);
            0
        }
        "run" => {
            // First non-flag token is the command name.
            let name = rest.iter().find(|a| !a.starts_with("--")).map(|s| s.as_str());
            let name = match name {
                Some(n) => n,
                None => {
                    eprintln!("Usage: syscribe -m <root> scripts run <command> [--json]");
                    return 1;
                }
            };
            match env.run_command(elems, vcfg, name) {
                Ok(out) => {
                    if !out.is_empty() {
                        println!("{out}");
                    }
                    0
                }
                Err(err) => {
                    match err {
                        ScriptError::NotFound(m) | ScriptError::Runtime(m) | ScriptError::Load(m) => {
                            eprintln!("Error: {m}");
                        }
                    }
                    1
                }
            }
        }
        "validate" => {
            let gate = parse_gate_options(rest);
            let (findings, runtime_error) = env.run_checks(elems, vcfg);
            scripts_validate_report(&findings, &gate, runtime_error, json)
        }
        _ => unreachable!(),
    }
}

/// Render `scripts validate` findings and compute the exit code (REQ-TRS-SCRIPT-006).
/// Findings are namespaced `<check>/<code>`; the exit contract mirrors built-in
/// `validate`: 1 on any error-severity finding, 2 on a tripped gate, else 0. A
/// runtime check failure also forces a non-zero (1) exit.
fn scripts_validate_report(
    findings: &[scripting::ScriptFinding],
    gate: &query::GateOptions,
    runtime_error: bool,
    json: bool,
) -> i32 {
    let ns = |f: &scripting::ScriptFinding| format!("{}/{}", f.check, f.code);

    let errors: Vec<&scripting::ScriptFinding> =
        findings.iter().filter(|f| f.severity == "error").collect();
    let warnings: Vec<&scripting::ScriptFinding> =
        findings.iter().filter(|f| f.severity == "warning").collect();
    let infos: Vec<&scripting::ScriptFinding> =
        findings.iter().filter(|f| f.severity == "info").collect();

    // Gate evaluation over the namespaced codes (`<check>/<code>`).
    let denied: Vec<&scripting::ScriptFinding> = if gate.warnings_as_errors {
        warnings.clone()
    } else {
        warnings.iter().filter(|f| gate.deny.contains(&ns(f))).copied().collect()
    };
    let denied_infos: Vec<&scripting::ScriptFinding> =
        infos.iter().filter(|f| gate.deny.contains(&ns(f))).copied().collect();
    let over_max = gate.max_warnings.is_some_and(|m| warnings.len() > m);
    let gate_tripped = !denied.is_empty() || !denied_infos.is_empty() || over_max;

    let exit_code = if !errors.is_empty() || runtime_error {
        1
    } else if gate_tripped {
        2
    } else {
        0
    };

    if json {
        let items: Vec<serde_json::Value> = findings
            .iter()
            .map(|f| {
                serde_json::json!({
                    "code": ns(f),
                    "severity": f.severity,
                    "file": f.file,
                    "message": f.message,
                    "source": f.source,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&items).unwrap());
        return exit_code;
    }

    if findings.is_empty() {
        println!("0 errors, 0 warnings — no extension-check findings.");
        return exit_code;
    }

    println!("| Code | Severity | File | Message | Source |");
    println!("|---|---|---|---|---|");
    for f in findings {
        println!(
            "| {} | {} | {} | {} | {} |",
            ns(f),
            f.severity,
            f.file,
            f.message,
            f.source
        );
    }
    exit_code
}

/// The top-level command registry and router (REQ-TRS-CLI-008). Subcommands are derived
/// from the single embedded help-page list (`help::commands()`) so the router cannot
/// drift from the man pages. Used only to validate the command line and reject unknown
/// commands; each subcommand collects its arguments as trailing values so the existing
/// per-command handlers parse their own flags unchanged. `--help`/`--version`/`spec`/
/// `--agent-instructions` are handled before this router runs and are intentionally not
/// modelled here.
/// First non-flag positional argument, skipping value-taking flags and their values
/// (so `cmd --format json` does not mistake `json` for a positional).
fn first_positional<'a>(args: &'a [String], value_flags: &[&str]) -> Option<&'a str> {
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if value_flags.contains(&a) {
            i += 2;
        } else if a.starts_with("--") {
            i += 1;
        } else {
            return Some(a);
        }
    }
    None
}

/// Remove `--results-as-of <run>` / `--results-as-of=<run>` from the command line; the run id (if any)
/// is returned separately. A flag without a value exits 1.
fn strip_results_as_of(args: Vec<String>) -> (Vec<String>, Option<String>) {
    let mut out = Vec::with_capacity(args.len());
    let mut run = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if a == "--results-as-of" {
            match it.next() {
                Some(v) if !v.starts_with('-') => run = Some(v),
                _ => {
                    eprintln!("--results-as-of needs a run id (a run retained with `ingest-results --run <id>`)");
                    std::process::exit(1);
                }
            }
        } else if let Some(v) = a.strip_prefix("--results-as-of=") {
            run = Some(v.to_string());
        } else {
            out.push(a);
        }
    }
    (out, run)
}

/// The first command-line token after any leading `-m <root>` / `--model <root>` /
/// `--model=<root>` / `-m<root>` model flags — the command name position.
fn first_command_token(args: &[String]) -> Option<&str> {
    let mut i = 1;
    while let Some(a) = args.get(i) {
        if a == "-m" || a == "--model" {
            i += 2;
        } else if a.starts_with("--model=") || (a.starts_with("-m") && !a.starts_with("--")) {
            i += 1;
        } else {
            return Some(a.as_str());
        }
    }
    None
}

/// The `-m`/`--model` value on the command line, if any (REQ-TRS-LINKTYPE-012).
/// Parsed ahead of the normal model resolution because `--agent-instructions`
/// is handled before it; only an explicit flag counts (no env/walk-up discovery),
/// so the bare prompt stays model-independent.
fn agent_instructions_model_root(args: &[String]) -> Option<String> {
    let mut iter = args.iter().skip(1);
    while let Some(a) = iter.next() {
        if a == "-m" || a == "--model" {
            return iter.next().cloned();
        }
        if let Some(v) = a.strip_prefix("--model=") {
            return Some(v.to_string());
        }
        if let Some(v) = a.strip_prefix("-m").filter(|v| !v.is_empty() && !a.starts_with("--")) {
            return Some(v.to_string());
        }
    }
    None
}

fn build_cli() -> clap::Command {
    let mut cmd = clap::Command::new("syscribe")
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .subcommand_required(false)
        .arg_required_else_help(false)
        .allow_external_subcommands(false)
        .arg(
            clap::Arg::new("model")
                .short('m')
                .long("model")
                .num_args(1)
                .global(true),
        )
        // Global flags (GH #443/#444), read by `provenance::extract` before dispatch.
        .arg(clap::Arg::new("dry-run").long("dry-run").num_args(0).global(true))
        .arg(clap::Arg::new("commit").long("commit").num_args(0).global(true))
        .arg(clap::Arg::new("as-human").long("as-human").num_args(0).global(true))
        .arg(clap::Arg::new("by").long("by").num_args(1).global(true))
        .arg(clap::Arg::new("reason").long("reason").num_args(1).global(true))
        .arg(clap::Arg::new("expect-hash").long("expect-hash").num_args(1).global(true));
    for (name, about) in help::commands() {
        cmd = cmd.subcommand(
            clap::Command::new(name).about(about).arg(
                clap::Arg::new("args")
                    .num_args(0..)
                    .trailing_var_arg(true)
                    .allow_hyphen_values(true),
            ),
        );
    }
    cmd
}

/// Heading of the default Markdown validation report (REQ-TRS-OUT-001, GH #174):
/// `<Name> Validation Report` from the model root package's `name:` (the root
/// `_index.md`, qualified name `""`), else the neutral `Model Validation Report`.
fn report_title(elems: &[RawElement]) -> String {
    elems
        .iter()
        .find(|e| e.qualified_name.is_empty())
        .and_then(|e| e.frontmatter.name.as_deref())
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map_or_else(|| "Model Validation Report".to_string(), |n| format!("{n} Validation Report"))
}

fn main() {
    // FMI plant co-simulation (REQ-TRS-FMI-001): present only in a build with `--features fmi`.
    #[cfg(feature = "fmi")]
    syscribe_fmi::register();
    // Restore the default SIGPIPE disposition. Rust ignores SIGPIPE at startup, so
    // writing to a pipe whose reader has closed early — `syscribe --help | head`,
    // `... | grep -q`, `... | less` quit early — turns into an EPIPE that makes
    // println! panic ("failed printing to stdout", exit 101). Resetting to SIG_DFL
    // makes the process exit quietly on a broken pipe like a normal Unix tool.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    // `--results-as-of <run>` is a global option like `-m` (GH #258): taken out before anything else
    // looks at the command line, wherever it appears.
    let (args, results_as_of) = strip_results_as_of(std::env::args().collect());

    // REQ-TRS-CLI-007: version reporting. `--version`, `-V`, or the `version`
    // subcommand print "syscribe <semver>" to stdout and exit 0, handled before any
    // model resolution so they work from any directory with no model present.
    // A model flag before `version` (`-m <root> version`) is skipped (GH #133).
    if args.iter().skip(1).any(|a| a == "--version" || a == "-V")
        || first_command_token(&args) == Some("version")
    {
        println!("syscribe {}", syscribe_model::build_info::FULL_VERSION);
        return;
    }

    // GH #413/#414: the machine contract needs no model, so it is handled before one is resolved.
    if let Some(c @ ("schema" | "capabilities")) = first_command_token(&args) {
        let at = args.iter().position(|a| a == c).unwrap_or(1);
        let rest = &args[at + 1..];
        let model = agent_instructions_model_root(&args);
        let code = if c == "schema" { contract::cmd_schema(rest) } else { contract::cmd_capabilities(rest, model.as_deref().map(std::path::Path::new)) };
        std::process::exit(code);
    }

    // REQ-TRS-CLI-006: `--agent-instructions [topic]`. No topic (or `general`) →
    // the general modeling prompt; `magicgrid` → the MagicGrid modeling prompt; an
    // unknown topic exits non-zero. The token after the flag is a topic only when it
    // is not itself an option.
    if let Some(pos) = args.iter().position(|a| a == "--agent-instructions") {
        let topic = args.get(pos + 1).map(|s| s.as_str()).filter(|t| !t.starts_with('-'));
        match topic {
            None | Some("general") => {
                print!("{}", AGENT_INSTRUCTIONS);
                // REQ-TRS-LINKTYPE-012 — with an explicit `-m <root>` whose
                // `.syscribe.toml` declares link types, append the project's
                // vocabulary so the agent never has to guess a `links:` key.
                if let Some(root) = agent_instructions_model_root(&args) {
                    let reg = syscribe_model::link_types::LinkTypeRegistry::load(std::path::Path::new(&root));
                    if let Some(section) = syscribe_model::link_types::agent_instructions_section(&reg) {
                        print!("{}", section);
                    }
                    // REQ-TRS-BT-005 — likewise a refined binding-time vocabulary.
                    let bt = syscribe_model::binding_time::BindingTimeVocab::load(std::path::Path::new(&root));
                    if let Some(section) = bt.agent_instructions_section() {
                        print!("{}", section);
                    }
                    // REQ-TRS-USERTYPE-006 — and the declared project element types.
                    let ut = syscribe_model::user_types::UserTypeRegistry::load(std::path::Path::new(&root));
                    if let Some(section) = syscribe_model::user_types::agent_instructions_section(&ut) {
                        print!("\n{}", section);
                    }
                }
            }
            Some("magicgrid") => print!("{}", MAGICGRID_INSTRUCTIONS),
            Some(other) => {
                eprintln!(
                    "Unknown --agent-instructions topic '{}'. Available topics: magicgrid (or omit for the general modeling prompt).",
                    other
                );
                std::process::exit(2);
            }
        }
        return;
    }

    // Detailed help (REQ-TRS-CLI-005), handled before model resolution so it
    // works without a model directory.
    //   syscribe help [<command>]
    //   syscribe <command> --help | -h   (also `spec --help`, etc.)
    if args.iter().skip(1).any(|a| a == "--help" || a == "-h") {
        match args.iter().skip(1).find(|a| help::is_command(a)) {
            Some(cmd) => print!("{}", help::page(cmd).unwrap_or("")),
            None => query::print_help(), // bare `--help` → command index
        }
        return;
    }
    if args.get(1).map(|a| a == "help").unwrap_or(false) {
        help::cmd_help(args.get(2..).unwrap_or(&[]));
        return;
    }

    if args.get(1).map(|a| a == "explain").unwrap_or(false) {
        match args.get(2) {
            Some(code) => std::process::exit(explain::cmd_explain(code)),
            None => {
                eprintln!("Usage: syscribe explain <code>");
                std::process::exit(1);
            }
        }
    }

    if args.get(1).map(|a| a == "spec").unwrap_or(false) {
        let section = args.get(2).map(|s| s.as_str()).unwrap_or("toc");
        spec::cmd_spec(section);
        return;
    }

    let top_help = args.get(1).map(|a| a == "--help" || a == "-h").unwrap_or(false);
    if top_help || args.len() == 1 {
        query::print_help();
        return;
    }

    // REQ-TRS-CLI-008: validate the command line through the clap registry before any
    // model work, so an unknown command is rejected with a clear error + non-zero exit
    // from any directory. `--help`/`-h`/`help`/`--version`/`version`/`--agent-instructions`/
    // `spec` are all handled above, so clap only sees real commands here. clap is used
    // for validation/rejection only — the matched values are discarded and the existing
    // hand-rolled dispatch below runs unchanged (per-command flags pass through as
    // trailing args).
    if let Err(e) = build_cli().try_get_matches_from(&args) {
        // An unknown command lists the three nearest with their purpose (GH #439), instead of
        // clap's single "similar subcommand" tip. The exit status is unchanged.
        if e.kind() == clap::error::ErrorKind::InvalidSubcommand {
            let word = args.iter().skip(1).find(|a| !a.starts_with('-') && !help::is_command(a) && !std::path::Path::new(a).exists());
            if let Some(word) = word {
                eprintln!("error: unrecognized command '{word}'{}", help::unknown_hint(word));
                std::process::exit(e.exit_code());
            }
        }
        e.exit();
    }

    // `eval` is model-free and takes an arbitrary expression, which may begin with `-m…` (`-max(1, 2)`):
    // dispatch it before the `-m` short-flag stripping below ever sees its arguments. An optional
    // `-m <root>` / `--model <root>` / `--model=<root>` / `-m<root>` may precede the command.
    {
        let mut at = 1;
        while let Some(a) = args.get(at) {
            if a == "-m" || a == "--model" {
                at += 2;
            } else if a.starts_with("--model=") || (a.starts_with("-m") && a.len() > 2) {
                at += 1;
            } else {
                break;
            }
        }
        if args.get(at).map(String::as_str) == Some("eval") {
            std::process::exit(exec_cmd::cmd_eval(&args[at + 1..]));
        }
    }

    // Strip --model <path> or --model=<path> from args; collect remaining args.
    let mut remaining: Vec<String> = Vec::new();
    let mut model_flag: Option<String> = None;
    {
        let mut iter = args[1..].iter();
        while let Some(a) = iter.next() {
            if a == "--model" || a == "-m" {
                model_flag = iter.next().cloned();
            } else if let Some(val) = a.strip_prefix("--model=") {
                model_flag = Some(val.to_string());
            } else if let Some(val) = a.strip_prefix("-m") {
                // POSIX short-flag concatenation: -mPATH (no space)
                if !val.is_empty() {
                    model_flag = Some(val.to_string());
                } else {
                    // bare "-m" already caught above; this branch is unreachable
                    model_flag = iter.next().cloned();
                }
            } else {
                remaining.push(a.clone());
            }
        }
    }

    // Priority (REQ-TRS-CLI-004): --model flag > SYSCRIBE_MODEL env > walk-up to
    // the nearest ancestor `.syscribe.toml` > the literal "model" default.
    // `init` creates a model, so only an explicit `-m` (never the environment or discovery) names it.
    let explicit_model = model_flag.clone();
    let model_root_arg = model_flag
        .or_else(|| std::env::var("SYSCRIBE_MODEL").ok())
        .or_else(discover_model_root)
        .unwrap_or_else(|| "model".to_string());

    // Global flags (GH #443/#444): `--dry-run`, `--by`, `--reason`, `--commit`, `--expect-hash`.
    let (remaining, globals) = provenance::extract(remaining);
    syscribe_model::fsio::set_dry_run(globals.dry_run);
    if let Err(m) = provenance::init(globals) {
        eprintln!("Error: {m}");
        std::process::exit(1);
    }
    let subcommand_args: &[String] = &remaining;
    if let Err(m) = provenance::check_supported(subcommand_args.first().map(String::as_str)) {
        eprintln!("Error: {m}");
        std::process::exit(1);
    }
    // A long-lived server (`mcp`, `lsp`) never records: it would accumulate every path it ever wrote.
    if !matches!(subcommand_args.first().map(String::as_str), Some("mcp" | "lsp")) {
        syscribe_model::fsio::enable_recording();
    }

    // Model-free commands: re-check after -m stripping so `syscribe -m <root> spec`
    // and `syscribe -m <root> help` work even when the model flag precedes the subcommand.
    match subcommand_args.first().map(String::as_str) {
        Some("spec") => {
            let section = subcommand_args.get(1).map(String::as_str).unwrap_or("toc");
            spec::cmd_spec(section);
            return;
        }
        Some("explain") => match subcommand_args.get(1) {
            Some(code) => std::process::exit(explain::cmd_explain(code)),
            None => {
                eprintln!("Usage: syscribe explain <code>");
                std::process::exit(1);
            }
        },
        Some("help") => {
            help::set_model_root(std::path::Path::new(&model_root_arg));
            help::cmd_help(subcommand_args.get(1..).unwrap_or(&[]));
            return;
        }
        _ => {}
    }

    // `guard` (GH #485) reads only `.syscribe.toml` and runs as a pre-tool hook, so it is answered before any
    // model work; it checks its own options, because in hook mode a usage error must fail closed (exit 2).
    if subcommand_args.first().map(String::as_str) == Some("guard") {
        std::process::exit(guard::cmd_guard(std::path::Path::new(&model_root_arg), subcommand_args.get(1..).unwrap_or(&[])));
    }

    // REQ-TRS-CLI-009 / GH #133: reject an unknown option (or a value-taking option
    // with no value) on the checked commands before any model work, so the usage
    // error is the same with or without a valid model directory.
    if let Some(cmd) = subcommand_args.first() {
        cliargs::or_exit(cliargs::check_known_options(cmd, &subcommand_args[1..]));
    }

    // `init` (GH #576) starts a model, so it runs before any model is looked for.
    if subcommand_args.first().map(String::as_str) == Some("init") {
        std::process::exit(init::cmd_init(&subcommand_args[1..], explicit_model.as_deref()));
    }

    let model_root = std::path::Path::new(&model_root_arg);
    let model_root_str = model_root.to_string_lossy().into_owned();

    // `template` needs no model: with no model directory it still prints the skeleton.
    if subcommand_args.first().map(String::as_str) == Some("template") && !model_root.is_dir() {
        run_template(model_root, &subcommand_args);
        return;
    }
    if !model_root.exists() {
        eprintln!("Error: model path does not exist: {}", model_root_str);
        std::process::exit(1);
    }
    if !model_root.is_dir() {
        eprintln!("Error: model path is not a directory: {}", model_root_str);
        std::process::exit(1);
    }

    // GH #496: a model that declares `[syscribe] minVersion` is refused by an older syscribe, for every
    // command (including `mcp` and `lsp`), before anything reads it.
    if let Err(m) = syscribe_model::min_version::check(model_root, syscribe_model::build_info::FULL_VERSION) {
        eprintln!("Error: {m}");
        std::process::exit(1);
    }

    // The derived safety diagrams read `[cyber]` and the results sidecar from here.
    syscribe_model::vis::derive::context::set_model_root(model_root);

    // `mcp` and `lsp` each own model loading (they build a long-lived, reloadable
    // store), so dispatch them before the eager `walk_model` below to avoid loading
    // the model twice.
    if results_as_of.is_some() && matches!(subcommand_args.first().map(String::as_str), Some("mcp") | Some("lsp") | Some("ingest-results")) {
        eprintln!("--results-as-of does not apply to `{}`.", subcommand_args[0]);
        std::process::exit(1);
    }
    // `check-staged` decides from `git` alone whether there is anything to check, so a commit that
    // stages no model file never pays for loading the model (GH #445).
    if subcommand_args.first().map(String::as_str) == Some("check-staged") {
        std::process::exit(checkstaged::cmd_check_staged(model_root, subcommand_args.get(1..).unwrap_or(&[])));
    }
    if subcommand_args.first().map(String::as_str) == Some("mcp") && subcommand_args.iter().any(|a| a == "--print-instructions") {
        // The text a client receives in `initialize`, for pasting into other agent configuration.
        let read_only = subcommand_args.iter().any(|a| a == "--read-only");
        let elems = match walker::walk_model(model_root) {
            Ok(e) => e,
            Err(err) => {
                eprintln!("Error walking model: {err}");
                std::process::exit(1);
            }
        };
        let _ = ValidateConfig::with_model_root(model_root);
        let profile = mcp::profile_from_args(subcommand_args, model_root).unwrap_or_else(|m| {
            eprintln!("{m}");
            std::process::exit(1);
        });
        println!("{}", mcp::instructions_for(&agentguide::build(model_root, &elems), read_only, &profile));
        return;
    }
    if subcommand_args.first().map(String::as_str) == Some("mcp") {
        let read_only = subcommand_args.iter().any(|a| a == "--read-only");
        let watch = !subcommand_args.iter().any(|a| a == "--no-watch");
        // `--tools <spec>` / `[mcp] tools` (ADR-SYS-MCP-003): an unknown name in the flag ends start-up.
        let profile = mcp::profile_from_args(subcommand_args, model_root).unwrap_or_else(|m| {
            eprintln!("{m}");
            std::process::exit(1);
        });
        if let Err(e) = mcp::cmd_mcp(model_root, read_only, watch, profile) {
            eprintln!("Error: mcp server failed: {e}");
            std::process::exit(1);
        }
        return;
    }
    if subcommand_args.first().map(String::as_str) == Some("lsp") {
        if let Err(e) = lsp::cmd_lsp(model_root) {
            eprintln!("Error: lsp server failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    let elems = match walker::walk_model(model_root) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("Error walking model: {}", err);
            std::process::exit(1);
        }
    };

    // ADR-SYS-OVERLAY-001 point 6: the base files of `importedFrom:` packages are read-only to every writer of
    // this process (a no-op for a model without one).
    syscribe_model::overlay::install_guard(model_root, &elems);

    // GH #611: an execution that meets a feature-parameter placeholder it could not substitute says whether a
    // `--config` is missing (naming the model's Configurations) instead of a parse error at the braces.
    if matches!(
        subcommand_args.first().map(String::as_str),
        Some("simulate" | "mutate" | "knockout" | "requirement-coverage" | "exec-coverage" | "inject" | "compile")
    ) {
        let configured = subcommand_args.iter().any(|a| a == "--config" || a == "--all-configs");
        syscribe_model::placeholders::set_exec_config(&elems, configured);
    }

    // Validation config rooted at the model directory so on-disk references
    // (e.g. `sourceFile:`) resolve correctly per spec §11.12.
    let mut vcfg = ValidateConfig::with_model_root(model_root);
    // ADR-SYS-REPO-001: the `repoImports:` mounts, so the read queries resolve a mount path
    // (`<package>::<as>::X`) and show a peer element under it. Empty without `[repos]`; the
    // validator recomputes them from whatever element set it validates.
    syscribe_model::peer_view::install_mounts(&mut vcfg, &elems);
    // `--results-as-of <run>` (GH #258): evaluate evidence against a retained run, not the latest sidecar.
    if let Some(run) = &results_as_of {
        if let Err(e) = runhist::set_as_of(model_root, run) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        vcfg.results = runhist::as_of().cloned();
    }
    // `--config C` on an evidence-reading command judges the evidence as C sees it (GH #258): the
    // global results overlaid with C's own. `diff` names two configurations and `ingest-results`
    // *writes* one, so neither takes the lens.
    let results_failures = subcommand_args.first().map(String::as_str) == Some("results") && subcommand_args.get(1).map(String::as_str) == Some("failures");
    if results_failures || matches!(
        subcommand_args.first().map(String::as_str),
        Some("validate" | "audit" | "trace" | "why" | "who-verifies" | "safety-case" | "coverage" | "matrix" | "testplan" | "verification-depth" | "stats" | "digest" | "trace-export" | "hara" | "due")
    ) {
        if let Some(key) = subcommand_args.windows(2).find(|w| w[0] == "--config").and_then(|w| runhist::config_key(&elems, &w[1])) {
            // With `[results] transfer` on, the lens also carries the evidence other Configurations transfer to it
            // (ADR-SYS-EVXFER-001).
            vcfg.results = runhist::install_lens(&key, vcfg.results.take(), &elems, &vcfg.transfer);
        }
    }

    provenance::set_context(model_root, subcommand_args);
    if let Err(m) = policy_gate::init(model_root, subcommand_args.first().map(String::as_str).unwrap_or(""), subcommand_args.get(1..).unwrap_or(&[])) {
        eprintln!("Refusing: {m}");
        std::process::exit(1);
    }
    // ── Subcommand dispatch ───────────────────────────────────────────────────
    // `report` (and a bare invocation with no subcommand) fall through to the default
    // full validation report below (REQ-TRS-CLI-008).
    if let Some(subcmd) = subcommand_args.first().map(|s| s.as_str()).filter(|s| *s != "report") {
        let resolver = Resolver::new(&elems);
        // subcommand_args[0] = subcommand, subcommand_args[1] = key, subcommand_args[2] = scope, …
        let key = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
        match subcmd {
            "show" => {
                // ADR-SYS-REPO-001 §6: a reference that resolves only in a peer shows that element.
                if let Some(pe) = peerview::peer_lookup(&elems, &resolver, &vcfg, key) {
                    peerview::show(&elems, &resolver, &vcfg, &pe);
                    return;
                }
                // Build a validation result with the MagicGrid index active so the
                // `actorIn` reverse index is available to surface (REQ-TRS-MG-002).
                let mut show_cfg = vcfg.clone();
                show_cfg.magicgrid = true;
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let show_related = !rest.iter().any(|a| a == "--no-related");
                // `--config <C>` (GH #601, REQ-TRS-VARVAL-005 #show): the element as projected onto C — its gated
                // entries reduced to C's, bound values and placeholders substituted. `contentHash` stays the base file's.
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let key = first_positional(rest, &["--config"]).unwrap_or("");
                // `--json` (GH #612, REQ-TRS-BT-044 #json): the element as MCP `get_element` with detail returns it, with
                // `entryBindings` under `--config`.
                let json = rest.iter().any(|a| a == "--json");
                match config {
                    Some(c) => {
                        let view = lensed_for_key(&elems, Some(c), key);
                        let vres = Resolver::new(&view);
                        if json {
                            query::show_json(&view, &vres, &elems, key, Some(c));
                            return;
                        }
                        let result = validator::validate_with_config(&view, &show_cfg);
                        query::cmd_show(&view, &vres, &result, &show_cfg, key, show_related, Some((c, &elems)));
                    }
                    None => {
                        if json {
                            query::show_json(&elems, &resolver, &elems, key, None);
                            return;
                        }
                        let result = validator::validate_with_config(&elems, &show_cfg);
                        query::cmd_show(&elems, &resolver, &result, &show_cfg, key, show_related, None);
                    }
                }
            }
            "ls" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let wheres = parse_where_options(rest);
                // `ls` takes an optional positional parent that is not a flag/flag-value.
                let parent = if key.starts_with("--") || key == "--where" { "" } else { key };
                query::cmd_ls(&elems, parent, &wheres);
            }
            "tree" => {
                query::cmd_tree(&elems, key);
            }
            "find" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let wheres = parse_where_options(rest);
                if key.is_empty() || key.starts_with("--") {
                    eprintln!("Usage: syscribe --model <root> find <pattern> [--where custom.<key>[op<val>]]");
                    std::process::exit(1);
                }
                query::cmd_find(&elems, &vcfg, key, &wheres);
            }
            "extref" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> extref <external-reference> [--json]");
                    std::process::exit(1);
                }
                let json = subcommand_args.iter().any(|a| a == "--json");
                if !query::cmd_extref(&elems, key, json) {
                    std::process::exit(1);
                }
            }
            "links" => {
                // --config lens (REQ-TRS-PROJ-001, GH #139).
                let config = subcommand_args.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let view = lensed_for_key(&elems, config, key);
                let view_resolver = Resolver::new(&view);
                match peerview::peer_lookup(&view, &view_resolver, &vcfg, key) {
                    Some(pe) => peerview::links(&view, &view_resolver, &vcfg, &pe),
                    None => query::cmd_links(&view, &view_resolver, &vcfg, key),
                }
            }
            "follow" => {
                // REQ-TRS-LINKTYPE-007 — traverse one named link. Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = linktypes::cmd_follow(&elems, &resolver, &vcfg, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "budgets" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = budgetcmd::cmd_budgets(&elems, model_root, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "design-report" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = designreportcmd::cmd_design_report(&elems, model_root, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "meta" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = metacmd::cmd_meta(&elems, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "link-types" => {
                // REQ-TRS-LINKTYPE-008 — the declared link-type vocabulary. Read-only.
                let json = subcommand_args.iter().any(|a| a == "--json");
                linktypes::cmd_link_types(&elems, &vcfg.link_types, json);
            }
            "params" => {
                // REQ-TRS-BT-023..030 — the late-bound parameter file. Read-only on the model.
                let code = params::cmd_params(&elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "residual" => {
                // REQ-TRS-BT-016 — what a Configuration leaves open. Read-only.
                let json = subcommand_args.iter().any(|a| a == "--json");
                let Some(conf) = subcommand_args.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str()) else {
                    eprintln!("Usage: syscribe -m <root> residual --config <Configuration> [--json]");
                    std::process::exit(2);
                };
                let code = residual::cmd_residual(&elems, conf, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "sample" => {
                // GH #620, ADR-SYS-SAMPLE-001 — t-wise interaction coverage and proposals. Writes only with --write.
                let code = sample::cmd_sample(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "binding-times" => {
                // REQ-TRS-BT-005 — the effective binding-time vocabulary. Read-only.
                let json = subcommand_args.iter().any(|a| a == "--json");
                bindingtimes::cmd_binding_times(&vcfg.binding_times, json);
            }
            "sysml" => {
                // REQ-TRS-SYSMLV2-031 — SysMLv2 submodel inspection. Read-only.
                let json = subcommand_args.iter().any(|a| a == "--json");
                linktypes::cmd_sysml(&elems, json);
            }
            "view" => {
                // GH #205 — materialise a View: the elements its `expose:` selects.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                // GH #531: `--config` projects the model the view is evaluated in.
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let view = projected_elements(&elems, config);
                let vres = Resolver::new(&view);
                let code = view_render::cmd_view(&elems, &view, &vres, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "export-sysml" => {
                // REQ-TRS-SYSMLV2-037 — one-way SysML v2 textual export. Read-only on the model.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = sysml_export::cmd_export_sysml(&elems, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "connectivity" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = connectivity::cmd_connectivity(&elems, &resolver, &vcfg, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "refs" => {
                // --config lens (REQ-TRS-PROJ-001, GH #139).
                let config = subcommand_args.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                // `refs Elem.attr [--json]` (GH #452): uses and copies of one attribute value.
                let json = subcommand_args.iter().any(|a| a == "--json");
                // Under a lens the start-element check applies to the element part.
                let lens_key = match key.split_once('.') {
                    Some((elem_part, _)) if config.is_some() && resolver.resolve_ref(&elems, key).is_none() => elem_part,
                    _ => key,
                };
                let view = lensed_for_key(&elems, config, lens_key);
                let vres = Resolver::new(&view);
                if !query::refs_value(&view, &vres, model_root, key, json, &elems, config) {
                    if json {
                        eprintln!("refs --json is supported for an attribute value reference (`refs <Elem>.<attr> --json`); `{key}` is not one");
                        std::process::exit(1);
                    }
                    query::cmd_refs(&view, &vres, key);
                    // GH #530: a feature parameter's uses in the external documents.
                    docrender::print_parameter_uses(&view, model_root.as_ref(), key);
                }
            }
            "plantuml" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let puml_cfg = syscribe_model::config::load_plantuml_config(model_root);
                plantuml::cmd_plantuml(&elems, rest, &puml_cfg, model_root);
            }
            "diagram" => {
                // `diagram export <qname> --format plantuml|mermaid|svg [--out <file>]`
                // (REQ-TRS-VIS-009/010) — the one diagram subcommand after ADR-SYS-VIS-001.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = diagram_export::cmd_diagram(&elems, &resolver, model_root, &vcfg, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "doc" => {
                // GH #532: Document elements — `doc list`, `doc build <Document> [--check]`.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = doctemplate::cmd_doc(&elems, &vcfg, model_root.as_ref(), rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "render" if subcommand_args.iter().any(|a| a == "--template") => {
                // GH #532: a template rendered with the model as its data.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let view = projected_elements(&elems, config);
                let code = doctemplate::cmd_render_template(&elems, view, &vcfg, model_root.as_ref(), rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "render" => {
                if key.is_empty() {
                    eprintln!("{}", docrender::USAGE);
                    std::process::exit(1);
                }
                // GH #530: a file that is not a Diagram element is an external document whose value
                // references are replaced; the Diagram form is unchanged.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                if docrender::is_document_call(&elems, key, rest) {
                    let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                    let view = projected_elements(&elems, config);
                    let code = docrender::cmd_render_document(&elems, &view, model_root.as_ref(), rest);
                    if code != 0 {
                        std::process::exit(code);
                    }
                } else {
                    render::cmd_render(&elems, &resolver, key, &vcfg);
                }
            }
            "validate" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let file_filter = rest.windows(2)
                    .find(|w| w[0] == "--file")
                    .map(|w| w[1].as_str());
                let gate = parse_gate_options(rest);
                // Named severity profile (issue #18): load `[profiles.<name>]` from
                // <model_root>/.syscribe.toml. An undefined name (or missing file) is
                // a usage error → exit 1.
                let profile_name = rest.windows(2)
                    .find(|w| w[0] == "--profile")
                    .map(|w| w[1].as_str());
                let profile = if let Some(name) = profile_name {
                    let profiles = syscribe_model::config::load_profiles(model_root);
                    match profiles.get(name) {
                        Some(p) => Some(p.clone()),
                        None => {
                            eprintln!(
                                "Error: profile '{}' is not defined in {}/.syscribe.toml",
                                name,
                                model_root.display()
                            );
                            std::process::exit(1);
                        }
                    }
                } else {
                    None
                };
                let profile_ref = profile.as_ref();
                // Ad-hoc results ingest for this run (does not write the sidecar).
                let results_file = rest.windows(2)
                    .find(|w| w[0] == "--results")
                    .map(|w| w[1].as_str());
                let mut vcfg_run = vcfg.clone();
                // REQ-TRS-MG-*: a magicgrid-enabled profile (`magicgrid = true`)
                // turns on the gated MagicGrid validation pass for this run.
                vcfg_run.magicgrid = profile_ref.is_some_and(|p| p.magicgrid);
                // GH #439: opt-in workflow hints (I910–I912).
                vcfg_run.hints = rest.iter().any(|a| a == "--hints");
                // ADR-SYS-RECUR-001 D6: the agenda codes (W780–W783, I780, I781, W943) only as of an explicit date;
                // without --as-of validate reads no clock.
                if let Some(v) = rest.windows(2).find(|w| w[0] == "--as-of").map(|w| w[1].as_str()) {
                    match syscribe_model::recurrence::parse_as_of(v) {
                        Ok(d) => vcfg_run.as_of = Some(d),
                        Err(m) => cliargs::usage_exit(&format!("validate: --as-of {m}")),
                    }
                }
                if let Some(rf) = results_file {
                    let inferred = if rf.ends_with(".xml") { "junit" } else { "cargo-json" };
                    let fmt = cliargs::or_exit(cliargs::enum_value(
                        "validate",
                        rest,
                        "--format",
                        &["cargo-json", "junit", "session-log"],
                        inferred,
                    ));
                    // An unreadable/unparseable results file is a usage error, not a
                    // run silently without results (GH #133); parse_file says why.
                    match ingest::parse_file(fmt, rf) {
                        Some(data) => vcfg_run.results = Some(data),
                        None => cliargs::usage_exit(&format!(
                            "validate: cannot use --results '{rf}' (format {fmt})"
                        )),
                    }
                }
                // Opt-in: enable the .syscribe.toml download hook for remote sourceFiles.
                if rest.iter().any(|a| a == "--fetch-remote") {
                    vcfg_run.remote_hook =
                        syscribe_model::remote::RemoteHook::load(model_root);
                    if vcfg_run.remote_hook.is_none() {
                        eprintln!("--fetch-remote: no [remote] download hook configured in .syscribe.toml");
                    }
                }
                // `--deny-meta <Def.key=value>` / `[gates] deny_meta` (REQ-TRS-META-051): a stereotype condition
                // that must not hold. A hit lists the elements and trips the gate (exit 2) once the report is out.
                let mut meta_conds: Vec<String> = syscribe_model::tagged_values::load_gate_conditions(model_root);
                meta_conds.extend(rest.windows(2).filter(|w| w[0] == "--deny-meta").map(|w| w[1].clone()));
                let meta_hits = match query::meta_gate_hits(&elems, elems.iter(), &meta_conds) {
                    Ok(h) => h,
                    Err(m) => {
                        eprintln!("Error: {m}");
                        std::process::exit(1);
                    }
                };
                if !meta_hits.is_empty() {
                    let lines: Vec<String> = meta_hits.iter().map(|(c, q)| format!("deny-meta {c}: {q}")).collect();
                    if json {
                        eprintln!("{}", lines.join("\n"));
                    } else {
                        println!("Metadata gate tripped ({} element(s)):\n{}\n", meta_hits.len(), lines.join("\n"));
                    }
                }
                // `[[gates.coverage]]` (REQ-TRS-META-053): a threshold for the requirements a stereotype selector chooses.
                let cov_lines = match covtree::coverage_gates(&elems, &vcfg_run, model_root) {
                    Ok(l) => l,
                    Err(m) => {
                        eprintln!("Error: {m}");
                        std::process::exit(1);
                    }
                };
                if !cov_lines.is_empty() {
                    if json {
                        eprintln!("{}", cov_lines.join("\n"));
                    } else {
                        println!("Coverage gate tripped ({}):\n{}\n", cov_lines.len(), cov_lines.join("\n"));
                    }
                }
                let meta_tripped = !meta_hits.is_empty() || !cov_lines.is_empty();
                // Configuration lens: --all-configs gate, or --config <C> projection.
                let all_configs = rest.iter().any(|a| a == "--all-configs");
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                // Every mode honours the same gate, --profile and --file (issue #126);
                // a usage error exits 1 — exit 2 is reserved for a tripped gate.
                if all_configs {
                    query::cmd_validate_all_configs(&elems, &vcfg_run, &gate, profile_ref, file_filter, json);
                } else if let Some(c) = config {
                    match syscribe_model::projection::resolve_config_flag(&elems, c) {
                        syscribe_model::projection::SelectionOutcome::Dormant => {
                            query::cmd_validate(&elems, &vcfg_run, &gate, profile_ref, file_filter, json)
                        }
                        syscribe_model::projection::SelectionOutcome::Resolved(sel) => {
                            query::cmd_validate_projected(&elems, &vcfg_run, &gate, profile_ref, file_filter, json, &sel)
                        }
                        syscribe_model::projection::SelectionOutcome::Error(m) => {
                            eprintln!("Error: {m}");
                            std::process::exit(1);
                        }
                    }
                } else {
                    query::cmd_validate(&elems, &vcfg_run, &gate, profile_ref, file_filter, json);
                }
                // validate itself exits 1 on errors and 2 on its own tripped gate; reaching here means it was clean.
                if meta_tripped {
                    std::process::exit(2);
                }
            }
            "diff" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let all = rest.iter().any(|a| a == "--all");
                let cfgs: Vec<&str> = rest
                    .windows(2)
                    .filter(|w| w[0] == "--config")
                    .map(|w| w[1].as_str())
                    .collect();
                if cfgs.len() != 2 {
                    eprintln!("Usage: syscribe --model <root> diff --config <A> --config <B> [--all] [--json]");
                    std::process::exit(1);
                }
                query::cmd_diff(&elems, cfgs[0], cfgs[1], json, all);
            }
            "audit" => {
                // Read-only safety-readiness dashboard (GH #15 / REQ-TRS-OUT-013).
                // Reuses validate_with_config, the matrix coverage computation and
                // the issue-#18 profile loader/promotion. Exit 0 PASS · 2 FAIL.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let profile_name = rest
                    .windows(2)
                    .find(|w| w[0] == "--profile")
                    .map(|w| w[1].as_str());
                let profile = if let Some(name) = profile_name {
                    let profiles = syscribe_model::config::load_profiles(model_root);
                    match profiles.get(name) {
                        Some(p) => Some(p.clone()),
                        None => {
                            eprintln!(
                                "Error: profile '{}' is not defined in {}/.syscribe.toml",
                                name,
                                model_root.display()
                            );
                            std::process::exit(1);
                        }
                    }
                } else {
                    None
                };
                // Configuration lens (GH #35): project the dashboard onto a variant.
                // Plan lens (GH #40): `--plan TP-X` validates the FULL model and counts
                // only findings whose element is in the plan's scope (no escaping-ref
                // artifacts); the sections are scoped to the plan but resolve refs
                // against the full model. The two lenses compose.
                let all_configs = rest.iter().any(|a| a == "--all-configs");
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let plan = rest.windows(2).find(|w| w[0] == "--plan").map(|w| w[1].as_str());
                let plan_scope: Option<std::collections::HashSet<String>> = plan.map(|tp| {
                    // plan_lens exits 1 on an unknown plan id.
                    testplan::plan_lens(&elems, tp)
                        .iter()
                        .map(|e| e.file_path.clone())
                        .collect()
                });
                let ps = plan_scope.as_ref();
                // REQ-TRS-MG-*: a magicgrid-enabled profile turns on the gated pass.
                let mut vcfg_audit = vcfg.clone();
                vcfg_audit.magicgrid = profile.as_ref().is_some_and(|p| p.magicgrid);
                let vcfg = &vcfg_audit;
                let code = if all_configs {
                    audit::cmd_audit_all_configs(&elems, vcfg, profile.as_ref(), json)
                } else if let Some(c) = config {
                    match syscribe_model::projection::resolve_config_flag(&elems, c) {
                        syscribe_model::projection::SelectionOutcome::Dormant => {
                            audit::cmd_audit(&elems, vcfg, model_root, profile.as_ref(), None, ps, json)
                        }
                        syscribe_model::projection::SelectionOutcome::Resolved(sel) => {
                            audit::cmd_audit(&elems, vcfg, model_root, profile.as_ref(), Some(&sel), ps, json)
                        }
                        syscribe_model::projection::SelectionOutcome::Error(m) => {
                            eprintln!("Error: {m}");
                            std::process::exit(1);
                        }
                    }
                } else {
                    audit::cmd_audit(&elems, vcfg, model_root, profile.as_ref(), None, ps, json)
                };
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "stats" => {
                // Read-only corpus-shape digest (REQ-TRS-OUT-021). Reuses
                // coverage_summary, the validator reverse indices, the --where
                // predicate and the --config projection lens. Exit 0 · 1 on usage.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let group_by = rest.windows(2).find(|w| w[0] == "--group-by").map(|w| w[1].as_str());
                let status = rest.windows(2).find(|w| w[0] == "--status").map(|w| w[1].as_str());
                let tag = rest.windows(2).find(|w| w[0] == "--tag").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let top_n = cliargs::or_exit(cliargs::usize_value("stats", rest, "--package-top-n"));
                let wheres = parse_where_options(rest);
                let opts = stats::StatsOptions {
                    group_by,
                    wheres: &wheres,
                    status,
                    tag,
                    package_top_n: top_n,
                    repos: rest.iter().any(|a| a == "--repos"),
                };
                let code = stats::cmd_stats(&elems, &vcfg, config, &opts, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "coverage" => {
                // Coverage roll-up through the derivation tree (GH #252). Read-only. Exit 0 · 1 usage/unresolved.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                // Bare `coverage [--json]`: the model-wide summary (GH #456), the MCP `coverage` document.
                if rest.iter().all(|a| a == "--json") {
                    let result = syscribe_model::validator::validate_with_config(&elems, &vcfg);
                    let cov = syscribe_model::link_types::coverage_view(&elems, &vcfg.link_types);
                    let results = runhist::load_results(model_root);
                    let code = coverage::cmd_coverage_summary(&cov, &result, results.as_ref(), !rest.is_empty());
                    if code != 0 {
                        std::process::exit(code);
                    }
                    return;
                }
                // `coverage --repos [--json]` (GH #543, REQ-TRS-REPO-010): the summary over the composed view, adding the
                // peer requirements local elements reference, judged by local evidence only.
                if rest.iter().any(|a| a == "--repos") && rest.iter().all(|a| a == "--json" || a == "--repos") {
                    let composed = peercov::compose(&elems, &vcfg);
                    let result = syscribe_model::validator::validate_with_config(&composed.elements, &vcfg);
                    let cov = syscribe_model::link_types::coverage_view(&composed.elements, &vcfg.link_types);
                    let results = runhist::load_results(model_root);
                    let code = coverage::cmd_coverage_summary_composed(&cov, &result, results.as_ref(), rest.iter().any(|a| a == "--json"), &composed);
                    if code != 0 {
                        std::process::exit(code);
                    }
                    return;
                }
                if rest.iter().any(|a| a == "--repos") {
                    eprintln!("--repos applies to the bare `coverage [--json]` summary only");
                    std::process::exit(1);
                }
                if rest.first().map(|s| s.as_str()) != Some("tree") {
                    eprintln!("Usage: syscribe --model <root> coverage [--json] | coverage tree <req> [--plan <TP>] [--config <id>] [--json]");
                    std::process::exit(1);
                }
                let rest = &rest[1..];
                let json = rest.iter().any(|a| a == "--json");
                let Some(root) = first_positional(rest, &["--plan", "--config"]) else {
                    eprintln!("Usage: syscribe --model <root> coverage tree <req> [--plan <TP>] [--config <id>] [--json]");
                    std::process::exit(1);
                };
                // --plan / --config lenses (REQ-TRS-COVPLAN-001), composed as for `matrix`.
                let plan = rest.windows(2).find(|w| w[0] == "--plan").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let lens = [plan.map(|p| format!("plan {p}")), config.map(|c| format!("configuration {c}"))].into_iter().flatten().collect::<Vec<_>>().join(", ");
                let view = if plan.is_some() || config.is_some() { lensed_elements(&elems, plan, config) } else { elems.clone() };
                let result = syscribe_model::validator::validate_with_config(&view, &vcfg);
                let results = runhist::load_results(model_root);
                let code = covtree::cmd_coverage_tree(&view, &result, results.as_ref(), &syscribe_model::config::CoveragePolicy::load(model_root), root, &lens, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "digest" => {
                // Token-budgeted, one-line-per-requirement bulk view (REQ-TRS-OUT-022).
                // Reuses the stats scoping + coverage 'verified' notion. Exit 0 · 1 usage.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let status = rest.windows(2).find(|w| w[0] == "--status").map(|w| w[1].as_str());
                let tag = rest.windows(2).find(|w| w[0] == "--tag").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let limit = cliargs::or_exit(cliargs::usize_value("digest", rest, "--limit"));
                let offset = cliargs::or_exit(cliargs::usize_value("digest", rest, "--offset"));
                let wheres = parse_where_options(rest);
                let opts = digest::DigestOptions { wheres: &wheres, status, tag, limit, offset };
                let code = digest::cmd_digest(&elems, config, &opts, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "search-text" => {
                // Ranked full-text (BM25) over normative text (REQ-TRS-SEARCH-001).
                // Exit 0 · 1 on empty query or unresolvable --config.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let type_filter = rest.windows(2).find(|w| w[0] == "--type").map(|w| w[1].as_str());
                let status = rest.windows(2).find(|w| w[0] == "--status").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let limit = cliargs::or_exit(cliargs::usize_value("search-text", rest, "--limit")).unwrap_or(10);
                // Query = first positional token (skipping value-taking flags/their values).
                let query = first_positional(rest, &["--type", "--status", "--config", "--limit"]).unwrap_or("");
                let code = ftsearch::cmd_search_text(&elems, query, type_filter, status, config, limit, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "summarize" => {
                // Hierarchical extractive content digest + content-hash cache
                // (REQ-TRS-OUT-023). Exit 0 · 1 on unresolvable --scope/--config.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let no_cache = rest.iter().any(|a| a == "--no-cache");
                let scope = rest.windows(2).find(|w| w[0] == "--scope").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let depth = cliargs::or_exit(cliargs::usize_value("summarize", rest, "--depth"));
                let code = summarize::cmd_summarize(&elems, model_root, scope, depth, no_cache, config, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "topics" => {
                // Per-package TF-IDF distinctive keywords (REQ-TRS-SEARCH-002).
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let type_filter = rest.windows(2).find(|w| w[0] == "--type").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let top = cliargs::or_exit(cliargs::usize_value("topics", rest, "--top")).unwrap_or(10);
                let code = topics::cmd_topics(&elems, type_filter, top, config, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "clusters" => {
                // TF-IDF cosine k-means topical clustering (REQ-TRS-SEARCH-003).
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let type_filter = rest.windows(2).find(|w| w[0] == "--type").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let k = cliargs::or_exit(cliargs::usize_value("clusters", rest, "--k")).unwrap_or(8);
                let code = clusters::cmd_clusters(&elems, type_filter, k, config, json);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "ingest-results" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let format = rest.windows(2)
                    .find(|w| w[0] == "--format")
                    .map(|w| w[1].as_str());
                // The results file is the first positional arg (not a flag/flag-value).
                let mut file: Option<&str> = None;
                let mut i = 0;
                while i < rest.len() {
                    if rest[i] == "--format" || rest[i] == "--run" || rest[i] == "--config" || rest[i] == "--environment" || rest[i] == "--build-commit" || rest[i] == "--operator" || rest[i] == "--artefact" || rest[i] == "--utc-offset" || rest[i] == "--unit" || rest[i] == "--unit-of" || rest[i] == "--lot" || rest[i] == "--condition" { i += 2; continue; }
                    if rest[i].starts_with("--") { i += 1; continue; }
                    file = Some(rest[i].as_str());
                    break;
                }
                if let Some(r) = rest.windows(2).find(|w| w[0] == "--run").map(|w| w[1].as_str()) {
                    if r.is_empty() || r.starts_with('-') {
                        eprintln!("ingest-results: --run needs a run id that is not empty and does not start with '-' (got '{r}')");
                        std::process::exit(1);
                    }
                }
                match file {
                    Some(f) => {
                        let val = |name: &str| rest.windows(2).find(|w| w[0] == name).map(|w| w[1].as_str());
                        let opts = ingest::RecordOpts {
                            replace: rest.iter().any(|a| a == "--replace"),
                            strict: rest.iter().any(|a| a == "--strict"),
                            environment: val("--environment"),
                            build_commit: val("--build-commit"),
                            operator: val("--operator"),
                            utc_offset: val("--utc-offset"),
                            artefacts: rest.windows(2).filter(|w| w[0] == "--artefact").map(|w| w[1].as_str()).collect(),
                            unit: val("--unit"),
                            unit_of: val("--unit-of"),
                            lot: val("--lot"),
                            conditions: rest.windows(2).filter(|w| w[0] == "--condition").map(|w| w[1].as_str()).collect(),
                        };
                        ingest::cmd_ingest_results(model_root, format, f, val("--run"), val("--config"), &opts, &elems)
                    }
                    None => {
                        eprintln!("Usage: syscribe --model <root> ingest-results [--format cargo-json|junit|session-log|records] [--run <run-id>] [--config <CONF-id>] [--replace] [--strict] [--environment <TE-id>] [--build-commit <sha>] [--operator <name>] [--artefact <file>]... [--unit <id> [--unit-of <PartDef>] [--lot <lot>]] [--condition <axis>=<point>]... [--utc-offset <Z|+HH:MM>] <file>");
                        std::process::exit(1);
                    }
                }
            }
            "simulate" => {
                // State-machine interpreter (GH #279). Read-only. Exit 0 · 1 usage · 2 run error.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let lens = |cfg: Option<&str>| lensed_elements(&elems, None, cfg);
                let code = exec_cmd::cmd_simulate(&elems, rest, &lens, &model_root);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "mutate" => {
                // Mutation analysis of state-machine scenarios (GH #282). Read-only. Exit 0 · 1 usage · 2 gate.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let (rest, projected) = with_config_lens(rest, &elems);
                let elems = projected.as_deref().unwrap_or(&elems);
                let code = exec_cmd::cmd_mutate(elems, &rest, &model_root);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "knockout" => {
                // Knockout screens for design values (GH #585, ADR-SYS-KNOCKOUT-001). Read-only except --record.
                // Exit 0 · 1 usage or an unreadable record · 2 below --min-score.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = knockout_cmd::cmd_knockout(&elems, rest, &model_root);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "requirement-coverage" | "exec-coverage" => {
                // Executable evidence per requirement / per architecture element (GH #344, #333). Read-only. Exit 0 · 1 usage · 2 gate.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let lens = |cfg: Option<&str>| lensed_elements(&elems, None, cfg);
                let code = if subcommand_args[0] == "exec-coverage" { evidence_cmd::cmd_exec_coverage(&elems, rest, &lens, &model_root) } else { evidence_cmd::cmd_requirement_coverage(&elems, rest, &lens, &model_root, &vcfg) };
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "inject" => {
                // Fault-injection campaign over a composite's @invariant scenarios (GH #306). Read-only. Exit 0 · 1 usage · 2 defeated.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].clone());
                let (rest, projected) = with_config_lens(rest, &elems);
                let elems = projected.as_deref().unwrap_or(&elems);
                let code = exec_cmd::cmd_inject(elems, &rest, &model_root, config.as_deref());
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "export-scxml" => {
                // SCXML export of a state machine (GH #283). Read-only. Exit 0 · 1 usage · 2 diagnostics.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = exec_cmd::cmd_export_scxml(&elems, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "compile" => {
                // State-machine IR (GH #278). Read-only. Exit 0 · 1 usage · 2 lowering diagnostics.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let (rest, projected) = with_config_lens(rest, &elems);
                let elems = projected.as_deref().unwrap_or(&elems);
                let code = exec_cmd::cmd_compile(elems, &rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "constraints" => {
                // Parametric constraint checking (GH #274). Read-only. Exit 0 · 1 usage · 2 a check failed.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let lens = |cfg: Option<&str>| lensed_elements(&elems, None, cfg);
                let code = exec_cmd::cmd_constraints(&elems, rest, &lens);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "mechanisms" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = mechanisms::cmd_mechanisms(&elems, rest.iter().any(|a| a == "--json"), rest.iter().any(|a| a == "--uncovered"));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "compliance" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let val = |k: &str| rest.windows(2).find(|w| w[0] == k).map(|w| w[1].as_str());
                let view = projected_elements(&elems, val("--config"));
                let code = compliance::cmd_compliance(
                    model_root,
                    &view,
                    val("--standard"),
                    rest.iter().any(|a| a == "--json"),
                    rest.iter().any(|a| a == "--fail-on-missing"),
                );
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "import-reqif" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let val = |k: &str| rest.windows(2).find(|w| w[0] == k).map(|w| w[1].as_str());
                let usage = "Usage: syscribe --model <root> import-reqif <file.reqif> [--into <package>] [--id-prefix <PFX>] [--class <reqClass>] [--domain <reqDomain>] [--update] [--prune] [--dry-run]\n       syscribe --model <root> import-reqif --adopt <package> [--label <label>] [--dry-run]";
                if let Some(package) = val("--adopt") {
                    // ADR-SYS-OVERLAY-001 point 10: the one-time switch of an existing import to base files + overlays.
                    if first_positional(rest, &["--adopt", "--label", "--into", "--id-prefix", "--class", "--domain"]).is_some() || ["--into", "--id-prefix", "--class", "--domain", "--update", "--prune"].iter().any(|f| rest.iter().any(|a| a == f)) {
                        eprintln!("import-reqif: --adopt takes a package and optionally --label and --dry-run, not a ReqIF file or import options\n{usage}");
                        std::process::exit(1);
                    }
                    let opts = reqif_import::AdoptOptions { package, label: val("--label").unwrap_or("reqif"), dry_run: rest.iter().any(|a| a == "--dry-run") };
                    let code = reqif_import::cmd_adopt(model_root, &elems, &opts);
                    if code != 0 {
                        std::process::exit(code);
                    }
                } else {
                    if val("--label").is_some() {
                        eprintln!("import-reqif: --label applies only with --adopt\n{usage}");
                        std::process::exit(1);
                    }
                    let Some(file) = first_positional(rest, &["--into", "--id-prefix", "--class", "--domain"]) else {
                        eprintln!("{usage}");
                        std::process::exit(1);
                    };
                    let opts = reqif_import::ImportOptions {
                        file,
                        into: val("--into").unwrap_or("Requirements"),
                        id_prefix: val("--id-prefix").unwrap_or("REQ-IMP"),
                        req_class: val("--class").unwrap_or("stakeholder"),
                        req_domain: val("--domain").unwrap_or("system"),
                        update: rest.iter().any(|a| a == "--update"),
                        dry_run: rest.iter().any(|a| a == "--dry-run"),
                        prune: rest.iter().any(|a| a == "--prune"),
                    };
                    let code = reqif_import::cmd_import_reqif(model_root, &elems, &opts);
                    if code != 0 {
                        std::process::exit(code);
                    }
                }
            }
            "results" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let code = runhist::cmd_results(model_root, &elems, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "export" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let ndjson = rest.iter().any(|a| a == "--ndjson");
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                // GH #529: `--resolved` adds bodies, effective parameter values, reverse links and build identity.
                let resolved = rest.iter().any(|a| a == "--resolved").then(|| export::Resolved { model_root: model_root.as_ref(), full: &elems, config });
                match config {
                    None => export::cmd_export(&elems, &vcfg, ndjson, resolved.as_ref()),
                    Some(c) => match syscribe_model::projection::resolve_config_flag(&elems, c) {
                        syscribe_model::projection::SelectionOutcome::Dormant => {
                            export::cmd_export(&elems, &vcfg, ndjson, resolved.as_ref())
                        }
                        syscribe_model::projection::SelectionOutcome::Resolved(sel) => {
                            let view = syscribe_model::projection::project(&elems, &sel);
                            export::cmd_export(&view, &vcfg, ndjson, resolved.as_ref());
                        }
                        syscribe_model::projection::SelectionOutcome::Error(m) => {
                            eprintln!("{m}");
                            std::process::exit(1);
                        }
                    },
                }
            }
            "export-html" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                export_html::cmd_export_html(&elems, &resolver, &vcfg, &syscribe_model::cyber_config::CyberConfig::load(model_root), rest);
            }
            "trace-export" => {
                // ADR-SYS-TREX-001 / REQ-TRS-TREX-004 — the single-document
                // traceability export. Read-only; `--config` mirrors `export`.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                trace_export::cmd_trace_export(model_root, &elems, &vcfg, rest);
            }
            "types" => {
                // ADR-SYS-USERTYPE-001 — the inventory, plus the declared element types and `types migrate`.
                let code = usertypes::cmd_types(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "untyped" => {
                query::cmd_untyped(&elems);
            }
            "list" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> list <type> [scope] [--tag <t>]... [--config <c>] [--feature <F>] [--status <s>] [--sil <v>] [--priority <level>[,<level>]] [--json]");
                    eprintln!("       --tag may be repeated; all tags must be present (AND)");
                    std::process::exit(1);
                }
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let tags: Vec<&str> = rest
                    .windows(2)
                    .filter(|w| w[0] == "--tag")
                    .map(|w| w[1].as_str())
                    .collect();
                let config = rest
                    .windows(2)
                    .find(|w| w[0] == "--config")
                    .map(|w| w[1].as_str());
                let feature = rest
                    .windows(2)
                    .find(|w| w[0] == "--feature")
                    .map(|w| w[1].as_str());
                // Repeatable (all must hold); each value is a comma list (any) with `!` negation (GH #376).
                let metadata: Vec<&str> = rest
                    .windows(2)
                    .filter(|w| w[0] == "--metadata")
                    .map(|w| w[1].as_str())
                    .collect();
                let unknown = query::unknown_metadata_names(&elems, &metadata);
                if !unknown.is_empty() {
                    eprintln!("Error: --metadata names no MetadataDef in the model: {}", unknown.join(", "));
                    std::process::exit(1);
                }
                let status = rest
                    .windows(2)
                    .find(|w| w[0] == "--status")
                    .map(|w| w[1].as_str());
                let sil = rest
                    .windows(2)
                    .find(|w| w[0] == "--sil")
                    .map(|w| w[1].as_str());
                let has_wcet = rest.iter().any(|a| a == "--has-wcet");
                let open_questions = rest.iter().any(|a| a == "--open-questions");
                // `--priority <level>[,<level>]` (GH #622, REQ-TRS-PLANITEM-014): a PlanningItem's own priority.
                let mut priority: Vec<syscribe_model::priority::Level> = Vec::new();
                for w in rest.windows(2).filter(|w| w[0] == "--priority") {
                    for v in w[1].split(',').map(str::trim).filter(|v| !v.is_empty()) {
                        match syscribe_model::priority::Level::parse(v) {
                            Some(l) => priority.push(l),
                            None => {
                                let hint = syscribe_model::priority::suggestion(v).map(|s| format!(" (did you mean '{s}'?)")).unwrap_or_default();
                                eprintln!("Error: --priority '{v}' is not one of {}{hint}", syscribe_model::priority::LEVELS.join(", "));
                                std::process::exit(1);
                            }
                        }
                    }
                }
                let json = rest.iter().any(|a| a == "--json");
                // `--repos` (REQ-TRS-REPO-004): add the peer elements of the type, tagged with their repo.
                let peers = rest.iter().any(|a| a == "--repos").then_some(&vcfg);
                let wheres = parse_where_options(rest);
                // `--rate-status <s>` (GH #343): fault-tree events and FMEA rows whose `rateStatus` is s
                let rate_status = rest.windows(2).find(|w| w[0] == "--rate-status").map(|w| w[1].clone());
                let elems: Vec<syscribe_model::element::RawElement> = match &rate_status {
                    None => elems.clone(),
                    Some(rs) => elems
                        .iter()
                        .filter(|e| {
                            !matches!(e.frontmatter.element_type, Some(syscribe_model::element::ElementType::FaultTreeEvent) | Some(syscribe_model::element::ElementType::FMEAEntry))
                                || match e.frontmatter.rate_status.as_deref() {
                                    Some(s) => s == rs,
                                    // `none`: a rate with no status, not an event with no rate at all
                                    None => rs == "none" && e.frontmatter.failure_rate.is_some(),
                                }
                        })
                        .cloned()
                        .collect(),
                };
                // scope = first positional argument that is not a flag or flag
                // value. Two-arg flags consume their value so it is not mistaken
                // for the positional scope.
                let mut scope = "";
                let mut i = 0;
                while i < rest.len() {
                    if matches!(
                        rest[i].as_str(),
                        "--tag" | "--config" | "--feature" | "--metadata" | "--status" | "--sil"
                            | "--where" | "--rate-status" | "--priority"
                    ) {
                        i += 2;
                        continue;
                    }
                    if rest[i].starts_with("--") {
                        i += 1;
                        continue;
                    }
                    scope = rest[i].as_str();
                    break;
                }
                match config {
                    None => query::cmd_list(&elems, key, scope, &tags, feature, &metadata, status, sil, has_wcet, open_questions, &wheres, json, peers, &vcfg, &priority),
                    Some(c) => match syscribe_model::projection::resolve_config_flag(&elems, c) {
                        syscribe_model::projection::SelectionOutcome::Dormant => {
                            query::cmd_list(&elems, key, scope, &tags, feature, &metadata, status, sil, has_wcet, open_questions, &wheres, json, peers, &vcfg, &priority)
                        }
                        syscribe_model::projection::SelectionOutcome::Resolved(sel) => {
                            let view = syscribe_model::projection::project(&elems, &sel);
                            query::cmd_list(&view, key, scope, &tags, feature, &metadata, status, sil, has_wcet, open_questions, &wheres, json, peers, &vcfg, &priority);
                        }
                        syscribe_model::projection::SelectionOutcome::Error(m) => {
                            eprintln!("{m}");
                            std::process::exit(1);
                        }
                    },
                }
            }
            "matrix" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                // REQ-TRS-MG-006: `matrix --allocations` is an Allocation source ×
                // target matrix mode, distinct from the Requirement × Configuration grid.
                // `--repos` (GH #543) adds peer requirement rows to the Requirement × Configuration grid only.
                let repos = rest.iter().any(|a| a == "--repos");
                if repos {
                    if let Some(m) = ["--allocations", "--rollup", "--features", "--by"].iter().find(|m| rest.iter().any(|a| a == *m)) {
                        eprintln!("--repos applies to the Requirement × Configuration grid only, not to {m}");
                        std::process::exit(1);
                    }
                }
                if rest.iter().any(|a| a == "--allocations") {
                    mgreport::cmd_matrix_allocations(&elems, json);
                    return;
                }
                let gaps_only = rest.iter().any(|a| a == "--gaps-only");
                let linked_only = rest.iter().any(|a| a == "--linked-only");
                let tag = rest
                    .windows(2)
                    .find(|w| w[0] == "--tag")
                    .map(|w| w[1].as_str());
                let status = rest
                    .windows(2)
                    .find(|w| w[0] == "--status")
                    .map(|w| w[1].as_str());
                // `--select 'Def where <expr>'` (repeatable, ANDed): keep the requirements a stereotype selector matches
                // (REQ-TRS-META-024).
                let mut selectors = Vec::new();
                for w in rest.windows(2).filter(|w| w[0] == "--select") {
                    match syscribe_model::tagged_values::parse_selector(&serde_yaml::Value::String(w[1].clone())) {
                        Ok(sel) => selectors.push(sel),
                        Err(m) => {
                            eprintln!("Error: --select '{}': {m}", w[1]);
                            std::process::exit(1);
                        }
                    }
                }
                matrix::set_select(selectors);
                // `--stage S` (REQ-TRS-BT-035): the grid as it can be known at binding stage S.
                let stage = match rest.windows(2).find(|w| w[0] == "--stage").map(|w| w[1].as_str()) {
                    None => None,
                    Some(name) => match syscribe_model::binding_time::BindingTime::parse(name) {
                        Some(bt) => Some(bt),
                        None => {
                            eprintln!("Unknown stage '{name}'; the vocabulary is: {}", syscribe_model::binding_time::active().names_hint());
                            std::process::exit(2);
                        }
                    },
                };
                matrix::set_stage(stage);
                let plan = rest.windows(2).find(|w| w[0] == "--plan").map(|w| w[1].as_str());
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                // --plan lens (REQ-TRS-PLAN-006), composing with --config.
                let mut view = lensed_elements(&elems, plan, config);
                // matrix is a Requirement × Configuration grid; when --config names
                // a single stored Configuration, reduce the columns to just that
                // variant (projection alone keeps every Configuration element, so
                // the grid would otherwise still show every column — GH #38 review).
                if let Some(c) = config {
                    if let Some(keep) = elems.iter().find(|e| {
                        matches!(e.frontmatter.element_type, Some(ElementType::Configuration))
                            && (e.frontmatter.id.as_deref() == Some(c) || e.qualified_name == c)
                    }) {
                        let keep_qn = keep.qualified_name.clone();
                        view.retain(|e| {
                            !matches!(e.frontmatter.element_type, Some(ElementType::Configuration))
                                || e.qualified_name == keep_qn
                        });
                    }
                }
                if repos {
                    let composed = peercov::compose(&view, &vcfg);
                    matrix::set_peer_rows(composed.tags_by_display_id());
                    view = composed.elements;
                }
                if rest.iter().any(|a| a == "--rollup") {
                    let result = syscribe_model::validator::validate_with_config(&view, &vcfg);
                    let results = runhist::load_results(model_root);
                    let code = covtree::cmd_rollup(&view, &result, results.as_ref(), &syscribe_model::config::CoveragePolicy::load(model_root), tag, status, json);
                    if code != 0 {
                        std::process::exit(code);
                    }
                } else if rest.iter().any(|a| a == "--features") {
                    matrix::cmd_matrix_features(&view, json);
                } else if let Some(by) = rest.windows(2).find(|w| w[0] == "--by").map(|w| w[1].as_str()) {
                    if by != "environment" {
                        eprintln!("Unknown --by '{by}'; the only grouping is: environment");
                        std::process::exit(2);
                    }
                    let results = runhist::load_results(model_root);
                    envmatrix::cmd_env_matrix(&view, results.as_ref(), model_root, &envmatrix::Options { status, tag, gaps_only }, json);
                } else {
                    // Surface executed-evidence by default when a sidecar exists
                    // (issue #21); absent results, behaves exactly as before.
                    let results = runhist::load_results(model_root);
                    matrix::cmd_matrix(
                        &view,
                        json,
                        tag,
                        status,
                        gaps_only,
                        results.as_ref(),
                        linked_only,
                    );
                }
            }
            "magicgrid" => {
                // REQ-TRS-MG-003: read-only B/W/S × 1-4 grid report over mg_cell.
                // REQ-TRS-MG-013: `--audit` rolls up the gated MagicGrid findings,
                // a readiness summary, and a PASS/FAIL verdict (exit 0/2).
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                if rest.iter().any(|a| a == "--audit") {
                    let mut vcfg_audit = vcfg.clone();
                    vcfg_audit.magicgrid = true;
                    let result =
                        syscribe_model::validator::validate_with_config(&elems, &vcfg_audit);
                    std::process::exit(mgreport::cmd_magicgrid_audit(&elems, &result, json));
                }
                // REQ-TRS-MG-016: `--svg [-o <file>]` renders the grid as a standalone
                // SVG, usable as a Diagram element's companion.
                if rest.iter().any(|a| a == "--svg") {
                    let out_file = rest
                        .windows(2)
                        .find(|w| w[0] == "-o" || w[0] == "--output")
                        .map(|w| w[1].as_str());
                    mgreport::cmd_magicgrid_svg(&elems, out_file);
                } else {
                    mgreport::cmd_magicgrid(&elems, json);
                }
            }
            "trade-study" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let results_specs: Vec<String> = rest.windows(2).filter(|w| w[0] == "--results").map(|w| w[1].clone()).collect();
                let run_id: Option<&str> = rest.windows(2).find(|w| w[0] == "--run").map(|w| w[1].as_str());
                if tradestudy::has_trade_studies(&elems) {
                    if !results_specs.is_empty() || run_id.is_some() {
                        cliargs::usage_exit("trade-study: --results and --run apply to the MagicGrid MoE trade study, not to TradeStudy elements");
                    }
                    // §15 (GH #63): general-purpose TradeStudy elements take precedence.
                    let filter = rest.iter().find(|a| !a.starts_with("--")).map(|s| s.as_str());
                    tradestudy::cmd_trade_study(&elems, filter, json);
                } else {
                    // REQ-TRS-MG-007: MoE-weighted trade study scoring Configurations.
                    let config_filter: Vec<String> = rest
                        .windows(2)
                        .filter(|w| w[0] == "--config")
                        .map(|w| w[1].clone())
                        .collect();
                    // A MoE that names a recorded measurement reads the verdict sidecar (GH #467).
                    let results = syscribe_model::results::ResultsData::load_sidecar(model_root);
                    // `--run <id>`: a retained run's records (GH #471). An unknown id is a usage error, like `results diff`.
                    let run = run_id.map(|id| match syscribe_model::run_history::RunHistory::load(model_root).and_then(|h| h.load_run(model_root, id).map(|r| (h, r))) {
                        Ok((_, Some(run))) => run,
                        Ok((h, None)) => {
                            let known: Vec<&str> = h.runs.iter().map(|r| r.run.as_str()).collect();
                            cliargs::usage_exit(&format!("trade-study: no run '{id}' is retained{}", if known.is_empty() { " (none is: ingest one with `ingest-results --run <id> ...`)".to_string() } else { format!(" (retained: {})", known.join(", ")) }))
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            std::process::exit(1);
                        }
                    });
                    mgreport::cmd_trade_study(&elems, json, &config_filter, results.as_ref(), &results_specs, run.as_ref());
                }
            }
            "co-analysis" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let view = projected_elements(&elems, config);
                coanalysis::cmd_coanalysis(&view, json);
            }
            "metrics" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let view = projected_elements(&elems, config);
                let code = metrics_cmd::cmd_metrics(&view, json, rest.iter().any(|a| a == "--sensitivity"), std::path::Path::new(&model_root));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "cyber-risk" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let view = projected_elements(&elems, config);
                let cfg = syscribe_model::cyber_config::CyberConfig::load(model_root);
                if let Some(f) = analysis_cmd::format_arg(rest) {
                    if !analysis_cmd::is_graph_format(f) && !["md", "html", "json"].contains(&f) {
                        let all: Vec<&str> = ["md", "html", "json"].into_iter().chain(analysis_cmd::GRAPH_FORMATS.iter().copied()).collect();
                        cliargs::usage_exit(&format!("cyber-risk: invalid value '{f}' for --format; valid values: {}", all.join(", ")));
                    }
                }
                if let Some(fmt) = analysis_cmd::format_arg(rest).filter(|f| analysis_cmd::is_graph_format(f)) {
                    // GH #223: the threat graph (threat, damage, asset, goal, control) with risk tones.
                    let code = analysis_cmd::cmd_model_graph("cyber-risk", syscribe_model::vis::DiagramKind::ThreatGraph, &view, &cfg, None, fmt);
                    if code != 0 {
                        std::process::exit(code);
                    }
                } else if let Some(fmt) = heat_cmd::parse_format("cyber-risk", rest) {
                    heat_cmd::cyber_heat(&view, &cfg, fmt);
                } else {
                    cyberrisk::cmd_cyber_risk(&view, &cfg, json);
                }
            }
            "safety-case" => {
                // GSN safety-argument tree (issue #20). Read-only; reuses Resolver
                // and the issue-#21 results sidecar for TestCase verdicts.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let no_implicit = rest.iter().any(|a| a == "--no-implicit");
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                // `--format text|json|dot|mermaid` (GH #223); `--json` stays the JSON shorthand.
                let format = match rest.windows(2).find(|w| w[0] == "--format") {
                    Some(w) => match safety_case::Format::parse(&w[1]) {
                        Some(f) => f,
                        None => {
                            eprintln!(
                                "Error: invalid value '{}' for --format; valid values: {}",
                                w[1],
                                safety_case::Format::VALUES.join(", ")
                            );
                            std::process::exit(1);
                        }
                    },
                    None if json => safety_case::Format::Json,
                    None => safety_case::Format::Text,
                };
                // optional positional <SG-id> = first non-flag arg that is not a flag value.
                let mut goal = "";
                let mut gi = 0;
                while gi < rest.len() {
                    if rest[gi] == "--config" || rest[gi] == "--format" {
                        gi += 2;
                        continue;
                    }
                    if rest[gi].starts_with("--") {
                        gi += 1;
                        continue;
                    }
                    goal = rest[gi].as_str();
                    break;
                }
                let results = runhist::load_results(model_root);
                let sidecar_loaded = results.is_some();
                let view = projected_elements(&elems, config);
                let view_resolver = Resolver::new(&view);
                let code = safety_case::cmd_safety_case(&view, &view_resolver, goal, results.as_ref(), format, no_implicit, sidecar_loaded, Some(model_root.as_ref()), config);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "testplan" => {
                // Read-only TestPlan surface (GH #38 / REQ-TRS-PLAN-005).
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let results = runhist::load_results(model_root);
                // First non-flag positional = optional TP-id.
                let tp = rest.iter().find(|a| !a.starts_with("--")).map(|s| s.as_str());
                match tp {
                    None => testplan::cmd_testplan_list(&elems, json, results.as_ref()),
                    Some(id) => {
                        let code =
                            testplan::cmd_testplan_detail(&elems, id, json, results.as_ref());
                        if code != 0 {
                            std::process::exit(code);
                        }
                    }
                }
            }
            "export-reqif" => {
                // ReqIF 1.2 export (§21, GH #73). Read-only, export-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let scope = rest.windows(2).find(|w| w[0] == "--scope").map(|w| w[1].as_str());
                let output = rest.windows(2).find(|w| w[0] == "--output").map(|w| w[1].as_str());
                let view = projected_elements(&elems, config);
                let title = std::path::Path::new(model_root).file_name().and_then(|s| s.to_str()).unwrap_or("model");
                let opts = reqif::ReqifOptions {
                    scope,
                    include_tests: rest.iter().any(|a| a == "--include-tests"),
                    output,
                    zip: rest.iter().any(|a| a == "--zip"),
                    title,
                    tool_version: syscribe_model::build_info::FULL_VERSION,
                };
                reqif::cmd_export_reqif(&view, &opts);
            }
            "zones" => {
                // IEC 62443 zones (§13, GH #61). Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let coverage = rest.iter().any(|a| a == "--coverage");
                // `--format dot|mermaid|plantuml|svg` (GH #223): the zones and conduits as a diagram.
                if let Some(fmt) = analysis_cmd::format_arg(rest) {
                    if !analysis_cmd::is_graph_format(fmt) {
                        eprintln!("Error: invalid value '{fmt}' for --format; valid values: {}", analysis_cmd::GRAPH_FORMATS.join(", "));
                        std::process::exit(1);
                    }
                    let code = analysis_cmd::cmd_model_graph("zones", syscribe_model::vis::DiagramKind::ZoneConduit, &elems, &Default::default(), None, fmt);
                    if code != 0 {
                        std::process::exit(code);
                    }
                } else {
                    zones::cmd_zones(&elems, coverage, json);
                }
            }
            "conduits" => {
                // IEC 62443 conduits (§13, GH #61). Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                zones::cmd_conduits(&elems, rest.iter().any(|a| a == "--json"));
            }
            "repos" => {
                // Multi-repository composition (§14, GH #62). Read-only listing + sync.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let sub = rest.iter().find(|a| !a.starts_with("--")).map(|s| s.as_str());
                let code = match sub {
                    Some("status") => repos::cmd_status(&vcfg, json),
                    Some("sync") => {
                        let all = rest.iter().any(|a| a == "--all");
                        let alias = rest
                            .iter()
                            .skip_while(|a| a.as_str() != "sync")
                            .nth(1)
                            .filter(|a| !a.starts_with("--"))
                            .map(|s| s.as_str());
                        repos::cmd_sync(&vcfg, alias, all)
                    }
                    // `repos` / `repos list`
                    _ => {
                        repos::cmd_list(&vcfg, json);
                        0
                    }
                };
                std::process::exit(code);
            }
            "plugins" => {
                // stdio-subprocess foreign-format plugins (ADR-SYS-PLUGIN-002).
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let sub = rest.iter().find(|a| !a.starts_with("--")).map(|s| s.as_str());
                let code = match sub {
                    Some("run") => {
                        let alias = rest
                            .iter()
                            .skip_while(|a| a.as_str() != "run")
                            .nth(1)
                            .filter(|a| !a.starts_with("--"))
                            .map(|s| s.as_str());
                        let dry_run = rest.iter().any(|a| a == "--dry-run");
                        let report = rest.windows(2).find(|w| w[0] == "--report").map(|w| w[1].as_str());
                        match alias {
                            Some(a) if dry_run => plugins::cmd_run(&vcfg, model_root, a, report),
                            _ => {
                                eprintln!("Usage: plugins run <alias> --dry-run   (a foreign-format plugin)\n       plugins run <alias> --report <file> --dry-run   (a results plugin)");
                                1
                            }
                        }
                    }
                    _ => {
                        eprintln!("Usage: plugins run <alias> --dry-run");
                        1
                    }
                };
                std::process::exit(code);
            }
            "annotations" => {
                // Annotated-source comment-marker scanning (ADR-SYS-ANNOTATE-001).
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let sub = rest.iter().find(|a| !a.starts_with("--")).map(|s| s.as_str());
                let code = match sub {
                    Some("scan") => {
                        let selector = rest
                            .iter()
                            .skip_while(|a| a.as_str() != "scan")
                            .nth(1)
                            .filter(|a| !a.starts_with("--"))
                            .map(|s| s.as_str());
                        let dry_run = rest.iter().any(|a| a == "--dry-run");
                        match selector {
                            Some(s) if dry_run => annotations::cmd_scan(model_root, s),
                            _ => {
                                eprintln!("Usage: annotations scan <qname-or-label> --dry-run");
                                1
                            }
                        }
                    }
                    _ => {
                        eprintln!("Usage: annotations scan <qname-or-label> --dry-run");
                        1
                    }
                };
                std::process::exit(code);
            }
            "sbom" => {
                // SBOM generation (§18, GH #66). Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let format = cliargs::or_exit(cliargs::enum_value("sbom", rest, "--format", &["cyclonedx", "spdx"], "cyclonedx"));
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let scope = rest.windows(2).find(|w| w[0] == "--scope").map(|w| w[1].as_str());
                let output = rest.windows(2).find(|w| w[0] == "--output").map(|w| w[1].as_str());
                let view = projected_elements(&elems, config);
                let root_name = std::path::Path::new(model_root)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("model");
                let opts = sbom::SbomOptions {
                    format,
                    scope,
                    include_tests: rest.iter().any(|a| a == "--include-tests"),
                    output,
                    root_name,
                    tool_version: syscribe_model::build_info::FULL_VERSION,
                };
                sbom::cmd_sbom(&view, &opts);
            }
            "behavioral-coverage" => {
                // Behavioral coverage report (§20, GH #72). Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let scope = first_positional(rest, &["--depth", "--format"]);
                let depth = cliargs::or_exit(cliargs::usize_value("behavioral-coverage", rest, "--depth"));
                let format = cliargs::or_exit(cliargs::enum_value("behavioral-coverage", rest, "--format", &["text", "json"], "text"));
                let opts = bcov::BcovOptions {
                    scope,
                    depth,
                    format,
                    uncovered_only: rest.iter().any(|a| a == "--uncovered-only"),
                    include_planned: rest.iter().any(|a| a == "--include-planned"),
                };
                bcov::cmd_behavioral_coverage(&elems, &opts);
            }
            "generate" => {
                // GH #373: run a generator plugin, write its files and manifest, or check them for drift.
                let code = generate::cmd_generate(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                provenance::exit(code);
            }
            "owners" => {
                // GH #485: the design elements, requirements and tests a source path serves. Read-only.
                let code = owners::cmd_owners(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                provenance::exit(code);
            }
            "req-lint" => {
                // GH #586, ADR-SYS-REQLINT-001: the requirement quality lint as a report. Read-only.
                // Exit 0 · 1 usage or configuration error · 2 a --deny code found.
                std::process::exit(reqlint::cmd_req_lint(&elems, &vcfg, model_root, subcommand_args.get(1..).unwrap_or(&[])));
            }
            "glossary" => {
                // GH #586, ADR-SYS-REQLINT-001: the project glossary of Terms. Read-only.
                std::process::exit(reqlint::cmd_glossary(&elems, &vcfg, model_root, subcommand_args.get(1..).unwrap_or(&[])));
            }
            "trace-code" => {
                // GH #451: code that no implementedBy:/sourceFile: names, against a shrink-only baseline.
                let code = tracecode::cmd_trace_code(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                provenance::exit(code);
            }
            "impact" => {
                // Change impact analysis (§17, GH #65). Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                // GH #434: start from changed files or a revision instead of one element.
                if rest.iter().any(|a| a == "--files" || a == "--since") {
                    std::process::exit(impactfiles::cmd_impact_files(model_root, &elems, &vcfg, rest));
                }
                let root = match first_positional(rest, &["--direction", "--depth", "--format", "--kinds"]) {
                    Some(r) => r,
                    None => {
                        eprintln!("Usage: syscribe --model <root> impact <qname|id> [--direction downstream|upstream|both] [--depth N] [--format text|json|dot] [--kinds <csv>]");
                        std::process::exit(2);
                    }
                };
                let direction = match cliargs::or_exit(cliargs::enum_value(
                    "impact",
                    rest,
                    "--direction",
                    &["downstream", "upstream", "both"],
                    "downstream",
                )) {
                    "upstream" => impact::Direction::Upstream,
                    "both" => impact::Direction::Both,
                    _ => impact::Direction::Downstream,
                };
                let depth = cliargs::or_exit(cliargs::usize_value("impact", rest, "--depth"));
                let format = cliargs::or_exit(cliargs::enum_value("impact", rest, "--format", &["text", "json", "dot"], "text"));
                let kinds = rest
                    .windows(2)
                    .find(|w| w[0] == "--kinds")
                    .map(|w| w[1].split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>());
                let opts = impact::ImpactOptions { root, direction, depth, format, kinds };
                impact::cmd_impact(&elems, &vcfg, &opts);
            }
            "n2" => {
                // N² interface matrix (§16, GH #64). Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let scope = first_positional(rest, &["--depth", "--format"]);
                let depth = cliargs::or_exit(cliargs::usize_value("n2", rest, "--depth")).unwrap_or(1);
                let format = cliargs::or_exit(cliargs::enum_value("n2", rest, "--format", &["text", "html", "json"], "text"));
                let opts = n2::N2Options {
                    scope,
                    depth,
                    format,
                    interfaces_only: rest.iter().any(|a| a == "--interfaces-only"),
                    allocations: rest.iter().any(|a| a == "--allocations"),
                };
                n2::cmd_n2(&elems, &vcfg, &opts);
            }
            "reviews" => {
                // ReviewRecord surface (§19, GH #71). Read-only.
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let open_only = rest.iter().any(|a| a == "--open-only");
                let coverage = rest.iter().any(|a| a == "--coverage");
                let filter = rest.iter().find(|a| !a.starts_with("--")).map(|s| s.as_str());
                reviews::cmd_reviews(&elems, filter, open_only, coverage, json);
            }
            "review" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                match rest.iter().find(|a| !a.starts_with("--")) {
                    Some(id) => {
                        let code = reviews::cmd_review(&elems, id, json);
                        if code != 0 {
                            std::process::exit(code);
                        }
                    }
                    None => {
                        eprintln!("Usage: syscribe --model <root> review <RR-id> [--json]");
                        std::process::exit(2);
                    }
                }
            }
            "feature-check" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let deep = rest.iter().any(|a| a == "--deep");
                let count = rest.iter().any(|a| a == "--count");
                let enumerate = rest.iter().any(|a| a == "--enumerate");
                let prove = rest
                    .windows(2)
                    .find(|w| w[0] == "--prove")
                    .map(|w| w[1].as_str());
                let gate = parse_gate_options(rest);
                query::cmd_feature_check(&elems, &vcfg, &resolver, json, deep, count, enumerate, prove, &gate);
            }
            "features" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                discover::cmd_features(&elems, json);
            }
            "feature" => {
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                if key.is_empty() || key.starts_with("--") {
                    eprintln!("Usage: syscribe --model <root> feature <qname|name> [--json]");
                    std::process::exit(1);
                }
                discover::cmd_feature(&elems, key, json);
            }
            "why-active" => {
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let config = rest
                    .windows(2)
                    .find(|w| w[0] == "--config")
                    .map(|w| w[1].as_str());
                if key.is_empty() || key.starts_with("--") {
                    eprintln!("Usage: syscribe --model <root> why-active <qname|id> --config <Configuration|features> [--json]");
                    std::process::exit(1);
                }
                discover::cmd_why_active(&elems, key, config, json);
            }
            "configure" => {
                let conf = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                if conf.is_empty() || conf.starts_with("--") {
                    eprintln!("Usage: syscribe --model <root> configure <Configuration> [--stage <stage>] [--open] [--json]");
                    std::process::exit(1);
                }
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let open = rest.iter().any(|a| a == "--open");
                let stage = rest.windows(2).find(|w| w[0] == "--stage").map(|w| w[1].as_str());
                query::cmd_configure(&elems, conf, json, stage, open);
            }
            "build-config" => {
                let conf = subcommand_args.windows(2)
                    .find(|w| w[0] == "--config")
                    .map(|w| w[1].as_str())
                    .unwrap_or("");
                let all = subcommand_args.iter().any(|a| a == "--all-configs");
                // --all-configs always emits a JSON array, so only `json` is valid there.
                let formats: &[&'static str] = if all {
                    &["json"]
                } else {
                    &["cmake", "c-header", "makefile", "env", "json", "kconfig"]
                };
                let format = match cliargs::enum_value("build-config", subcommand_args, "--format", formats, "json") {
                    Ok(f) => f,
                    Err(m) if all => cliargs::usage_exit(&format!("{m} (--all-configs always emits JSON)")),
                    Err(m) => cliargs::usage_exit(&m),
                };
                let prefix = subcommand_args.windows(2)
                    .find(|w| w[0] == "--prefix")
                    .map(|w| w[1].as_str())
                    .unwrap_or("");
                let no_validate = subcommand_args.iter().any(|a| a == "--no-validate");
                let allow_open = subcommand_args.iter().any(|a| a == "--allow-open");
                if all {
                    build_config::cmd_build_config_all(&elems, &vcfg, format, prefix, no_validate);
                } else {
                    if conf.is_empty() || conf.starts_with("--") {
                        eprintln!("Usage: syscribe -m <root> build-config --config <id> --format <fmt> [--prefix <p>] [--no-validate] [--allow-open]");
                        eprintln!("       syscribe -m <root> build-config --all-configs [--format json] [--prefix <p>] [--no-validate]");
                        std::process::exit(1);
                    }
                    build_config::cmd_build_config(&elems, &vcfg, conf, format, prefix, no_validate, allow_open);
                }
            }
            "path-for" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> path-for <qname|id>");
                    std::process::exit(1);
                }
                query::cmd_path_for(&elems, &resolver, key);
            }
            "check-ref" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> check-ref <qname|id>");
                    std::process::exit(1);
                }
                // An item/question reference whose element is a peer element (GH #546).
                if resolver.resolve_ref(&elems, key).is_none() {
                    if let Some((elem_part, part)) = syscribe_model::req_items::parse_ref(key) {
                        if syscribe_model::req_items::resolve_elem(&elems, &resolver, &elem_part).is_none() {
                            if let Some(pe) = peerview::peer_lookup(&elems, &resolver, &vcfg, &elem_part) {
                                peerview::check_item_ref(&vcfg, &pe, key, &part);
                                return;
                            }
                        }
                    }
                }
                match peerview::peer_lookup(&elems, &resolver, &vcfg, key) {
                    Some(pe) => peerview::check_ref(&vcfg, &pe),
                    None => query::cmd_check_ref(&elems, &resolver, &vcfg, key),
                }
            }
            "next-id" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> next-id <id-prefix> [--reserve [--count N] [--by <who>]] | --release <id> | --list-reserved [--json]");
                    std::process::exit(1);
                }
                nextid::cmd(model_root, &elems, subcommand_args.get(1..).unwrap_or(&[]), provenance::get().by.as_deref());
            }
            "template" => run_template(model_root, &subcommand_args),
            "move" => {
                let dest = subcommand_args.get(2).map(|s| s.as_str()).unwrap_or("");
                if key.is_empty() || dest.is_empty() {
                    eprintln!("Usage: syscribe --model <root> move <source-qname|id> <dest-qname> [--dry-run]");
                    std::process::exit(1);
                }
                let dry_run = subcommand_args.iter().any(|a| a == "--dry-run");
                mv::cmd_move(model_root, &elems, &resolver, key, dest, dry_run);
            }
            "scaffold-gherkin" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> scaffold-gherkin <TC> [--fix]");
                    std::process::exit(1);
                }
                let fix = subcommand_args.iter().any(|a| a == "--fix");
                scaffold::cmd_scaffold_gherkin(&elems, &resolver, key, fix);
            }
            "set" => {
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                if key.is_empty() || rest.is_empty() {
                    eprintln!("Usage: syscribe --model <root> set <qname|id> status=<value> | evidence.add ref=<id>|path=<path> | achieves.add <ref> | <scalar>=<value> | <list>.add <value>  [--dry-run]");
                    std::process::exit(1);
                }
                let dry_run = rest.iter().any(|a| a == "--dry-run");
                let op_args: Vec<&str> = rest.iter().map(|s| s.as_str()).filter(|a| *a != "--dry-run").collect();
                set::cmd_set(model_root, &elems, &resolver, key, &op_args, dry_run);
            }
            "policy" => {
                let code = policy_gate::cmd_policy(model_root, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "log" => {
                let code = logcmd::cmd_log(model_root, &elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "context" => {
                let results = runhist::load_results(model_root);
                let findings = validator::validate_with_config(&elems, &vcfg).findings;
                let code = context::cmd_context(&elems, results.as_ref(), &findings, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "new" => {
                let code = newcmd::cmd_new(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                provenance::exit(code);
            }
            "timing" => {
                let code = timing::cmd_timing(model_root, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "timeline" => {
                let code = timeline::cmd_timeline(&elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "bind" => {
                let code = bind::cmd_bind(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                provenance::exit(code);
            }
            "change-impact" => {
                let code = changeimpact::cmd_change_impact(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "health" => {
                let results = runhist::load_results(model_root);
                let code = health::cmd_health(&elems, &vcfg, results.as_ref(), subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "children" => {
                let findings = validator::validate_with_config(&elems, &vcfg).findings;
                let code = children::cmd_children(&elems, &findings, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "explain-feature" => {
                let code = explainfeature::cmd_explain_feature(&elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "propagate" => {
                let code = propagate::cmd_propagate(&elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "questions" => {
                let code = questions::cmd_questions(model_root, &elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "due" => {
                let code = due::cmd_due(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "next" => {
                let code = workflow_cmd::cmd_next(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "done" => {
                let code = workflow_cmd::cmd_done(model_root, &elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "steps" => {
                let code = steps::cmd_steps(&elems, &vcfg, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "agent-guide" => {
                let code = agentguide::cmd_agent_guide(model_root, &elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "changes" => {
                let code = changes::cmd_changes(model_root, &elems, subcommand_args.get(1..).unwrap_or(&[]));
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "claim" => {
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let by = rest.windows(2).find(|w| w[0] == "--by").map(|w| w[1].as_str());
                if key.is_empty() || by.is_none() {
                    eprintln!("Usage: syscribe --model <root> claim <PI-id> --by <agent-id> [--dry-run]");
                    std::process::exit(1);
                }
                let dry_run = rest.iter().any(|a| a == "--dry-run");
                claim::cmd_claim(model_root, &elems, &resolver, key, by.unwrap(), dry_run);
            }
            "release" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> release <PI-id> [--dry-run]");
                    std::process::exit(1);
                }
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let dry_run = rest.iter().any(|a| a == "--dry-run");
                claim::cmd_release(model_root, &elems, &resolver, key, dry_run);
            }
            "applies-when" => {
                if key.is_empty() {
                    eprintln!("Usage: syscribe --model <root> applies-when <element-qname|id> (--set \"<expr>\" | --clear) [--dry-run]");
                    std::process::exit(1);
                }
                let set_expr = subcommand_args
                    .windows(2)
                    .find(|w| w[0] == "--set")
                    .map(|w| w[1].as_str());
                let clear = subcommand_args.iter().any(|a| a == "--clear");
                let dry_run = subcommand_args.iter().any(|a| a == "--dry-run");
                let json = subcommand_args.iter().any(|a| a == "--json");
                // No --set / --clear → read-only display of the gate (REQ-TRS-AW-002).
                if set_expr.is_some() && clear {
                    eprintln!("applies-when: --set and --clear are mutually exclusive");
                    std::process::exit(1);
                }
                aw::cmd_applies_when(model_root, &elems, &resolver, key, set_expr, clear, json, dry_run);
            }
            "trace" | "why" | "who-verifies" => {
                // --config lens (REQ-TRS-PROJ-001, GH #139): the query, its
                // resolver and the reverse indices all read the projected view.
                let full_elems = &elems;
                let config = subcommand_args.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let elems = lensed_for_key(&elems, config, key);
                let resolver = Resolver::new(&elems);
                // ADR-SYS-REPO-001 §6: a peer element as the root reports the local
                // elements linking to it; links inside the peer are not followed.
                if let Some(pe) = peerview::peer_lookup(&elems, &resolver, &vcfg, key) {
                    match subcmd {
                        "trace" => peerview::trace(&elems, &resolver, &vcfg, &pe),
                        "who-verifies" => peerview::who_verifies(&elems, &resolver, &vcfg, &pe),
                        // `why` explains upstream links, which a peer element keeps inside its own repo.
                        _ => peerview::trace(&elems, &resolver, &vcfg, &pe),
                    }
                    return;
                }
                let result = validator::validate_with_config(&elems, &vcfg);
                match subcmd {
                    "trace" => {
                        let rest = subcommand_args.get(1..).unwrap_or(&[]);
                        let linked_only = rest.iter().any(|a| a == "--linked-only");
                        // Annotate verifying TestCases with ingested verdicts when a
                        // sidecar exists (issue #21).
                        let results = runhist::load_results(model_root);
                        query::cmd_trace(
                            &elems,
                            &resolver,
                            &result,
                            key,
                            results.as_ref(),
                            linked_only,
                            Some(model_root),
                        );
                        query::trace_knockout(&elems, &full_elems, &result, key, model_root);
                    }
                    "why" => query::cmd_why(&elems, &resolver, &result, key),
                    "who-verifies" => query::cmd_who_verifies(&elems, &resolver, &result, key),
                    _ => unreachable!(),
                }
            }
            "verification-depth" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                let sil = rest.windows(2).find(|w| w[0] == "--sil").map(|w| w[1].as_str());
                let status = rest.windows(2).find(|w| w[0] == "--status").map(|w| w[1].as_str());
                let json = rest.iter().any(|a| a == "--json");
                let min_levels = cliargs::or_exit(cliargs::usize_value("verification-depth", rest, "--min-levels"));
                let config = rest.windows(2).find(|w| w[0] == "--config").map(|w| w[1].as_str());
                let plan = rest.windows(2).find(|w| w[0] == "--plan").map(|w| w[1].as_str());
                // --plan lens (REQ-TRS-PLAN-006), composing with --config.
                let view = lensed_elements(&elems, plan, config);
                let view_resolver = Resolver::new(&view);
                let result = validator::validate_with_config(&view, &vcfg);
                let ok = vdepth::cmd_verification_depth(
                    &view, &view_resolver, &result, sil, status, min_levels, json, vcfg.results.as_ref(),
                );
                if !ok {
                    std::process::exit(2);
                }
            }
            "scripts" => {
                // REQ-TRS-SCRIPT-005/006 — `scripts list|run|validate`. The
                // built-in `validate` never touches this path (separation).
                let sub = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let code = cmd_scripts(&elems, &vcfg, sub, rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "fmea" => {
                let sub = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let json = rest.iter().any(|a| a == "--json");
                let sheet_filter = rest.windows(2).find(|w| w[0] == "--fmea-sheet").map(|w| w[1].as_str());
                match sub {
                    "report" => {
                        let heat = heat_cmd::parse_format("fmea", rest);
                        let code = fmea_report::cmd_fmea_report(&elems, sheet_filter, json, heat);
                        if code != 0 {
                            std::process::exit(code);
                        }
                    }
                    _ => {
                        eprintln!("Usage: syscribe -m <model> fmea report [--fmea-sheet <id>] [--json | --format md|html|json]");
                        std::process::exit(1);
                    }
                }
            }
            "hara" => {
                let sub = subcommand_args.get(1).map(String::as_str).unwrap_or("");
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let code = if sub == "trace" {
                    // GH #223: the hazard-to-test graph with the ingested test verdicts.
                    let results = runhist::load_results(model_root);
                    let cyber = syscribe_model::cyber_config::CyberConfig::load(model_root);
                    analysis_cmd::cmd_hara_trace(&elems, &cyber, results.as_ref(), rest)
                } else {
                    heat_cmd::cmd_hara(&elems, sub, rest)
                };
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "fault-tree" => {
                let sub = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                let rest = subcommand_args.get(2..).unwrap_or(&[]);
                let ft_id = {
                    // First positional that is not the value of `--format`.
                    let mut found = "";
                    let mut i = 0;
                    while i < rest.len() {
                        if rest[i] == "--format" {
                            i += 2;
                            continue;
                        }
                        if !rest[i].starts_with("--") {
                            found = rest[i].as_str();
                            break;
                        }
                        i += 1;
                    }
                    found
                };
                match sub {
                    "render" => {
                        if ft_id.is_empty() {
                            eprintln!("{}", fta_cmd::RENDER_USAGE);
                            std::process::exit(1);
                        }
                        match rest.windows(2).find(|w| w[0] == "--format").map(|w| w[1].as_str()) {
                            // GH #223: the analysed diagram (gate symbols, cut sets,
                            // probabilities) from the Diagram IR.
                            Some(format) => {
                                let code = fta_cmd::cmd_fault_tree_render_diagram(&elems, ft_id, format);
                                if code != 0 {
                                    std::process::exit(code);
                                }
                            }
                            None => fmea_report::cmd_fault_tree_render(&elems, ft_id),
                        }
                    }
                    "analyze" => {
                        let args = match fta_cmd::parse_args(rest) {
                            Ok(a) => a,
                            Err(msg) => {
                                eprintln!("Error: {msg}");
                                eprintln!("{}", fta_cmd::USAGE);
                                std::process::exit(1);
                            }
                        };
                        let code = fta_cmd::cmd_fault_tree_analyze(&elems, &args);
                        if code != 0 {
                            std::process::exit(code);
                        }
                    }
                    _ => {
                        eprintln!("{}", fta_cmd::RENDER_USAGE);
                        eprintln!("       {}", fta_cmd::USAGE.trim_start_matches("Usage: "));
                        std::process::exit(1);
                    }
                }
            }
            "lint-docs" => {
                let rest = subcommand_args.get(1..).unwrap_or(&[]);
                const USAGE: &str = "Usage: syscribe -m <model> lint-docs <path>... [--json] [--deny <CODES>]";
                let parsed = match lint_docs::parse_lint_args(rest) {
                    Ok(p) => p,
                    Err(msg) => {
                        eprintln!("Error: {msg}");
                        eprintln!("{USAGE}");
                        std::process::exit(1);
                    }
                };
                let paths: Vec<&str> = parsed.paths.iter().map(|s| s.as_str()).collect();
                if paths.is_empty() {
                    eprintln!("{USAGE}");
                    std::process::exit(1);
                }
                // A nonexistent path is a usage error, not a clean run (issue #130).
                let missing = lint_docs::missing_paths(&paths);
                if !missing.is_empty() {
                    for p in &missing {
                        eprintln!("Error: lint-docs: path '{p}' does not exist");
                    }
                    std::process::exit(1);
                }
                let code = lint_docs::cmd_lint_docs(&elems, Some(model_root), &paths, parsed.json, &parsed.deny);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "link-review" => {
                // Evidence codes on trace links (ADR-SYS-LINKPROV-001, REQ-TRS-EVCODE-004..006).
                let sub = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                let rest: Vec<String> = subcommand_args.get(2..).unwrap_or(&[]).to_vec();
                let code = linkreview::cmd(&elems, &resolver, model_root, sub, &rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "suspect" => {
                // §SuspectLinks — content-baseline suspect-link management
                // (REQ-TRS-SUS-LINKS-005/006).
                let sub = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                let rest: Vec<String> = subcommand_args.get(2..).unwrap_or(&[]).to_vec();
                let code = suspect::cmd_suspect(&elems, &resolver, model_root, sub, &rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "overlay" => {
                // Overlays of imported read-only requirements (ADR-SYS-OVERLAY-001 point 5, REQ-TRS-OVERLAY-006).
                let sub = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                let rest: Vec<String> = subcommand_args.get(2..).unwrap_or(&[]).to_vec();
                let code = overlaycmd::cmd_overlay(&elems, &resolver, model_root, sub, &rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            "baseline" => {
                // Release-baseline management (ADR-SYS-BASELINE-001; REQ-TRS-BL-004/006/007/008).
                let sub = subcommand_args.get(1).map(|s| s.as_str()).unwrap_or("");
                let rest: Vec<String> = subcommand_args.get(2..).unwrap_or(&[]).to_vec();
                let code = baseline::cmd_baseline(&elems, &resolver, model_root, sub, &rest);
                if code != 0 {
                    std::process::exit(code);
                }
            }
            other => {
                eprintln!("Unknown command: {other}");
                eprintln!("Run `syscribe --help` for usage.");
                std::process::exit(1);
            }
        }
        provenance::finish(model_root, subcommand_args);
        return;
    }

    let result = validator::validate_with_config(&elems, &vcfg);

    // REQ-TRS-LINKTYPE-006 — the report sections below read the reporting view: a
    // `coverage = true` user-defined link extending satisfies/verifies/derivedFrom
    // counts as that base link (labelled `(via <type>)` where a list shows it).
    // Validation above ran on the authored elements; borrowed when unused.
    let (cov_elems, link_prov) =
        syscribe_model::link_types::coverage_view_with_provenance(&elems, &vcfg.link_types);
    let elems: &[RawElement] = &cov_elems;
    // `entries` of `e`'s `base` field, each suffixed ` (via <type>)` when contributed.
    let labelled = |e: &RawElement, base: syscribe_model::link_types::BaseLink, entries: &[String]| -> Vec<String> {
        entries
            .iter()
            .enumerate()
            .map(|(i, t)| match link_prov.via(&e.qualified_name, base, i) {
                Some(n) => format!("{t} (via {n})"),
                None => t.clone(),
            })
            .collect()
    };

    let error_count = result.errors().count();
    let warning_count = result.warnings().count();
    let info_count = result.infos().count();

    // Pre-compute sets we reuse across sections
    let native_reqs: Vec<&RawElement> = elems.iter().filter(|e| is_native_req(e)).collect();
    let native_tcs: Vec<&RawElement> = elems.iter().filter(|e| is_native_tc(e)).collect();
    let native_adrs: Vec<&RawElement> = elems.iter().filter(|e| is_native_adr(e)).collect();

    let parent_ids: std::collections::HashSet<&str> = result
        .derived_children
        .keys()
        .map(|s| s.as_str())
        .collect();

    let req_count = native_reqs.len();
    let parent_req_count = native_reqs
        .iter()
        .filter(|e| {
            e.frontmatter
                .id
                .as_deref()
                .map(|id| parent_ids.contains(id))
                .unwrap_or(false)
        })
        .count();
    let leaf_req_count = req_count - parent_req_count;

    let tc_count = native_tcs.len();
    let adr_count = native_adrs.len();

    let gherkin_scenario_count: usize = native_tcs.iter().map(|e| count_gherkin_scenarios(&e.doc)).sum();

    let arch_with_satisfies = elems
        .iter()
        .filter(|e| {
            is_arch_element(e)
                && e.frontmatter.satisfies.as_ref().is_some_and(|v| !v.is_empty())
        })
        .count();
    let arch_without_satisfies = elems
        .iter()
        .filter(|e| {
            is_arch_element(e)
                && e.frontmatter.is_abstract != Some(true)
                && e.frontmatter.satisfies.as_ref().is_none_or(|v| v.is_empty())
        })
        .count();

    // ── Header ────────────────────────────────────────────────────────────────
    println!("# {}", report_title(elems));
    println!();

    // ── Section 1: Executive Summary ─────────────────────────────────────────
    println!("## 1. Executive Summary");
    println!();
    println!("| Metric | Count |");
    println!("|---|---|");
    println!("| Total elements | {} |", elems.len());
    println!("| Errors | {} |", error_count);
    println!("| Warnings | {} |", warning_count);
    println!("| Informational | {} |", info_count);
    println!("| Requirements (total) | {} |", req_count);
    println!("| Requirements (parent) | {} |", parent_req_count);
    println!("| Requirements (leaf) | {} |", leaf_req_count);
    println!("| Test cases | {} |", tc_count);
    println!("| ADRs | {} |", adr_count);
    println!("| Gherkin scenarios | {} |", gherkin_scenario_count);
    println!("| Architecture elements with `satisfies` | {} |", arch_with_satisfies);
    println!("| Architecture elements without `satisfies` | {} |", arch_without_satisfies);
    println!();

    println!("---");
    println!();

    // ── Section 2: Validation Findings ───────────────────────────────────────
    println!("## 2. Validation Findings");
    println!();

    let errors: Vec<_> = result.errors().collect();
    let warnings: Vec<_> = result.warnings().collect();
    let infos: Vec<_> = result.infos().collect();

    if errors.is_empty() && warnings.is_empty() && infos.is_empty() {
        println!("> **All validation rules pass — 0 errors, 0 warnings.**");
    } else {
        if !errors.is_empty() {
            println!("### Errors");
            println!();
            println!("| Code | File | Message |");
            println!("|---|---|---|");
            for f in &errors {
                println!("| {} | {} | {} |", f.code, f.file, f.message);
            }
            println!();
        }
        if !warnings.is_empty() {
            println!("### Warnings");
            println!();
            println!("| Code | File | Message |");
            println!("|---|---|---|");
            for f in &warnings {
                println!("| {} | {} | {} |", f.code, f.file, f.message);
            }
            println!();
        }
        if !infos.is_empty() {
            println!("### Informational");
            println!();
            println!("| Code | File | Message |");
            println!("|---|---|---|");
            for f in &infos {
                println!("| {} | {} | {} |", f.code, f.file, f.message);
            }
            println!();
        }
    }

    println!("---");
    println!();

    // ── Section 3: Requirements ───────────────────────────────────────────────
    println!("## 3. Requirements");
    println!();

    // 3.1 Parent vs Leaf table
    println!("### 3.1 Parent vs Leaf");
    println!();
    println!("| ID | Title | Kind | Status | reqDomain | SIL | ASIL |");
    println!("|---|---|---|---|---|---|---|");
    let mut sorted_reqs = native_reqs.clone();
    // REQ-TRS-ORDER-001 — displayOrder ascending, unset sinks last, id tie-break.
    sorted_reqs.sort_by(|a, b| {
        a.frontmatter
            .display_order_key()
            .total_cmp(&b.frontmatter.display_order_key())
            .then_with(|| {
                a.frontmatter
                    .id
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.frontmatter.id.as_deref().unwrap_or(""))
            })
    });
    for e in &sorted_reqs {
        let id = e.frontmatter.id.as_deref().unwrap_or("—");
        let title = e.frontmatter.name.as_deref().unwrap_or("—");
        let kind = if parent_ids.contains(id) { "Parent" } else { "Leaf" };
        let status = e.frontmatter.status.as_deref().unwrap_or("—");
        let req_domain = e.frontmatter.req_domain.as_deref().unwrap_or("—");
        let sil = e
            .frontmatter
            .sil_level
            .map(|v| v.to_string())
            .unwrap_or_else(|| "—".to_string());
        let asil = e.frontmatter.asil_level.as_deref().unwrap_or("—");
        println!("| {} | {} | {} | {} | {} | {} | {} |", id, title, kind, status, req_domain, sil, asil);
    }
    println!();

    // 3.2 Status progression
    println!("### 3.2 Status Progression");
    println!();
    let statuses = ["draft", "review", "approved", "implemented", "verified"];
    println!("| Status | Count | IDs |");
    println!("|---|---|---|");
    for s in &statuses {
        let ids: Vec<&str> = native_reqs
            .iter()
            .filter(|e| e.frontmatter.status.as_deref() == Some(s))
            .filter_map(|e| e.frontmatter.id.as_deref())
            .collect();
        let count = ids.len();
        let ids_str = if ids.is_empty() { "—".to_string() } else { ids.join(", ") };
        println!("| {} | {} | {} |", s, count, ids_str);
    }
    println!();

    // 3.3 Domain distribution
    println!("### 3.3 Domain Distribution");
    println!();
    println!("| reqDomain | Count | Requirement IDs |");
    println!("|---|---|---|");
    let domain_keys = ["system", "hardware", "software"];
    for d in &domain_keys {
        let ids: Vec<&str> = native_reqs
            .iter()
            .filter(|e| e.frontmatter.req_domain.as_deref() == Some(d))
            .filter_map(|e| e.frontmatter.id.as_deref())
            .collect();
        if !ids.is_empty() {
            println!("| {} | {} | {} |", d, ids.len(), ids.join(", "));
        }
    }
    // Row for no reqDomain
    let no_domain_ids: Vec<&str> = native_reqs
        .iter()
        .filter(|e| e.frontmatter.req_domain.is_none())
        .filter_map(|e| e.frontmatter.id.as_deref())
        .collect();
    if !no_domain_ids.is_empty() {
        println!("| (none) | {} | {} |", no_domain_ids.len(), no_domain_ids.join(", "));
    }
    println!();

    // 3.4 SIL/ASIL summary
    println!("### 3.4 SIL/ASIL Summary");
    println!();
    println!("| ID | SIL | ASIL |");
    println!("|---|---|---|");
    for e in &sorted_reqs {
        let id = e.frontmatter.id.as_deref().unwrap_or("—");
        let sil = e
            .frontmatter
            .sil_level
            .map(|v| v.to_string())
            .unwrap_or_else(|| "—".to_string());
        let asil = e.frontmatter.asil_level.as_deref().unwrap_or("—");
        println!("| {} | {} | {} |", id, sil, asil);
    }
    println!();

    // 3.5 Derivation tree
    println!("### 3.5 Derivation Tree");
    println!();
    println!("```");
    // Collect top-level parents (requirements that have children but no derivedFrom themselves)
    let mut top_parents: Vec<&str> = result
        .derived_children
        .keys()
        .filter(|pid| {
            // A top-level parent has no derivedFrom of its own
            native_reqs
                .iter()
                .find(|e| e.frontmatter.id.as_deref() == Some(pid.as_str()))
                .map(|e| e.frontmatter.derived_from.as_ref().is_none_or(|v| v.is_empty()))
                .unwrap_or(true)
        })
        .map(|s| s.as_str())
        .collect();
    top_parents.sort();

    fn print_tree(
        pid: &str,
        derived_children: &HashMap<String, Vec<String>>,
        indent: &str,
        native_reqs: &[&RawElement],
    ) {
        let empty = Vec::new();
        let mut children: Vec<&str> = derived_children
            .get(pid)
            .unwrap_or(&empty)
            .iter()
            .map(|s| s.as_str())
            .collect();
        children.sort();
        let last_idx = if children.is_empty() { 0 } else { children.len() - 1 };
        for (i, cid) in children.iter().enumerate() {
            let connector = if i == last_idx { "└──" } else { "├──" };
            // Find breakdownAdr for this child
            let breakdown = native_reqs
                .iter()
                .find(|e| e.frontmatter.id.as_deref() == Some(cid))
                .and_then(|e| e.frontmatter.breakdown_adr.as_deref())
                .unwrap_or("—");
            println!("{}  {} {}  (breakdownAdr: {})", indent, connector, cid, breakdown);
            // Recurse
            let child_indent = format!("{}  {}", indent, if i == last_idx { " " } else { "|" });
            print_tree(cid, derived_children, &child_indent, native_reqs);
        }
    }

    for pid in &top_parents {
        println!("{}", pid);
        print_tree(pid, &result.derived_children, "", &native_reqs);
    }
    println!("```");
    println!();

    println!("---");
    println!();

    // ── Section 4: Traceability Matrix ────────────────────────────────────────
    println!("## 4. Traceability Matrix");
    println!();

    let mut sorted_req_ids: Vec<&str> = native_reqs
        .iter()
        .filter_map(|e| e.frontmatter.id.as_deref())
        .collect();
    sorted_req_ids.sort();

    let mut sorted_tc_ids: Vec<&str> = native_tcs
        .iter()
        .filter_map(|e| e.frontmatter.id.as_deref())
        .collect();
    sorted_tc_ids.sort();

    if sorted_req_ids.is_empty() || sorted_tc_ids.is_empty() {
        println!("No requirements or test cases found.");
    } else {
        // Header row
        print!("| Requirement |");
        for tc_id in &sorted_tc_ids {
            print!(" {} |", tc_id);
        }
        println!(" Active TCs |");

        // Separator
        print!("|---|");
        for _ in &sorted_tc_ids {
            print!("---|");
        }
        println!("---|");

        // Data rows
        for req_id in &sorted_req_ids {
            print!("| {} |", req_id);
            let covering_tcs = result.verified_by.get(*req_id);
            let mut active_count = 0usize;
            for tc_id in &sorted_tc_ids {
                let covers = covering_tcs
                    .map(|tcs| tcs.iter().any(|t| t == tc_id))
                    .unwrap_or(false);
                if covers {
                    active_count += 1;
                    print!(" \u{2713} |");
                } else {
                    print!("  |");
                }
            }
            println!(" {} |", active_count);
        }
    }
    println!();

    println!("---");
    println!();

    // ── Section 5: Test Cases ─────────────────────────────────────────────────
    println!("## 5. Test Cases");
    println!();
    println!("| ID | Level | Gherkin Scenarios | Status | Verifies |");
    println!("|---|---|---|---|---|");
    let mut sorted_tcs = native_tcs.clone();
    sorted_tcs.sort_by_key(|e| e.frontmatter.id.as_deref().unwrap_or(""));
    for e in &sorted_tcs {
        let id = e.frontmatter.id.as_deref().unwrap_or("—");
        let level = e.frontmatter.test_level.as_deref().unwrap_or("—");
        let scenarios = count_gherkin_scenarios(&e.doc);
        let status = e.frontmatter.status.as_deref().unwrap_or("—");
        let verifies = e
            .frontmatter
            .verifies
            .as_ref()
            .map(|v| labelled(e, syscribe_model::link_types::BaseLink::Verifies, v).join(", "))
            .unwrap_or_else(|| "—".to_string());
        println!("| {} | {} | {} | {} | {} |", id, level, scenarios, status, verifies);
    }
    println!();

    // Level summary lines
    let l2_count = native_tcs
        .iter()
        .filter(|e| e.frontmatter.test_level.as_deref() == Some("L2"))
        .count();
    let l5_count = native_tcs
        .iter()
        .filter(|e| e.frontmatter.test_level.as_deref() == Some("L5"))
        .count();
    println!("L2 (analysis/review): {} test cases", l2_count);
    println!();
    println!("L5 (physical/HIL test): {} test cases", l5_count);
    println!();

    println!("---");
    println!();

    // ── Section 6: Architecture Decision Records ──────────────────────────────
    println!("## 6. Architecture Decision Records");
    println!();
    let mut sorted_adrs = native_adrs.clone();
    sorted_adrs.sort_by_key(|e| e.frontmatter.id.as_deref().unwrap_or(""));
    if sorted_adrs.is_empty() {
        println!("No ADRs found.");
    } else {
        println!("| ID | Status | Title |");
        println!("|---|---|---|");
        for e in &sorted_adrs {
            let id = e.frontmatter.id.as_deref().unwrap_or("—");
            let status = e.frontmatter.status.as_deref().unwrap_or("—");
            let title = e.frontmatter.name.as_deref().unwrap_or("—");
            println!("| {} | {} | {} |", id, status, title);
        }
    }
    println!();

    println!("---");
    println!();

    // ── Section 7: Satisfaction Links ─────────────────────────────────────────
    println!("## 7. Satisfaction Links");
    println!();

    // 7.1 Elements with satisfies
    println!("### 7.1 Elements with `satisfies`");
    println!();
    let with_satisfies: Vec<&RawElement> = elems
        .iter()
        .filter(|e| e.frontmatter.satisfies.as_ref().is_some_and(|v| !v.is_empty()))
        .collect();
    if with_satisfies.is_empty() {
        println!("None.");
    } else {
        println!("| Qualified Name | Domain | Satisfies |");
        println!("|---|---|---|");
        let mut sorted_ws = with_satisfies.clone();
        sorted_ws.sort_by_key(|e| e.qualified_name.as_str());
        for e in sorted_ws {
            let qn = &e.qualified_name;
            let domain = e.frontmatter.domain.as_deref().unwrap_or("—");
            // Display every satisfies target regardless of id-form vs qname-form —
            // `is_req_id` is a shape check meant for id-based cross-reference
            // resolution, not a display gate. Filtering on it here silently hid
            // qname-form targets even though they resolve correctly and correctly
            // suppress W300 elsewhere.
            let satisfies_targets: Vec<String> = labelled(
                e,
                syscribe_model::link_types::BaseLink::Satisfies,
                e.frontmatter.satisfies.as_ref().unwrap(),
            );
            let sat_str = if satisfies_targets.is_empty() {
                "—".to_string()
            } else {
                satisfies_targets.join(", ")
            };
            println!("| {} | {} | {} |", linked_label(qn, e, &vcfg), domain, sat_str);
        }
    }
    println!();

    // 7.2 Elements without satisfies
    // Only flag elements with `domain` set but no `satisfies` — these represent a meaningful
    // gap where the element has been deliberately classified but has no requirement allocation.
    // Structural sub-components (Motor, Rotor, IMU, …) that carry no domain are listed
    // separately as an informational count, not as gaps.
    println!("### 7.2 Architecture Elements without `satisfies`");
    println!();
    let domain_no_satisfies: Vec<&RawElement> = elems
        .iter()
        .filter(|e| {
            is_arch_element(e)
                && e.frontmatter.is_abstract != Some(true)
                && e.frontmatter.domain.is_some()
                && e.frontmatter.satisfies.as_ref().is_none_or(|v| v.is_empty())
        })
        .collect();
    if domain_no_satisfies.is_empty() {
        println!("> All domain-classified architecture elements have at least one satisfaction link.");
    } else {
        println!("The following elements have `domain` set but no `satisfies` — requirement allocation is missing:");
        println!();
        println!("| Qualified Name | Domain |");
        println!("|---|---|");
        let mut sorted_dns = domain_no_satisfies.clone();
        sorted_dns.sort_by_key(|e| e.qualified_name.as_str());
        for e in sorted_dns {
            let domain = e.frontmatter.domain.as_deref().unwrap_or("—");
            println!("| {} | {} |", linked_label(&e.qualified_name, e, &vcfg), domain);
        }
    }
    println!();
    // Informational: count structural sub-components (no domain, no satisfies)
    let structural_count = elems
        .iter()
        .filter(|e| {
            is_arch_element(e)
                && e.frontmatter.is_abstract != Some(true)
                && e.frontmatter.domain.is_none()
                && e.frontmatter.satisfies.as_ref().is_none_or(|v| v.is_empty())
        })
        .count();
    if structural_count > 0 {
        println!(
            "> {} structural sub-component(s) carry no `domain` or `satisfies` — this is expected for \
leaf hardware parts (Motor, Rotor, IMU, etc.) that are not directly allocated a requirement.",
            structural_count
        );
        println!();
    }

    println!("---");
    println!();

    // ── Section 8: Allocation Summary ─────────────────────────────────────────
    println!("## 8. Allocation Summary");
    println!();

    let alloc_elems: Vec<&RawElement> = elems
        .iter()
        .filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::Allocation)))
        .collect();

    if alloc_elems.is_empty() {
        println!("No Allocation elements found.");
    } else {
        // Collect rows: (group_name, from, to)
        let mut rows: Vec<(String, String, String)> = Vec::new();
        for alloc in &alloc_elems {
            let group_name = alloc
                .frontmatter
                .name
                .clone()
                .unwrap_or_else(|| alloc.qualified_name.clone());

            // Prefer top-level allocated_from / allocated_to
            if alloc.frontmatter.allocated_from.is_some() || alloc.frontmatter.allocated_to.is_some() {
                let from = alloc.frontmatter.allocated_from.as_ref()
                    .map(|v| v.join(", ")).unwrap_or_else(|| "—".into());
                let to = alloc.frontmatter.allocated_to.as_ref()
                    .map(|v| v.join(", ")).unwrap_or_else(|| "—".into());
                rows.push((group_name, from, to));
            } else if let Some(ref features) = alloc.frontmatter.features {
                // Look for allocatedFrom / allocatedTo in inline feature maps
                for feat in features {
                    if let serde_yaml::Value::Mapping(map) = feat {
                        let from = map
                            .get(serde_yaml::Value::String("allocatedFrom".into()))
                            .and_then(|v| v.as_str())
                            .unwrap_or("—")
                            .to_string();
                        let to = map
                            .get(serde_yaml::Value::String("allocatedTo".into()))
                            .and_then(|v| v.as_str())
                            .unwrap_or("—")
                            .to_string();
                        rows.push((group_name.clone(), from, to));
                    }
                }
                if features.is_empty() {
                    rows.push((group_name, "—".to_string(), "—".to_string()));
                }
            } else {
                rows.push((group_name, "—".to_string(), "—".to_string()));
            }
        }

        // Group by allocation element name
        let mut grouped: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for (group, from, to) in rows {
            grouped.entry(group).or_default().push((from, to));
        }

        for (group, pairs) in &grouped {
            println!("**{}**", group);
            println!();
            println!("| From | To |");
            println!("|---|---|");
            for (from, to) in pairs {
                println!("| {} | {} |", from, to);
            }
            println!();
        }
    }

    println!("---");
    println!();

    // ── Section 9: Open Gaps ──────────────────────────────────────────────────
    println!("## 9. Open Gaps");
    println!();

    // Requirements still at approved
    let approved_ids: Vec<&str> = native_reqs
        .iter()
        .filter(|e| e.frontmatter.status.as_deref() == Some("approved"))
        .filter_map(|e| e.frontmatter.id.as_deref())
        .collect();
    if approved_ids.is_empty() {
        println!("- No requirements remain at `approved` status.");
    } else {
        println!(
            "- Requirements still at `approved` (none have advanced to `implemented` or `verified`): {}",
            approved_ids.join(", ")
        );
    }

    // Leaf requirements with no SIL/ASIL
    let no_sil_ids: Vec<&str> = native_reqs
        .iter()
        .filter(|e| {
            let id = e.frontmatter.id.as_deref().unwrap_or("");
            !parent_ids.contains(id) // leaf only
                && e.frontmatter.sil_level.is_none()
                && e.frontmatter.asil_level.is_none()
                && !e.frontmatter.integrity_pending()
        })
        .filter_map(|e| e.frontmatter.id.as_deref())
        .collect();
    if no_sil_ids.is_empty() {
        println!("- All leaf requirements have SIL/ASIL classification.");
    } else {
        println!(
            "- Leaf requirements with no SIL/ASIL classification: {}",
            no_sil_ids.join(", ")
        );
    }

    // Non-abstract PartDef/Part with no satisfies and no domain
    let no_sat_no_domain: Vec<&str> = elems
        .iter()
        .filter(|e| {
            is_arch_element(e)
                && e.frontmatter.is_abstract != Some(true)
                && e.frontmatter.satisfies.as_ref().is_none_or(|v| v.is_empty())
                && e.frontmatter.domain.is_none()
        })
        .map(|e| e.qualified_name.as_str())
        .collect();
    if no_sat_no_domain.is_empty() {
        println!("- All non-abstract PartDef/Part elements have either `satisfies` or `domain` set.");
    } else {
        println!(
            "- Architecture elements (non-abstract PartDef/Part) with no `satisfies` and no `domain`: {}",
            no_sat_no_domain.join(", ")
        );
    }
    println!();

    println!("---");
    println!();

    // ── Section 10: Element Inventory by Package ──────────────────────────────
    println!("## 10. Element Inventory by Package");
    println!();

    // For each top-level package, count elements by type
    let mut pkg_map: BTreeMap<String, HashMap<String, usize>> = BTreeMap::new();
    for e in elems {
        let pkg = top_level_package(&e.file_path, &model_root_str);
        let type_str = e
            .frontmatter
            .element_type
            .as_ref()
            .map(query::type_label)
            .unwrap_or("Unknown")
            .to_string();
        *pkg_map.entry(pkg).or_default().entry(type_str).or_insert(0) += 1;
    }

    println!("| Package | Total | Top Element Types |");
    println!("|---|---|---|");
    for (pkg, type_counts) in &pkg_map {
        let total: usize = type_counts.values().sum();
        // Sort by count descending, take top 3
        let mut types: Vec<(&String, &usize)> = type_counts.iter().collect();
        types.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let top3: Vec<String> = types
            .iter()
            .take(3)
            .map(|(t, c)| format!("{}x{}", t, c))
            .collect();
        println!("| {} | {} | {} |", pkg, total, top3.join(", "));
    }
    println!();

    if error_count > 0 {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod cli_router_tests {
    use super::*;

    /// The clap registry is structurally valid and stays consistent with the embedded
    /// help pages: every command with a man page is a registered subcommand
    /// (REQ-TRS-CLI-008).
    #[test]
    fn clap_registry_matches_help_pages() {
        build_cli().debug_assert();
        let cli = build_cli();
        for (name, _) in help::commands() {
            assert!(
                cli.find_subcommand(name).is_some(),
                "command '{name}' has a man page but is not registered in build_cli()"
            );
        }
    }

    /// GH #174 — the report is titled from the model root package's `name:`,
    /// with a neutral fallback, never a fixed example name.
    #[test]
    fn report_title_comes_from_the_root_package_name() {
        let elem = |qname: &str, yaml: &str| RawElement {
            qualified_name: qname.to_string(),
            file_path: format!("{qname}/_index.md"),
            frontmatter: serde_yaml::from_str(yaml).unwrap(),
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: vec![],
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        };
        let named = [elem("", "type: Package\nname: EngineECU\n"), elem("Sub", "type: Package\nname: Other\n")];
        assert_eq!(report_title(&named), "EngineECU Validation Report");
        let unnamed_root = [elem("", "type: Package\nname: \"  \"\n")];
        assert_eq!(report_title(&unnamed_root), "Model Validation Report");
        let no_root = [elem("Sub", "type: Package\nname: Other\n")];
        assert_eq!(report_title(&no_root), "Model Validation Report");
    }
}
