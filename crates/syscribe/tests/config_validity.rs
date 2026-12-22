//! Configuration validity in plain `validate` (GH #617, `ADR-SYS-CFGVAL-001`,
//! `REQ-TRS-CFGVAL-000..006`): every Configuration (bill-of-features) is checked against the
//! structural and cross-tree constraints of its feature model by direct, three-valued evaluation.
//!
//! Fixtures: `fixtures/config_validity/model` (one Configuration per kind of violation, valid
//! ones, a `draft` one, an heir, an empty one and a consolidating one) and
//! `fixtures/config_validity/staged` (two staged chains).

mod common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config_validity").join(name)
}

fn run(model: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).output().unwrap()
}

fn text(o: &[u8]) -> String {
    String::from_utf8_lossy(o).into_owned()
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

/// The codes reported against Configuration `cfg`, sorted.
fn codes_of(rows: &[(String, String, String)], cfg: &str) -> Vec<String> {
    let mut v: Vec<String> = rows.iter().filter(|(_, f, _)| f == cfg).map(|(c, _, _)| c.clone()).collect();
    v.sort();
    v
}

fn message(rows: &[(String, String, String)], cfg: &str, code: &str) -> String {
    rows.iter().find(|(c, f, _)| c == code && f == cfg).map(|(_, _, m)| m.clone()).unwrap_or_else(|| panic!("no {code} on {cfg}: {rows:?}"))
}

fn validate(model: &Path) -> (Vec<(String, String, String)>, Option<i32>) {
    let o = run(model, &["validate"]);
    (rows(&text(&o.stdout)), o.status.code())
}

// ── REQ-TRS-CFGVAL-001 ───────────────────────────────────────────────────────

#[test]
fn a_mandatory_feature_that_is_not_selected_is_e216() {
    let (r, code) = validate(&fixture("model"));
    assert_eq!(code, Some(1));
    assert_eq!(codes_of(&r, "CONF-CV-MAND"), ["E216"], "{r:?}");
    let m = message(&r, "CONF-CV-MAND", "E216");
    assert!(m.contains("CONF-CV-MAND") && m.contains("Features::Platform") && m.contains("mandatory"), "{m}");
    // A valid product raises nothing.
    assert!(codes_of(&r, "CONF-CV-OK").is_empty(), "{r:?}");
}

#[test]
fn a_feature_selected_with_its_parent_deselected_is_e244() {
    let model = fixture("model");
    let (r, _) = validate(&model);
    // `Extras: false` with `Extras::Logging: true`.
    assert_eq!(codes_of(&r, "CONF-CV-PARENT"), ["E244"], "{r:?}");
    let m = message(&r, "CONF-CV-PARENT", "E244");
    assert!(m.contains("Features::Extras::Logging") && m.contains("Features::Extras"), "{m}");
    let o = run(&model, &["feature-check", "--deep", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&text(&o.stdout)).unwrap();
    assert!(v["invalidConfigurations"].as_array().unwrap().iter().any(|c| c == "CONF-CV-PARENT"), "{v}");
}

#[test]
fn a_parent_the_configuration_does_not_name_is_implied_by_a_selected_child() {
    // GH #228: `Extras::Logging: true` alone selects `Extras` — in validate and in the solver check alike.
    let model = fixture("model");
    let (r, _) = validate(&model);
    assert!(codes_of(&r, "CONF-CV-IMPLIED").is_empty(), "{r:?}");
    let o = run(&model, &["feature-check", "--deep", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&text(&o.stdout)).unwrap();
    assert!(!v["invalidConfigurations"].as_array().unwrap().iter().any(|c| c == "CONF-CV-IMPLIED"), "{v}");
    assert!(!v["findings"].as_array().unwrap().iter().any(|f| f["file"].as_str().unwrap().ends_with("CONF-CV-IMPLIED.md")), "{v}");
}

#[test]
fn a_configuration_with_no_selection_gets_w016_and_nothing_else() {
    let (r, _) = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-CV-EMPTY"), ["W016"], "{r:?}");
}

// ── REQ-TRS-CFGVAL-002 ───────────────────────────────────────────────────────

#[test]
fn an_alternative_group_with_two_or_no_selected_children_is_e217() {
    let (r, _) = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-CV-ALT"), ["E217"], "{r:?}");
    let m = message(&r, "CONF-CV-ALT", "E217");
    assert!(m.contains("Features::Platform") && m.contains("Features::Platform::Arm") && m.contains("Features::Platform::Riscv"), "{m}");
    assert_eq!(codes_of(&r, "CONF-CV-ALTNONE"), ["E217"], "{r:?}");
}

#[test]
fn an_exact_cardinality_is_read_as_n_to_n_and_the_or_group_outside_it_is_e218() {
    let (r, _) = validate(&fixture("model"));
    // `cardinality: "2"` with three selected sensors.
    assert_eq!(codes_of(&r, "CONF-CV-OR"), ["E218"], "{r:?}");
    let m = message(&r, "CONF-CV-OR", "E218");
    assert!(m.contains("Features::Sensors") && m.contains("2..2") && m.contains('3'), "{m}");
}

#[test]
fn the_deep_encoding_reads_the_exact_cardinality_the_same_way() {
    // `configure` judges the selection with the solver encoding: three of an exact-two group is
    // not satisfiable, two is.
    let model = fixture("model");
    let o = run(&model, &["configure", "CONF-CV-OR", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&text(&o.stdout)).unwrap_or_else(|e| panic!("{e}: {}", text(&o.stdout)));
    assert_eq!(v["satisfiable"], false, "{v}");
    let o = run(&model, &["configure", "CONF-CV-OK", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&text(&o.stdout)).unwrap();
    assert_eq!(v["satisfiable"], true, "{v}");
}

// ── REQ-TRS-CFGVAL-003 ───────────────────────────────────────────────────────

#[test]
fn requires_and_excludes_are_reported_by_validate_and_by_feature_check() {
    let model = fixture("model");
    let (r, _) = validate(&model);
    assert_eq!(codes_of(&r, "CONF-CV-REQ"), ["E219"], "{r:?}");
    assert_eq!(codes_of(&r, "CONF-CV-EXC"), ["E220"], "{r:?}");
    let fc = rows(&text(&run(&model, &["feature-check"]).stdout));
    assert_eq!(message(&fc, "CONF-CV-REQ", "E219"), message(&r, "CONF-CV-REQ", "E219"));
    assert_eq!(message(&fc, "CONF-CV-EXC", "E220"), message(&r, "CONF-CV-EXC", "E220"));
}

// ── REQ-TRS-CFGVAL-004 ───────────────────────────────────────────────────────

#[test]
fn a_draft_configuration_is_reported_only_for_definite_violations() {
    let (r, _) = validate(&fixture("model"));
    // Platform selected with no child named, Tracing without Extras or Logging named: all open.
    assert!(codes_of(&r, "CONF-CV-DRAFT").is_empty(), "{r:?}");
    // An explicitly deselected mandatory feature, and three selected children of an exact-two group.
    assert_eq!(codes_of(&r, "CONF-CV-DRAFTBAD"), ["E216", "E218"], "{r:?}");
}

#[test]
fn a_staged_configuration_leaves_its_open_features_unknown() {
    let model = fixture("staged");
    let (r, _) = validate(&model);
    // BUILD leaves the radio kind to load time; DEPLOY leaves logging to the running system.
    assert!(codes_of(&r, "CONF-CVS-BUILD").is_empty(), "{r:?}");
    assert!(codes_of(&r, "CONF-CVS-DEPLOY").is_empty(), "{r:?}");
    // Two radios chosen at compile time is a definite violation, partial or not.
    assert_eq!(codes_of(&r, "CONF-CVS-BAD"), ["E217"], "{r:?}");
    // E219 uses the same open set in feature-check: no E219 for logging left to run time.
    let fc = rows(&text(&run(&model, &["feature-check"]).stdout));
    assert!(codes_of(&fc, "CONF-CVS-DEPLOY").is_empty(), "{fc:?}");
}

// ── REQ-TRS-CFGVAL-005 ───────────────────────────────────────────────────────

#[test]
fn an_inherited_violation_is_reported_on_the_heir_naming_the_ancestor() {
    let (r, _) = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-CV-HEIR"), ["E217"], "{r:?}");
    let m = message(&r, "CONF-CV-HEIR", "E217");
    assert!(m.contains("inherited from CONF-CV-ALT"), "{m}");
    let (s, _) = validate(&fixture("staged"));
    let m = message(&s, "CONF-CVS-BADLOAD", "E217");
    assert!(m.contains("inherited from CONF-CVS-BAD"), "{m}");
}

#[test]
fn the_config_lens_reports_the_selected_configuration_only() {
    let model = fixture("model");
    let o = run(&model, &["validate", "--config", "CONF-CV-ALT"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stdout));
    let r = rows(&text(&o.stdout));
    assert_eq!(codes_of(&r, "CONF-CV-ALT"), ["E217"], "{r:?}");
    assert!(r.iter().all(|(_, f, _)| f == "CONF-CV-ALT"), "{r:?}");
    let o = run(&model, &["validate", "--config", "CONF-CV-OK"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stdout));
}

#[test]
fn all_configs_counts_the_findings_in_the_configurations_row() {
    let o = run(&fixture("model"), &["validate", "--all-configs"]);
    assert_eq!(o.status.code(), Some(1));
    let out = text(&o.stdout);
    let row = |id: &str| out.lines().find(|l| l.starts_with(&format!("| {id} |"))).unwrap_or_else(|| panic!("{id}: {out}")).to_string();
    assert_eq!(row("CONF-CV-OK"), "| CONF-CV-OK | 0 | 0 | pass |");
    for id in ["CONF-CV-ALT", "CONF-CV-MAND", "CONF-CV-OR", "CONF-CV-PARENT", "CONF-CV-REQ", "CONF-CV-EXC", "CONF-CV-HEIR"] {
        assert!(row(id).starts_with(&format!("| {id} | 1 |")) && row(id).ends_with("| error |"), "{}", row(id));
    }
    assert!(row("CONF-CV-DRAFT").ends_with("| pass |"), "{}", row("CONF-CV-DRAFT"));
}

#[test]
fn feature_check_reports_the_same_findings() {
    let model = fixture("model");
    let (v, _) = validate(&model);
    let fc = rows(&text(&run(&model, &["feature-check"]).stdout));
    let pick = |r: &[(String, String, String)]| {
        let mut x: Vec<(String, String, String)> = r.iter().filter(|(c, _, _)| matches!(c.as_str(), "E216" | "E217" | "E218" | "E219" | "E220" | "E244")).cloned().collect();
        x.sort();
        x
    };
    assert!(!pick(&v).is_empty());
    assert_eq!(pick(&v), pick(&fc));
}

#[test]
fn e518_names_the_code_found_on_a_sub_configuration() {
    let (r, _) = validate(&fixture("model"));
    let m = message(&r, "CONF-CV-TOP", "E518");
    assert!(m.contains("CONF-CV-REQ") && m.contains("E219"), "{m}");
}

#[test]
fn a_guarded_write_that_introduces_a_violation_is_committed_with_the_finding_in_its_delta() {
    let src = fixture("model");
    let model = std::env::temp_dir().join(format!("syscribe-cfgval-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    copy_dir(&src, &model);
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let features = json!({
        "Features::Platform": true,
        "Features::Platform::Arm": true,
        "Features::Platform::Riscv": true,
        "Features::Sensors": true,
        "Features::Sensors::Imu": true,
        "Features::Sensors::Gps": true,
    });
    let r = mcp.call_tool("update_element", json!({"ref": "CONF-CV-OK", "fields": {"features": features}, "dry_run": false}));
    assert_eq!(r["written"], true, "{r}");
    let errs = r["validationDelta"]["newErrors"].as_array().unwrap();
    assert!(errs.iter().any(|e| e["code"] == "E217" && e["gating"] != true), "{r}");
    assert!(std::fs::read_to_string(model.join("Configurations/CONF-CV-OK.md")).unwrap().contains("Riscv: true"));
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

// ── REQ-TRS-CFGVAL-006 ───────────────────────────────────────────────────────

#[test]
fn e225_does_not_repeat_a_violation_that_validate_reports() {
    for (model, quiet) in [
        ("model", &["CONF-CV-MAND", "CONF-CV-ALT", "CONF-CV-ALTNONE", "CONF-CV-OR", "CONF-CV-PARENT", "CONF-CV-HEIR", "CONF-CV-DRAFT", "CONF-CV-DRAFTBAD"][..]),
        ("staged", &["CONF-CVS-BAD", "CONF-CVS-BADLOAD", "CONF-CVS-DEPLOY"][..]),
    ] {
        let o = run(&fixture(model), &["feature-check", "--deep"]);
        let r = rows(&text(&o.stdout));
        for cfg in quiet {
            assert!(!codes_of(&r, cfg).contains(&"E225".to_string()), "{cfg}: {r:?}");
        }
    }
}

#[test]
fn every_new_code_is_documented_and_explained() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalogue = std::fs::read_to_string(root.join("prompts/spec/validation.md")).unwrap();
    let rules = std::fs::read_to_string(root.join("docs/validation/rules.md")).unwrap();
    let spec = std::fs::read_to_string(root.join("spec/markdown-sysml-format.md")).unwrap();
    for code in ["E216", "E217", "E218", "E244", "E219", "E220"] {
        let row = |doc: &str| doc.lines().find(|l| l.starts_with(&format!("| `{code}` |")) || l.contains(&format!("id=\"{}\"></a>{code} |", code.to_lowercase()))).map(str::to_string);
        let c = row(&catalogue).unwrap_or_else(|| panic!("{code} missing from prompts/spec/validation.md"));
        assert!(c.contains("validate"), "{c}");
        assert!(row(&rules).is_some(), "{code} missing from docs/validation/rules.md");
        let s = row(&spec).unwrap_or_else(|| panic!("{code} missing from the spec's §9.11 table"));
        assert!(!s.contains("Not yet implemented"), "{s}");
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["explain", code]).output().unwrap();
        assert!(o.status.success(), "explain {code}");
    }
    assert!(!spec.contains("(`E216`/`E217`/`E218` — `--deep` enforces"), "§9.11 still lists E216–E218 as not implemented");
}

// ── REQ-TRS-CFGVAL-000 ───────────────────────────────────────────────────────

#[test]
fn every_kind_of_violation_is_reported_by_plain_validate_without_deep() {
    let (r, code) = validate(&fixture("model"));
    assert_eq!(code, Some(1));
    let mut seen: Vec<&str> = r.iter().map(|(c, _, _)| c.as_str()).filter(|c| matches!(*c, "E216" | "E217" | "E218" | "E219" | "E220" | "E244")).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen, ["E216", "E217", "E218", "E219", "E220", "E244"]);
    assert!(r.iter().all(|(c, _, _)| c != "E225"), "validate never runs the solver check: {r:?}");
}
