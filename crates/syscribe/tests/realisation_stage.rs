//! GH #616, `ADR-SYS-BT-003`: the realisation mechanism bounds binding time. A design element states the latest stage
//! at which it can accept a decision (`realisedAt:`); a build variable takes the build stage by derivation; both are
//! checked against the windows of what they consume.
//!
//! - TC-TRS-BT-046 (REQ-TRS-BT-045): the field, its vocabulary, `W047` on process types and entries, the effective
//!   stage through `typedBy:`, and no effect on the contract.
//! - TC-TRS-BT-047 (REQ-TRS-BT-046): the consumption edges (gates, placeholders, `consumedBy:`) and the build stage.
//! - TC-TRS-BT-048 (REQ-TRS-BT-047): `E765` and `W758`.
//! - TC-TRS-BT-049 (REQ-TRS-BT-048): `E766` and `build-config`.
//! - TC-TRS-BT-050 (REQ-TRS-BT-049): `show`, `feature` and the generator request.
//!
//! The fixture (`tests/fixtures/entry_binding/model`) is `examples/staged-configuration` (BUILD `compile`, DEPLOY
//! `load`, FLIGHT `runtime`; `Propulsion.motorKV` `compile..load` required, `Propulsion.maxCurrentA` `load..runtime`
//! default 40, `Telemetry` `load..runtime`) with a draft `Design::Drone`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

const BUILD: &str = "CONF-UAV-BUILD-001";
const DEPLOY: &str = "CONF-UAV-DEPLOY-001";

struct Fx {
    root: PathBuf,
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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
    /// A private copy of `src` (relative to the repository).
    fn of(tag: &str, src: &str) -> Fx {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-realise-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        copy_dir(&repo().join(src), &root);
        Fx { root }
    }

    /// The staged UAV fixture.
    fn new(tag: &str) -> Fx {
        Fx::of(tag, "crates/syscribe/tests/fixtures/entry_binding/model")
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

    fn out(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string(), o.status.code().unwrap_or(-1))
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let (o, e, c) = self.out(args);
        (format!("{o}{e}"), c)
    }

    fn json(&self, args: &[&str]) -> Value {
        let (s, e, _) = self.out(args);
        serde_json::from_str(&s).unwrap_or_else(|x| panic!("{args:?}: not JSON ({x}): {s}{e}"))
    }

    fn validate(&self) -> String {
        self.run(&["validate"]).0
    }

    /// A design element in `Design/<name>.md`.
    fn part(&self, name: &str, front: &str, body: &str) {
        self.write(&format!("Design/{name}.md"), &format!("---\ntype: PartDef\nname: {name}\n{front}---\n\n{body}\n"));
    }

    /// `buildVar: <var>` on parameter `param` of `Features/<feature>.md`.
    fn build_var(&self, feature: &str, param: &str, var: &str) {
        self.edit(&format!("Features/{feature}.md"), &format!("  - name: {param}\n"), &format!("  - name: {param}\n    buildVar: {var}\n"));
    }

    /// The `realisation` object of `show <q> --json [--config c]`.
    fn realisation(&self, q: &str, config: Option<&str>) -> Value {
        let mut args = vec!["show", q, "--json"];
        if let Some(c) = config {
            args.extend(["--config", c]);
        }
        let v = self.json(&args);
        v.get("realisation").cloned().unwrap_or_else(|| panic!("no realisation: {v}"))
    }
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The validate rows of `code`.
fn rows<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).collect()
}

/// The consumed items of a `realisation` object, as `item` strings.
fn items(r: &Value) -> Vec<String> {
    r["consumes"].as_array().unwrap_or_else(|| panic!("{r}")).iter().map(|c| c["item"].as_str().unwrap_or_default().to_string()).collect()
}

fn consumed<'a>(r: &'a Value, item: &str) -> &'a Value {
    r["consumes"].as_array().and_then(|l| l.iter().find(|c| c["item"] == item)).unwrap_or_else(|| panic!("{item} not consumed: {r}"))
}

// ── TC-TRS-BT-046: the field ────────────────────────────────────────────────────────────────────────────────────

#[test]
fn realised_at_takes_a_stage_of_the_vocabulary() {
    let fx = Fx::new("vocab");
    fx.part("Ctl", "realisedAt: load\n", "The controller.");
    let out = fx.validate();
    assert!(rows(&out, "E230").is_empty() && !rows(&out, "W047").iter().any(|r| r.contains("Ctl.md")), "{out}");

    fx.edit("Design/Ctl.md", "realisedAt: load", "realisedAt: flash");
    let out = fx.validate();
    let e = rows(&out, "E230");
    assert!(e.len() == 1 && e[0].contains("Ctl.md") && e[0].contains("realisedAt") && e[0].contains("flash") && e[0].contains("compile, load, runtime"), "{out}");

    fx.write(".syscribe.toml", "[bindingTimes.flash]\nafter = \"compile\"\n");
    let out = fx.validate();
    assert!(rows(&out, "E230").is_empty(), "a declared stage is accepted: {out}");
}

#[test]
fn realised_at_on_a_process_type_or_an_entry_is_w047() {
    let fx = Fx::new("w047");
    fx.write(
        "Requirements/REQ-UAV-001.md",
        "---\ntype: Requirement\nid: REQ-UAV-001\nname: Downlink\nstatus: draft\nrealisedAt: compile\n---\n\nThe UAV shall send telemetry.\n",
    );
    fx.part("Radio", "features:\n  - {name: tx, value: 1, realisedAt: compile}\n", "The radio.");
    let out = fx.validate();
    let w = rows(&out, "W047");
    assert!(w.iter().any(|r| r.contains("REQ-UAV-001.md") && r.contains("realisedAt") && r.contains("design element")), "{out}");
    assert!(w.iter().any(|r| r.contains("Radio.md") && r.contains("realisedAt") && r.contains("design element")), "{out}");
}

#[test]
fn a_part_takes_the_stage_of_its_definition() {
    let fx = Fx::new("typed");
    fx.part("Ctl", "realisedAt: compile\n", "The controller.");
    fx.write("Design/ctl1.md", "---\ntype: Part\nname: ctl1\ntypedBy: Design::Ctl\n---\n\nThe controller instance.\n");
    let r = fx.realisation("Design::ctl1", None);
    assert_eq!(r["stage"], "compile", "{r}");
    assert_eq!(r["derived"], false, "{r}");
}

#[test]
fn realised_at_does_not_change_the_contract() {
    let fx = Fx::new("nowindow");
    let (before, code) = fx.run(&["params", "export", "--config", DEPLOY]);
    assert_eq!(code, 0, "{before}");
    fx.part("Ctl", "realisedAt: runtime\n", "Reads {{Features::Propulsion.maxCurrentA}}.");
    let (after, _) = fx.run(&["params", "export", "--config", DEPLOY]);
    let strip = |s: &str| s.lines().filter(|l| !l.contains("projection-hash")).collect::<Vec<_>>().join("\n");
    assert_eq!(strip(&before), strip(&after));
}

// ── TC-TRS-BT-047: the edges ────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_realisation_consumes_its_gate_and_its_placeholders() {
    let fx = Fx::new("edges");
    fx.part("Ctl", "realisedAt: runtime\nappliesWhen: Features::Telemetry\n", "Limits the current to {{Features::Propulsion.maxCurrentA}} A.");
    let r = fx.realisation("Design::Ctl", None);
    assert_eq!(r["stage"], "runtime", "{r}");
    assert_eq!(consumed(&r, "Features::Telemetry")["kind"], "feature", "{r}");
    let p = consumed(&r, "Features::Propulsion.maxCurrentA");
    assert_eq!((p["kind"].as_str(), p["window"].as_str()), (Some("parameter"), Some("load..runtime")), "{r}");
}

#[test]
fn consumed_by_a_path_the_element_implements() {
    let fx = Fx::new("consumedby");
    fx.edit("Features/Telemetry.md", "  - name: rateHz\n", "  - name: rateHz\n    consumedBy: src/telemetry.c\n");
    fx.part("Radio", "realisedAt: runtime\nimplementedBy: [src/]\n", "The radio driver.");
    let r = fx.realisation("Design::Radio", None);
    assert!(items(&r).contains(&"Features::Telemetry.rateHz".to_string()), "{r}");
}

#[test]
fn a_placeholder_on_a_driven_parameter_consumes_the_driver() {
    let fx = Fx::new("drives");
    fx.edit("Features/Propulsion.md", "  - name: maxCurrentA\n", "  - name: peakA\n    type: ScalarValues::Real\n    drives: Features::Propulsion.maxCurrentA\n    bindingTime: compile\n  - name: maxCurrentA\n");
    fx.part("Ctl", "realisedAt: runtime\n", "Limits the current to {{Features::Propulsion.maxCurrentA}} A.");
    let r = fx.realisation("Design::Ctl", None);
    assert!(items(&r).contains(&"Features::Propulsion.peakA".to_string()), "{r}");
}

#[test]
fn a_build_variable_takes_the_build_stage() {
    let fx = Fx::new("buildstage");
    fx.build_var("Propulsion", "motorKV", "MOTOR_KV");
    fx.write(".syscribe.toml", "[bindingTimes.flash]\nafter = \"compile\"\n\n[variability]\nbuild_stage = \"flash\"\n");
    let r = fx.realisation("Features::Propulsion", None);
    assert_eq!((r["stage"].as_str(), r["derived"].as_bool()), (Some("flash"), Some(true)), "{r}");
    assert!(items(&r).contains(&"Features::Propulsion.motorKV".to_string()), "{r}");

    fx.write(".syscribe.toml", "[variability]\nbuild_stage = \"nosuch\"\n");
    let out = fx.validate();
    assert!(rows(&out, "W757").iter().any(|r| r.contains("build_stage") && r.contains("nosuch")), "{out}");
    assert_eq!(fx.realisation("Features::Propulsion", None)["stage"], "compile");
}

// ── TC-TRS-BT-048: E765 and W758 ────────────────────────────────────────────────────────────────────────────────

/// `examples/single-file-feature-model` with `Wdt.timeoutMs` at `bindingTime: <stage>`.
fn single_file(tag: &str, stage: &str) -> Fx {
    let fx = Fx::of(tag, "examples/single-file-feature-model/model");
    let t = fx.read("Features/_index.md");
    let re = regex::Regex::new(r"(?m)^(\s+bindingTime: )\w+").unwrap();
    assert_eq!(re.find_iter(&t).count(), 1, "one bindingTime: in the sheet");
    fx.write("Features/_index.md", &re.replace(&t, format!("${{1}}{stage}")));
    fx
}

#[test]
fn a_build_variable_on_a_load_time_parameter_is_e765() {
    let fx = single_file("sheet-load", "load");
    let out = fx.validate();
    let e = rows(&out, "E765");
    assert!(e.len() == 1 && e[0].contains("Features/_index.md") && e[0].contains("buildVar") && e[0].contains("timeoutMs") && e[0].contains("compile"), "{out}");

    let fx = Fx::of("sheet-shipped", "examples/single-file-feature-model/model");
    let out = fx.validate();
    assert!(rows(&out, "E765").is_empty() && rows(&out, "W758").is_empty(), "the example as shipped: {out}");
}

#[test]
fn a_gate_in_every_product_is_e765_and_under_or_is_not() {
    let fx = Fx::new("gate");
    fx.part("Telem", "realisedAt: compile\nappliesWhen: Features::Telemetry\n", "The telemetry encoder.");
    let out = fx.validate();
    let e = rows(&out, "E765");
    assert!(e.len() == 1 && e[0].contains("Telem.md") && e[0].contains("realisedAt") && e[0].contains("Features::Telemetry") && e[0].contains("load..runtime"), "{out}");

    fx.edit("Design/Telem.md", "appliesWhen: Features::Telemetry", "appliesWhen: Features::Telemetry or Features::Propulsion");
    let out = fx.validate();
    assert!(rows(&out, "E765").is_empty(), "{out}");
}

#[test]
fn a_window_reaching_past_the_stage_is_w758_unless_draft() {
    let fx = Fx::new("w758");
    fx.part("Esc", "realisedAt: compile\n", "Tuned for {{Features::Propulsion.motorKV}} rpm/V.");
    let out = fx.validate();
    let w = rows(&out, "W758");
    assert!(w.len() == 1 && w[0].contains("Esc.md") && w[0].contains("motorKV") && w[0].contains("compile..load"), "{out}");
    assert!(rows(&out, "E765").is_empty(), "{out}");

    fx.edit("Design/Esc.md", "realisedAt: compile\n", "realisedAt: compile\nstatus: draft\n");
    let out = fx.validate();
    assert!(rows(&out, "W758").is_empty(), "draft: {out}");
}

// ── TC-TRS-BT-049: E766 and build-config ────────────────────────────────────────────────────────────────────────

#[test]
fn a_build_variable_open_at_the_build_stage_is_e766_on_the_build_configuration() {
    let fx = Fx::new("e766");
    fx.build_var("Propulsion", "motorKV", "MOTOR_KV");
    let out = fx.validate();
    let e = rows(&out, "E766");
    assert!(e.len() == 1 && e[0].contains("CONF-UAV-BUILD-001.md") && e[0].contains("motorKV") && e[0].contains("MOTOR_KV"), "{out}");

    let (stdout, _, code) = fx.out(&["build-config", "--config", BUILD, "--format", "env"]);
    assert_eq!(code, 1, "{stdout}");
    assert!(!stdout.contains("MOTOR_KV"), "{stdout}");

    fx.edit("Configurations/CONF-UAV-BUILD-001.md", "parameterNarrowing:", "parameterBindings:\n  Features::Propulsion.motorKV: 1000\nparameterNarrowing:");
    let out = fx.validate();
    assert!(rows(&out, "E766").is_empty(), "{out}");
    let (stdout, _, code) = fx.out(&["build-config", "--config", BUILD, "--format", "env"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("export MOTOR_KV=1000"), "{stdout}");
}

#[test]
fn build_config_no_longer_writes_what_the_adr_measured() {
    let fx = Fx::new("adr");
    fx.build_var("Propulsion", "motorKV", "MOTOR_KV");
    fx.build_var("Propulsion", "maxCurrentA", "MAX_CURRENT_A");
    fx.edit("Features/Telemetry.md", "latestBindingTime: runtime\n", "latestBindingTime: runtime\nbuildExports:\n  - var: ENABLE_TELEM\n    whenSelected: 1\n    whenDeselected: 0\n");
    let out = fx.validate();
    assert!(rows(&out, "E765").len() == 2, "MAX_CURRENT_A and ENABLE_TELEM open at load: {out}");
    for c in [BUILD, DEPLOY] {
        let (stdout, stderr, code) = fx.out(&["build-config", "--config", c, "--format", "env"]);
        assert_eq!(code, 1, "{c}: {stdout}{stderr}");
        for v in ["ENABLE_TELEM=0", "MAX_CURRENT_A=40", "MOTOR_KV=1000"] {
            assert!(!stdout.contains(v), "{c}: {stdout}");
        }
        assert!(stderr.contains("E765"), "{c}: {stderr}");
    }
}

#[test]
fn a_gated_design_element_is_e766_where_its_gate_is_undecided() {
    let fx = Fx::new("gated");
    fx.part("Telem", "realisedAt: load\nappliesWhen: Features::Telemetry\n", "The telemetry encoder.");
    let out = fx.validate();
    assert!(rows(&out, "E766").is_empty(), "DEPLOY selects Telemetry at load: {out}");

    fx.write(
        "Features/Lights.md",
        "---\ntype: FeatureDef\nid: FEAT-UAV-LIGHTS\nname: Lights\ngroupKind: optional\nbindingTime: load\nlatestBindingTime: runtime\n---\n\nNavigation lights.\n",
    );
    fx.edit("Design/Telem.md", "appliesWhen: Features::Telemetry", "appliesWhen: Features::Lights");
    let out = fx.validate();
    let e = rows(&out, "E766");
    assert!(e.len() == 1 && e[0].contains("CONF-UAV-DEPLOY-001.md") && e[0].contains("Design::Telem") && e[0].contains("Features::Lights"), "{out}");
}

#[test]
fn a_configuration_earlier_than_the_build_stage_withholds_what_is_open() {
    let fx = Fx::new("early");
    fx.write(".syscribe.toml", "[variability]\nbuild_stage = \"load\"\n");
    fx.edit("Features/Telemetry.md", "latestBindingTime: runtime\n", "latestBindingTime: runtime\nbuildExports:\n  - var: ENABLE_TELEM\n    whenSelected: 1\n    whenDeselected: 0\n");
    let out = fx.validate();
    assert!(rows(&out, "E765").is_empty() && rows(&out, "E766").is_empty(), "{out}");

    let (stdout, stderr, code) = fx.out(&["build-config", "--config", BUILD, "--format", "env"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert!(!stdout.contains("ENABLE_TELEM"), "an undecided feature is not written as deselected: {stdout}");
    assert!(stderr.contains("ENABLE_TELEM") && stderr.contains("open"), "{stderr}");

    let (stdout, _, code) = fx.out(&["build-config", "--config", BUILD, "--format", "env", "--allow-open"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.lines().any(|l| l.starts_with('#') && l.contains("ENABLE_TELEM") && l.contains("open")), "{stdout}");

    let (stdout, _, code) = fx.out(&["build-config", "--config", DEPLOY, "--format", "env"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("export ENABLE_TELEM=1"), "{stdout}");
}

#[test]
fn the_staged_examples_have_no_e766_and_a_correct_build_story() {
    for ex in ["examples/staged-configuration/model", "examples/generators/aconfig/model", "examples/ple-fixture/model"] {
        let fx = Fx::of("ex", ex);
        let out = fx.validate();
        assert!(rows(&out, "E766").is_empty() && rows(&out, "E765").is_empty(), "{ex}: {out}");
    }
    let fx = Fx::of("ex-build", "examples/staged-configuration/model");
    let (stdout, stderr, code) = fx.out(&["build-config", "--config", BUILD, "--format", "env"]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert!(!stdout.contains("MOTOR_KV=") && stderr.contains("MOTOR_KV"), "{stdout}{stderr}");
    for c in [DEPLOY, "CONF-UAV-FLIGHT-001"] {
        let (stdout, _, code) = fx.out(&["build-config", "--config", c, "--format", "env"]);
        assert_eq!(code, 0, "{c}: {stdout}");
        assert!(stdout.contains("export MOTOR_KV=1000"), "{c}: {stdout}");
    }
}

// ── TC-TRS-BT-050: the readers ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn show_lists_the_consumed_items_and_marks_a_late_one() {
    let fx = Fx::new("show");
    fx.part("Esc", "realisedAt: compile\n", "Tuned for {{Features::Propulsion.motorKV}} rpm/V.");
    let (out, code) = fx.run(&["show", "Design::Esc"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("realisedAt: compile"), "{out}");
    assert!(out.lines().any(|l| l.contains("Features::Propulsion.motorKV [compile..load]")), "{out}");

    let (out, _) = fx.run(&["show", "Design::Esc", "--config", DEPLOY]);
    assert!(out.lines().any(|l| l.contains("Features::Propulsion.motorKV") && l.contains("late")), "{out}");
    let r = fx.realisation("Design::Esc", Some(DEPLOY));
    let m = consumed(&r, "Features::Propulsion.motorKV");
    assert_eq!((m["late"].as_bool(), m["decidedAt"].as_str()), (Some(true), Some("load")), "{r}");
}

#[test]
fn feature_lists_its_consumers_with_their_stage() {
    let fx = Fx::new("feature");
    fx.part("Esc", "realisedAt: compile\n", "Tuned for {{Features::Propulsion.motorKV}} rpm/V.");
    let (out, _) = fx.run(&["feature", "Features::Propulsion"]);
    assert!(out.lines().any(|l| l.contains("motorKV") && l.contains("Design::Esc [compile]")), "{out}");
}

#[test]
fn the_generator_request_carries_latest_accepted() {
    let fx = Fx::new("contract");
    fx.write(".syscribe.toml", "[plugins.gen]\ncommand = \"true\"\nkind = \"generator\"\n");
    fx.part("Esc", "realisedAt: compile\n", "Tuned for {{Features::Propulsion.motorKV}} rpm/V.");
    let req = fx.json(&["generate", "gen", "--print-request", "--config", DEPLOY]);
    let params = req["variability"]["parameters"].as_array().unwrap_or_else(|| panic!("{req}"));
    let kv = params.iter().find(|p| p["name"] == "motorKV").unwrap();
    assert_eq!(kv["latestAccepted"], "compile", "{kv}");
    let mc = params.iter().find(|p| p["name"] == "maxCurrentA").unwrap();
    assert!(mc.get("latestAccepted").is_none(), "omitted without a consumer stating one: {mc}");
}

#[test]
fn the_aconfig_contract_hash_is_unchanged() {
    let fx = Fx::of("aconfig", "examples/generators/aconfig/model");
    for (c, h) in ACONFIG_HASHES {
        let req = fx.json(&["generate", "aconfig", "--print-request", "--config", c]);
        // GH #620 (`ADR-SYS-GEN-003`) added `guards[]`, which changes the hash of a contract with open rules;
        // without it the contract is still the one pinned before GH #616.
        let mut v: syscribe_model::plugins::generator_api::Variability =
            serde_json::from_value(req["variability"].clone()).unwrap();
        assert!(!v.guards.is_empty(), "{c}: the aconfig example has open rules");
        assert_eq!(syscribe_model::plugins::generator_api::contract_hash(&v), v.contract_hash, "{c}: the hash is recomputable");
        v.guards.clear();
        assert_eq!(syscribe_model::plugins::generator_api::contract_hash(&v), *h, "{c}");
    }
}

/// `generate aconfig --print-request --config <C>` on `examples/generators/aconfig` at 1045f1ea (before GH #616).
const ACONFIG_HASHES: &[(&str, &str)] = &[
    ("CONF-UAV-BUILD-001", "blake3:fa54713bdd0b4018451f39ae11140172799d7685e3249368ff673fa87c512a30"),
    ("CONF-UAV-DEPLOY-001", "blake3:6beed741fc8781ce33387f1ea39c68b0d50f2d0facd4bad14850c869100c1b5e"),
    ("CONF-UAV-FLIGHT-001", "blake3:d5e47694fbc09d3e1524cc6c43a3b966675fabf07b3f27f7833f5ca75de5286e"),
];
