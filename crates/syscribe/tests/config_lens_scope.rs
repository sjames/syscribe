//! The judgement of one Configuration covers that Configuration only (GH #630, GH #631).
//!
//! - `validate --config <C>` and the `<C>` row of `validate --all-configs` report no finding raised
//!   on another stored Configuration, not even one with the same selection (`REQ-TRS-CFGVAL-012`,
//!   `TC-TRS-CFGVAL-013`).
//! - The consolidation codes of `<C>` (`E516`–`E519`, `E523`, `W513`) are judged over the whole
//!   model: a local Configuration `<C>` consolidates is not "missing" because the lens keeps `<C>`
//!   only, and an error on it is `<C>`'s `E518` (GH #633, `REQ-TRS-CFGVAL-012`, `TC-TRS-CFGVAL-013`).
//! - `build-config --config <C>` refuses on an error of `<C>`, of a Configuration `<C>` consolidates
//!   (`subConfigurations:`), or of the feature model itself, never on another Configuration's;
//!   `build-config --all-configs` reports each Configuration's errors in its own entry
//!   (`REQ-TRS-BUILD-017`, `REQ-TRS-BUILD-018`, `TC-TRS-BUILD-001`).
//!
//! Fixtures: `fixtures/config_lens_scope/model` (the twins `CONF-LS-DRAFT` and `CONF-LS-NAV`, which
//! select the same features, `NAV` binding a value over a parameter limit (`E221`); `CONF-LS-GPSOFF`
//! deselecting a mandatory member (`E216`); `CONF-LS-TOP` consolidating it; `CONF-LS-PAIR` consolidating
//! its twin `CONF-LS-DRAFT`; the valid `CONF-LS-FULL`)
//! and `fixtures/config_lens_scope/model_level` (a feature-model error, `E213`, about no Configuration).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config_lens_scope").join(name)
}

fn run(model: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).output().unwrap()
}

fn text(o: &[u8]) -> String {
    String::from_utf8_lossy(o).into_owned()
}

/// `(code, file stem)` of every row of the Markdown finding tables in `out`.
fn rows(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|l| {
            let cells: Vec<&str> = l.strip_prefix("| ")?.strip_suffix(" |")?.split(" | ").collect();
            if cells.len() < 3 || !matches!(cells[0].as_bytes().first(), Some(b'E' | b'W' | b'I')) || cells[0].len() != 4 {
                return None;
            }
            let stem = Path::new(cells[1]).file_stem()?.to_string_lossy().into_owned();
            Some((cells[0].to_string(), stem))
        })
        .collect()
}

/// The row of `cfg` in the `validate --all-configs` table.
fn all_configs_row(out: &str, cfg: &str) -> String {
    out.lines().find(|l| l.starts_with(&format!("| {cfg} |"))).unwrap_or_else(|| panic!("{cfg}: {out}")).to_string()
}

// ── REQ-TRS-CFGVAL-012 (GH #630) ─────────────────────────────────────────────

#[test]
fn the_lens_of_a_draft_reports_no_finding_of_its_twin() {
    let m = fixture("model");
    let o = run(&m, &["validate", "--config", "CONF-LS-DRAFT"]);
    let r = rows(&text(&o.stdout));
    assert!(!r.iter().any(|(_, f)| f.starts_with("CONF-") && f != "CONF-LS-DRAFT"), "{r:?}");
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stdout));
}

#[test]
fn the_lens_of_a_configuration_still_reports_its_own_findings() {
    let m = fixture("model");
    let o = run(&m, &["validate", "--config", "CONF-LS-NAV"]);
    let r = rows(&text(&o.stdout));
    assert!(r.contains(&("E221".to_string(), "CONF-LS-NAV".to_string())), "{r:?}");
    assert!(!r.iter().any(|(_, f)| f.starts_with("CONF-") && f != "CONF-LS-NAV"), "{r:?}");
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn all_configs_counts_a_finding_in_its_own_configurations_row_only() {
    let o = run(&fixture("model"), &["validate", "--all-configs"]);
    let out = text(&o.stdout);
    assert_eq!(all_configs_row(&out, "CONF-LS-DRAFT"), "| CONF-LS-DRAFT | 0 | 0 | pass |");
    assert_eq!(all_configs_row(&out, "CONF-LS-FULL"), "| CONF-LS-FULL | 0 | 0 | pass |");
    assert_eq!(all_configs_row(&out, "CONF-LS-NAV"), "| CONF-LS-NAV | 1 | 0 | error |");
    assert_eq!(all_configs_row(&out, "CONF-LS-GPSOFF"), "| CONF-LS-GPSOFF | 1 | 0 | error |");
    // The consolidating Configuration counts its own E518 once; the twin it consolidates is valid.
    assert_eq!(all_configs_row(&out, "CONF-LS-TOP"), "| CONF-LS-TOP | 1 | 0 | error |");
    assert_eq!(all_configs_row(&out, "CONF-LS-PAIR"), "| CONF-LS-PAIR | 0 | 0 | pass |");
    assert_eq!(o.status.code(), Some(1));
}

// ── REQ-TRS-CFGVAL-012 #consolidation (GH #633) ──────────────────────────────

/// `(code, file stem, message)` of every finding of `validate --config <cfg> --json`.
fn json_findings(model: &Path, cfg: &str) -> (Vec<(String, String, String)>, Option<i32>) {
    let o = run(model, &["validate", "--config", cfg, "--json"]);
    let v: Value = serde_json::from_str(&text(&o.stdout)).unwrap_or_else(|e| panic!("{e}: {}", text(&o.stdout)));
    let list = v.get("findings").and_then(Value::as_array).or_else(|| v.as_array()).cloned().unwrap_or_default();
    let out = list
        .iter()
        .map(|f| {
            let s = |k: &str| f[k].as_str().unwrap_or_default().to_string();
            let stem = Path::new(&s("file")).file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            (s("code"), stem, s("message"))
        })
        .collect();
    (out, o.status.code())
}

#[test]
fn the_lens_judges_a_consolidated_local_configuration_over_the_whole_model() {
    let (f, code) = json_findings(&fixture("model"), "CONF-LS-TOP");
    assert!(!f.iter().any(|(c, _, _)| c == "E516"), "{f:?}");
    let e518: Vec<_> = f.iter().filter(|(c, s, _)| c == "E518" && s == "CONF-LS-TOP").collect();
    assert_eq!(e518.len(), 1, "{f:?}");
    assert!(e518[0].2.contains("CONF-LS-GPSOFF") && e518[0].2.contains("E216"), "{f:?}");
    // The consolidated Configuration's own finding stays in its own judgement.
    assert!(!f.iter().any(|(_, s, _)| s.starts_with("CONF-") && s != "CONF-LS-TOP"), "{f:?}");
    assert_eq!(code, Some(1));
}

#[test]
fn the_lens_resolves_a_consolidated_twin_of_the_configuration() {
    let (f, code) = json_findings(&fixture("model"), "CONF-LS-PAIR");
    assert!(f.is_empty(), "{f:?}");
    assert_eq!(code, Some(0));
}

/// A `--config` that lists features names no stored Configuration: every stored Configuration
/// with that (effective) selection stays in the lens, as before.
#[test]
fn an_ad_hoc_feature_set_keeps_every_configuration_with_that_selection() {
    let o = run(&fixture("model"), &["validate", "--config", "Features::Nav,Features::Brakes,Features::Nav::Gps"]);
    let r = rows(&text(&o.stdout));
    assert!(r.contains(&("E221".to_string(), "CONF-LS-NAV".to_string())), "{r:?}");
}

// ── REQ-TRS-BUILD-017 / REQ-TRS-BUILD-018 (GH #631) ──────────────────────────

#[test]
fn build_config_builds_a_valid_configuration_when_another_one_is_invalid() {
    let o = run(&fixture("model"), &["build-config", "--config", "CONF-LS-DRAFT"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let v: Value = serde_json::from_str(&text(&o.stdout)).unwrap_or_else(|e| panic!("{e}: {}", text(&o.stdout)));
    assert_eq!(v["vars"]["ENABLE_NAV"], 1, "{v}");
    assert_eq!(v["vars"]["ENABLE_BRAKES"], 1, "{v}");
}

#[test]
fn build_config_refuses_on_an_error_of_the_named_configuration_only() {
    let o = run(&fixture("model"), &["build-config", "--config", "CONF-LS-NAV"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty(), "{}", text(&o.stdout));
    let err = text(&o.stderr);
    assert!(err.contains("E221") && err.contains("CONF-LS-NAV"), "{err}");
    assert!(!err.contains("CONF-LS-GPSOFF") && !err.contains("E216"), "{err}");
}

#[test]
fn build_config_refuses_on_an_error_of_a_consolidated_configuration() {
    let o = run(&fixture("model"), &["build-config", "--config", "CONF-LS-TOP"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty(), "{}", text(&o.stdout));
    let err = text(&o.stderr);
    assert!(err.contains("E216") && err.contains("CONF-LS-GPSOFF"), "{err}");
    assert!(!err.contains("CONF-LS-NAV"), "{err}");
}

#[test]
fn build_config_refuses_on_a_feature_model_error() {
    let o = run(&fixture("model_level"), &["build-config", "--config", "CONF-LM-NAV"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty(), "{}", text(&o.stdout));
    assert!(text(&o.stderr).contains("E213"), "{}", text(&o.stderr));
    let o = run(&fixture("model_level"), &["build-config", "--all-configs"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty(), "{}", text(&o.stdout));
}

#[test]
fn build_config_all_configs_reports_each_configurations_errors_in_its_own_entry() {
    let o = run(&fixture("model"), &["build-config", "--all-configs"]);
    assert_eq!(o.status.code(), Some(1), "{}", text(&o.stderr));
    let v: Value = serde_json::from_str(&text(&o.stdout)).unwrap_or_else(|e| panic!("{e}: {}", text(&o.stdout)));
    let entry = |id: &str| v.as_array().unwrap().iter().find(|e| e["config"] == id).cloned().unwrap_or_else(|| panic!("{id}: {v}"));
    for id in ["CONF-LS-DRAFT", "CONF-LS-FULL"] {
        assert!(entry(id).get("error").is_none(), "{}", entry(id));
        assert_eq!(entry(id)["vars"]["ENABLE_NAV"], 1, "{}", entry(id));
    }
    let nav = entry("CONF-LS-NAV")["error"].as_str().unwrap_or_default().to_string();
    assert!(nav.contains("E221") && !nav.contains("E216"), "{nav}");
    let gps = entry("CONF-LS-GPSOFF")["error"].as_str().unwrap_or_default().to_string();
    assert!(gps.contains("E216") && !gps.contains("E221"), "{gps}");
    // A consolidating Configuration fails with the Configuration it consolidates.
    let top = entry("CONF-LS-TOP")["error"].as_str().unwrap_or_default().to_string();
    assert!(top.contains("E216") && top.contains("CONF-LS-GPSOFF"), "{top}");
}
