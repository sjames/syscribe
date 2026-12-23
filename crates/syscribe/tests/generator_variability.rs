//! Generators receive the whole resolved variability contract (GH #592, `ADR-SYS-GEN-002`).
//!
//! TC-TRS-GENVAR-002..008 (L2, REQ-TRS-GENVAR-002..008) drive the real binary on variations of
//! `examples/staged-configuration`; TC-TRS-GENVAR-009 (L2, REQ-TRS-GENVAR-009) checks the reference aconfig
//! generator in `examples/generators/aconfig/`, and TC-TRS-GENVAR-001 (L4, REQ-TRS-GENVAR-001) runs it end to
//! end. The tests that run a Python generator are skipped when `python3` is not on PATH.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_name() == "__pycache__" {
            continue;
        }
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

fn tmp(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("syscribe-genvar-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// A private copy of `examples/staged-configuration/model` with a generator entry whose command does not
/// exist (`--print-request` never runs it), under `<tmp>/model`.
fn staged() -> PathBuf {
    let root = tmp("staged").join("model");
    copy_dir(&examples().join("staged-configuration/model"), &root);
    std::fs::write(root.join(".syscribe.toml"), "[plugins.probe]\nkind = \"generator\"\ncommand = \"./does-not-exist\"\n").unwrap();
    root
}

/// A private copy of the aconfig example (model, script and committed output).
fn aconfig() -> PathBuf {
    let d = tmp("aconfig");
    copy_dir(&examples().join("generators/aconfig"), &d);
    d
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

/// Replace `from` by `to` in `<root>/<rel>`, insisting it is there.
fn edit(root: &Path, rel: &str, from: &str, to: &str) {
    let p = root.join(rel);
    let t = std::fs::read_to_string(&p).unwrap();
    assert!(t.contains(from), "{rel} has no {from:?}:\n{t}");
    std::fs::write(p, t.replacen(from, to, 1)).unwrap();
}

const DEPLOY: &str = "Configurations/CONF-UAV-DEPLOY-001.md";
const FLIGHT: &str = "Configurations/CONF-UAV-FLIGHT-001.md";

/// G1: Telemetry left undecided at `load` (and nothing bound at `runtime`).
fn undecided_telemetry() -> PathBuf {
    let r = staged();
    edit(&r, DEPLOY, "features:\n  Features::Telemetry: true\n", "");
    edit(&r, DEPLOY, "  Features::Telemetry.mode: sport\n", "");
    edit(&r, FLIGHT, "parameterBindings:\n  Features::Telemetry.rateHz: 20\n", "");
    r
}

/// G2: Telemetry switched off at `load`.
fn deselected_telemetry() -> PathBuf {
    let r = staged();
    edit(&r, DEPLOY, "Features::Telemetry: true", "Features::Telemetry: false");
    edit(&r, DEPLOY, "  Features::Telemetry.mode: sport\n", "");
    edit(&r, FLIGHT, "parameterBindings:\n  Features::Telemetry.rateHz: 20\n", "");
    r
}

fn run(root: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().expect("spawn syscribe");
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code().unwrap_or(-1))
}

fn run_bare(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(args).output().expect("spawn syscribe");
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code().unwrap_or(-1))
}

/// `generate <alias> --print-request` (plus `extra`), parsed.
fn request(root: &Path, alias: &str, extra: &[&str]) -> Value {
    let mut args = vec!["generate", alias, "--print-request"];
    args.extend_from_slice(extra);
    let (o, e, c) = run(root, &args);
    assert_eq!(c, 0, "{args:?}: {e}");
    serde_json::from_str(&o).unwrap_or_else(|x| panic!("not one JSON object ({x}): {o}"))
}

fn variability(root: &Path, conf: &str, extra: &[&str]) -> Value {
    let mut args = vec!["--config", conf];
    args.extend_from_slice(extra);
    request(root, "probe", &args)["variability"].clone()
}

fn feature<'a>(v: &'a Value, qname: &str) -> &'a Value {
    v["features"].as_array().unwrap().iter().find(|f| f["qualifiedName"] == qname).unwrap_or_else(|| panic!("no feature {qname} in {v}"))
}

fn param<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| format!("{}.{}", p["featureQualifiedName"].as_str().unwrap(), p["name"].as_str().unwrap()) == key)
        .unwrap_or_else(|| panic!("no parameter {key} in {v}"))
}

/// Keys (`Features::X` / `Features::X.p`) of every open item.
fn open_keys(v: &Value) -> Vec<String> {
    let mut k: Vec<String> = v["features"].as_array().unwrap().iter().filter(|f| f["open"] == true).map(|f| f["qualifiedName"].as_str().unwrap().to_string()).collect();
    k.extend(
        v["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["open"] == true)
            .map(|p| format!("{}.{}", p["featureQualifiedName"].as_str().unwrap(), p["name"].as_str().unwrap())),
    );
    k.sort();
    k
}

/// Keys of every item `residual --json` lists as still bindable (not closed).
fn residual_keys(root: &Path, conf: &str) -> Vec<String> {
    let (o, e, c) = run(root, &["residual", "--config", conf, "--json"]);
    assert_eq!(c, 0, "{e}");
    let r: Value = serde_json::from_str(&o).unwrap();
    let mut k: Vec<String> = r["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["closed"] == false)
        .flat_map(|g| g["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()))
        .collect();
    k.sort();
    k
}

fn codes(root: &Path) -> String {
    run(root, &["validate"]).0
}

fn python3() -> bool {
    Command::new("python3").arg("--version").output().is_ok_and(|o| o.status.success())
}

/// Validate `v` against the published schema `name`.
fn schema_errors(name: &str, v: &Value) -> Option<String> {
    let (text, e, c) = run_bare(&["schema", name]);
    assert_eq!(c, 0, "no schema {name}: {e}");
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    let url = format!("https://syscribe.dev/schemas/{name}.schema.json");
    compiler.add_resource(&url, serde_json::from_str(&text).unwrap()).unwrap();
    let idx = compiler.compile(&url, &mut schemas).unwrap();
    schemas.validate(v, idx).err().map(|e| format!("{e:#}"))
}

/// Run a Python generator script on `req` and return its parsed response.
fn run_script(script: &Path, args: &[&str], req: &Value, cwd: &Path) -> Value {
    use std::io::Write;
    let mut child = Command::new("python3").arg(script).args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(req.to_string().as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

// ── TC-TRS-GENVAR-002: the variability object ─────────────────────────────────

#[test]
fn the_request_lists_every_feature_parameter_and_constraint_with_its_value() {
    let root = staged();
    for conf in ["CONF-UAV-BUILD-001", "CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        let v = variability(&root, conf, &[]);
        assert_eq!(v["configuration"], conf);
        assert_eq!(v["features"].as_array().unwrap().len(), 2, "{conf}: both features");
        assert_eq!(v["parameters"].as_array().unwrap().len(), 4, "{conf}: all four parameters");
        assert_eq!(v["constraints"].as_array().unwrap().len(), 1, "{conf}: the constraint");
        assert_eq!(v["constraints"][0]["id"], "PC-UAV-CURRENT");
        assert!(v["contractHash"].as_str().unwrap().starts_with("blake3:"));
        let stages: Vec<&str> = v["stages"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
        assert_eq!(stages, ["compile", "load", "runtime"]);
        assert_eq!(v["stages"][2]["binder"], "system");
        // every value `configure --json` (what `show` prints) gives is the same in the request
        let (o, e, c) = run(&root, &["configure", conf, "--json"]);
        assert_eq!(c, 0, "{e}");
        let cfg: Value = serde_json::from_str(&o).unwrap();
        let shown = cfg["parameters"].as_array().or_else(|| cfg["provenance"]["parameters"].as_array()).unwrap_or_else(|| panic!("{cfg}"));
        assert!(!shown.is_empty() || conf == "CONF-UAV-BUILD-001");
        for p in shown {
            let key = p["key"].as_str().unwrap();
            assert_eq!(param(&v, key)["value"], p["value"], "{conf} {key}");
        }
    }
    let flight = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    assert_eq!(flight["derivedFrom"], serde_json::json!(["CONF-UAV-DEPLOY-001", "CONF-UAV-BUILD-001"]));
    assert_eq!(param(&flight, "Features::Telemetry.mode")["value"], "sport");
    assert_eq!(param(&flight, "Features::Telemetry.mode")["decidedBy"], "CONF-UAV-DEPLOY-001");
    assert_eq!(param(&flight, "Features::Telemetry.mode")["stage"], "load");
    assert_eq!(param(&flight, "Features::Telemetry.rateHz")["source"], "own");
}

#[test]
fn nothing_is_filtered_out_of_the_request() {
    // a deselected feature's parameters, and a compile-only feature and parameter, are all sent
    let root = deselected_telemetry();
    let v = variability(&root, "CONF-UAV-DEPLOY-001", &[]);
    assert_eq!(feature(&v, "Features::Telemetry")["state"], "deselected");
    for p in ["Features::Telemetry.mode", "Features::Telemetry.rateHz"] {
        assert!(param(&v, p)["value"].is_null(), "{p} of a closed, deselected feature has no value");
    }
    let ac = aconfig();
    let v = request(&ac.join("model"), "aconfig", &["--config", "CONF-UAV-FLIGHT-001"])["variability"].clone();
    assert_eq!(feature(&v, "Features::Camera")["window"], serde_json::json!({"earliest": "compile", "latest": "compile"}));
    assert_eq!(param(&v, "Features::Propulsion.motorKV")["window"]["latest"], "compile");
}

#[test]
fn without_a_configuration_the_request_is_as_before() {
    let root = staged();
    let r = request(&root, "probe", &[]);
    for k in ["variability", "config", "effectiveParameters", "options"] {
        assert!(r.get(k).is_none(), "{k} without --config: {r}");
    }
    assert_eq!(r["protocolVersion"], 1);
    // the AIDL reference generator's committed output is still what it generates
    if python3() {
        let d = tmp("aidl");
        copy_dir(&examples().join("generators/aidl-stub"), &d);
        let (o, e, c) = run(&d.join("model"), &["generate", "aidl-stub", "--check"]);
        assert_eq!(c, 0, "{o}{e}");
    }
}

#[test]
fn the_request_is_deterministic() {
    let root = staged();
    let args = ["generate", "probe", "--print-request", "--config", "CONF-UAV-FLIGHT-001"];
    let (a, _, _) = run(&root, &args);
    let (b, _, _) = run(&root, &args);
    assert!(!a.is_empty());
    assert_eq!(a, b);
}

// ── TC-TRS-GENVAR-003: state and openness ─────────────────────────────────────

#[test]
fn an_unnamed_late_feature_is_undecided_and_open() {
    let root = undecided_telemetry();
    for conf in ["CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        let v = variability(&root, conf, &[]);
        let t = feature(&v, "Features::Telemetry");
        assert_eq!((t["state"].as_str(), t["open"].as_bool()), (Some("undecided"), Some(true)), "{conf}: {t}");
        assert!(t["source"].is_null());
    }
}

#[test]
fn a_feature_decided_before_runtime_is_closed() {
    let v = variability(&staged(), "CONF-UAV-FLIGHT-001", &[]);
    let t = feature(&v, "Features::Telemetry");
    assert_eq!((t["state"].as_str(), t["open"].as_bool(), t["stage"].as_str()), (Some("selected"), Some(false), Some("load")));
    let v = variability(&deselected_telemetry(), "CONF-UAV-FLIGHT-001", &[]);
    let t = feature(&v, "Features::Telemetry");
    assert_eq!((t["state"].as_str(), t["open"].as_bool()), (Some("deselected"), Some(false)));
}

#[test]
fn a_runtime_stage_value_is_an_initial_value_and_stays_open() {
    let root = undecided_telemetry();
    edit(&root, FLIGHT, "derivedFrom: CONF-UAV-DEPLOY-001\n", "derivedFrom: CONF-UAV-DEPLOY-001\nfeatures:\n  Features::Telemetry: true\n");
    let v = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    let t = feature(&v, "Features::Telemetry");
    assert_eq!((t["state"].as_str(), t["open"].as_bool(), t["stage"].as_str()), (Some("selected"), Some(true), Some("runtime")));
    // a value bound at runtime stays open too
    let v = variability(&staged(), "CONF-UAV-FLIGHT-001", &[]);
    let r = param(&v, "Features::Telemetry.rateHz");
    assert_eq!((r["value"].as_i64(), r["open"].as_bool()), (Some(20), Some(true)));
}

#[test]
fn fixed_derived_and_windowless_items_are_never_open() {
    let root = staged();
    edit(
        &root,
        "Features/Propulsion.md",
        "parameters:\n",
        "parameters:\n  - name: poles\n    type: ScalarValues::Integer\n    value: 14\n    bindingTime: runtime\n  - name: peakA\n    type: ScalarValues::Real\n    derivedFrom: \"Features::Propulsion.maxCurrentA * 2\"\n    bindingTime: runtime\n",
    );
    let v = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    assert_eq!(param(&v, "Features::Propulsion.poles")["open"], false);
    assert_eq!(param(&v, "Features::Propulsion.poles")["fixed"], true);
    assert_eq!(param(&v, "Features::Propulsion.peakA")["open"], false);
    assert_eq!(param(&v, "Features::Propulsion.peakA")["derivedFrom"], "Features::Propulsion.maxCurrentA * 2");
    let p = feature(&v, "Features::Propulsion");
    assert!(p["window"].is_null());
    assert_eq!(p["open"], false);
}

#[test]
fn a_default_decides_nothing() {
    let v = variability(&undecided_telemetry(), "CONF-UAV-FLIGHT-001", &[]);
    let r = param(&v, "Features::Telemetry.rateHz");
    assert_eq!((r["value"].as_i64(), r["source"].as_str(), r["open"].as_bool()), (Some(10), Some("default"), Some(true)));
    let m = param(&v, "Features::Telemetry.mode");
    assert_eq!((m["value"].as_str(), m["source"].as_str(), m["open"].as_bool()), (Some("normal"), Some("fallback"), Some(true)));
}

#[test]
fn open_items_agree_with_residual_before_runtime() {
    for (root, conf) in [
        (staged(), "CONF-UAV-BUILD-001"),
        (staged(), "CONF-UAV-DEPLOY-001"),
        (undecided_telemetry(), "CONF-UAV-DEPLOY-001"),
        (deselected_telemetry(), "CONF-UAV-DEPLOY-001"),
    ] {
        let v = variability(&root, conf, &[]);
        assert_eq!(open_keys(&v), residual_keys(&root, conf), "{conf} in {}", root.display());
    }
}

#[test]
fn a_project_stage_before_runtime_closes_what_it_decides() {
    let root = undecided_telemetry();
    let toml = std::fs::read_to_string(root.join(".syscribe.toml")).unwrap();
    std::fs::write(root.join(".syscribe.toml"), format!("{toml}\n[bindingTimes.field]\ndescription = \"field service\"\nafter = \"load\"\nbefore = \"runtime\"\n")).unwrap();
    write(
        &root,
        "Configurations/CONF-UAV-FIELD-001.md",
        "---\ntype: Configuration\nid: CONF-UAV-FIELD-001\nname: field\nstatus: approved\nfeatureModel: Features\nbindingStage: field\nderivedFrom: CONF-UAV-DEPLOY-001\nfeatures:\n  Features::Telemetry: true\n---\n\nField service.\n",
    );
    edit(&root, FLIGHT, "derivedFrom: CONF-UAV-DEPLOY-001", "derivedFrom: CONF-UAV-FIELD-001");
    let v = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    let names: Vec<&str> = v["stages"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["compile", "load", "field", "runtime"]);
    let t = feature(&v, "Features::Telemetry");
    assert_eq!((t["state"].as_str(), t["open"].as_bool(), t["stage"].as_str()), (Some("selected"), Some(false), Some("field")));
}

// ── TC-TRS-GENVAR-004: params export ──────────────────────────────────────────

fn export(root: &Path, conf: &str, extra: &[&str]) -> (String, String, i32) {
    let mut args = vec!["params", "export", "--config", conf];
    args.extend_from_slice(extra);
    run(root, &args)
}

fn header_hash(text: &str) -> String {
    text.lines().find_map(|l| l.strip_prefix("# projection-hash: ")).unwrap().to_string()
}

#[test]
fn params_export_keeps_an_undecided_features_parameters_and_marks_it() {
    let (undecided, e, c) = export(&undecided_telemetry(), "CONF-UAV-FLIGHT-001", &[]);
    assert_eq!(c, 0, "{e}");
    assert!(undecided.contains("FEAT-UAV-TELEM: false  # undecided"), "{undecided}");
    assert!(undecided.contains("    mode: normal") && undecided.contains("    rateHz: 10"), "{undecided}");
    let (deselected, e, c) = export(&deselected_telemetry(), "CONF-UAV-FLIGHT-001", &[]);
    assert_eq!(c, 0, "{e}");
    assert!(deselected.contains("FEAT-UAV-TELEM: false  # inherited from CONF-UAV-DEPLOY-001 (load)"), "{deselected}");
    assert!(!deselected.contains("mode:") && !deselected.contains("rateHz:"), "{deselected}");
    assert_ne!(header_hash(&undecided), header_hash(&deselected));
}

#[test]
fn a_required_parameter_of_an_undecided_feature_without_a_value_fails_the_export() {
    let root = undecided_telemetry();
    edit(&root, "Features/Telemetry.md", "    fallback: normal\n", "");
    let (_o, e, c) = export(&root, "CONF-UAV-FLIGHT-001", &[]);
    assert_eq!(c, 1);
    assert!(e.contains("FEAT-UAV-TELEM.mode"), "{e}");
    let (o, e, c) = export(&root, "CONF-UAV-FLIGHT-001", &["--allow-open"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("    mode: null  # OPEN"), "{o}");
}

#[test]
fn the_exported_file_passes_params_check_and_its_schema() {
    let root = undecided_telemetry();
    let dir = tmp("export");
    std::fs::create_dir_all(&dir).unwrap();
    let (file, schema) = (dir.join("values.yaml"), dir.join("values.schema.json"));
    let (_o, e, c) = export(&root, "CONF-UAV-FLIGHT-001", &["--out", file.to_str().unwrap(), "--schema", schema.to_str().unwrap()]);
    assert_eq!(c, 0, "{e}");
    let (o, e, c) = run(&root, &["params", "check", file.to_str().unwrap(), "--config", "CONF-UAV-FLIGHT-001"]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(o.contains("matches the contract"), "{o}");
    let values: Value = serde_yaml::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.add_resource("file:///values.schema.json", serde_json::from_str(&std::fs::read_to_string(&schema).unwrap()).unwrap()).unwrap();
    let idx = compiler.compile("file:///values.schema.json", &mut schemas).unwrap();
    schemas.validate(&values, idx).unwrap_or_else(|e| panic!("{e:#}\n{values}"));
    assert!(values["parameters"]["FEAT-UAV-TELEM"]["mode"].is_string());
}

// ── TC-TRS-GENVAR-005: E203 narrowed ──────────────────────────────────────────

/// G3: Telemetry undecided at `load`, but its `mode` bound there.
fn bound_before_its_feature() -> PathBuf {
    let r = undecided_telemetry();
    edit(&r, DEPLOY, "  Features::Propulsion.maxCurrentA: 45\n", "  Features::Propulsion.maxCurrentA: 45\n  Features::Telemetry.mode: sport\n");
    r
}

#[test]
fn a_parameter_of_an_undecided_feature_can_be_bound_and_is_inherited() {
    let root = bound_before_its_feature();
    let out = codes(&root);
    assert!(!out.contains("E203"), "{out}");
    let v = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    let m = param(&v, "Features::Telemetry.mode");
    assert_eq!((m["value"].as_str(), m["decidedBy"].as_str(), m["open"].as_bool()), (Some("sport"), Some("CONF-UAV-DEPLOY-001"), Some(false)));
    // feature-check gives the same answer
    let (o, _e, _c) = run(&root, &["feature-check"]);
    assert!(!o.contains("E203"), "{o}");
}

#[test]
fn e203_stays_for_a_deselected_feature_and_an_unstaged_configuration() {
    let root = bound_before_its_feature();
    edit(&root, DEPLOY, "derivedFrom: CONF-UAV-BUILD-001\n", "derivedFrom: CONF-UAV-BUILD-001\nfeatures:\n  Features::Telemetry: false\n");
    let out = codes(&root);
    assert!(out.contains("E203") && out.contains("CONF-UAV-DEPLOY-001"), "{out}");
    let (o, _e, _c) = run(&root, &["feature-check"]);
    assert!(o.contains("E203"), "feature-check agrees: {o}");

    let root = staged();
    write(
        &root,
        "Configurations/CONF-UAV-PLAIN-001.md",
        "---\ntype: Configuration\nid: CONF-UAV-PLAIN-001\nname: plain\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Propulsion: true\nparameterBindings:\n  Features::Propulsion.motorKV: 1000\n  Features::Telemetry.mode: eco\n---\n\nUnstaged.\n",
    );
    let out = codes(&root);
    assert!(out.lines().any(|l| l.contains("E203") && l.contains("CONF-UAV-PLAIN-001")), "{out}");
}

#[test]
fn a_binding_of_an_undecided_feature_is_still_checked() {
    let root = bound_before_its_feature();
    edit(&root, DEPLOY, "Features::Telemetry.mode: sport", "Features::Telemetry.mode: turbo");
    assert!(codes(&root).contains("E206"));
    let root = undecided_telemetry();
    edit(&root, FLIGHT, "derivedFrom: CONF-UAV-DEPLOY-001\n", "derivedFrom: CONF-UAV-DEPLOY-001\nparameterBindings:\n  Features::Telemetry.rateHz: 99\n");
    let out = codes(&root);
    assert!(out.contains("E205") && !out.contains("E203"), "{out}");
}

#[test]
fn a_later_deselection_drops_the_inherited_binding_without_an_error() {
    let root = bound_before_its_feature();
    edit(&root, FLIGHT, "derivedFrom: CONF-UAV-DEPLOY-001\n", "derivedFrom: CONF-UAV-DEPLOY-001\nfeatures:\n  Features::Telemetry: false\n");
    let out = codes(&root);
    assert!(!out.contains("E203") && !out.contains("E754"), "{out}");
    let v = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    assert_eq!(feature(&v, "Features::Telemetry")["state"], "deselected");
    assert_ne!(param(&v, "Features::Telemetry.mode")["value"], "sport", "the binding is not inherited");
}

#[test]
fn bind_accepts_and_refuses_what_validate_does() {
    let root = undecided_telemetry();
    let (o, e, c) = run(&root, &["bind", "CONF-UAV-DEPLOY-001", "Features::Telemetry.mode", "sport", "--dry-run"]);
    assert_eq!(c, 0, "{o}{e}");
    edit(&root, DEPLOY, "derivedFrom: CONF-UAV-BUILD-001\n", "derivedFrom: CONF-UAV-BUILD-001\nfeatures:\n  Features::Telemetry: false\n");
    let (o, e, c) = run(&root, &["bind", "CONF-UAV-DEPLOY-001", "Features::Telemetry.mode", "sport", "--dry-run"]);
    assert_ne!(c, 0, "{o}{e}");
    assert!(format!("{o}{e}").contains("E203"), "{o}{e}");
}

// ── TC-TRS-GENVAR-006: options ────────────────────────────────────────────────

/// A generator that saves its request beside the model and writes one file holding `options.flavour`.
fn options_model(options: &str) -> PathBuf {
    let root = staged();
    let script = root.join("gen.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\ncat > ../request.json\nflavour=$(sed -n 's/.*\"flavour\":\"\\([a-z]*\\)\".*/\\1/p' ../request.json)\nprintf '{\"files\":[{\"path\":\"out.txt\",\"content\":\"%s\\\\n\"}]}' \"$flavour\"\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(root.join(".syscribe.toml"), format!("[plugins.g]\nkind = \"generator\"\ncommand = \"./gen.sh\"\n{options}")).unwrap();
    root
}

#[test]
fn options_reach_the_generator_unchanged() {
    let root = options_model("[plugins.g.options]\nflavour = \"plain\"\nlevel = 3\nratio = 0.5\nlist = [\"a\", 2]\n[plugins.g.options.nested]\non = true\n");
    let (_o, e, c) = run(&root, &["generate", "g"]);
    assert_eq!(c, 0, "{e}");
    let req: Value = serde_json::from_str(&std::fs::read_to_string(root.parent().unwrap().join("request.json")).unwrap()).unwrap();
    assert_eq!(req["options"], serde_json::json!({"flavour": "plain", "level": 3, "ratio": 0.5, "list": ["a", 2], "nested": {"on": true}}));
    let none = options_model("");
    assert!(request(&none, "g", &[]).get("options").is_none());
}

#[test]
fn a_changed_option_makes_check_report_the_output() {
    let root = options_model("[plugins.g.options]\nflavour = \"plain\"\n");
    assert_eq!(run(&root, &["generate", "g"]).2, 0);
    assert_eq!(run(&root, &["generate", "g", "--check"]).2, 0);
    edit(&root, ".syscribe.toml", "flavour = \"plain\"", "flavour = \"spicy\"");
    let (o, _e, c) = run(&root, &["generate", "g", "--check"]);
    assert_eq!(c, 2, "{o}");
    assert!(o.contains("differs:") && o.contains("out.txt"), "{o}");
}

// ── TC-TRS-GENVAR-007: published schemas ──────────────────────────────────────

#[test]
fn the_schemas_are_published_without_a_model() {
    let (o, _e, c) = run_bare(&["schema"]);
    assert_eq!(c, 0);
    assert!(o.contains("| generator-request | 2.0 |") && o.contains("| generator-response | 1.0 |"), "{o}");
    for name in ["generator-request", "generator-response"] {
        let (o, e, c) = run_bare(&["schema", name]);
        assert_eq!(c, 0, "{e}");
        let s: Value = serde_json::from_str(&o).unwrap();
        assert_eq!(s["$schema"], "https://json-schema.org/draft/2020-12/schema");
    }
    let (o, _e, _c) = run_bare(&["capabilities", "--json"]);
    let caps: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(caps["jsonSchemas"]["generator-request"]["available"], true);
}

#[test]
fn real_traffic_validates_against_the_schemas() {
    let root = staged();
    for conf in ["CONF-UAV-BUILD-001", "CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        let r = request(&root, "probe", &["--config", conf]);
        assert_eq!(schema_errors("generator-request", &r), None, "{conf}");
    }
    assert_eq!(schema_errors("generator-request", &request(&root, "probe", &[])), None);
    assert!(schema_errors("generator-response", &serde_json::json!({"diagnostics": []})).is_some(), "a response without files does not validate");
    assert!(schema_errors("generator-response", &serde_json::json!({"files": [], "extra": 1})).is_some());
    if !python3() {
        return;
    }
    // the response of each reference generator
    let ac = aconfig();
    let req = request(&ac.join("model"), "aconfig", &["--config", "CONF-UAV-FLIGHT-001"]);
    assert_eq!(schema_errors("generator-request", &req), None);
    let resp = run_script(&ac.join("aconfig_gen.py"), &[], &req, &ac.join("model"));
    assert_eq!(schema_errors("generator-response", &resp), None);
    let aidl = tmp("aidl-schema");
    copy_dir(&examples().join("generators/aidl-stub"), &aidl);
    let req = request(&aidl.join("model"), "aidl-stub", &[]);
    assert_eq!(schema_errors("generator-request", &req), None);
    let resp = run_script(&aidl.join("aidl_stub.py"), &["--root", "Interfaces"], &req, &aidl.join("model"));
    assert_eq!(schema_errors("generator-response", &resp), None);
}

// ── TC-TRS-GENVAR-008: --print-request and --stage ────────────────────────────

#[test]
fn print_request_runs_nothing_and_writes_nothing() {
    let root = staged();
    let (o, e, c) = run(&root, &["generate", "probe", "--print-request", "--config", "CONF-UAV-DEPLOY-001"]);
    assert_eq!(c, 0, "{e}");
    let v: Value = serde_json::from_str(o.trim()).unwrap();
    assert_eq!(o.trim().lines().count(), 1, "one JSON object");
    assert_eq!(v["alias"], "probe");
    assert!(!root.join("generated").exists(), "nothing written");
}

#[test]
fn the_printed_request_gives_the_files_generate_writes() {
    if !python3() {
        return;
    }
    let ac = aconfig();
    let model = ac.join("model");
    let req = request(&model, "aconfig", &["--config", "CONF-UAV-FLIGHT-001"]);
    let resp = run_script(&ac.join("aconfig_gen.py"), &[], &req, &model);
    for f in resp["files"].as_array().unwrap() {
        let on_disk = std::fs::read_to_string(ac.join("generated").join(f["path"].as_str().unwrap())).unwrap();
        assert_eq!(f["content"].as_str().unwrap(), on_disk, "{}", f["path"]);
    }
}

#[test]
fn stage_overrides_the_configurations_and_is_recorded() {
    let root = staged();
    let v = variability(&root, "CONF-UAV-DEPLOY-001", &["--stage", "runtime"]);
    assert_eq!(v["stage"], "runtime");
    assert_eq!(param(&v, "Features::Telemetry.rateHz")["open"], true);
    if !python3() {
        return;
    }
    let ac = aconfig();
    let model = ac.join("model");
    let (_o, e, c) = run(&model, &["generate", "aconfig", "--config", "CONF-UAV-DEPLOY-001", "--stage", "runtime"]);
    assert_eq!(c, 0, "{e}");
    let m: Value = serde_json::from_str(&std::fs::read_to_string(ac.join("generated/.syscribe-generated.json")).unwrap()).unwrap();
    assert_eq!((m["config"].as_str(), m["stage"].as_str()), (Some("CONF-UAV-DEPLOY-001"), Some("runtime")));
    let (o, e, c) = run(&model, &["generate", "aconfig", "--check"]);
    assert_eq!(c, 0, "--check reuses the recorded stage: {o}{e}");
    let (o, _e, c) = run(&model, &["generate", "aconfig", "--check", "--stage", "load"]);
    assert_eq!(c, 2, "{o}");
}

#[test]
fn an_unstaged_configuration_has_no_stage_and_nothing_open() {
    let root = staged();
    write(
        &root,
        "Configurations/CONF-UAV-PLAIN-001.md",
        "---\ntype: Configuration\nid: CONF-UAV-PLAIN-001\nname: plain\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Propulsion: true\n---\n\nUnstaged.\n",
    );
    let v = variability(&root, "CONF-UAV-PLAIN-001", &[]);
    assert!(v["stage"].is_null());
    assert!(open_keys(&v).is_empty(), "{v}");
    assert!(v["features"].as_array().unwrap().iter().all(|f| f["state"] != "undecided"));
}

#[test]
fn usage_errors_exit_1() {
    let root = staged();
    for args in [
        &["generate", "probe", "--print-request", "--config", "CONF-UAV-DEPLOY-001", "--stage", "launch"][..],
        &["generate", "probe", "--print-request", "--stage", "load"][..],
        &["generate", "probe", "--print-request", "--check"][..],
        &["generate", "probe", "--print-request", "--dry-run"][..],
    ] {
        let (o, e, c) = run(&root, args);
        assert_eq!(c, 1, "{args:?}: {o}{e}");
        assert!(o.is_empty(), "{args:?} prints no request");
    }
}

// ── TC-TRS-GENVAR-009: the aconfig reference generator ────────────────────────

/// `(name, state, permission)` of each flag value in the textproto.
fn flag_values(text: &str) -> Vec<(String, String, String)> {
    let field = |block: &str, k: &str| block.lines().find_map(|l| l.trim().strip_prefix(&format!("{k}: ")).map(|v| v.trim_matches('"').to_string())).unwrap();
    text.split("flag_value {").skip(1).map(|b| (field(b, "name"), field(b, "state"), field(b, "permission"))).collect()
}

#[test]
fn the_aconfig_generator_maps_state_and_openness() {
    let ex = examples().join("generators/aconfig/generated");
    let values = flag_values(&std::fs::read_to_string(ex.join("flag_values.textproto")).unwrap());
    let get = |n: &str| values.iter().find(|v| v.0 == n).map(|v| (v.1.as_str(), v.2.as_str())).unwrap_or_else(|| panic!("no flag {n}"));
    assert_eq!(get("feat_uav_telem"), ("ENABLED", "READ_ONLY"), "selected at load: closed");
    assert_eq!(get("feat_uav_legacy"), ("DISABLED", "READ_ONLY"), "deselected at load: closed");
    assert_eq!(get("feat_uav_geofence"), ("ENABLED", "READ_WRITE"), "selected at runtime: open");
    assert_eq!(get("feat_uav_diaglog"), ("DISABLED", "READ_WRITE"), "undecided: open, off");
    assert_eq!(get("feat_uav_telem_encrypted"), ("ENABLED", "READ_ONLY"));
    assert_eq!(get("feat_uav_geofence_strict_mode"), ("DISABLED", "READ_WRITE"));
    assert!(!values.iter().any(|v| v.0.contains("camera") || v.0.contains("prop")), "no flag for compile-only or mandatory items");
}

#[test]
fn every_aconfig_name_follows_the_grammar() {
    let ex = examples().join("generators/aconfig/generated");
    let decl = std::fs::read_to_string(ex.join("flags.aconfig")).unwrap();
    let ident = |s: &str| !s.is_empty() && s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !s.contains("__");
    let quoted = |l: &str, k: &str| l.trim().strip_prefix(&format!("{k}: ")).map(|v| v.trim_matches('"').to_string());
    let package = decl.lines().find_map(|l| quoted(l, "package")).unwrap();
    assert!(package.contains('.') && package.split('.').all(ident), "{package}");
    let names: Vec<String> = decl.lines().filter_map(|l| quoted(l, "name")).collect();
    assert_eq!(names.len(), 6);
    assert!(names.iter().all(|n| ident(n)), "{names:?}");
    for k in ["namespace", "description", "bug"] {
        assert_eq!(decl.lines().filter_map(|l| quoted(l, k)).count(), 6, "every flag has {k}");
    }
    assert!(decl.starts_with("# GENERATED by syscribe generate aconfig from CONF-UAV-FLIGHT-001, CONF-UAV-DEPLOY-001, CONF-UAV-BUILD-001"));
}

#[test]
fn what_aconfig_cannot_express_is_named_in_diagnostics() {
    if !python3() {
        return;
    }
    let ac = aconfig();
    let (_o, e, c) = run(&ac.join("model"), &["generate", "aconfig", "--config", "CONF-UAV-FLIGHT-001"]);
    assert_eq!(c, 0, "{e}");
    for needle in ["Features::Telemetry.rateHz (ScalarValues::Real) is not Boolean", "Features::LegacyLink excludes Features::Telemetry", "Features::Geofence requires Features::Telemetry", "constraint PC-UAV-GEOFENCE-RATE"] {
        assert!(e.contains(needle), "{needle}: {e}");
    }
    // missing options fail the generator
    edit(&ac.join("model"), ".syscribe.toml", "namespace = \"uav_flight\"\n", "");
    let (_o, e, c) = run(&ac.join("model"), &["generate", "aconfig", "--config", "CONF-UAV-FLIGHT-001"]);
    assert_eq!(c, 1, "{e}");
    assert!(e.contains("namespace"), "{e}");
}

#[test]
fn the_committed_aconfig_example_is_up_to_date() {
    if !python3() {
        return;
    }
    let ac = aconfig();
    let (o, e, c) = run(&ac.join("model"), &["generate", "aconfig", "--check"]);
    assert_eq!(c, 0, "{o}{e}");
}

// ── TC-TRS-GENVAR-001 (L4): end to end through the reference generator ────────

#[test]
fn a_platform_file_follows_a_late_bound_feature_end_to_end() {
    if !python3() {
        return;
    }
    let ac = aconfig();
    let model = ac.join("model");
    let _ = std::fs::remove_dir_all(ac.join("generated"));
    let (_o, e, c) = run(&model, &["generate", "aconfig", "--config", "CONF-UAV-FLIGHT-001"]);
    assert_eq!(c, 0, "{e}");
    assert!(ac.join("generated/.syscribe-generated.json").exists());
    assert_eq!(run(&model, &["generate", "aconfig", "--check"]).2, 0);
    let before = std::fs::read_to_string(ac.join("generated/flag_values.textproto")).unwrap();
    assert_eq!(flag_values(&before).iter().find(|v| v.0 == "feat_uav_diaglog").map(|v| (v.1.as_str(), v.2.as_str())), Some(("DISABLED", "READ_WRITE")));

    // deployment now decides the diagnostics log: the file is stale until regenerated
    edit(&model, DEPLOY, "  Features::LegacyLink: false\n", "  Features::LegacyLink: false\n  Features::DiagnosticsLog: true\n");
    let (o, _e, c) = run(&model, &["generate", "aconfig", "--check"]);
    assert_eq!(c, 2, "{o}");
    assert!(o.contains("flag_values.textproto"), "{o}");
    assert_eq!(run(&model, &["generate", "aconfig", "--config", "CONF-UAV-FLIGHT-001"]).2, 0);
    let after = std::fs::read_to_string(ac.join("generated/flag_values.textproto")).unwrap();
    assert_eq!(flag_values(&after).iter().find(|v| v.0 == "feat_uav_diaglog").map(|v| (v.1.as_str(), v.2.as_str())), Some(("ENABLED", "READ_ONLY")));
    assert_eq!(run(&model, &["generate", "aconfig", "--check"]).2, 0);
    assert!(!codes(&model).contains("W554"));
}

// ── GH #606: window edge, implied selection, bindTo openness (TC-TRS-GENVAR-003/004) ──

/// Keys of every item `residual --json` lists as closed.
fn residual_closed_keys(root: &Path, conf: &str) -> Vec<String> {
    let (o, e, c) = run(root, &["residual", "--config", conf, "--json"]);
    assert_eq!(c, 0, "{e}");
    let r: Value = serde_json::from_str(&o).unwrap();
    let mut k: Vec<String> = r["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["closed"] == true)
        .flat_map(|g| g["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()))
        .collect();
    k.sort();
    k
}

/// The `provenance` of `configure <conf> --json` (what `show` prints).
fn configure_provenance(root: &Path, conf: &str) -> Value {
    let (o, e, c) = run(root, &["configure", conf, "--json"]);
    assert_eq!(c, 0, "{e}");
    serde_json::from_str::<Value>(&o).unwrap()["provenance"].clone()
}

fn assert_agrees_with_residual(root: &Path, conf: &str) {
    let v = variability(root, conf, &[]);
    assert_eq!(open_keys(&v), residual_keys(root, conf), "{conf} in {}", root.display());
}

/// Telemetry left undecided at `load`, its window closing exactly at `load`.
fn window_closing_at_load() -> PathBuf {
    let r = undecided_telemetry();
    edit(&r, "Features/Telemetry.md", "bindingTime: load\nlatestBindingTime: runtime\nparameters:", "bindingTime: load\nlatestBindingTime: load\nparameters:");
    r
}

#[test]
fn a_window_closing_at_the_stage_deselects_and_closes_the_feature() {
    let root = window_closing_at_load();
    for conf in ["CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        let v = variability(&root, conf, &[]);
        let t = feature(&v, "Features::Telemetry");
        assert_eq!((t["state"].as_str(), t["open"].as_bool()), (Some("deselected"), Some(false)), "{conf}: {t}");
        assert!(param(&v, "Features::Telemetry.mode")["value"].is_null(), "{conf}");
    }
    // residual lists it as closed, not as bindable at load
    assert!(!residual_keys(&root, "CONF-UAV-DEPLOY-001").contains(&"Features::Telemetry".to_string()));
    assert!(residual_closed_keys(&root, "CONF-UAV-DEPLOY-001").contains(&"Features::Telemetry".to_string()));
    assert_agrees_with_residual(&root, "CONF-UAV-DEPLOY-001");
    // params export writes it off and drops its parameters
    let (o, e, c) = export(&root, "CONF-UAV-DEPLOY-001", &[]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("FEAT-UAV-TELEM: false  # unselected"), "{o}");
    assert!(!o.contains("mode:"), "{o}");
    // and nothing can bind its parameters any more
    edit(&root, DEPLOY, "  Features::Propulsion.maxCurrentA: 45\n", "  Features::Propulsion.maxCurrentA: 45\n  Features::Telemetry.mode: sport\n");
    let out = codes(&root);
    assert!(out.lines().any(|l| l.contains("E203") && l.contains("CONF-UAV-DEPLOY-001")), "{out}");
}

#[test]
fn a_mandatory_feature_no_configuration_names_is_selected() {
    let root = staged();
    edit(&root, "Configurations/CONF-UAV-BUILD-001.md", "features:\n  Features::Propulsion: true\n", "");
    assert!(!codes(&root).contains("E203"), "binding a mandatory feature's parameters is valid");
    for conf in ["CONF-UAV-BUILD-001", "CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        let v = variability(&root, conf, &[]);
        let p = feature(&v, "Features::Propulsion");
        assert_eq!((p["state"].as_str(), p["open"].as_bool(), p["source"].as_str()), (Some("selected"), Some(false), Some("mandatory")), "{conf}: {p}");
        assert!(schema_errors("generator-request", &request(&root, "probe", &["--config", conf])).is_none());
    }
    let v = variability(&root, "CONF-UAV-DEPLOY-001", &[]);
    assert_eq!(param(&v, "Features::Propulsion.motorKV")["value"], 1000);
    // the export is the one naming it gives
    let (implied, e, c) = export(&root, "CONF-UAV-DEPLOY-001", &[]);
    assert_eq!(c, 0, "{e}");
    let (named, _e, _c) = export(&staged(), "CONF-UAV-DEPLOY-001", &[]);
    assert_eq!(implied, named);
    // configure (and show) list the selection and its parameters
    let prov = configure_provenance(&root, "CONF-UAV-BUILD-001");
    let s = prov["selections"].as_array().unwrap().iter().find(|s| s["feature"] == "Features::Propulsion").unwrap_or_else(|| panic!("{prov}"));
    assert_eq!((s["selected"].as_bool(), s["source"]["kind"].as_str()), (Some(true), Some("mandatory")));
    let prov = configure_provenance(&root, "CONF-UAV-DEPLOY-001");
    assert!(prov["parameters"].as_array().unwrap().iter().any(|p| p["key"] == "Features::Propulsion.motorKV" && p["value"] == 1000), "{prov}");
}

/// A `Lora` child of `Telemetry` (window load..runtime), selected by `conf_file`; Telemetry named nowhere.
fn lora_selected_by(conf_file: &str, anchor: &str, replacement: &str) -> PathBuf {
    let root = undecided_telemetry();
    write(
        &root,
        "Features/Lora.md",
        "---\ntype: FeatureDef\nid: FEAT-UAV-LORA\nname: Lora\nparentFeature: Features::Telemetry\nbindingTime: load\nlatestBindingTime: runtime\n---\n\nA LoRa radio.\n",
    );
    edit(&root, conf_file, anchor, replacement);
    root
}

#[test]
fn a_parent_implied_by_a_selected_child_is_selected() {
    // the child selected at load: the parent is selected and closed, decided where the child is
    let root = lora_selected_by(DEPLOY, "derivedFrom: CONF-UAV-BUILD-001\n", "derivedFrom: CONF-UAV-BUILD-001\nfeatures:\n  Features::Lora: true\n");
    edit(&root, DEPLOY, "  Features::Propulsion.maxCurrentA: 45\n", "  Features::Propulsion.maxCurrentA: 45\n  Features::Telemetry.mode: sport\n");
    assert!(!codes(&root).contains("E203"), "binding a parameter of an implied parent is valid");
    for conf in ["CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        let v = variability(&root, conf, &[]);
        let t = feature(&v, "Features::Telemetry");
        assert_eq!(
            (t["state"].as_str(), t["open"].as_bool(), t["source"].as_str(), t["decidedBy"].as_str(), t["stage"].as_str()),
            (Some("selected"), Some(false), Some("implied"), Some("CONF-UAV-DEPLOY-001"), Some("load")),
            "{conf}: {t}"
        );
        assert_eq!(param(&v, "Features::Telemetry.mode")["value"], "sport");
        assert!(schema_errors("generator-request", &request(&root, "probe", &["--config", conf])).is_none());
    }
    assert!(!residual_keys(&root, "CONF-UAV-DEPLOY-001").contains(&"Features::Telemetry".to_string()));
    assert_agrees_with_residual(&root, "CONF-UAV-DEPLOY-001");
    let (o, e, c) = export(&root, "CONF-UAV-FLIGHT-001", &[]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("FEAT-UAV-TELEM: true  # implied by Features::Lora (load)"), "{o}");
    assert!(o.contains("    mode: sport") && o.contains("    rateHz: 10"), "{o}");

    // the child selected at runtime is an initial value: the parent is selected and stays open
    let root = lora_selected_by(FLIGHT, "derivedFrom: CONF-UAV-DEPLOY-001\n", "derivedFrom: CONF-UAV-DEPLOY-001\nfeatures:\n  Features::Lora: true\n");
    let v = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    let t = feature(&v, "Features::Telemetry");
    assert_eq!((t["state"].as_str(), t["open"].as_bool(), t["stage"].as_str()), (Some("selected"), Some(true), Some("runtime")), "{t}");
    let v = variability(&root, "CONF-UAV-DEPLOY-001", &[]);
    assert_eq!(feature(&v, "Features::Telemetry")["state"], "undecided");
}

/// Telemetry gets `downlinkA`, spread from `Features::Propulsion.maxCurrentA` by `bindTo:` (written `target`).
fn bind_to(target: &str) -> PathBuf {
    let root = staged();
    edit(
        &root,
        "Features/Telemetry.md",
        "parameters:\n",
        &format!("parameters:\n  - name: downlinkA\n    type: ScalarValues::Real\n    unit: A\n    range: \"0..60\"\n    bindTo: {target}\n    bindingTime: load\n    latestBindingTime: runtime\n"),
    );
    root
}

#[test]
fn binding_the_bind_to_source_closes_the_parameters_it_spreads_to() {
    for target in ["Features::Propulsion.maxCurrentA", "FEAT-UAV-PROP.maxCurrentA"] {
        let root = bind_to(target);
        let out = codes(&root);
        assert!(!out.contains("E202") && !out.contains("E229"), "{out}");
        for conf in ["CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
            let v = variability(&root, conf, &[]);
            let d = param(&v, "Features::Telemetry.downlinkA");
            assert_eq!(
                (d["value"].as_i64(), d["source"].as_str(), d["decidedBy"].as_str(), d["stage"].as_str(), d["open"].as_bool()),
                (Some(45), Some("bindTo"), Some("CONF-UAV-DEPLOY-001"), Some("load"), Some(false)),
                "{target} {conf}: {d}"
            );
        }
        assert!(!residual_keys(&root, "CONF-UAV-DEPLOY-001").contains(&"Features::Telemetry.downlinkA".to_string()));
        assert_agrees_with_residual(&root, "CONF-UAV-DEPLOY-001");
        // show and configure give the same source and stage
        let prov = configure_provenance(&root, "CONF-UAV-DEPLOY-001");
        let p = prov["parameters"].as_array().unwrap().iter().find(|p| p["key"] == "Features::Telemetry.downlinkA").unwrap_or_else(|| panic!("{prov}"));
        assert_eq!((p["value"].as_i64(), p["source"]["kind"].as_str(), p["stage"].as_str()), (Some(45), Some("bindTo"), Some("load")));
        let (o, e, c) = export(&root, "CONF-UAV-FLIGHT-001", &[]);
        assert_eq!(c, 0, "{e}");
        assert!(o.contains(&format!("    downlinkA: 45  # unit: A; range: 0..60; source: bindTo {target} (load)")), "{o}");
    }

    // the source unbound: the parameter stays open and residual lists it
    let root = bind_to("Features::Propulsion.maxCurrentA");
    edit(&root, DEPLOY, "  Features::Propulsion.maxCurrentA: 45\n", "");
    let v = variability(&root, "CONF-UAV-DEPLOY-001", &[]);
    assert_eq!(param(&v, "Features::Telemetry.downlinkA")["open"], true);
    assert!(residual_keys(&root, "CONF-UAV-DEPLOY-001").contains(&"Features::Telemetry.downlinkA".to_string()));
    assert_agrees_with_residual(&root, "CONF-UAV-DEPLOY-001");

    // the source bound at runtime is an initial value: the parameter takes it and stays open
    edit(&root, FLIGHT, "  Features::Telemetry.rateHz: 20\n", "  Features::Telemetry.rateHz: 20\n  Features::Propulsion.maxCurrentA: 50\n");
    let v = variability(&root, "CONF-UAV-FLIGHT-001", &[]);
    let d = param(&v, "Features::Telemetry.downlinkA");
    assert_eq!((d["value"].as_i64(), d["stage"].as_str(), d["open"].as_bool()), (Some(50), Some("runtime"), Some(true)), "{d}");
}

/// GH #618 (`REQ-TRS-HPLE-008`): the same edge written the new way — `drives:` on
/// `Features::Propulsion.maxCurrentA` — decides `downlinkA` exactly like `bindTo:`, with source `drives`.
#[test]
fn binding_the_driver_closes_the_parameters_it_drives() {
    for target in ["Features::Telemetry.downlinkA", "FEAT-UAV-TELEM.downlinkA"] {
        let root = staged();
        edit(
            &root,
            "Features/Telemetry.md",
            "parameters:\n",
            "parameters:\n  - name: downlinkA\n    type: ScalarValues::Real\n    unit: A\n    range: \"0..60\"\n    bindingTime: load\n    latestBindingTime: runtime\n",
        );
        edit(&root, "Features/Propulsion.md", "    fallback: 30\n", &format!("    fallback: 30\n    drives: [{target}]\n"));
        let out = codes(&root);
        assert!(!out.contains("E202") && !out.contains("E229") && !out.contains("E256") && !out.contains("E257") && !out.contains("W256"), "{out}");
        for conf in ["CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
            let v = variability(&root, conf, &[]);
            let d = param(&v, "Features::Telemetry.downlinkA");
            assert_eq!(
                (d["value"].as_i64(), d["source"].as_str(), d["decidedBy"].as_str(), d["stage"].as_str(), d["open"].as_bool()),
                (Some(45), Some("drives"), Some("CONF-UAV-DEPLOY-001"), Some("load"), Some(false)),
                "{target} {conf}: {d}"
            );
        }
        assert!(!residual_keys(&root, "CONF-UAV-DEPLOY-001").contains(&"Features::Telemetry.downlinkA".to_string()));
        assert_agrees_with_residual(&root, "CONF-UAV-DEPLOY-001");
        let prov = configure_provenance(&root, "CONF-UAV-DEPLOY-001");
        let p = prov["parameters"].as_array().unwrap().iter().find(|p| p["key"] == "Features::Telemetry.downlinkA").unwrap_or_else(|| panic!("{prov}"));
        assert_eq!((p["value"].as_i64(), p["source"]["kind"].as_str(), p["stage"].as_str()), (Some(45), Some("drives"), Some("load")));
        let (o, e, c) = export(&root, "CONF-UAV-FLIGHT-001", &[]);
        assert_eq!(c, 0, "{e}");
        assert!(o.contains("    downlinkA: 45  # unit: A; range: 0..60; source: drives Features::Propulsion.maxCurrentA (load)"), "{o}");
        assert!(schema_errors("generator-request", &request(&root, "probe", &["--config", "CONF-UAV-DEPLOY-001"])).is_none());
    }
}
