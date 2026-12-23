//! GH #618, `ADR-SYS-HPLE-002`: spec §9.9 (two-level feature models) is retired and every
//! variability link points from the user to the used.
//!
//! * TC-TRS-HPLE-008 (L2, `REQ-TRS-HPLE-006`) — an upper tier's `requires:`/`excludes:`/
//!   `crossTreeConstraints:` may name a `FeatureDef` of a consolidated lower tier, judged against
//!   the selections of the consolidated `Configuration`s (`E219`/`E220`/`E212`, `--deep` `E225`).
//! * TC-TRS-HPLE-009 (L2, `REQ-TRS-HPLE-007`) — `contributesTo:` and a `Configuration`'s
//!   `satisfies:` are `W047` naming the replacement; `E210`/`E211`/`E214`/`W013` are retired.
//! * TC-TRS-HPLE-010 (L2, `REQ-TRS-HPLE-008`) — `drives:` on the driving parameter, the inverse of
//!   the deprecated `bindTo:` (`E256`/`E257`/`W256`).
//! * TC-TRS-HPLE-011 (L2, `REQ-TRS-HPLE-009`) — `exports:` on a lower-tier package (`E524`/`E525`,
//!   `W048`).
//!
//! Every test drives the real binary on models written to a temporary directory.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn tmp(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("syscribe-hple2-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_syscribe"))
}

/// `syscribe -m <root> <args…>`: (exit code, stdout).
fn run(root: &Path, args: &[&str]) -> (i32, String) {
    let o = bin().arg("-m").arg(root).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
}

/// The findings of `validate --json` (or of `feature-check --json [--deep]`).
fn findings(root: &Path, args: &[&str]) -> Vec<Value> {
    let (_, out) = run(root, args);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("not JSON ({e}): {out}"));
    // `feature-check --deep --json` wraps the findings in an object
    let list = if v.is_object() { v["findings"].clone() } else { v };
    serde_json::from_value::<Vec<Value>>(list).unwrap_or_else(|e| panic!("no findings array ({e}): {out}"))
}

fn validate(root: &Path) -> Vec<Value> {
    findings(root, &["validate", "--json"])
}

fn with_code<'a>(f: &'a [Value], code: &str) -> Vec<&'a Value> {
    f.iter().filter(|x| x["code"] == code).collect()
}

fn msg(v: &Value) -> &str {
    v["message"].as_str().unwrap_or("")
}

// ── fixtures ────────────────────────────────────────────────────────────────

/// The battery product line (the lower tier): `Features::Pack` = `Nmc` | `Lfp`, with a parameter
/// `capacityKwh` left open, and the two variants `CONF-PACK-NMC` / `CONF-PACK-LFP`. `exports` is
/// spliced into the `Features` package `_index.md`.
fn battery(exports: &str) -> PathBuf {
    let root = tmp("battery");
    write(&root, "_index.md", "---\ntype: Package\nname: Battery\n---\n");
    write(&root, "Features/_index.md", &format!("---\ntype: Package\nname: Features\n{exports}---\nBattery features.\n"));
    write(
        &root,
        "Features/Pack.md",
        "---\ntype: FeatureDef\nid: FEAT-PACK\nname: Pack\nmandatory: true\ngroupKind: alternative\nparameters:\n  - name: capacityKwh\n    type: ScalarValues::Real\n    range: \"40..120\"\n    isRequired: true\n  - name: cellCount\n    type: ScalarValues::Integer\n    isRequired: true\n---\n",
    );
    write(&root, "Features/Nmc.md", "---\ntype: FeatureDef\nid: FEAT-PACK-NMC\nname: Nmc\nparentFeature: Features::Pack\ngroupKind: optional\n---\n");
    write(&root, "Features/Lfp.md", "---\ntype: FeatureDef\nid: FEAT-PACK-LFP\nname: Lfp\nparentFeature: Features::Pack\ngroupKind: optional\n---\n");
    write(&root, "Configurations/_index.md", "---\ntype: Package\nname: Configurations\n---\n");
    for (id, on, off) in [("CONF-PACK-NMC", "Nmc", "Lfp"), ("CONF-PACK-LFP", "Lfp", "Nmc")] {
        write(
            &root,
            &format!("Configurations/{id}.md"),
            &format!("---\ntype: Configuration\nid: {id}\nname: {on} pack\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Pack: true\n  Features::{on}: true\n  Features::{off}: false\n---\n"),
        );
    }
    root
}

/// The vehicle product line (the upper tier) consolidating `battery`: `Features::Range` =
/// `Long` | `Standard`. `long` is spliced into `Long.md`; each `(id, long, subConfigurations,
/// parameterBindings)` becomes a Configuration.
fn vehicle(battery: &Path, long: &str, confs: &[(&str, bool, &str, &str)]) -> PathBuf {
    let root = tmp("vehicle");
    write(&root, ".syscribe.toml", &format!("[repos.battery]\npath = \"{}\"\nroot = \".\"\n", battery.display().to_string().replace('\\', "\\\\")));
    write(&root, "_index.md", "---\ntype: Package\nname: Vehicle\n---\n");
    write(&root, "Features/_index.md", "---\ntype: Package\nname: Features\n---\n");
    write(&root, "Features/Range.md", "---\ntype: FeatureDef\nid: FEAT-VEH-RANGE\nname: Range\nmandatory: true\ngroupKind: alternative\n---\n");
    write(&root, "Features/Long.md", &format!("---\ntype: FeatureDef\nid: FEAT-VEH-LONG\nname: Long\nparentFeature: Features::Range\ngroupKind: optional\n{long}---\n"));
    write(&root, "Features/Standard.md", "---\ntype: FeatureDef\nid: FEAT-VEH-STD\nname: Standard\nparentFeature: Features::Range\ngroupKind: optional\n---\n");
    write(&root, "Configurations/_index.md", "---\ntype: Package\nname: Configurations\n---\n");
    for (id, is_long, subs, bindings) in confs {
        let (on, off) = if *is_long { ("Long", "Standard") } else { ("Standard", "Long") };
        let subs = if subs.is_empty() { String::new() } else { format!("subConfigurations: {subs}\n") };
        let bindings = if bindings.is_empty() {
            "parameterBindings:\n  Features::Pack.capacityKwh: 100.0\n  Features::Pack.cellCount: 96\n".to_string()
        } else {
            format!("parameterBindings:\n{bindings}")
        };
        write(
            &root,
            &format!("Configurations/{id}.md"),
            &format!("---\ntype: Configuration\nid: {id}\nname: {id}\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Range: true\n  Features::{on}: true\n  Features::{off}: false\n{subs}{bindings}---\n"),
        );
    }
    root
}

/// The ADR's two-repo example: `Long` with `long` (a constraint naming a battery feature), one
/// Configuration `CONF-VEH-LONG` selecting `Long` and consolidating `subs`.
fn pair(long: &str, subs: &str) -> (PathBuf, PathBuf) {
    let b = battery("");
    let v = vehicle(&b, long, &[("CONF-VEH-LONG", true, subs, "")]);
    (b, v)
}

// ── TC-TRS-HPLE-008: cross-tier feature constraints (REQ-TRS-HPLE-006) ───────

#[test]
fn cross_tier_requires_met_when_the_consolidated_configuration_selects_the_target() {
    let (_b, v) = pair("requires: [FEAT-PACK-LFP]\n", "CONF-PACK-LFP");
    let f = validate(&v);
    assert!(with_code(&f, "E219").is_empty(), "{f:#?}");
    assert!(with_code(&f, "E212").is_empty(), "{f:#?}");
    let fc = findings(&v, &["feature-check", "--json"]);
    assert!(with_code(&fc, "E212").is_empty() && with_code(&fc, "E219").is_empty(), "{fc:#?}");
}

#[test]
fn cross_tier_requires_violated_names_the_judged_configuration_and_repo() {
    let (_b, v) = pair("requires: [FEAT-PACK-LFP]\n", "CONF-PACK-NMC");
    let f = validate(&v);
    let e = with_code(&f, "E219");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(e[0]["file"].as_str().unwrap().ends_with("CONF-VEH-LONG.md"), "{e:#?}");
    assert!(msg(e[0]).contains("CONF-PACK-NMC") && msg(e[0]).contains("battery"), "{}", msg(e[0]));
    // feature-check: resolves the target (no E212) and judges it the same way
    let fc = findings(&v, &["feature-check", "--json"]);
    assert!(with_code(&fc, "E212").is_empty(), "{fc:#?}");
    assert_eq!(with_code(&fc, "E219").len(), 1, "{fc:#?}");
}

#[test]
fn cross_tier_requires_by_qualified_name_and_by_mount_path() {
    // peer-native qualified name
    let (_b, v) = pair("requires: [Features::Lfp]\n", "CONF-PACK-NMC");
    let f = validate(&v);
    let e = with_code(&f, "E219");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(msg(e[0]).contains("CONF-PACK-NMC"), "{}", msg(e[0]));
    // repoImports: mount path
    let (_b2, v2) = pair("requires: [Vendor::Bat::Lfp]\n", "CONF-PACK-NMC");
    write(&v2, "Vendor/_index.md", "---\ntype: Package\nname: Vendor\nrepoImports:\n  - repo: battery\n    qname: Features\n    as: Bat\n---\n");
    let f2 = validate(&v2);
    assert!(with_code(&f2, "E212").is_empty(), "{f2:#?}");
    let e2 = with_code(&f2, "E219");
    assert_eq!(e2.len(), 1, "{f2:#?}");
    assert!(msg(e2[0]).contains("CONF-PACK-NMC"), "{}", msg(e2[0]));
    let fc = findings(&v2, &["feature-check", "--json"]);
    assert!(with_code(&fc, "E212").is_empty(), "{fc:#?}");
}

#[test]
fn cross_tier_excludes_violated_only_when_a_consolidated_configuration_selects_the_target() {
    let (_b, v) = pair("excludes: [FEAT-PACK-LFP]\n", "CONF-PACK-LFP");
    let f = validate(&v);
    let e = with_code(&f, "E220");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(msg(e[0]).contains("CONF-PACK-LFP") && msg(e[0]).contains("battery"), "{}", msg(e[0]));
    let (_b2, v2) = pair("excludes: [FEAT-PACK-LFP]\n", "CONF-PACK-NMC");
    let f2 = validate(&v2);
    assert!(with_code(&f2, "E220").is_empty() && with_code(&f2, "E219").is_empty(), "{f2:#?}");
}

#[test]
fn cross_tier_cross_tree_constraints_entry_gives_the_same_findings() {
    let b = battery("");
    let v = vehicle(&b, "", &[("CONF-VEH-LONG", true, "CONF-PACK-NMC", "")]);
    // the vehicle's features as one FeatureModel sheet, with the constraint in crossTreeConstraints:
    for f in ["Range", "Long", "Standard"] {
        std::fs::remove_file(v.join(format!("Features/{f}.md"))).unwrap();
    }
    write(
        &v,
        "Features/Tree.md",
        "---\ntype: FeatureModel\nname: Tree\nfeatureTree:\n  - name: Range\n    id: FEAT-VEH-RANGE\n    mandatory: true\n    groupKind: alternative\n  - name: Range.Long\n    id: FEAT-VEH-LONG\n    groupKind: optional\n  - name: Range.Standard\n    id: FEAT-VEH-STD\n    groupKind: optional\ncrossTreeConstraints:\n  - feature: Range.Long\n    requires: [FEAT-PACK-LFP]\n---\n",
    );
    for (id, is_long) in [("CONF-VEH-LONG", true)] {
        let (on, off) = if is_long { ("Long", "Standard") } else { ("Standard", "Long") };
        write(
            &v,
            &format!("Configurations/{id}.md"),
            &format!("---\ntype: Configuration\nid: {id}\nname: {id}\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Tree::Range: true\n  Features::Tree::Range::{on}: true\n  Features::Tree::Range::{off}: false\nsubConfigurations: CONF-PACK-NMC\nparameterBindings:\n  Features::Pack.capacityKwh: 100.0\n  Features::Pack.cellCount: 96\n---\n"),
        );
    }
    let f = validate(&v);
    let e = with_code(&f, "E219");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(msg(e[0]).contains("CONF-PACK-NMC"), "{}", msg(e[0]));
    assert!(with_code(&f, "E233").is_empty(), "{f:#?}");
}

#[test]
fn cross_tier_two_consolidated_configurations_either_satisfies_requires_both_count_for_excludes() {
    let (_b, v) = pair("requires: [FEAT-PACK-LFP]\n", "[CONF-PACK-NMC, CONF-PACK-LFP]");
    let f = validate(&v);
    assert!(with_code(&f, "E219").is_empty(), "{f:#?}");
    let (_b2, v2) = pair("excludes: [FEAT-PACK-LFP]\n", "[CONF-PACK-NMC, CONF-PACK-LFP]");
    let f2 = validate(&v2);
    assert_eq!(with_code(&f2, "E220").len(), 1, "{f2:#?}");
}

#[test]
fn cross_tier_configuration_without_sub_configurations_selects_no_lower_tier_feature() {
    let (_b, v) = pair("requires: [FEAT-PACK-LFP]\n", "");
    let f = validate(&v);
    let e = with_code(&f, "E219");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(msg(e[0]).contains("consolidates no lower-tier Configuration"), "{}", msg(e[0]));
}

#[test]
fn cross_tier_target_in_no_loaded_model_stays_e212() {
    let (_b, v) = pair("requires: [FEAT-PACK-SODIUM]\n", "CONF-PACK-LFP");
    let fc = findings(&v, &["feature-check", "--json"]);
    assert_eq!(with_code(&fc, "E212").len(), 1, "{fc:#?}");
}

#[test]
fn cross_tier_deep_reports_e225_and_not_a_dead_feature() {
    let b = battery("");
    let v = vehicle(&b, "requires: [FEAT-PACK-LFP]\n", &[("CONF-VEH-LONG", true, "CONF-PACK-NMC", ""), ("CONF-VEH-LONG-LFP", true, "CONF-PACK-LFP", "")]);
    let fc = findings(&v, &["feature-check", "--deep", "--json"]);
    let e = with_code(&fc, "E225");
    assert_eq!(e.len(), 1, "{fc:#?}");
    assert!(e[0]["file"].as_str().unwrap().ends_with("CONF-VEH-LONG.md"), "{e:#?}");
    assert!(with_code(&fc, "E224").iter().all(|x| !msg(x).contains("Features::Long")), "{fc:#?}");
}

#[test]
fn cross_tier_lower_tier_validated_alone_reports_nothing() {
    let (b, _v) = pair("requires: [FEAT-PACK-LFP]\n", "CONF-PACK-NMC");
    let f = validate(&b);
    for code in ["E212", "E219", "E220", "E225", "E524"] {
        assert!(with_code(&f, code).is_empty(), "{code}: {f:#?}");
    }
    let fc = findings(&b, &["feature-check", "--deep", "--json"]);
    assert!(with_code(&fc, "E225").is_empty() && with_code(&fc, "E219").is_empty(), "{fc:#?}");
}

// ── TC-TRS-HPLE-009: retired two-level fields (REQ-TRS-HPLE-007) ─────────────

fn single(extra_feature: &str, extra_conf: &str) -> PathBuf {
    let root = tmp("single");
    write(&root, "_index.md", "---\ntype: Package\nname: One\n---\n");
    write(&root, "Features/_index.md", "---\ntype: Package\nname: Features\n---\n");
    write(&root, "Features/Comms.md", &format!("---\ntype: FeatureDef\nid: FEAT-COMMS\nname: Comms\ngroupKind: optional\n{extra_feature}---\n"));
    write(&root, "Features/Radio.md", "---\ntype: FeatureDef\nid: FEAT-RADIO\nname: Radio\ngroupKind: optional\n---\n");
    write(
        &root,
        "Configurations/CONF-ONE.md",
        &format!("---\ntype: Configuration\nid: CONF-ONE\nname: One\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Comms: true\n  Features::Radio: true\n{extra_conf}---\n"),
    );
    root
}

#[test]
fn retired_contributes_to_is_w047_naming_requires() {
    let r = single("contributesTo: Features::Radio\n", "");
    let f = validate(&r);
    let w: Vec<_> = with_code(&f, "W047").into_iter().filter(|x| msg(x).contains("contributesTo")).collect();
    assert_eq!(w.len(), 1, "{f:#?}");
    assert!(msg(w[0]).contains("requires:"), "{}", msg(w[0]));
}

#[test]
fn retired_configuration_satisfies_is_w047_naming_sub_configurations_and_no_link() {
    let r = single("", "satisfies: [Features::Radio]\n");
    let f = validate(&r);
    let w: Vec<_> = with_code(&f, "W047").into_iter().filter(|x| msg(x).contains("satisfies")).collect();
    assert_eq!(w.len(), 1, "{f:#?}");
    assert!(msg(w[0]).contains("subConfigurations:"), "{}", msg(w[0]));
    let (_, links) = run(&r, &["links", "CONF-ONE"]);
    assert!(!links.contains("satisfies"), "{links}");
}

#[test]
fn retired_part_satisfies_is_not_w047() {
    let r = single("", "");
    write(&r, "Requirements/REQ-ONE-001.md", "---\ntype: Requirement\nid: REQ-ONE-001\nname: One\nstatus: draft\nreqDomain: system\n---\nThe system shall do one thing within 5 s.\n");
    write(&r, "Parts/Box.md", "---\ntype: PartDef\nname: Box\ndomain: system\nsatisfies: [REQ-ONE-001]\n---\n");
    let f = validate(&r);
    assert!(with_code(&f, "W047").is_empty(), "{f:#?}");
}

#[test]
fn retired_codes_are_explained_as_retired() {
    for code in ["E210", "E211", "E214", "W013"] {
        let o = bin().args(["explain", code]).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
        assert!(o.status.success() && out.contains("retired"), "{code}: {out}");
    }
}

#[test]
fn retired_configuration_still_needs_feature_model() {
    let r = single("", "");
    let c = std::fs::read_to_string(r.join("Configurations/CONF-ONE.md")).unwrap().replace("featureModel: Features\n", "");
    write(&r, "Configurations/CONF-ONE.md", &c);
    let f = validate(&r);
    assert!(with_code(&f, "E201").iter().any(|x| msg(x).contains("featureModel")), "{f:#?}");
}

// ── TC-TRS-HPLE-010: drives: and the deprecated bindTo: (REQ-TRS-HPLE-008) ───

/// One catalogue: `Features::Vehicle::Long.packCapacityKwh` (the driver) and
/// `Features::Battery::Pack.capacityKwh` (the driven, range 40..120). `long_p`/`pack_p` are extra
/// lines of the two parameter entries; `value` is what `CONF-ONE` binds the driver to.
fn catalogue(long_p: &str, pack_p: &str, value: &str) -> PathBuf {
    let root = tmp("drives");
    write(&root, "_index.md", "---\ntype: Package\nname: One\n---\n");
    write(&root, "Features/_index.md", "---\ntype: Package\nname: Features\n---\n");
    write(
        &root,
        "Features/Vehicle/Long.md",
        &format!("---\ntype: FeatureDef\nid: FEAT-VEH-LONG\nname: Long\ngroupKind: optional\nparameters:\n  - name: packCapacityKwh\n    type: ScalarValues::Real\n    isRequired: true\n{long_p}---\n"),
    );
    write(
        &root,
        "Features/Battery/Pack.md",
        &format!("---\ntype: FeatureDef\nid: FEAT-PACK\nname: Pack\nmandatory: true\nparameters:\n  - name: capacityKwh\n    type: ScalarValues::Real\n    range: \"40..120\"\n{pack_p}---\n"),
    );
    write(
        &root,
        "Configurations/CONF-ONE.md",
        &format!("---\ntype: Configuration\nid: CONF-ONE\nname: One\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Vehicle::Long: true\n  Features::Battery::Pack: true\nparameterBindings:\n  Features::Vehicle::Long.packCapacityKwh: {value}\n---\n"),
    );
    root
}

const DRIVES: &str = "    drives: [Features::Battery::Pack.capacityKwh]\n";
const BIND_TO: &str = "    bindTo: Features::Vehicle::Long.packCapacityKwh\n";

fn driven(root: &Path) -> Value {
    let (_, out) = run(root, &["configure", "CONF-ONE", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    v["provenance"]["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["key"] == "Features::Battery::Pack.capacityKwh")
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn drives_gives_the_driven_parameter_the_drivers_value_with_drives_provenance() {
    let r = catalogue(DRIVES, "", "100");
    let p = driven(&r);
    assert_eq!(p["value"].as_f64(), Some(100.0), "{p}");
    assert_eq!(p["source"]["kind"], "drives", "{p}");
    assert_eq!(p["source"]["from"], "Features::Vehicle::Long.packCapacityKwh", "{p}");
    let f = validate(&r);
    assert!(f.iter().all(|x| x["severity"] != "error") && with_code(&f, "W256").is_empty(), "{f:#?}");
    // `show --config` prints the same source
    let (_, show) = run(&r, &["show", "CONF-ONE"]);
    assert!(show.contains("drives Features::Vehicle::Long.packCapacityKwh"), "{show}");
}

#[test]
fn drives_and_bind_to_resolve_the_same_value_and_bind_to_is_w256() {
    let d = catalogue(DRIVES, "", "100");
    let b = catalogue("", BIND_TO, "100");
    let (pd, pb) = (driven(&d), driven(&b));
    assert_eq!(pd["value"], pb["value"]);
    assert_eq!(pb["source"]["kind"], "bindTo", "{pb}");
    assert_eq!(pd["source"]["from"], pb["source"]["from"]);
    let f = validate(&b);
    let w = with_code(&f, "W256");
    assert_eq!(w.len(), 1, "{f:#?}");
    assert!(msg(w[0]).contains("drives: [Features::Battery::Pack.capacityKwh]") && msg(w[0]).contains("Features::Vehicle::Long.packCapacityKwh"), "{}", msg(w[0]));
}

#[test]
fn drives_value_outside_the_driven_range_is_e202() {
    let r = catalogue(DRIVES, "", "200");
    let fc = findings(&r, &["feature-check", "--json"]);
    assert_eq!(with_code(&fc, "E202").len(), 1, "{fc:#?}");
}

#[test]
fn drives_window_closing_before_the_driver_opens_is_e229() {
    let r = catalogue(&format!("{DRIVES}    bindingTime: runtime\n"), "    bindingTime: compile\n    latestBindingTime: compile\n", "100");
    let f = validate(&r);
    assert_eq!(with_code(&f, "E229").len(), 1, "{f:#?}");
}

#[test]
fn drives_entry_naming_an_undeclared_parameter_is_e256() {
    let r = catalogue("    drives: [Features::Battery::Pack.voltage]\n", "", "100");
    assert_eq!(with_code(&validate(&r), "E256").len(), 1);
    let m = catalogue("    drives: 42\n", "", "100");
    assert_eq!(with_code(&validate(&m), "E256").len(), 1);
    let n = catalogue("    drives: [Features::Battery::Pack]\n", "", "100");
    assert_eq!(with_code(&validate(&n), "E256").len(), 1);
}

#[test]
fn drives_entry_naming_a_lower_tier_parameter_is_e256_naming_parameter_bindings() {
    let b = battery("");
    let v = vehicle(&b, "parameters:\n  - name: packCapacityKwh\n    type: ScalarValues::Real\n    drives: [Features::Pack.capacityKwh]\n", &[("CONF-VEH-LONG", true, "CONF-PACK-LFP", "")]);
    let f = validate(&v);
    let e = with_code(&f, "E256");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(msg(e[0]).contains("parameterBindings:"), "{}", msg(e[0]));
}

#[test]
fn drives_conflicts_are_e257() {
    // two drivers
    let two = catalogue(DRIVES, "", "100");
    write(
        &two,
        "Features/Vehicle/Std.md",
        "---\ntype: FeatureDef\nid: FEAT-VEH-STD\nname: Std\ngroupKind: optional\nparameters:\n  - name: cap\n    type: ScalarValues::Real\n    drives: Features::Battery::Pack.capacityKwh\n---\n",
    );
    assert_eq!(with_code(&validate(&two), "E257").len(), 1, "two drivers");
    // a fixed driven parameter
    let fixed = catalogue(DRIVES, "    value: 60\n", "100");
    assert_eq!(with_code(&validate(&fixed), "E257").len(), 1, "fixed");
    // a derived driven parameter
    let derived = catalogue(DRIVES, "    derivedFrom: \"40 + 20\"\n", "100");
    assert_eq!(with_code(&validate(&derived), "E257").len(), 1, "derived");
    // drives itself
    let own = catalogue("    drives: [Features::Vehicle::Long.packCapacityKwh]\n", "", "100");
    assert_eq!(with_code(&validate(&own), "E257").len(), 1, "self");
    // a cycle
    let cyc = catalogue(DRIVES, "    drives: [FEAT-VEH-LONG.packCapacityKwh]\n", "100");
    let f = validate(&cyc);
    let e = with_code(&f, "E257");
    assert_eq!(e.len(), 1, "cycle: {f:#?}");
    assert!(msg(e[0]).contains("Features::Vehicle::Long.packCapacityKwh") && msg(e[0]).contains("Features::Battery::Pack.capacityKwh"), "{}", msg(e[0]));
}

#[test]
fn drives_and_bind_to_stating_the_same_edge_count_once() {
    let r = catalogue(DRIVES, BIND_TO, "100");
    let f = validate(&r);
    assert!(with_code(&f, "E257").is_empty(), "{f:#?}");
    assert_eq!(with_code(&f, "W256").len(), 1, "{f:#?}");
    assert_eq!(driven(&r)["value"].as_f64(), Some(100.0));
}

// ── TC-TRS-HPLE-011: exports: (REQ-TRS-HPLE-009) ─────────────────────────────

const EXPORTS: &str = "exports:\n  - FEAT-PACK-LFP\n  - Features::Pack.capacityKwh\n  - Features::Pack.cellCount\n";

#[test]
fn exports_allow_what_is_exported() {
    let b = battery(EXPORTS);
    let v = vehicle(&b, "requires: [FEAT-PACK-LFP]\n", &[("CONF-VEH-LONG", true, "CONF-PACK-LFP", "")]);
    let f = validate(&v);
    assert!(with_code(&f, "E524").is_empty(), "{f:#?}");
    assert!(with_code(&validate(&b), "E525").is_empty());
}

#[test]
fn exports_deny_an_unexported_feature_and_list_the_exports() {
    let b = battery(EXPORTS);
    let v = vehicle(&b, "requires: [FEAT-PACK-NMC]\n", &[("CONF-VEH-LONG", true, "CONF-PACK-NMC", "")]);
    let f = validate(&v);
    let e = with_code(&f, "E524");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(msg(e[0]).contains("FEAT-PACK-LFP") && msg(e[0]).contains("Features::Pack.capacityKwh"), "{}", msg(e[0]));
}

#[test]
fn exports_deny_an_unexported_parameter_binding() {
    let b = battery("exports:\n  - FEAT-PACK-LFP\n  - Features::Pack.capacityKwh\n");
    let v = vehicle(&b, "", &[("CONF-VEH-LONG", true, "CONF-PACK-LFP", "")]);
    let f = validate(&v);
    let e = with_code(&f, "E524");
    assert_eq!(e.len(), 1, "{f:#?}");
    assert!(msg(e[0]).contains("cellCount"), "{}", msg(e[0]));
}

#[test]
fn exports_absent_means_everything_is_visible() {
    let b = battery("");
    let v = vehicle(&b, "requires: [FEAT-PACK-NMC]\n", &[("CONF-VEH-LONG", true, "CONF-PACK-NMC", "")]);
    assert!(with_code(&validate(&v), "E524").is_empty());
}

#[test]
fn exports_malformed_unresolved_or_outside_the_subtree_is_e525_in_the_lower_tier() {
    let b = battery("exports:\n  - FEAT-PACK-SODIUM\n  - Configurations::CONF-PACK-LFP\n  - Features::Pack.voltage\n");
    let f = validate(&b);
    assert_eq!(with_code(&f, "E525").len(), 3, "{f:#?}");
    // a FeatureDef outside the declaring package
    let b2 = battery("");
    write(&b2, "Other/_index.md", "---\ntype: Package\nname: Other\nexports:\n  - FEAT-PACK-LFP\n---\n");
    write(&b2, "Other/Spare.md", "---\ntype: FeatureDef\nid: FEAT-SPARE\nname: Spare\ngroupKind: optional\n---\n");
    let f2 = validate(&b2);
    assert_eq!(with_code(&f2, "E525").len(), 1, "{f2:#?}");
    // not a list of strings
    let b3 = battery("exports: FEAT-PACK-LFP\n");
    assert_eq!(with_code(&validate(&b3), "E525").len(), 1);
}

#[test]
fn exports_on_a_feature_def_is_w048() {
    let b = battery("");
    write(&b, "Features/Lfp.md", "---\ntype: FeatureDef\nid: FEAT-PACK-LFP\nname: Lfp\nparentFeature: Features::Pack\ngroupKind: optional\nexports: [FEAT-PACK-LFP]\n---\n");
    let f = validate(&b);
    assert_eq!(with_code(&f, "W048").len(), 1, "{f:#?}");
    assert!(with_code(&f, "W047").is_empty(), "{f:#?}");
}
