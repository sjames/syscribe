//! Runtime guards in the generator contract (GH #620 item 2, `ADR-SYS-GEN-003`).
//!
//! - TC-TRS-BT-051 (REQ-TRS-BT-050): `variability.guards[]` lists each rule the open items can break, with the
//!   set and status of `residual --json` `breakable[]`, stable ids, items, `checkAt`; omitted when empty.
//! - TC-TRS-BT-052 (REQ-TRS-BT-051): `expr` is a normalised tree over the open items only: closed items
//!   substituted and simplified, `appliesWhen:` as an implication, derived parameters inlined, literals in the
//!   declared unit, `null` with a `reason` for what the tree cannot express; it is published in the schema.
//! - TC-TRS-BT-053 (REQ-TRS-BT-052): `params check --json` names the guard of each finding and undetermined
//!   entry, and a guard's `expr` is false exactly when `params check` reports that guard (differential).
//! - TC-TRS-BT-054 (REQ-TRS-BT-053): the Python reference evaluator in `examples/generators/guards/` agrees with
//!   `params check`, and the aconfig generator names each guard id in its diagnostics. Skipped without `python3`.

#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn tmp(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("syscribe-guards-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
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

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

fn run(root: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().expect("spawn syscribe");
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code().unwrap_or(-1))
}

fn python3() -> bool {
    Command::new("python3").arg("--version").output().is_ok_and(|o| o.status.success())
}

/// A private copy of the aconfig example; returns `(example dir, model dir)`.
fn aconfig() -> (PathBuf, PathBuf) {
    let d = tmp("aconfig");
    copy_dir(&examples().join("generators/aconfig"), &d);
    let m = d.join("model");
    (d, m)
}

const FEATURES_INDEX: &str = "---
type: Package
name: Features
parameterConstraints:
  - id: PC-G-SUM
    expression: \"Features::A.x + Features::B.y <= 100\"
  - id: PC-G-DIST
    expression: \"Features::B.d <= 2 km\"
  - id: PC-G-TOTAL
    expression: \"Features::B.total <= 150\"
  - id: PC-G-MAX
    expression: \"max(Features::B.y, 3) <= 50\"
    severity: warning
---

The guarded feature model.
";

/// A fixture with one closed and one open parameter in a sum, a unit literal, a derived parameter, a function
/// call and an or-group over two open features, staged at `compile`.
fn fixture() -> PathBuf {
    let root = tmp("fixture").join("model");
    write(&root, "_index.md", "---\ntype: Package\nname: Guarded\n---\n\nRuntime guards.\n");
    write(&root, ".syscribe.toml", "[plugins.probe]\nkind = \"generator\"\ncommand = \"./does-not-exist\"\n");
    write(&root, "Features/_index.md", FEATURES_INDEX);
    write(
        &root,
        "Features/A.md",
        "---\ntype: FeatureDef\nid: FEAT-G-A\nname: A\ngroupKind: optional\nparameters:\n  - name: x\n    type: ScalarValues::Real\n    range: \"0..100\"\n    bindingTime: compile\n---\n\nA.\n",
    );
    write(
        &root,
        "Features/B.md",
        "---\ntype: FeatureDef\nid: FEAT-G-B\nname: B\ngroupKind: optional\nparameters:\n  - name: y\n    type: ScalarValues::Real\n    range: \"0..100\"\n    default: 10\n    bindingTime: load\n    latestBindingTime: runtime\n  - name: d\n    type: ScalarValues::Real\n    unit: m\n    range: \"0..5000\"\n    default: 100\n    bindingTime: load\n    latestBindingTime: runtime\n  - name: total\n    type: ScalarValues::Real\n    derivedFrom: \"y * 2\"\n---\n\nB.\n",
    );
    write(&root, "Features/Sensors.md", "---\ntype: FeatureDef\nid: FEAT-G-SENSORS\nname: Sensors\ngroupKind: or\n---\n\nAt least one sensor.\n");
    for (id, n) in [("FEAT-G-LIDAR", "Lidar"), ("FEAT-G-RADAR", "Radar")] {
        write(
            &root,
            &format!("Features/Sensors/{n}.md"),
            &format!("---\ntype: FeatureDef\nid: {id}\nname: {n}\ngroupKind: optional\nbindingTime: load\nlatestBindingTime: runtime\n---\n\n{n}.\n"),
        );
    }
    write(
        &root,
        "Configurations/CONF-G-BUILD-001.md",
        "---\ntype: Configuration\nid: CONF-G-BUILD-001\nname: build\nstatus: draft\nfeatureModel: Features\nbindingStage: compile\nfeatures:\n  Features::A: true\n  Features::B: true\n  Features::Sensors: true\nparameterBindings:\n  Features::A.x: 40\n---\n\nBuild.\n",
    );
    root
}

/// A private copy of `examples/<name>/model` with a generator entry `probe` (`--print-request` never runs it).
fn example_with_probe(name: &str) -> PathBuf {
    let root = tmp(name).join("model");
    copy_dir(&examples().join(name).join("model"), &root);
    let toml = root.join(".syscribe.toml");
    let mut t = std::fs::read_to_string(&toml).unwrap_or_default();
    t.push_str("\n[plugins.probe]\nkind = \"generator\"\ncommand = \"./does-not-exist\"\n");
    std::fs::write(toml, t).unwrap();
    root
}

fn request(root: &Path, alias: &str, conf: &str, extra: &[&str]) -> Value {
    let mut args = vec!["generate", alias, "--print-request", "--config", conf];
    args.extend_from_slice(extra);
    let (o, e, c) = run(root, &args);
    assert_eq!(c, 0, "{args:?}: {e}");
    serde_json::from_str(&o).unwrap_or_else(|x| panic!("not JSON ({x}): {o}"))
}

fn guards(root: &Path, alias: &str, conf: &str) -> Vec<Value> {
    request(root, alias, conf, &[])["variability"]["guards"].as_array().cloned().unwrap_or_default()
}

fn guard<'a>(gs: &'a [Value], id: &str) -> &'a Value {
    gs.iter().find(|g| g["id"] == id).unwrap_or_else(|| panic!("no guard {id} in {gs:?}"))
}

fn ids(gs: &[Value]) -> Vec<String> {
    gs.iter().map(|g| g["id"].as_str().unwrap().to_string()).collect()
}

fn residual(root: &Path, conf: &str) -> Value {
    let (o, e, c) = run(root, &["residual", "--config", conf, "--json"]);
    assert_eq!(c, 0, "{e}");
    serde_json::from_str(&o).unwrap()
}

fn schema_errors(name: &str, v: &Value) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["schema", name]).output().unwrap();
    assert!(out.status.success());
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    let url = format!("https://syscribe.dev/schemas/{name}.schema.json");
    compiler.add_resource(&url, serde_json::from_slice(&out.stdout).unwrap()).unwrap();
    let idx = compiler.compile(&url, &mut schemas).unwrap();
    schemas.validate(v, idx).err().map(|e| format!("{e:#}"))
}

const ACONFIG_REQ: &str = "rule:requires:FEAT-UAV-GEOFENCE:FEAT-UAV-TELEM";
const ACONFIG_EXC: &str = "rule:excludes:FEAT-UAV-LEGACY:FEAT-UAV-TELEM";
const ACONFIG_PC: &str = "PC-UAV-GEOFENCE-RATE";

// ── TC-TRS-BT-051 ───────────────────────────────────────────────────────────────

#[test]
fn tc_bt_051_the_contract_lists_the_breakable_rules_as_guards() {
    let (_d, m) = aconfig();
    let build = guards(&m, "aconfig", "CONF-UAV-BUILD-001");
    assert_eq!(ids(&build), [ACONFIG_REQ, ACONFIG_EXC, ACONFIG_PC]);
    for g in &build {
        for k in ["id", "kind", "severity", "status", "items", "checkAt", "expr", "example"] {
            assert!(g.get(k).is_some(), "{k} missing in {g}");
        }
        assert_eq!(g["status"], "breakable");
        assert_eq!(g["severity"], "error");
    }
    assert_eq!(guard(&build, ACONFIG_REQ)["kind"], "requires");
    assert_eq!(guard(&build, ACONFIG_EXC)["kind"], "excludes");
    assert_eq!(guard(&build, ACONFIG_PC)["kind"], "parameterConstraint");
    assert_eq!(guard(&build, ACONFIG_REQ)["items"], json!(["Features::Geofence", "Features::Telemetry"]));
    assert_eq!(guard(&build, ACONFIG_REQ)["checkAt"], json!(["load", "runtime"]));
    assert_eq!(guard(&build, ACONFIG_REQ)["example"], json!([{"item": "Features::Geofence", "value": true}, {"item": "Features::Telemetry", "value": false}]));

    let deploy = guards(&m, "aconfig", "CONF-UAV-DEPLOY-001");
    assert_eq!(ids(&deploy), [ACONFIG_PC], "Telemetry is closed on at load: the two feature rules are guaranteed");
    let pc = guard(&deploy, ACONFIG_PC);
    assert_eq!(pc["items"], json!(["Features::Geofence", "Features::Telemetry.rateHz"]), "the appliesWhen feature is an item");
    assert_eq!(pc["checkAt"], json!(["runtime"]));
}

#[test]
fn tc_bt_051_guards_and_residual_breakable_are_one_computation() {
    let (_d, m) = aconfig();
    let f = fixture();
    for (root, alias, conf) in [
        (&m, "aconfig", "CONF-UAV-BUILD-001"),
        (&m, "aconfig", "CONF-UAV-DEPLOY-001"),
        (&m, "aconfig", "CONF-UAV-FLIGHT-001"),
        (&f, "probe", "CONF-G-BUILD-001"),
    ] {
        let gs = guards(root, alias, conf);
        let r = residual(root, conf);
        let b = r["breakable"].as_array().unwrap();
        assert_eq!(gs.len(), b.len(), "{conf}");
        for (g, b) in gs.iter().zip(b) {
            assert_eq!(g["id"], b["guard"], "{conf}: residual names the guard");
            assert_eq!(g["status"], b["status"], "{conf}");
            assert_eq!(g["expr"], b["expr"], "{conf}: residual carries the same expr");
            assert_eq!(g["checkAt"], b["checkAt"], "{conf}");
        }
    }
}

#[test]
fn tc_bt_051_guards_are_deterministic_and_omitted_when_empty() {
    let (_d, m) = aconfig();
    let a = request(&m, "aconfig", "CONF-UAV-BUILD-001", &[])["variability"]["guards"].to_string();
    let b = request(&m, "aconfig", "CONF-UAV-BUILD-001", &[])["variability"]["guards"].to_string();
    assert_eq!(a, b);
    // An unstaged Configuration has nothing open: no `guards` key at all.
    write(
        &m,
        "Configurations/CONF-UAV-PLAIN-001.md",
        "---\ntype: Configuration\nid: CONF-UAV-PLAIN-001\nname: plain\nstatus: draft\nfeatureModel: Features\nfeatures:\n  Features::Propulsion: true\nparameterBindings:\n  Features::Propulsion.motorKV: 1000\n---\n\nUnstaged.\n",
    );
    let v = request(&m, "aconfig", "CONF-UAV-PLAIN-001", &[])["variability"].clone();
    assert!(v.get("guards").is_none(), "{v}");
}

#[test]
fn tc_bt_051_stage_option_moves_the_guards() {
    let (_d, m) = aconfig();
    // BUILD seen at runtime: the same open features, checked at runtime only.
    let v = request(&m, "aconfig", "CONF-UAV-BUILD-001", &["--stage", "runtime"])["variability"].clone();
    let gs = v["guards"].as_array().unwrap();
    assert_eq!(ids(gs), [ACONFIG_REQ, ACONFIG_EXC, ACONFIG_PC]);
    assert!(gs.iter().all(|g| g["checkAt"] == json!(["runtime"])), "{gs:?}");
}

// ── TC-TRS-BT-052 ───────────────────────────────────────────────────────────────

#[test]
fn tc_bt_052_feature_rules_and_the_aconfig_constraint_as_trees() {
    let (_d, m) = aconfig();
    let build = guards(&m, "aconfig", "CONF-UAV-BUILD-001");
    assert_eq!(guard(&build, ACONFIG_REQ)["expr"], json!({"implies": [{"feature": "FEAT-UAV-GEOFENCE"}, {"feature": "FEAT-UAV-TELEM"}]}));
    assert_eq!(guard(&build, ACONFIG_EXC)["expr"], json!({"not": {"and": [{"feature": "FEAT-UAV-LEGACY"}, {"feature": "FEAT-UAV-TELEM"}]}}));
    let deploy = guards(&m, "aconfig", "CONF-UAV-DEPLOY-001");
    assert_eq!(
        guard(&deploy, ACONFIG_PC)["expr"],
        json!({"implies": [{"feature": "FEAT-UAV-GEOFENCE"}, {"cmp": ">=", "args": [{"param": {"feature": "FEAT-UAV-TELEM", "name": "rateHz"}}, {"lit": 5}]}]})
    );
    assert!(guard(&deploy, ACONFIG_PC).get("reason").is_none());
}

#[test]
fn tc_bt_052_closed_items_are_substituted_and_simplified() {
    let f = fixture();
    let gs = guards(&f, "probe", "CONF-G-BUILD-001");
    assert_eq!(ids(&gs), ["rule:group:FEAT-G-SENSORS", "PC-G-DIST", "PC-G-MAX", "PC-G-SUM", "PC-G-TOTAL"]);
    let y = json!({"param": {"feature": "FEAT-G-B", "name": "y"}});
    // 40 + y <= 100 → y <= 60, and A.x is gone.
    let sum = guard(&gs, "PC-G-SUM");
    assert_eq!(sum["expr"], json!({"cmp": "<=", "args": [y, {"lit": 60}]}));
    assert!(!sum["expr"].to_string().contains("FEAT-G-A"));
    assert_eq!(sum["items"], json!(["Features::B.y"]));
    // the group: Sensors is selected (closed), so only the count is left.
    assert_eq!(
        guard(&gs, "rule:group:FEAT-G-SENSORS")["expr"],
        json!({"count": [{"feature": "FEAT-G-LIDAR"}, {"feature": "FEAT-G-RADAR"}], "min": 1, "max": null})
    );
}

#[test]
fn tc_bt_052_derived_units_and_inexpressible() {
    let f = fixture();
    let gs = guards(&f, "probe", "CONF-G-BUILD-001");
    let y = json!({"param": {"feature": "FEAT-G-B", "name": "y"}});
    assert_eq!(guard(&gs, "PC-G-TOTAL")["expr"], json!({"cmp": "<=", "args": [{"arith": "*", "args": [y, {"lit": 2}]}, {"lit": 150}]}), "derived total inlined");
    assert_eq!(guard(&gs, "PC-G-TOTAL")["items"], json!(["Features::B.y"]));
    let dist = guard(&gs, "PC-G-DIST");
    assert_eq!(dist["expr"], json!({"cmp": "<=", "args": [{"param": {"feature": "FEAT-G-B", "name": "d"}}, {"lit": 2000}]}), "2 km in the declared unit m");
    let max = guard(&gs, "PC-G-MAX");
    assert!(max["expr"].is_null(), "{max}");
    assert!(max["reason"].as_str().unwrap_or("").contains("max"), "{max}");
    assert_eq!(max["severity"], "warning");
}

#[test]
fn tc_bt_052_the_tree_is_published_in_the_schema() {
    let (_d, m) = aconfig();
    let f = fixture();
    for r in [request(&m, "aconfig", "CONF-UAV-BUILD-001", &[]), request(&m, "aconfig", "CONF-UAV-DEPLOY-001", &[]), request(&f, "probe", "CONF-G-BUILD-001", &[])] {
        assert_eq!(schema_errors("generator-request", &r), None);
    }
    // the node set is closed: an unknown node does not validate
    let mut r = request(&m, "aconfig", "CONF-UAV-BUILD-001", &[]);
    r["variability"]["guards"][0]["expr"] = json!({"xor": [{"feature": "FEAT-UAV-TELEM"}]});
    assert!(schema_errors("generator-request", &r).is_some());
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["schema", "generator-request"]).output().unwrap();
    let s: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_ne!(s["x-syscribe-schemaVersion"], "2.0", "an additive change bumps the minor version");
}

// ── TC-TRS-BT-053 ───────────────────────────────────────────────────────────────

/// `params export` for `conf` at `stage`, parsed (YAML), as JSON.
fn export(root: &Path, conf: &str, stage: &str) -> Value {
    let (o, e, c) = run(root, &["params", "export", "--config", conf, "--stage", stage, "--allow-open"]);
    assert_eq!(c, 0, "{e}");
    let y: serde_yaml::Value = serde_yaml::from_str(&o).unwrap();
    serde_json::to_value(y).unwrap()
}

fn check(root: &Path, conf: &str, stage: &str, values: &Value, dir: &Path) -> Value {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let file = dir.join(format!("values-{n}.json"));
    std::fs::write(&file, values.to_string()).unwrap();
    let (o, e, _c) = run(root, &["params", "check", file.to_str().unwrap(), "--config", conf, "--stage", stage, "--json"]);
    serde_json::from_str(&o).unwrap_or_else(|x| panic!("not JSON ({x}): {o}{e}"))
}

fn reported(pc: &Value, id: &str) -> bool {
    pc["findings"].as_array().unwrap().iter().any(|f| f["guard"] == id)
}

#[test]
fn tc_bt_053_findings_name_their_guard() {
    let (_d, m) = aconfig();
    let dir = tmp("pc");
    // FLIGHT at runtime: Geofence on, rateHz 1.
    let mut v = export(&m, "CONF-UAV-FLIGHT-001", "runtime");
    v["features"]["FEAT-UAV-GEOFENCE"] = json!(true);
    v["parameters"]["FEAT-UAV-TELEM"]["rateHz"] = json!(1);
    let pc = check(&m, "CONF-UAV-FLIGHT-001", "runtime", &v, &dir);
    let f = pc["findings"].as_array().unwrap().iter().find(|f| f["code"] == "E764").unwrap_or_else(|| panic!("{pc}"));
    assert_eq!(f["guard"], ACONFIG_PC);
    // BUILD exported at load, edited to select LegacyLink with Telemetry.
    let mut v = export(&m, "CONF-UAV-BUILD-001", "load");
    v["features"]["FEAT-UAV-LEGACY"] = json!(true);
    v["features"]["FEAT-UAV-TELEM"] = json!(true);
    let pc = check(&m, "CONF-UAV-BUILD-001", "load", &v, &dir);
    let f = pc["findings"].as_array().unwrap().iter().find(|f| f["code"] == "E763").unwrap_or_else(|| panic!("{pc}"));
    assert_eq!(f["guard"], ACONFIG_EXC);
    // A finding of the file itself (not a rule) carries no guard.
    let mut v = export(&m, "CONF-UAV-FLIGHT-001", "runtime");
    v["parameters"]["FEAT-UAV-TELEM"]["rateHz"] = json!(500);
    let pc = check(&m, "CONF-UAV-FLIGHT-001", "runtime", &v, &dir);
    let f = pc["findings"].as_array().unwrap().iter().find(|f| f["code"] == "E205").unwrap_or_else(|| panic!("{pc}"));
    assert!(f.get("guard").is_none() || f["guard"].is_null(), "{f}");
}

#[test]
fn tc_bt_053_undetermined_entries_name_their_guard() {
    let (_d, m) = aconfig();
    let dir = tmp("pcu");
    // The staged export of BUILD at runtime leaves every late toggle undecided.
    let (o, e, c) = run(&m, &["params", "export", "--config", "CONF-UAV-BUILD-001", "--stage", "runtime"]);
    assert_eq!(c, 0, "{e}");
    let file = dir.join("values.yaml");
    std::fs::write(&file, o).unwrap();
    let (o, e, _c) = run(&m, &["params", "check", file.to_str().unwrap(), "--config", "CONF-UAV-BUILD-001", "--json"]);
    let pc: Value = serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}{e}"));
    let rules = pc["undeterminedRules"].as_array().unwrap();
    let guards: Vec<&str> = rules.iter().map(|r| r["guard"].as_str().unwrap_or("")).collect();
    assert!(guards.contains(&ACONFIG_REQ) && guards.contains(&ACONFIG_EXC), "{pc}");
    // A constraint that reads a value the file leaves unset is undetermined.
    let mut v = export(&m, "CONF-UAV-BUILD-001", "runtime");
    v["features"]["FEAT-UAV-GEOFENCE"] = json!(true);
    v["features"]["FEAT-UAV-TELEM"] = json!(true);
    v["parameters"]["FEAT-UAV-TELEM"]["rateHz"] = Value::Null;
    let pc = check(&m, "CONF-UAV-BUILD-001", "runtime", &v, &dir);
    let und = pc["undetermined"].as_array().unwrap();
    assert!(und.iter().any(|u| u["id"] == ACONFIG_PC && u["guard"] == ACONFIG_PC), "{pc}");
}

/// Evaluate a guard tree over a values file: `None` when an item has no value.
#[derive(Debug, Clone, PartialEq)]
enum V {
    B(bool),
    N(f64),
}

fn eval(e: &Value, values: &Value) -> Option<V> {
    let o = e.as_object().unwrap();
    let b = |x: &Value| match eval(x, values) {
        Some(V::B(b)) => Some(b),
        _ => None,
    };
    let n = |x: &Value| match eval(x, values) {
        Some(V::N(n)) => Some(n),
        _ => None,
    };
    if let Some(f) = o.get("feature") {
        return values["features"][f.as_str().unwrap()].as_bool().map(V::B);
    }
    if let Some(p) = o.get("param") {
        let v = &values["parameters"][p["feature"].as_str().unwrap()][p["name"].as_str().unwrap()];
        return v.as_f64().map(V::N).or_else(|| v.as_bool().map(V::B));
    }
    if let Some(l) = o.get("lit") {
        return l.as_f64().map(V::N).or_else(|| l.as_bool().map(V::B));
    }
    if let Some(x) = o.get("not") {
        return b(x).map(|v| V::B(!v));
    }
    if let Some(xs) = o.get("and") {
        let vs: Vec<Option<bool>> = xs.as_array().unwrap().iter().map(b).collect();
        return if vs.contains(&Some(false)) { Some(V::B(false)) } else if vs.iter().all(|v| v.is_some()) { Some(V::B(true)) } else { None };
    }
    if let Some(xs) = o.get("or") {
        let vs: Vec<Option<bool>> = xs.as_array().unwrap().iter().map(b).collect();
        return if vs.contains(&Some(true)) { Some(V::B(true)) } else if vs.iter().all(|v| v.is_some()) { Some(V::B(false)) } else { None };
    }
    if let Some(xs) = o.get("implies") {
        let xs = xs.as_array().unwrap();
        return match (b(&xs[0]), b(&xs[1])) {
            (Some(false), _) | (_, Some(true)) => Some(V::B(true)),
            (Some(true), Some(false)) => Some(V::B(false)),
            _ => None,
        };
    }
    if let Some(xs) = o.get("count") {
        let vs: Vec<Option<bool>> = xs.as_array().unwrap().iter().map(b).collect();
        if vs.iter().any(|v| v.is_none()) {
            return None;
        }
        let k = vs.iter().filter(|v| **v == Some(true)).count() as u64;
        let (lo, hi) = (o["min"].as_u64().unwrap(), o["max"].as_u64());
        return Some(V::B(k >= lo && hi.is_none_or(|h| k <= h)));
    }
    if let Some(op) = o.get("cmp") {
        let a = &o["args"];
        let (x, y) = (n(&a[0])?, n(&a[1])?);
        return Some(V::B(match op.as_str().unwrap() {
            "<" => x < y,
            "<=" => x <= y,
            ">" => x > y,
            ">=" => x >= y,
            "==" => (x - y).abs() < f64::EPSILON,
            "!=" => (x - y).abs() >= f64::EPSILON,
            other => panic!("cmp {other}"),
        }));
    }
    if let Some(op) = o.get("arith") {
        let a = &o["args"];
        let (x, y) = (n(&a[0])?, n(&a[1])?);
        return Some(V::N(match op.as_str().unwrap() {
            "+" => x + y,
            "-" => x - y,
            "*" => x * y,
            "/" => x / y,
            other => panic!("arith {other}"),
        }));
    }
    if let Some(x) = o.get("neg") {
        return n(x).map(|v| V::N(-v));
    }
    panic!("unknown node {e}")
}

/// Every assignment the differential tries for a guard's items: all toggle combinations, and for each numeric
/// parameter the bounds of its range, its midpoint and the example's value.
fn assignments(g: &Value, var: &Value) -> Vec<BTreeMap<String, Value>> {
    let items: Vec<String> = g["items"].as_array().unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect();
    let mut out: Vec<BTreeMap<String, Value>> = vec![BTreeMap::new()];
    for it in &items {
        let choices: Vec<Value> = match var["parameters"].as_array().unwrap().iter().find(|p| format!("{}.{}", p["featureQualifiedName"].as_str().unwrap(), p["name"].as_str().unwrap()) == *it) {
            Some(p) => {
                let (lo, hi) = (p["range"]["min"].as_f64().unwrap_or(0.0), p["range"]["max"].as_f64().unwrap_or(100.0));
                let mut c = vec![json!(lo), json!(hi), json!((lo + hi) / 2.0)];
                if let Some(x) = g["example"].as_array().unwrap().iter().find(|x| x["item"] == *it) {
                    c.push(x["value"].clone());
                }
                c
            }
            None => vec![json!(true), json!(false)],
        };
        out = out.into_iter().flat_map(|a| choices.iter().map(move |c| { let mut a = a.clone(); a.insert(it.clone(), c.clone()); a })).collect();
    }
    out
}

/// The value an exported values file holds for an item, if it carries it.
fn slot<'a>(values: &'a Value, item: &str, var: &Value) -> Option<&'a Value> {
    if let Some(f) = var["features"].as_array().unwrap().iter().find(|f| f["qualifiedName"] == item) {
        return values["features"].get(f["id"].as_str().unwrap());
    }
    let p = var["parameters"].as_array().unwrap().iter().find(|p| format!("{}.{}", p["featureQualifiedName"].as_str().unwrap(), p["name"].as_str().unwrap()) == item)?;
    values["parameters"].get(p["feature"].as_str().unwrap())?.get(p["name"].as_str().unwrap())
}

/// Put an assignment into an exported values file (FEAT ids for features, `FEAT.param` for parameters).
fn apply(values: &mut Value, a: &BTreeMap<String, Value>, var: &Value) {
    for (item, val) in a {
        if let Some(f) = var["features"].as_array().unwrap().iter().find(|f| f["qualifiedName"] == *item) {
            values["features"][f["id"].as_str().unwrap()] = val.clone();
        } else {
            let p = var["parameters"].as_array().unwrap().iter().find(|p| format!("{}.{}", p["featureQualifiedName"].as_str().unwrap(), p["name"].as_str().unwrap()) == *item).unwrap();
            values["parameters"][p["feature"].as_str().unwrap()][p["name"].as_str().unwrap()] = val.clone();
        }
    }
}

/// For every breakable guard with a tree: `expr` is false exactly when `params check` reports the guard. The
/// values file is the export at the last stage of `checkAt`, with the guard's items set; `assess` gets the
/// request, the guard, the file and the `params check` result and returns the evaluator's verdict.
fn differential(root: &Path, alias: &str, conf: &str, assess: &dyn Fn(&Value, &Value, &Value) -> Option<bool>) -> usize {
    let dir = tmp("diff");
    let req = request(root, alias, conf, &[]);
    let var = &req["variability"];
    let mut compared = 0;
    for g in var["guards"].as_array().cloned().unwrap_or_default() {
        if g["status"] != "breakable" || g["expr"].is_null() {
            continue;
        }
        // The values file of a stage in `checkAt` that carries every item of the guard.
        let carried = |values: &Value| g["items"].as_array().unwrap().iter().all(|it| slot(values, it.as_str().unwrap(), var).is_some());
        // A guard whose items are bound at different stages (ple-fixture's PC-PLF-BUFFER: one at `load`, one at
        // `runtime`) has no single values file; the equivalence is stated for one file.
        let Some((stage, base)) = g["checkAt"].as_array().unwrap().iter().rev().map(|s| s.as_str().unwrap().to_string()).map(|s| (s.clone(), export(root, conf, &s))).find(|(_, b)| carried(b)) else {
            eprintln!("{conf} {}: no stage of checkAt carries every item; not compared", g["id"]);
            continue;
        };
        for a in assignments(&g, var) {
            let mut values = base.clone();
            apply(&mut values, &a, var);
            let pc = check(root, conf, &stage, &values, &dir);
            let Some(holds) = assess(&g, &values, &pc) else { panic!("{}: {a:?} leaves the guard undetermined", g["id"]) };
            assert_eq!(!holds, reported(&pc, g["id"].as_str().unwrap()), "{conf} {} with {a:?}: expr says {holds}; params check: {pc}", g["id"]);
            compared += 1;
        }
    }
    compared
}

#[test]
fn tc_bt_053_expr_agrees_with_params_check() {
    let rust = |g: &Value, values: &Value, _pc: &Value| match eval(&g["expr"], values) {
        Some(V::B(b)) => Some(b),
        _ => None,
    };
    let (_d, m) = aconfig();
    let mut n = 0;
    for conf in ["CONF-UAV-BUILD-001", "CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        n += differential(&m, "aconfig", conf, &rust);
    }
    n += differential(&fixture(), "probe", "CONF-G-BUILD-001", &rust);
    for (example, conf) in [("staged-configuration", "CONF-UAV-BUILD-001"), ("ple-fixture", "CONF-PLF-BUILD-001")] {
        n += differential(&example_with_probe(example), "probe", conf, &rust);
    }
    assert!(n >= 40, "only {n} comparisons");
}

#[test]
fn tc_bt_053_each_example_breaks_its_guard() {
    let (_d, m) = aconfig();
    let dir = tmp("ex");
    for conf in ["CONF-UAV-BUILD-001", "CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        let req = request(&m, "aconfig", conf, &[]);
        let var = &req["variability"];
        for g in var["guards"].as_array().unwrap() {
            let a: BTreeMap<String, Value> = g["example"].as_array().unwrap().iter().map(|x| (x["item"].as_str().unwrap().to_string(), x["value"].clone())).collect();
            let stage = g["checkAt"].as_array().unwrap().last().unwrap().as_str().unwrap().to_string();
            let mut values = export(&m, conf, &stage);
            apply(&mut values, &a, var);
            assert_eq!(eval(&g["expr"], &values), Some(V::B(false)), "{conf} {}", g["id"]);
            assert!(reported(&check(&m, conf, &stage, &values, &dir), g["id"].as_str().unwrap()), "{conf} {}", g["id"]);
        }
    }
}

// ── TC-TRS-BT-054 ───────────────────────────────────────────────────────────────

fn guard_eval_py() -> PathBuf {
    examples().join("generators/guards/guard_eval.py")
}

#[test]
fn tc_bt_054_the_python_reference_evaluator_agrees_with_params_check() {
    if !python3() {
        eprintln!("python3 not available; skipping");
        return;
    }
    assert!(guard_eval_py().exists());
    // its own unit tests
    let out = Command::new("python3").arg(guard_eval_py()).arg("--self-test").output().unwrap();
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let python = |g: &Value, values: &Value, _pc: &Value| -> Option<bool> {
        let dir = tmp("py");
        let (gf, vf) = (dir.join("guard.json"), dir.join("values.json"));
        std::fs::write(&gf, g["expr"].to_string()).unwrap();
        std::fs::write(&vf, values.to_string()).unwrap();
        let out = Command::new("python3").arg(guard_eval_py()).arg("--expr").arg(&gf).arg("--values").arg(&vf).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        match String::from_utf8_lossy(&out.stdout).trim() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    };
    let (_d, m) = aconfig();
    let mut n = 0;
    for conf in ["CONF-UAV-BUILD-001", "CONF-UAV-DEPLOY-001"] {
        n += differential(&m, "aconfig", conf, &python);
    }
    n += differential(&fixture(), "probe", "CONF-G-BUILD-001", &python);
    assert!(n > 0);
}

#[test]
fn tc_bt_054_the_aconfig_generator_names_each_guard() {
    if !python3() {
        return;
    }
    let (_d, m) = aconfig();
    let (_o, e, c) = run(&m, &["generate", "aconfig", "--config", "CONF-UAV-BUILD-001"]);
    assert_eq!(c, 0, "{e}");
    for id in [ACONFIG_REQ, ACONFIG_EXC, ACONFIG_PC] {
        assert!(e.contains(id), "{id} not in the diagnostics: {e}");
    }
}
