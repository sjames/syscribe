//! TC-TRS-CAPS-002 / TC-TRS-CAPS-005 (GH #629, `ADR-SYS-CAPS-001`): the model-format capability registry, as
//! `capabilities` reports it and as a model requires it.

mod common;

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

fn run(model: Option<&Path>, args: &[&str]) -> (String, String, i32) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_syscribe"));
    if let Some(m) = model {
        c.arg("-m").arg(m);
    }
    let o = c.args(args).stdin(Stdio::null()).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
}

fn capabilities() -> Value {
    let (o, e, c) = run(None, &["capabilities", "--json"]);
    assert_eq!(c, 0, "{e}");
    serde_json::from_str(&o).unwrap()
}

/// Every addition since v0.66.0 (the ADR's Context table) and the three older entries of the former `W329` table.
const BACKFILL: &[(&str, &str)] = &[
    ("userTypes", "0.67.0"),
    ("recurrence", "0.67.0"),
    ("linkProvenance", "0.67.0"),
    ("filelessBaselines", "0.67.0"),
    ("usageSubsetting", "0.67.0"),
    ("unconditionalLoop", "0.67.0"),
    ("unitTable", "0.67.0"),
    ("budgetVerification", "0.67.0"),
    ("commitEvidenceRepo", "0.67.0"),
    ("requirementLint", "0.67.0"),
    ("evidenceTransfer", "0.67.0"),
    ("claimLease", "0.67.0"),
    ("blockedByQuestion", "0.67.0"),
    ("usageCompleteness", "0.67.0"),
    ("entryValuePlaceholders", "0.67.0"),
    ("planningPriority", "0.67.0"),
    ("planningAcceptance", "0.67.0"),
    ("effectiveSelection", "0.67.0"),
    ("oneSidedRange", "0.67.0"),
    ("residualConstraints", "0.67.0"),
    ("actionRanSteps", "0.67.0"),
    ("configurationOverrides", "0.67.0"),
    ("parameterDrives", "0.67.0"),
    ("crossTierConstraints", "0.67.0"),
    ("featureExports", "0.67.0"),
    ("realisationStage", "0.67.0"),
    ("featureLifecycle", "0.67.0"),
    ("runtimeGuards", "0.67.0"),
    ("parameterDerivedFrom", "0.61.0"),
    ("calculationBuildVar", "0.61.0"),
    ("amendments", "0.59.0"),
    ("interactionCoverage", "0.68.0"),
    ("sysmlFeatureConditions", "0.69.0"),
    ("stateEntryConditions", "0.70.0"),
];

#[test]
fn capabilities_json_lists_every_model_format_capability() {
    let v = capabilities();
    let mf = v["modelFormat"].as_object().unwrap_or_else(|| panic!("modelFormat is an object: {v}"));
    for (name, since) in BACKFILL {
        let e = mf.get(*name).unwrap_or_else(|| panic!("{name} missing from modelFormat"));
        assert_eq!(e["since"], *since, "{name}: {e}");
    }
    for (name, e) in mf {
        let first = name.chars().next().unwrap();
        assert!(first.is_ascii_lowercase() && name.chars().all(|c| c.is_ascii_alphanumeric()), "camelCase: {name}");
        assert!(e["since"].as_str().is_some_and(|s| s.split('.').count() == 3), "{name}: {e}");
        let covers = e["covers"].as_array().unwrap_or_else(|| panic!("{name}: covers"));
        assert!(!covers.is_empty() && covers.iter().all(|c| c.as_str().is_some_and(|s| !s.is_empty())), "{name}: {e}");
        assert!(e["ref"].as_str().is_some_and(|r| !r.is_empty()), "{name}: {e}");
    }
    let p = &mf["planningPriority"];
    assert!(p["covers"].as_array().unwrap().iter().any(|c| c == "PlanningItem.priority"), "{p}");
    assert_eq!(p["ref"], "GH #622");
    let a = &mf["planningAcceptance"];
    assert!(a["covers"].as_array().unwrap().iter().any(|c| c == "PlanningItem.evidence[].criterion"), "{a}");
    // The command map keeps its meaning: model-format names are not mixed into it.
    assert!(v["features"].get("planningPriority").is_none());
}

#[test]
fn the_text_form_lists_the_model_format_section() {
    let (t, _e, c) = run(None, &["capabilities"]);
    assert_eq!(c, 0);
    assert!(t.contains("## Model format"), "{t}");
    for (name, since) in BACKFILL {
        assert!(t.contains(&format!("{name} ({since})")), "{name}: {t}");
    }
}

#[test]
fn the_capabilities_document_matches_its_published_schema() {
    let (list, _e, c) = run(None, &["schema"]);
    assert_eq!(c, 0);
    assert!(list.contains("| capabilities |"), "{list}");
    let (text, e, c) = run(None, &["schema", "capabilities"]);
    assert_eq!(c, 0, "{e}");
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    let url = "https://syscribe.dev/schemas/capabilities.schema.json";
    compiler.add_resource(url, serde_json::from_str(&text).unwrap()).unwrap();
    let idx = compiler.compile(url, &mut schemas).unwrap();
    let doc = capabilities();
    if let Err(err) = schemas.validate(&doc, idx) {
        panic!("capabilities does not match its schema:\n{err:#}");
    }
    // With `-m`, modelMinVersion and modelRequires are part of the same contract.
    let m = Model::new("[syscribe]\nrequires = [\"planningPriority\"]\n");
    let (o, e, c) = run(Some(&m.root), &["capabilities", "--json"]);
    assert_eq!(c, 0, "{e}");
    let withm: Value = serde_json::from_str(&o).unwrap();
    assert!(schemas.validate(&withm, idx).is_ok(), "{withm}");
    // A document missing modelFormat's entry shape is rejected.
    let mut bad = doc.clone();
    bad["modelFormat"]["planningPriority"] = serde_json::json!({"since": 7});
    assert!(schemas.validate(&bad, idx).is_err());
    let contract = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/releases/json-contract.md")).unwrap();
    assert!(contract.contains("| `capabilities` |"), "json-contract.md lists capabilities");
}

#[test]
fn the_lsp_initialize_result_carries_the_model_format_registry() {
    let model = common::fixture_copy();
    let mut lsp = common::Lsp::start(&model);
    let init = lsp.initialize();
    let doc = &init["capabilities"]["experimental"]["syscribe"];
    let cli = capabilities();
    assert_eq!(doc["modelFormat"], cli["modelFormat"]);
    assert_eq!(doc["build"], cli["build"]);
    lsp.shutdown();
}

struct Model {
    root: PathBuf,
}

impl Model {
    fn new(toml: &str) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-caps-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Planning")).unwrap();
        std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
        std::fs::write(root.join("Planning/PI-001.md"), "---\ntype: PlanningItem\nid: PI-001\nname: Work\nstatus: todo\nitemType: task\npriority: high\nparent: PI-002\n---\n").unwrap();
        std::fs::write(root.join("Planning/PI-002.md"), "---\ntype: PlanningItem\nid: PI-002\nname: Epic\nstatus: todo\nitemType: feature\nachieves: [REQ-001]\n---\n").unwrap();
        std::fs::write(root.join("REQ-001.md"), "---\ntype: Requirement\nid: REQ-001\nname: Thing\nstatus: draft\n---\n\nThe system shall work.\n").unwrap();
        std::fs::write(root.join(".syscribe.toml"), toml).unwrap();
        Model { root }
    }
}

fn mcp_initializes(root: &Path) -> bool {
    let mut m = common::Mcp::start(root);
    let init = m.initialize();
    let ok = init.pointer("/serverInfo").is_some() || init.pointer("/result/serverInfo").is_some();
    m.close_stdin_and_wait(std::time::Duration::from_secs(20));
    ok
}

#[test]
fn a_front_end_checks_a_capability_and_a_model_requires_it_end_to_end() {
    // 1. The front end asks the binary instead of grepping a template.
    assert!(capabilities()["modelFormat"]["planningPriority"].is_object());
    // 2. A model that uses PlanningItem.priority requires it, and every entry point loads it.
    let m = Model::new("[syscribe]\nminVersion = \"0.59.0\"\nrequires = [\"planningPriority\"]\n");
    let (o, e, c) = run(Some(&m.root), &["validate"]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(!o.contains("W329") && !e.contains("W329"), "{o}{e}");
    let (o, _e, _c) = run(Some(&m.root), &["capabilities", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["modelRequires"], serde_json::json!(["planningPriority"]), "{o}");
    assert_eq!(v["modelMinVersion"], "0.59.0");
    assert!(mcp_initializes(&m.root));
    let mut lsp = common::Lsp::start(&m.root);
    let init = lsp.initialize();
    assert!(init["capabilities"].is_object(), "{init}");
    lsp.shutdown();
    // 3. Without the requires entry the same model is told what to add.
    let plain = Model::new("[syscribe]\nminVersion = \"0.59.0\"\n");
    let (o, e, _c) = run(Some(&plain.root), &["validate"]);
    let all = format!("{o}{e}");
    assert!(all.contains("W329") && all.contains("planningPriority") && all.contains("requires"), "{all}");
    // 4. A misspelt capability is refused by every entry point, with a suggestion.
    let typo = Model::new("[syscribe]\nrequires = [\"planningPriorty\"]\n");
    for args in [&["validate"][..], &["mcp"][..], &["lsp"][..]] {
        let (o, e, c) = run(Some(&typo.root), args);
        let all = format!("{o}{e}");
        assert_eq!(c, 1, "{args:?}: {all}");
        assert!(all.contains("planningPriorty") && all.contains("planningPriority") && all.contains("did you mean"), "{args:?}: {all}");
    }
}
