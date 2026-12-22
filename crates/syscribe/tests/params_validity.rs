//! Validity of late-bound combinations (GH #632, `ADR-SYS-GEN-002` owner decision 3):
//!
//! * `params check` rejects a values file whose feature toggles and parameter values break the
//!   feature model (`REQ-TRS-BT-040`, `TC-TRS-BT-040`);
//! * `residual` lists the constraints the open choices of a staged Configuration can break, and
//!   `validate` warns about them when `[variability] residual_constraints = true`
//!   (`REQ-TRS-BT-041`, `TC-TRS-BT-041`).
//!
//! The fixture is a small product line staged at `compile` and `load`: a mandatory root with
//! optional Wifi/Lora (they exclude each other), Logging (requires Storage), Storage, Radio (a
//! power and a rate parameter) and a mandatory Battery (the power limit, a fixed rate budget and
//! an unbounded cell count).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run(model: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).output().unwrap()
}

fn text(o: &[u8]) -> String {
    String::from_utf8_lossy(o).into_owned()
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

const LATE: &str = "bindingTime: load\nlatestBindingTime: runtime\n";

fn feature(root: &Path, name: &str, id: &str, extra: &str) {
    write(
        root,
        &format!("Features/{name}.md"),
        &format!("---\ntype: FeatureDef\nid: {id}\nname: {name}\nparentFeature: Features::Product\n{extra}---\n\n{name}.\n"),
    );
}

/// The fixture model; `toml` is the `.syscribe.toml` content, if any.
fn fixture(tag: &str, toml: Option<&str>) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe_params_validity_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n\nLate-bound validity fixture.\n");
    write(
        &root,
        "Features/_index.md",
        r#"---
type: Package
name: Features
parameterConstraints:
  - id: PC-POWER
    expression: "Features::Radio.txPowerDbm <= Features::Battery.maxDbm"
    appliesWhen: Features::Radio
  - id: PC-RATE
    expression: "Features::Radio.rateHz * 2 <= Features::Battery.budgetHz"
    appliesWhen: Features::Radio
    severity: warning
  - id: PC-CELLS
    expression: "Features::Battery.cells >= 1"
---

The feature model.
"#,
    );
    write(&root, "Features/Product.md", "---\ntype: FeatureDef\nid: FEAT-PRODUCT\nname: Product\nmandatory: true\n---\n\nThe product.\n");
    feature(&root, "Wifi", "FEAT-WIFI", &format!("{LATE}excludes: [FEAT-LORA]\n"));
    feature(&root, "Lora", "FEAT-LORA", LATE);
    feature(&root, "Logging", "FEAT-LOG", &format!("{LATE}requires: [FEAT-STORAGE]\n"));
    feature(&root, "Storage", "FEAT-STORAGE", LATE);
    feature(
        &root,
        "Radio",
        "FEAT-RADIO",
        &format!(
            r#"{LATE}parameters:
  - name: txPowerDbm
    type: ScalarValues::Real
    range: "0..30"
    default: 10
    bindingTime: load
    latestBindingTime: runtime
  - name: rateHz
    type: ScalarValues::Integer
    range: "1..100"
    default: 10
    bindingTime: load
    latestBindingTime: runtime
"#
        ),
    );
    feature(
        &root,
        "Battery",
        "FEAT-BATT",
        r#"mandatory: true
parameters:
  - name: maxDbm
    type: ScalarValues::Real
    range: "10..25"
    isRequired: true
    bindingTime: compile
  - name: budgetHz
    type: ScalarValues::Real
    value: 100
  - name: cells
    type: ScalarValues::Integer
    default: 2
    bindingTime: load
    latestBindingTime: runtime
"#,
    );
    write(
        &root,
        "Configurations/CONF-LB-COMPILE.md",
        r#"---
type: Configuration
id: CONF-LB-COMPILE
name: Build
status: approved
featureModel: Features
bindingStage: compile
features:
  FEAT-PRODUCT: true
parameterBindings:
  Features::Battery.maxDbm: 20
---

Build.
"#,
    );
    write(
        &root,
        "Configurations/CONF-LB-LOAD.md",
        r#"---
type: Configuration
id: CONF-LB-LOAD
name: Deploy
status: approved
featureModel: Features
bindingStage: load
derivedFrom: CONF-LB-COMPILE
features:
  FEAT-WIFI: true
  FEAT-LORA: false
  FEAT-LOG: true
  FEAT-STORAGE: true
  FEAT-RADIO: true
parameterBindings:
  Features::Radio.txPowerDbm: 15
  Features::Radio.rateHz: 10
  Features::Battery.cells: 2
---

Deploy.
"#,
    );
    write(
        &root,
        "Configurations/CONF-LB-NOLORA.md",
        r#"---
type: Configuration
id: CONF-LB-NOLORA
name: Deploy without LoRa
status: draft
featureModel: Features
bindingStage: load
derivedFrom: CONF-LB-COMPILE
features:
  FEAT-LORA: false
---

Only LoRa is decided.
"#,
    );
    if let Some(t) = toml {
        write(&root, ".syscribe.toml", t);
    }
    root
}

/// `params export` of CONF-LB-LOAD into `dir`, returning the file and its text.
fn export(root: &Path) -> (PathBuf, String) {
    let f = root.join("values.yaml");
    let o = run(root, &["params", "export", "--config", "CONF-LB-LOAD", "--out", f.to_str().unwrap()]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    let body = std::fs::read_to_string(&f).unwrap();
    (f, body)
}

fn check(root: &Path, body: &str, extra: &[&str]) -> (Option<i32>, String) {
    let f = root.join("edited.yaml");
    std::fs::write(&f, body).unwrap();
    let mut args = vec!["params", "check", f.to_str().unwrap(), "--config", "CONF-LB-LOAD"];
    args.extend_from_slice(extra);
    let o = run(root, &args);
    (o.status.code(), text(&o.stdout) + &text(&o.stderr))
}

/// Replace the value on the line `  <key>: <old>` (indentation and trailing comment kept).
fn set(body: &str, key: &str, value: &str) -> String {
    body.lines()
        .map(|l| {
            let t = l.trim_start();
            match t.strip_prefix(&format!("{key}: ")) {
                Some(rest) => {
                    let indent = &l[..l.len() - t.len()];
                    let comment = rest.find("  #").map(|i| &rest[i..]).unwrap_or("");
                    format!("{indent}{key}: {value}{comment}")
                }
                None => l.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

// ── TC-TRS-BT-040 ─────────────────────────────────────────────────────────────

#[test]
fn bt040_valid_export_passes() {
    let root = fixture("valid", None);
    let (f, _) = export(&root);
    let o = run(&root, &["params", "check", f.to_str().unwrap(), "--config", "CONF-LB-LOAD"]);
    let out = text(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(!out.contains("E763") && !out.contains("E764") && !out.contains("W755"), "{out}");
}

#[test]
fn bt040_excluded_pair_is_an_error_naming_both() {
    let root = fixture("excl", None);
    let (_, body) = export(&root);
    let (code, out) = check(&root, &set(&body, "FEAT-LORA", "true"), &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("E763"), "{out}");
    assert!(out.contains("Features::Wifi") && out.contains("Features::Lora"), "{out}");
}

#[test]
fn bt040_broken_requires_is_an_error() {
    let root = fixture("req", None);
    let (_, body) = export(&root);
    let (code, out) = check(&root, &set(&body, "FEAT-STORAGE", "false"), &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("E763") && out.contains("Features::Logging") && out.contains("Features::Storage"), "{out}");
}

#[test]
fn bt040_error_parameter_constraint_is_an_error() {
    let root = fixture("pcerr", None);
    let (_, body) = export(&root);
    // 25 is inside txPowerDbm's own range (0..30), so only the cross-parameter rule breaks.
    let (code, out) = check(&root, &set(&body, "txPowerDbm", "25"), &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("E764") && out.contains("PC-POWER"), "{out}");
    assert!(!out.contains("E205"), "{out}");
}

#[test]
fn bt040_warning_parameter_constraint_is_gateable() {
    let root = fixture("pcwarn", None);
    let (_, body) = export(&root);
    let edited = set(&body, "rateHz", "60");
    let (code, out) = check(&root, &edited, &[]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("W755") && out.contains("PC-RATE"), "{out}");
    let (code, out) = check(&root, &edited, &["--deny", "W755"]);
    assert_eq!(code, Some(2), "{out}");
}

#[test]
fn bt040_missing_value_is_undetermined_not_a_failure() {
    let root = fixture("undet", None);
    let (_, body) = export(&root);
    // `cells` has a default, so leaving it open is no E762; PC-CELLS then reads no value.
    let edited = set(&body, "cells", "null");
    let (code, out) = check(&root, &edited, &["--json"]);
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let undetermined: Vec<&str> = v["undetermined"].as_array().unwrap().iter().filter_map(|c| c["id"].as_str()).collect();
    assert!(undetermined.contains(&"PC-CELLS"), "{v}");
    assert!(v["findings"].as_array().unwrap().iter().all(|f| f["code"] != "E764"), "{v}");
}

// ── TC-TRS-BT-041 ─────────────────────────────────────────────────────────────

fn residual(root: &Path, conf: &str) -> serde_json::Value {
    let o = run(root, &["residual", "--config", conf, "--json"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

fn entry<'a>(v: &'a serde_json::Value, kind: &str, needle: &str) -> Option<&'a serde_json::Value> {
    v["breakable"].as_array().unwrap().iter().find(|e| e["kind"] == kind && e.to_string().contains(needle))
}

#[test]
fn bt041_open_excluded_pair_is_listed_with_an_example() {
    let root = fixture("r_excl", None);
    let v = residual(&root, "CONF-LB-COMPILE");
    let e = entry(&v, "excludes", "Features::Lora").unwrap_or_else(|| panic!("{v:#}"));
    assert_eq!(e["status"], "breakable", "{e}");
    let ex = e["example"].as_array().unwrap();
    let val = |item: &str| ex.iter().find(|x| x["item"] == item).map(|x| x["value"].clone());
    assert_eq!(val("Features::Wifi"), Some(serde_json::json!(true)), "{e}");
    assert_eq!(val("Features::Lora"), Some(serde_json::json!(true)), "{e}");
    assert!(entry(&v, "requires", "Features::Storage").is_some(), "{v:#}");
    // Deterministic: the same answer twice.
    assert_eq!(v, residual(&root, "CONF-LB-COMPILE"));
    // The text report names the rule too.
    let t = text(&run(&root, &["residual", "--config", "CONF-LB-COMPILE"]).stdout);
    assert!(t.contains("open choices can break") && t.contains("excludes"), "{t}");
}

#[test]
fn bt041_rule_guaranteed_by_a_closed_choice_is_not_listed() {
    let root = fixture("r_closed", None);
    let v = residual(&root, "CONF-LB-NOLORA");
    assert!(entry(&v, "excludes", "Features::Lora").is_none(), "{v:#}");
    assert!(entry(&v, "requires", "Features::Storage").is_some(), "{v:#}");
    // A fully decided Configuration leaves nothing to break.
    let full = residual(&root, "CONF-LB-LOAD");
    assert!(full["breakable"].as_array().unwrap().is_empty(), "{full:#}");
}

#[test]
fn bt041_parameter_constraint_breakable_within_ranges() {
    let root = fixture("r_pc", None);
    let v = residual(&root, "CONF-LB-COMPILE");
    let e = entry(&v, "parameterConstraint", "PC-POWER").unwrap_or_else(|| panic!("{v:#}"));
    assert_eq!(e["status"], "breakable", "{e}");
    let ex = e["example"].as_array().unwrap();
    let power = ex.iter().find(|x| x["item"] == "Features::Radio.txPowerDbm").unwrap();
    assert!(power["value"].as_f64().unwrap() > 20.0, "{e}");
    assert!(entry(&v, "parameterConstraint", "PC-RATE").is_some_and(|e| e["status"] == "breakable"), "{v:#}");
}

#[test]
fn bt041_undecidable_constraint_is_unknown_never_safe() {
    let root = fixture("r_unk", None);
    let v = residual(&root, "CONF-LB-COMPILE");
    let e = entry(&v, "parameterConstraint", "PC-CELLS").unwrap_or_else(|| panic!("{v:#}"));
    assert_eq!(e["status"], "unknown", "{e}");
}

#[test]
fn bt041_validate_warning_is_opt_in() {
    let off = fixture("w_off", None);
    let o = run(&off, &["validate"]);
    assert!(!text(&o.stdout).contains("W756"), "{}", text(&o.stdout));

    let on = fixture("w_on", Some("[variability]\nresidual_constraints = true\n"));
    let o = run(&on, &["validate"]);
    let out = text(&o.stdout);
    assert!(out.contains("W756") && out.contains("CONF-LB-COMPILE"), "{out}");
    // A draft Configuration is never reported, and a decided one has nothing to report.
    assert!(!out.lines().any(|l| l.contains("W756") && (l.contains("CONF-LB-NOLORA") || l.contains("CONF-LB-LOAD"))), "{out}");
    let d = run(&on, &["validate", "--deny", "W756"]);
    assert_eq!(d.status.code(), Some(2), "{}", text(&d.stdout));

    // A malformed key is reported, not ignored silently.
    let bad = fixture("w_bad", Some("[variability]\nresidual_constraints = \"yes\"\n"));
    let o = run(&bad, &["validate"]);
    assert!(text(&o.stdout).contains("W757"), "{}", text(&o.stdout));
}

// ── Undecided toggles and the rule kinds (owner decisions 2026-12-22) ─────────

/// A product with a mandatory, abstract `alternative` group Band whose children Eu and Us are bound
/// between `compile` and `load`; CONF-BD-COMPILE (staged at `compile`) leaves both undecided.
fn band_fixture(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe_params_validity_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n\nUndecided toggle fixture.\n");
    write(&root, "Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe feature model.\n");
    write(&root, "Features/Product.md", "---\ntype: FeatureDef\nid: FEAT-PRODUCT\nname: Product\nmandatory: true\n---\n\nThe product.\n");
    write(
        &root,
        "Features/Band.md",
        "---\ntype: FeatureDef\nid: FEAT-BAND\nname: Band\nparentFeature: Features::Product\nmandatory: true\nisAbstract: true\ngroupKind: alternative\n---\n\nThe radio band.\n",
    );
    for (name, id) in [("Eu", "FEAT-EU"), ("Us", "FEAT-US")] {
        write(
            &root,
            &format!("Features/{name}.md"),
            &format!("---\ntype: FeatureDef\nid: {id}\nname: {name}\nparentFeature: Features::Band\nbindingTime: compile\nlatestBindingTime: load\n---\n\n{name}.\n"),
        );
    }
    write(
        &root,
        "Configurations/CONF-BD-COMPILE.md",
        "---\ntype: Configuration\nid: CONF-BD-COMPILE\nname: Build\nstatus: approved\nfeatureModel: Features\nbindingStage: compile\nfeatures:\n  FEAT-PRODUCT: true\n---\n\nBuild; the band is chosen at load.\n",
    );
    root
}

fn band_check(root: &Path, body: &str) -> (Option<i32>, serde_json::Value) {
    let f = root.join("band.yaml");
    std::fs::write(&f, body).unwrap();
    let o = run(root, &["params", "check", f.to_str().unwrap(), "--config", "CONF-BD-COMPILE", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| panic!("{}{}", text(&o.stdout), text(&o.stderr)));
    (o.status.code(), v)
}

fn band_export(root: &Path) -> String {
    let o = run(root, &["params", "export", "--config", "CONF-BD-COMPILE"]);
    assert!(o.status.success(), "{}{}", text(&o.stdout), text(&o.stderr));
    text(&o.stdout)
}

#[test]
fn bt040_staged_export_with_undecided_group_passes() {
    let root = band_fixture("undecided");
    let body = band_export(&root);
    assert!(body.contains("FEAT-EU: false  # undecided") && body.contains("FEAT-US: false  # undecided"), "{body}");
    let (code, v) = band_check(&root, &body);
    assert_eq!(code, Some(0), "{v:#}");
    assert!(v["findings"].as_array().unwrap().iter().all(|f| f["code"] != "E763"), "{v:#}");
    // The group rule reads only undecided toggles: listed as undetermined, not as a failure.
    let rules = v["undeterminedRules"].as_array().unwrap_or_else(|| panic!("{v:#}"));
    let group = rules.iter().find(|r| r["kind"] == "group").unwrap_or_else(|| panic!("{v:#}"));
    assert!(group.to_string().contains("Features::Band"), "{group}");
    let undecided: Vec<&str> = group["undecided"].as_array().unwrap().iter().filter_map(|x| x.as_str()).collect();
    assert_eq!(undecided, vec!["Features::Eu", "Features::Us"], "{group}");
    // The text report says so too.
    let f = root.join("band.yaml");
    let t = text(&run(&root, &["params", "check", f.to_str().unwrap(), "--config", "CONF-BD-COMPILE"]).stdout);
    assert!(t.contains("leaves undecided") && t.contains("Features::Band"), "{t}");
}

#[test]
fn bt040_decided_false_breaking_rule_still_fails() {
    let root = band_fixture("decided");
    let body = band_export(&root).replace("false  # undecided", "false");
    let (code, v) = band_check(&root, &body);
    assert_eq!(code, Some(1), "{v:#}");
    assert!(v["findings"].as_array().unwrap().iter().any(|f| f["code"] == "E763" && f["message"].as_str().unwrap().contains("Features::Band")), "{v:#}");
    // A `true` with the marker left behind is a decision as well: two children of an alternative.
    let both = band_export(&root).replace("false  # undecided", "true  # undecided");
    let (code, v) = band_check(&root, &both);
    assert_eq!(code, Some(1), "{v:#}");
    assert!(v["findings"].as_array().unwrap().iter().any(|f| f["code"] == "E763"), "{v:#}");
}

#[test]
fn bt041_residual_lists_no_mandatory_rule() {
    let root = band_fixture("r_mand");
    let v = residual(&root, "CONF-BD-COMPILE");
    let kinds: Vec<&str> = v["breakable"].as_array().unwrap().iter().filter_map(|e| e["kind"].as_str()).collect();
    assert!(!kinds.contains(&"mandatory"), "{v:#}");
    assert!(entry(&v, "group", "Features::Band").is_some_and(|e| e["status"] == "breakable"), "{v:#}");
}
