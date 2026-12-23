//! The effective selection of a Configuration (GH #623, `ADR-SYS-CFGVAL-002`,
//! `REQ-TRS-CFGVAL-007..011`): authored entries plus what the feature tree implies — an unnamed
//! ancestor of a selected feature is selected, an unnamed mandatory member takes its parent's
//! state, a mandatory top-level feature is selected — read by every command, so a Configuration
//! that `validate` accepts is projected, matrixed and built as the same product.
//!
//! Fixtures: `fixtures/effective_selection/model` (Configurations that name only their choices,
//! ones that deselect a mandatory feature, a draft and an heir), `.../staged` (a staged chain that
//! leaves `Nav` open at compile time) and `.../default_value` (`defaultValue:` is not a field).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effective_selection").join(name)
}

fn run(model: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).output().unwrap()
}

fn text(o: &[u8]) -> String {
    String::from_utf8_lossy(o).into_owned()
}

fn stdout(model: &Path, args: &[&str]) -> String {
    text(&run(model, args).stdout)
}

fn json(model: &Path, args: &[&str]) -> Value {
    let o = run(model, args);
    serde_json::from_str(&text(&o.stdout)).unwrap_or_else(|e| panic!("{args:?}: {e}\n{}\n{}", text(&o.stdout), text(&o.stderr)))
}

/// `(code, file stem, message)` of every row of the Markdown finding tables in `out`.
fn rows(out: &str) -> Vec<(String, String, String)> {
    out.lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.strip_prefix("| ")?.strip_suffix(" |")?.split(" | ").collect();
            if cells.len() < 3 || !matches!(cells[0].as_bytes().first(), Some(b'E' | b'W' | b'I')) || cells[0].len() != 4 {
                return None;
            }
            let stem = Path::new(cells[1]).file_stem()?.to_string_lossy().into_owned();
            Some((cells[0].to_string(), stem, cells[2..].join(" | ")))
        })
        .collect()
}

/// The codes reported against `file` (a file stem), sorted, ignoring the fixture's unrelated
/// architecture warnings.
fn codes_of(rows: &[(String, String, String)], file: &str) -> Vec<String> {
    let mut v: Vec<String> = rows.iter().filter(|(_, f, _)| f == file).map(|(c, _, _)| c.clone()).collect();
    v.sort();
    v
}

fn validate(model: &Path) -> Vec<(String, String, String)> {
    rows(&stdout(model, &["validate"]))
}

/// The qualified names `list PartDef --config <cfg>` projects.
fn projected(model: &Path, cfg: &str) -> Vec<String> {
    let v = json(model, &["list", "PartDef", "--config", cfg, "--json"]);
    let mut out: Vec<String> = v.as_array().unwrap().iter().map(|e| e["qualifiedName"].as_str().unwrap().to_string()).collect();
    out.sort();
    out
}

/// `(feature, selected, source kind)` of `configure <cfg> --json`'s provenance.
fn selections(model: &Path, cfg: &str) -> Vec<(String, bool, String)> {
    let v = json(model, &["configure", cfg, "--json"]);
    v["provenance"]["selections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["feature"].as_str().unwrap().to_string(), s["selected"].as_bool().unwrap(), s["source"]["kind"].as_str().unwrap().to_string()))
        .collect()
}

fn source_of(sel: &[(String, bool, String)], feature: &str) -> String {
    sel.iter().find(|(f, on, _)| f == feature && *on).map(|(_, _, s)| s.clone()).unwrap_or_else(|| panic!("{feature} not selected: {sel:?}"))
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

// ── REQ-TRS-CFGVAL-007: one effective selection ──────────────────────────────

#[test]
fn an_unnamed_ancestor_and_unnamed_mandatory_members_follow_the_tree() {
    let m = fixture("model");
    // Names Brakes, Nav::Gps and Nav::Map: Nav is implied by its selected child.
    let leaf = selections(&m, "CONF-ES-LEAF");
    assert_eq!(source_of(&leaf, "Features::Nav"), "implied", "{leaf:?}");
    // Names only Nav: the mandatory top-level Brakes and the mandatory member Gps are selected.
    let nav = selections(&m, "CONF-ES-NAV");
    assert_eq!(source_of(&nav, "Features::Brakes"), "mandatory", "{nav:?}");
    assert_eq!(source_of(&nav, "Features::Nav::Gps"), "mandatory", "{nav:?}");
    assert_eq!(source_of(&nav, "Features::Nav"), "own", "{nav:?}");
    assert_eq!(projected(&m, "CONF-ES-NAV"), ["Arch::BrakeCtl", "Arch::GpsRx", "Arch::NavBox"]);
}

#[test]
fn an_explicit_entry_is_never_changed_by_the_closure() {
    let m = fixture("model");
    // Gps is mandatory but written `false`: it stays deselected (and is E216, below).
    assert_eq!(projected(&m, "CONF-ES-GPSOFF"), ["Arch::BrakeCtl", "Arch::NavBox"]);
    // Brakes is a mandatory top-level feature written `false`.
    assert_eq!(projected(&m, "CONF-ES-BRAKESOFF"), ["Arch::RadioUnit"]);
    // A redundant explicit entry is silent.
    assert!(codes_of(&validate(&m), "CONF-ES-FULL").is_empty());
}

#[test]
fn a_draft_configuration_selects_the_mandatory_members_of_a_selected_parent() {
    let m = fixture("model");
    assert_eq!(projected(&m, "CONF-ES-DRAFT"), ["Arch::BrakeCtl", "Arch::GpsRx", "Arch::NavBox"]);
}

#[test]
fn a_configuration_with_no_selection_is_not_closed() {
    let m = fixture("model");
    let r = validate(&m);
    assert_eq!(codes_of(&r, "CONF-ES-EMPTY"), ["W016"], "{r:?}");
    let v = json(&m, &["build-config", "--config", "CONF-ES-EMPTY"]);
    assert_eq!(v["vars"]["ENABLE_BRAKES"], 0, "{v}");
}

#[test]
fn the_authored_file_is_not_modified() {
    let m = fixture("model");
    let f = m.join("Configurations/CONF-ES-NAV.md");
    let before = std::fs::read(&f).unwrap();
    for args in [&["validate"][..], &["configure", "CONF-ES-NAV"], &["show", "CONF-ES-NAV"], &["build-config", "--config", "CONF-ES-NAV"]] {
        run(&m, args);
    }
    assert_eq!(std::fs::read(&f).unwrap(), before);
}

#[test]
fn show_lists_implied_and_mandatory_selections_with_their_source() {
    let m = fixture("model");
    let out = stdout(&m, &["show", "CONF-ES-LEAF"]);
    assert!(out.lines().any(|l| l.starts_with("| Features::Nav | true") && l.contains("implied by Features::Nav::")), "{out}");
    let out = stdout(&m, &["show", "CONF-ES-NAV"]);
    assert!(out.lines().any(|l| l.starts_with("| Features::Brakes | true") && l.contains("(mandatory)")), "{out}");
    assert!(out.lines().any(|l| l.starts_with("| Features::Nav::Gps | true") && l.contains("(mandatory)")), "{out}");
    let v = json(&m, &["show", "CONF-ES-NAV", "--json"]);
    let sel = v["featureSelections"].as_array().unwrap_or_else(|| panic!("{v}"));
    let brakes = sel.iter().find(|s| s["feature"] == "Features::Brakes").unwrap();
    assert_eq!(brakes["selected"], true);
    assert_eq!(brakes["source"]["kind"], "mandatory");
}

// ── REQ-TRS-CFGVAL-008: every command reads it ───────────────────────────────

/// The `CONF-SCR-LEAF` acceptance case of `ADR-SYS-CFGVAL-002`.
#[test]
fn a_configuration_naming_only_leaves_is_projected_and_built_as_validate_accepts_it() {
    let m = fixture("model");
    assert!(codes_of(&validate(&m), "CONF-ES-LEAF").is_empty());
    assert_eq!(projected(&m, "CONF-ES-LEAF"), ["Arch::BrakeCtl", "Arch::GpsRx", "Arch::MapDb", "Arch::NavBox"]);
    let why = stdout(&m, &["why-active", "Arch::NavBox", "--config", "CONF-ES-LEAF"]);
    assert!(why.contains("Features::Nav = true") && why.contains("Verdict: active"), "{why}");
    let v = json(&m, &["build-config", "--config", "CONF-ES-LEAF"]);
    assert_eq!(v["vars"]["ENABLE_NAV"], 1, "{v}");
    assert_eq!(v["vars"]["ENABLE_BRAKES"], 1, "{v}");
    let all = rows(&stdout(&m, &["validate", "--config", "CONF-ES-LEAF"]));
    assert!(!all.iter().any(|(c, _, _)| c.starts_with("E2")), "{all:?}");
}

#[test]
fn a_mandatory_feature_the_configuration_does_not_name_is_built_as_selected() {
    let m = fixture("model");
    let v = json(&m, &["build-config", "--config", "CONF-ES-NAV"]);
    assert_eq!(v["vars"]["ENABLE_BRAKES"], 1, "{v}");
    assert_eq!(v["vars"]["ENABLE_NAV"], 1, "{v}");
}

#[test]
fn matrix_features_marks_the_selections_the_tree_implies() {
    let m = fixture("model");
    let out = stdout(&m, &["matrix", "--features"]);
    let header: Vec<&str> = out.lines().find(|l| l.starts_with("| Feature |")).unwrap().split(" | ").collect();
    let col = |cfg: &str| header.iter().position(|h| h.trim_end_matches(" |") == cfg).unwrap_or_else(|| panic!("{cfg}: {out}"));
    let cell = |feature: &str, cfg: &str| -> String {
        let line = out.lines().find(|l| l.starts_with(&format!("| {feature} |"))).unwrap_or_else(|| panic!("{feature}: {out}"));
        line.split(" | ").nth(col(cfg)).unwrap().trim_end_matches(" |").trim().to_string()
    };
    assert_eq!(cell("Features::Nav", "CONF-ES-LEAF"), "(✓)", "{out}");
    assert_eq!(cell("Features::Brakes", "CONF-ES-NAV"), "(✓)", "{out}");
    assert_eq!(cell("Features::Nav", "CONF-ES-NAV"), "✓", "{out}");
    assert!(out.contains("(✓)") && out.to_lowercase().contains("implied"), "legend: {out}");
}

#[test]
fn a_required_parameter_of_an_unnamed_mandatory_feature_is_checked() {
    let m = fixture("model");
    let r = validate(&m);
    // Binding Brakes.maxBar is not E203, and nothing contradicts it (no E216).
    assert!(codes_of(&r, "CONF-ES-NAV").is_empty(), "{r:?}");
    // Leaving it unbound is W017.
    assert_eq!(codes_of(&r, "CONF-ES-NOBIND"), ["W017"], "{r:?}");
}

/// GH #636: the unbound required parameters of a Configuration were reported in hash-map order,
/// so two runs of `validate` on the same tree printed the W017 rows in different orders. They are
/// reported by feature, then parameter name — on every run. Each run is a fresh process (a fresh
/// hash seed); the old code put the rows in this order on one run in 48, so all eight in (1/48)^8.
#[test]
fn unbound_required_parameters_are_reported_in_a_stable_order() {
    let m = fixture("w017_order");
    let expected = [
        "Features::Cell.capacityAh",
        "Features::Cell.cycleLife",
        "Features::Cell.maxVolt",
        "Features::Cell.siteCode",
        "Features::Cooling.flowRate",
    ];
    let first = stdout(&m, &["validate"]);
    for _ in 0..8 {
        let out = stdout(&m, &["validate"]);
        let params: Vec<String> = rows(&out)
            .into_iter()
            .filter(|(c, f, _)| c == "W017" && f == "CONF-W017-ORDER")
            .filter_map(|(_, _, msg)| msg.split('\'').nth(1).map(str::to_string))
            .collect();
        assert_eq!(params, expected, "{out}");
        assert_eq!(out, first, "validate output differs between runs");
    }
}

#[test]
fn a_staged_configuration_retains_an_element_gated_on_a_mandatory_member_of_an_open_feature() {
    let m = fixture("staged");
    // Nav is open at compile time; its mandatory member Gps is open with it.
    assert_eq!(projected(&m, "CONF-ESS-BUILD"), ["Arch::BrakeCtl", "Arch::GpsRx", "Arch::NavBox"]);
    // At load time Nav is selected, and Gps with it.
    assert_eq!(projected(&m, "CONF-ESS-LOAD"), ["Arch::BrakeCtl", "Arch::GpsRx", "Arch::NavBox"]);
    let r = validate(&m);
    assert!(!r.iter().any(|(c, _, _)| c.starts_with('E')), "{r:?}");
}

// ── REQ-TRS-CFGVAL-009: E216 only for an explicitly deselected mandatory feature ──

#[test]
fn an_unnamed_mandatory_member_is_not_e216() {
    let m = fixture("model");
    let r = validate(&m);
    for cfg in ["CONF-ES-LEAF", "CONF-ES-NAV", "CONF-ES-DRAFT"] {
        assert!(codes_of(&r, cfg).is_empty(), "{cfg}: {r:?}");
    }
}

#[test]
fn an_explicitly_deselected_mandatory_feature_is_e216() {
    let m = fixture("model");
    let r = validate(&m);
    assert_eq!(codes_of(&r, "CONF-ES-GPSOFF"), ["E216"], "{r:?}");
    let msg = &r.iter().find(|(c, f, _)| c == "E216" && f == "CONF-ES-GPSOFF").unwrap().2;
    assert!(msg.contains("Features::Nav::Gps") && msg.contains("mandatory"), "{msg}");
    assert_eq!(codes_of(&r, "CONF-ES-BRAKESOFF"), ["E216"], "{r:?}");
    // Inherited: the heir names the ancestor that decided it.
    assert_eq!(codes_of(&r, "CONF-ES-HEIR"), ["E216"], "{r:?}");
    let msg = &r.iter().find(|(c, f, _)| c == "E216" && f == "CONF-ES-HEIR").unwrap().2;
    assert!(msg.contains("inherited from CONF-ES-GPSOFF"), "{msg}");
}

#[test]
fn feature_check_deep_judges_the_same_effective_selection() {
    let m = fixture("model");
    let v = json(&m, &["feature-check", "--deep", "--json"]);
    let mut invalid = strs(&v["invalidConfigurations"]);
    invalid.sort();
    assert_eq!(invalid, ["CONF-ES-BRAKESOFF", "CONF-ES-GPSOFF", "CONF-ES-HEIR"], "{v}");
}

// ── REQ-TRS-CFGVAL-010: configure ────────────────────────────────────────────

#[test]
fn configure_reads_a_complete_configuration_as_validate_does() {
    let m = fixture("model");
    let v = json(&m, &["configure", "CONF-ES-NAV", "--json"]);
    assert_eq!(v["satisfiable"], true, "{v}");
    assert_eq!(v["reading"], "closed", "{v}");
    // Nothing is open in a complete Configuration: Map and Radio are deselected, not free.
    assert!(strs(&v["free"]).is_empty() && strs(&v["forcedTrue"]).is_empty() && strs(&v["forcedFalse"]).is_empty(), "{v}");
    // An explicitly deselected mandatory feature: not satisfiable, as validate says (E216).
    let o = run(&m, &["configure", "CONF-ES-GPSOFF", "--json"]);
    assert_eq!(o.status.code(), Some(1));
    let v: Value = serde_json::from_str(&text(&o.stdout)).unwrap();
    assert_eq!(v["satisfiable"], false, "{v}");
    // A draft Configuration's open set is every feature it leaves unnamed.
    let v = json(&m, &["configure", "CONF-ES-DRAFT", "--json"]);
    assert_eq!(strs(&v["free"]), ["Features::Nav::Map", "Features::Radio"], "{v}");
}

#[test]
fn configure_open_reads_every_unnamed_feature_as_open() {
    let m = fixture("model");
    let v = json(&m, &["configure", "CONF-ES-NAV", "--open", "--json"]);
    assert_eq!(v["satisfiable"], true, "{v}");
    assert_eq!(v["reading"], "open", "{v}");
    assert_eq!(strs(&v["free"]), ["Features::Nav::Map", "Features::Radio"], "{v}");
    assert_eq!(strs(&v["forcedTrue"]), ["Features::Brakes", "Features::Nav::Gps"], "{v}");
    // The text output gives each selection's source.
    let out = stdout(&m, &["configure", "CONF-ES-NAV"]);
    assert!(out.lines().any(|l| l.starts_with("| Features::Brakes | true | mandatory")), "{out}");
    assert!(out.lines().any(|l| l.starts_with("| Features::Nav | true | own")), "{out}");
}

// ── REQ-TRS-CFGVAL-011: defaultValue is not part of the format ────────────────

#[test]
fn default_value_is_w047_naming_its_replacements() {
    let m = fixture("default_value");
    let r = validate(&m);
    let w: Vec<&(String, String, String)> = r.iter().filter(|(c, _, m)| c == "W047" && m.contains("defaultValue")).collect();
    assert_eq!(w.len(), 2, "{r:?}");
    for (_, _, msg) in w {
        assert!(msg.contains("mandatory: true") && msg.contains("features:") && msg.contains("derivedFrom:"), "{msg}");
    }
}

#[test]
fn the_specification_defines_no_default_value_field() {
    let spec = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/markdown-sysml-format.md")).unwrap();
    assert!(!spec.lines().any(|l| l.starts_with("| `defaultValue`")), "a defaultValue schema row is still in the spec");
    assert!(!spec.contains("takes its `FeatureDef` default"), "§9.10 still reads a FeatureDef default");
    assert!(spec.contains("effective selection"), "the spec does not define the effective selection");
}
