//! GH #612, `ADR-SYS-BT-002`: a `features:` entry has no binding time of its own. Its binding is derived per
//! Configuration from the parameter its value is bound to and the features that gate it, and reported.
//!
//! - TC-TRS-BT-042 (REQ-TRS-BT-042): the derived binding (presence, value source, open) and the `W047` hint.
//! - TC-TRS-BT-043 (REQ-TRS-BT-043): the placeholder checks follow the Configuration's stage (`E243`/`W245`,
//!   `E242` wording, `W246` window-aware).
//! - TC-TRS-BT-044 (REQ-TRS-BT-044): `show`, `show --config`, `show --json`, `refs`, `feature <F>`, MCP
//!   `get_element` with `config`.
//! - TC-TRS-BT-045 (REQ-TRS-BT-044 #contract): `consumedByEntries` and `gates` in the generator request, with no
//!   `contractHash` change for a model with neither.
//!
//! The fixture (`tests/fixtures/entry_binding/model`) is `examples/staged-configuration` with a `Design::Drone`
//! PartDef: `currentLimit` bound to `Propulsion.maxCurrentA` (`load..runtime`, default 40), `kv` bound to
//! `Propulsion.motorKV` (`compile..load`, required), `telemRate` bound to `Telemetry.rateHz` (`runtime`), a `radio`
//! port gated by `Telemetry` (`load..runtime`) and two `txPower` alternatives gated `Telemetry` / `not Telemetry`.
//! Configurations: BUILD (`compile`), DEPLOY (`load`, binds maxCurrentA 45, motorKV 1000, selects Telemetry), FLIGHT
//! (`runtime`, binds rateHz 20).

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

const BUILD: &str = "CONF-UAV-BUILD-001";
const DEPLOY: &str = "CONF-UAV-DEPLOY-001";
const FLIGHT: &str = "CONF-UAV-FLIGHT-001";

struct Fx {
    root: PathBuf,
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), &to).unwrap();
        }
    }
}

impl Fx {
    fn new(tag: &str) -> Fx {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-entrybt-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/entry_binding/model"), &root);
        Fx { root }
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap()
    }

    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    /// Replace `from` by `to` in `rel` (which must contain it).
    fn edit(&self, rel: &str, from: &str, to: &str) {
        let t = self.read(rel);
        assert!(t.contains(from), "{rel} has no `{from}`");
        self.write(rel, &t.replacen(from, to, 1));
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    }

    fn json(&self, args: &[&str]) -> Value {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        let s = String::from_utf8_lossy(&o.stdout).to_string();
        serde_json::from_str(&s).unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {s}{}", String::from_utf8_lossy(&o.stderr)))
    }

    /// The `entryBindings` of `show Design::Drone --json --config <c>`.
    fn bindings(&self, c: &str) -> Vec<Value> {
        let v = self.json(&["show", "Design::Drone", "--json", "--config", c]);
        v["entryBindings"].as_array().cloned().unwrap_or_else(|| panic!("no entryBindings: {v}"))
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn rows<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).collect()
}

/// The binding of the entry at `path` (the `n`th of that path, in written order).
fn binding<'a>(bs: &'a [Value], path: &str, n: usize) -> &'a Value {
    &bs.iter().filter(|b| b["path"] == path).nth(n).unwrap_or_else(|| panic!("no binding #{n} for {path}: {bs:?}"))["binding"]
}

/// The features-table row of `name` in `show` output (the `n`th).
fn row<'a>(out: &'a str, name: &str, n: usize) -> &'a str {
    out.lines().filter(|l| l.starts_with(&format!("| {name} |"))).nth(n).unwrap_or_else(|| panic!("no row {name}#{n}: {out}"))
}

// ── TC-TRS-BT-042: the derived binding ──────────────────────────────────────────────────────────────────────────

#[test]
fn a_bound_entry_is_open_at_build_and_closed_where_load_binds_it() {
    let fx = Fx::new("value");
    let b = fx.bindings(BUILD);
    let cl = binding(&b, "currentLimit", 0);
    assert_eq!(cl["open"], true, "{cl}");
    assert_eq!(cl["presence"], "present", "{cl}");
    assert_eq!(cl["value"]["source"], "default", "{cl}");
    let dep = &cl["dependsOn"][0];
    assert_eq!(dep["item"], "Features::Propulsion.maxCurrentA", "{cl}");
    assert_eq!(dep["window"], "load..runtime", "{cl}");
    assert_eq!(dep["open"], true, "{cl}");

    let d = fx.bindings(DEPLOY);
    let cl = binding(&d, "currentLimit", 0);
    assert_eq!(cl["open"], false, "{cl}");
    assert_eq!(cl["value"]["source"], "own", "{cl}");
    assert_eq!(cl["value"]["stage"], "load", "{cl}");

    let f = fx.bindings(FLIGHT);
    let cl = binding(&f, "currentLimit", 0);
    assert_eq!((cl["open"].clone(), cl["value"]["source"].clone(), cl["value"]["stage"].clone()), (json!(false), json!("inherited"), json!("load")), "{cl}");
    // a value a runtime-stage Configuration sets is an initial value: still open
    let tr = binding(&f, "telemRate", 0);
    assert_eq!((tr["open"].clone(), tr["value"]["source"].clone(), tr["value"]["stage"].clone()), (json!(true), json!("own"), json!("runtime")), "{tr}");
}

#[test]
fn a_gated_entry_is_undecided_until_a_stage_selects_its_feature() {
    let fx = Fx::new("presence");
    let b = fx.bindings(BUILD);
    let radio = binding(&b, "radio", 0);
    assert_eq!((radio["presence"].clone(), radio["open"].clone()), (json!("undecided"), json!(true)), "{radio}");
    let dep = &radio["dependsOn"][0];
    assert_eq!((dep["item"].clone(), dep["window"].clone(), dep["state"].clone()), (json!("Features::Telemetry"), json!("load..runtime"), json!("undecided")), "{radio}");
    // both alternatives are undecided at BUILD
    assert_eq!(binding(&b, "txPower", 0)["presence"], "undecided");
    assert_eq!(binding(&b, "txPower", 1)["presence"], "undecided");

    let d = fx.bindings(DEPLOY);
    assert_eq!((binding(&d, "radio", 0)["presence"].clone(), binding(&d, "radio", 0)["open"].clone()), (json!("present"), json!(false)));
    assert_eq!(binding(&d, "txPower", 0)["presence"], "present");
    assert_eq!(binding(&d, "txPower", 1)["presence"], "absent");
    // an ungated, unbound entry is not variant-dependent: no binding object
    let v = fx.json(&["show", "Design::Drone", "--json", "--config", DEPLOY]);
    assert!(!v["entryBindings"].as_array().unwrap().iter().any(|b| b["path"] == "plain"), "{v}");
}

#[test]
fn an_or_gate_is_present_when_one_selected_operand_decides_it() {
    let fx = Fx::new("orgate");
    fx.edit(
        "Design/Drone.md",
        "  - {name: radio,",
        "  - {name: beacon, value: 1, appliesWhen: Features::Telemetry or Features::Propulsion}\n  - {name: radio,",
    );
    let b = fx.bindings(BUILD);
    let beacon = binding(&b, "beacon", 0);
    assert_eq!(beacon["presence"], "present", "{beacon}");
    assert_eq!(beacon["open"], false, "Telemetry cannot change it: {beacon}");
}

#[test]
fn binding_time_on_an_entry_is_w047_with_a_hint_to_the_derivation() {
    let fx = Fx::new("w047");
    fx.edit("Design/Drone.md", "unit: A}", "unit: A, bindingTime: load}");
    let (out, _) = fx.run(&["validate"]);
    let w = rows(&out, "W047");
    let l = w.iter().find(|l| l.contains("currentLimit") && l.contains("bindingTime")).unwrap_or_else(|| panic!("{out}"));
    assert!(l.contains("show --config") && l.contains("refs"), "{l}");
    assert!(!l.contains("move it to the top level"), "{l}");
}

#[test]
fn binding_time_at_the_top_of_an_attribute_is_w047_with_the_same_hint() {
    // REQ-TRS-BT-042 #nofield: an Attribute or AttributeDef has no binding time of its own either; only a FeatureDef
    // and its parameters declare one (ADR-SYS-BT-001 rule 3, ADR-SYS-BT-002 decision 1).
    let fx = Fx::new("w047attr");
    fx.write("Design/Ceiling.md", "---\ntype: Attribute\nname: Ceiling\nstatus: draft\nvalue: \"{{Features::Propulsion.maxCurrentA}}\"\nunit: A\nbindingTime: load\n---\n\nThe ceiling.\n");
    fx.write("Design/Range.md", "---\ntype: AttributeDef\nname: Range\nstatus: draft\nlatestBindingTime: runtime\n---\n\nA range.\n");
    let (out, _) = fx.run(&["validate"]);
    let w = rows(&out, "W047");
    for (file, key) in [("Ceiling.md", "bindingTime"), ("Range.md", "latestBindingTime")] {
        let l = w.iter().find(|l| l.contains(file) && l.contains(key)).unwrap_or_else(|| panic!("{file} {key}: {out}"));
        assert!(l.contains("ADR-SYS-BT-002") && l.contains("show --config") && l.contains("refs") && l.contains("FeatureDef"), "{l}");
    }
    // A FeatureDef's own bindingTime stays a recognised field.
    assert!(!w.iter().any(|l| l.contains("Features/")), "{out}");
}

// ── TC-TRS-BT-043: the placeholder checks follow the stage ──────────────────────────────────────────────────────

#[test]
fn a_parameter_a_later_stage_can_bind_is_open_not_unbound() {
    let fx = Fx::new("open");
    fx.edit("Design/Drone.md", "status: draft", "status: approved");
    for args in [vec!["validate"], vec!["validate", "--config", BUILD]] {
        let (out, _) = fx.run(&args);
        assert!(rows(&out, "E243").is_empty() && rows(&out, "W245").is_empty(), "{args:?}: {out}");
    }
}

#[test]
fn a_closed_window_without_a_value_is_still_e243() {
    let fx = Fx::new("closed");
    fx.edit("Design/Drone.md", "status: draft", "status: approved");
    fx.edit("Features/Propulsion.md", "    bindingTime: compile\n    latestBindingTime: load\n", "    bindingTime: compile\n");
    let (out, _) = fx.run(&["validate"]);
    let e = rows(&out, "E243");
    assert!(e.iter().any(|l| l.contains("motorKV") && l.contains(BUILD)), "{out}");
}

#[test]
fn e242_says_undecided_and_names_the_stage() {
    let fx = Fx::new("e242");
    fx.edit("Design/Drone.md", ", unit: Hz, appliesWhen: Features::Telemetry}", ", unit: Hz}");
    let (out, _) = fx.run(&["validate"]);
    let e = rows(&out, "E242");
    let l = e.iter().find(|l| l.contains("telemRate")).unwrap_or_else(|| panic!("{out}"));
    assert!(l.contains("undecided") && l.contains(BUILD) && l.contains("compile"), "{l}");
    assert!(l.contains("load..runtime"), "names the stages that can still deselect it: {l}");
}

#[test]
fn w246_is_silent_where_a_runtime_stage_configuration_gives_an_initial_value() {
    let fx = Fx::new("w246");
    let (out, _) = fx.run(&["validate"]);
    assert!(rows(&out, "W246").is_empty(), "FLIGHT gives rateHz an initial value: {out}");
    // without it, the leaf product has no initial value
    fx.edit("Configurations/CONF-UAV-FLIGHT-001.md", "parameterBindings:\n  Features::Telemetry.rateHz: 20\n", "");
    let (out, _) = fx.run(&["validate"]);
    let w = rows(&out, "W246");
    assert!(w.iter().any(|l| l.contains("telemRate") && l.contains(FLIGHT)), "{out}");
    assert!(!w.iter().any(|l| l.contains(DEPLOY)), "FLIGHT completes DEPLOY: {out}");
}

// ── TC-TRS-BT-044: the readers ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn show_without_config_writes_the_windows() {
    let fx = Fx::new("show");
    let (out, code) = fx.run(&["show", "Design::Drone"]);
    assert_eq!(code, 0, "{out}");
    assert!(row(&out, "currentLimit", 0).contains("[load..runtime]"), "{out}");
    assert!(row(&out, "kv", 0).contains("[compile..load]"), "{out}");
    assert!(row(&out, "radio", 0).contains("Features::Telemetry [load..runtime]"), "{out}");
    assert!(row(&out, "txPower", 1).contains("not Features::Telemetry [load..runtime]"), "{out}");
}

#[test]
fn show_config_marks_only_what_is_open() {
    let fx = Fx::new("mark");
    let (out, _) = fx.run(&["show", "Design::Drone", "--config", BUILD]);
    assert!(row(&out, "currentLimit", 0).contains("40 A (default; open, load..runtime)"), "{out}");
    assert!(row(&out, "radio", 0).contains("(undecided)"), "{out}");
    assert!(row(&out, "txPower", 1).contains("(undecided)"), "{out}");
    let (out, _) = fx.run(&["show", "Design::Drone", "--config", DEPLOY]);
    assert!(row(&out, "currentLimit", 0).contains("| 45 A |"), "no mark once load binds it: {out}");
    assert!(!row(&out, "radio", 0).contains("undecided"), "{out}");
    let (out, _) = fx.run(&["show", "Design::Drone", "--config", FLIGHT]);
    assert!(row(&out, "telemRate", 0).contains("20 Hz (initial; open at runtime)"), "{out}");
    assert!(row(&out, "currentLimit", 0).contains("| 45 A |"), "{out}");
}

#[test]
fn a_model_with_no_windows_shows_as_before() {
    let fx = Fx::new("nowindow");
    for f in ["Features/Propulsion.md", "Features/Telemetry.md"] {
        let t = fx.read(f);
        let t: String = t.lines().filter(|l| !l.contains("indingTime:")).map(|l| format!("{l}\n")).collect();
        fx.write(f, &t);
    }
    for c in ["CONF-UAV-BUILD-001", "CONF-UAV-DEPLOY-001", "CONF-UAV-FLIGHT-001"] {
        fx.edit(&format!("Configurations/{c}.md"), "bindingStage:", "x-stage:");
    }
    let (out, _) = fx.run(&["show", "Design::Drone"]);
    assert!(!out.contains('['), "{out}");
    assert!(row(&out, "currentLimit", 0).contains("| {{Features::Propulsion.maxCurrentA}} A |"), "{out}");
    let (out, _) = fx.run(&["show", "Design::Drone", "--config", DEPLOY]);
    assert!(!out.contains("open") && !out.contains("undecided"), "{out}");
}

#[test]
fn refs_prints_the_window_and_the_mark() {
    let fx = Fx::new("refs");
    let (out, _) = fx.run(&["refs", "Design::Drone.currentLimit"]);
    assert!(out.contains("Features::Propulsion.maxCurrentA [load..runtime]"), "{out}");
    let (out, _) = fx.run(&["refs", "Design::Drone.currentLimit", "--config", BUILD]);
    assert!(out.contains("(default; open, load..runtime)"), "{out}");
    let (out, _) = fx.run(&["refs", "Design::Drone.currentLimit", "--config", DEPLOY]);
    assert!(!out.contains("open"), "{out}");
}

#[test]
fn feature_lists_consumers_per_entry() {
    let fx = Fx::new("feature");
    let (out, _) = fx.run(&["feature", "Features::Telemetry"]);
    assert!(out.contains("rateHz: Design::Drone.telemRate"), "{out}");
    let v = fx.json(&["feature", "Features::Telemetry", "--json"]);
    assert!(v["parameterConsumers"]["rateHz"].as_array().is_some_and(|l| l.iter().any(|x| x == "Design::Drone")), "element-level, as before: {v}");
    assert!(v["parameterConsumerEntries"]["rateHz"].as_array().is_some_and(|l| l.iter().any(|x| x == "Design::Drone.telemRate")), "{v}");
}

#[test]
fn mcp_get_element_with_config_carries_the_binding() {
    let fx = Fx::new("mcp");
    let mut mcp = common::Mcp::start(&fx.root);
    mcp.initialize();
    let r = mcp.call_tool("get_element", json!({"ref": "Design::Drone", "config": BUILD}));
    let bs = r["entryBindings"].as_array().unwrap_or_else(|| panic!("{r}"));
    let cl = binding(bs, "currentLimit", 0);
    assert_eq!((cl["open"].clone(), cl["value"]["source"].clone()), (json!(true), json!("default")), "{r}");
    // without config: no binding objects
    let r = mcp.call_tool("get_element", json!({"ref": "Design::Drone"}));
    assert!(r.get("entryBindings").is_none(), "{r}");
}

// ── TC-TRS-BT-045: the contract ─────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_generator_request_names_consuming_and_gated_entries() {
    let fx = Fx::new("contract");
    fx.write(".syscribe.toml", "[plugins.gen]\ncommand = \"true\"\nkind = \"generator\"\n");
    let req = fx.json(&["generate", "gen", "--print-request", "--config", DEPLOY]);
    let params = req["variability"]["parameters"].as_array().unwrap_or_else(|| panic!("{req}"));
    let p = params.iter().find(|p| p["name"] == "maxCurrentA").unwrap();
    assert!(p["consumedBy"].as_array().unwrap().iter().any(|x| x == "Design::Drone"), "element-level, as before: {p}");
    assert_eq!(p["consumedByEntries"], json!(["Design::Drone.currentLimit"]), "{p}");
    let feats = req["variability"]["features"].as_array().unwrap();
    let t = feats.iter().find(|f| f["qualifiedName"] == "Features::Telemetry").unwrap();
    assert_eq!(t["gates"], json!(["Design::Drone.telemRate", "Design::Drone.radio", "Design::Drone.txPower", "Design::Drone.txPower"]), "{t}");
    let pr = feats.iter().find(|f| f["qualifiedName"] == "Features::Propulsion").unwrap();
    assert!(pr.get("gates").is_none(), "omitted when empty: {pr}");
    // `params export` stays values-only
    let (exp, _) = fx.run(&["params", "export", "--config", DEPLOY]);
    assert!(!exp.contains("gates") && !exp.contains("consumedByEntries"), "{exp}");
}

#[test]
fn the_contract_hash_is_unchanged_without_bound_or_gated_entries() {
    let fx = Fx::new("hash");
    fx.write(".syscribe.toml", "[plugins.gen]\ncommand = \"true\"\nkind = \"generator\"\n");
    std::fs::remove_file(fx.root.join("Design/Drone.md")).unwrap();
    let req = fx.json(&["generate", "gen", "--print-request", "--config", DEPLOY]);
    let s = req["variability"].to_string();
    assert!(!s.contains("consumedByEntries") && !s.contains("\"gates\""), "{s}");
    // the hash of examples/staged-configuration's DEPLOY contract before GH #612
    assert_eq!(req["variability"]["contractHash"], PRE_612_HASH, "{s}");
}

/// `generate gen --print-request --config CONF-UAV-DEPLOY-001` on `examples/staged-configuration` at 0.66.0.
const PRE_612_HASH: &str = "blake3:67b8982c2f1d3226f93250ce80cde9b72d011a8701a7c4ededbe3d9c7c20df39";
