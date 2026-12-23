//! Declared overrides in Configuration inheritance (GH #626, `ADR-SYS-CFGVAL-003`,
//! `REQ-TRS-CFGVAL-013..017`).
//!
//! An own entry of a derived Configuration *overrides* when the nearest ancestor that authors the
//! same key gave it a different value. An override must be declared in `overrides:` (`W234`
//! otherwise), a stale entry is `W235`, a malformed one `E245`; a staged ancestor's decision is
//! closed for every descendant (`E754`); an inherited binding follows the effective selection; and
//! provenance reports the kind `override` with the ancestor and the value it replaced.
//!
//! Fixtures: `fixtures/config_overrides/model` (unstaged children of `CONF-OV-BASE`) and
//! `.../staged` (children of the staged `CONF-OVS-BASE` and the unstaged `CONF-OVS-UBASE`).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/config_overrides").join(name)
}

fn run(model: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).output().unwrap()
}

fn text(o: &[u8]) -> String {
    String::from_utf8_lossy(o).into_owned()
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

fn validate(model: &Path) -> Vec<(String, String, String)> {
    rows(&text(&run(model, &["validate"]).stdout))
}

/// The codes reported against `file` (a file stem), sorted.
fn codes_of(rows: &[(String, String, String)], file: &str) -> Vec<String> {
    let mut v: Vec<String> = rows.iter().filter(|(_, f, _)| f == file).map(|(c, _, _)| c.clone()).collect();
    v.sort();
    v
}

/// The messages of `code` reported against `file`.
fn messages(rows: &[(String, String, String)], file: &str, code: &str) -> Vec<String> {
    rows.iter().filter(|(c, f, _)| f == file && c == code).map(|(_, _, m)| m.clone()).collect()
}

/// The `source` object of `configure <cfg> --json` for a selection (`feature`) or a parameter (`key`).
fn source(model: &Path, cfg: &str, list: &str, key: &str) -> Value {
    let v = json(model, &["configure", cfg, "--json"]);
    let field = if list == "selections" { "feature" } else { "key" };
    v["provenance"][list]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s[field] == key)
        .map(|s| s["source"].clone())
        .unwrap_or_else(|| panic!("{cfg}: no {list} entry {key}: {v}"))
}

fn has_param(model: &Path, cfg: &str, key: &str) -> bool {
    let v = json(model, &["configure", cfg, "--json"]);
    v["provenance"]["parameters"].as_array().unwrap().iter().any(|p| p["key"] == key)
}

// ── REQ-TRS-CFGVAL-013: an undeclared override is W234 ───────────────────────

#[test]
fn an_undeclared_feature_override_is_w234() {
    let r = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-OV-FEAT"), ["W234"], "{r:?}");
    let m = &messages(&r, "CONF-OV-FEAT", "W234")[0];
    for part in ["Features::Log", "CONF-OV-BASE", "true", "overrides:"] {
        assert!(m.contains(part), "{part} in {m}");
    }
}

#[test]
fn an_undeclared_parameter_override_is_w234() {
    let r = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-OV-PARAM"), ["W234"], "{r:?}");
    let m = &messages(&r, "CONF-OV-PARAM", "W234")[0];
    for part in ["Features::Wdt.timeoutMs", "CONF-OV-BASE", "100", "250"] {
        assert!(m.contains(part), "{part} in {m}");
    }
}

#[test]
fn a_declared_override_is_silent() {
    // `FEAT-OV-LOG: false` declared as `Features::Log`, the binding declared as `FEAT-OV-WDT.timeoutMs`.
    let r = validate(&fixture("model"));
    assert!(codes_of(&r, "CONF-OV-DECL").is_empty(), "{r:?}");
}

#[test]
fn restating_an_inherited_value_is_silent() {
    // `FEAT-OV-LOG: true` restates `Features::Log: true`; `100.0` restates `100`.
    let r = validate(&fixture("model"));
    assert!(codes_of(&r, "CONF-OV-SAME").is_empty(), "{r:?}");
}

#[test]
fn setting_a_feature_the_base_only_implied_is_not_an_override() {
    // The base names `Nav::Map`, so `Nav` is only implied there.
    let r = validate(&fixture("model"));
    assert!(codes_of(&r, "CONF-OV-NEW").is_empty(), "{r:?}");
}

#[test]
fn a_grandchild_reports_its_nearest_author() {
    let r = validate(&fixture("model"));
    assert!(codes_of(&r, "CONF-OV-MID").is_empty(), "{r:?}");
    assert_eq!(codes_of(&r, "CONF-OV-GRAND"), ["W234"], "{r:?}");
    let m = &messages(&r, "CONF-OV-GRAND", "W234")[0];
    assert!(m.contains("CONF-OV-MID") && m.contains("250") && !m.contains("CONF-OV-BASE"), "{m}");
}

#[test]
fn w234_is_gated_by_deny() {
    let m = fixture("model");
    // The fixture has errors elsewhere, so gate a copy that keeps only the base and one override.
    let tmp = std::env::temp_dir().join(format!("syscribe-cfg-ovr-deny-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("Configurations")).unwrap();
    std::fs::create_dir_all(tmp.join("Features")).unwrap();
    std::fs::copy(m.join("Features/_index.md"), tmp.join("Features/_index.md")).unwrap();
    for c in ["CONF-OV-BASE", "CONF-OV-PARAM"] {
        std::fs::copy(m.join(format!("Configurations/{c}.md")), tmp.join(format!("Configurations/{c}.md"))).unwrap();
    }
    assert_eq!(run(&tmp, &["validate"]).status.code(), Some(0));
    let o = run(&tmp, &["validate", "--deny", "W234"]);
    assert_eq!(o.status.code(), Some(2), "{}", text(&o.stdout));
    let _ = std::fs::remove_dir_all(&tmp);
}

// ── REQ-TRS-CFGVAL-014: the overrides list ───────────────────────────────────

#[test]
fn a_stale_overrides_entry_is_w235() {
    // No own entry for Log; the same timeoutMs as the base; Nav authored by no ancestor.
    let r = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-OV-STALE"), ["W235", "W235", "W235"], "{r:?}");
    assert_eq!(codes_of(&r, "CONF-OV-ROOT"), ["W235"], "{r:?}");
    assert!(messages(&r, "CONF-OV-ROOT", "W235")[0].contains("derivedFrom"), "{r:?}");
}

#[test]
fn a_malformed_overrides_is_e245() {
    let r = validate(&fixture("model"));
    // A string, not a list: the override it would declare stays undeclared.
    assert_eq!(codes_of(&r, "CONF-OV-BAD"), ["E245", "W234"], "{r:?}");
    assert_eq!(codes_of(&r, "CONF-OV-BADENTRY"), ["E245", "E245"], "{r:?}");
    let msgs = messages(&r, "CONF-OV-BADENTRY", "E245").join("\n");
    assert!(msgs.contains("Features::Nope") && msgs.contains("Features::Log.nope"), "{msgs}");
}

#[test]
fn overrides_is_not_inherited() {
    // CONF-OV-HEIR derives from CONF-OV-MID, whose overrides: lists timeoutMs; the heir sets nothing
    // the list names and reports nothing for its parent's list.
    let r = validate(&fixture("model"));
    assert!(codes_of(&r, "CONF-OV-HEIR").is_empty(), "{r:?}");
}

#[test]
fn set_overrides_add_declares_an_override() {
    // A guarded write: W234 does not block it, and `overrides.add` records the declaration.
    let m = fixture("model");
    let tmp = std::env::temp_dir().join(format!("syscribe-cfg-ovr-set-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    copy_dir(&m, &tmp);
    let o = run(&tmp, &["set", "CONF-OV-PARAM", "overrides.add", "Features::Wdt.timeoutMs"]);
    assert_eq!(o.status.code(), Some(0), "{}{}", text(&o.stdout), text(&o.stderr));
    let file = std::fs::read_to_string(tmp.join("Configurations/CONF-OV-PARAM.md")).unwrap();
    assert!(file.contains("overrides:\n  - Features::Wdt.timeoutMs"), "{file}");
    assert!(codes_of(&validate(&tmp), "CONF-OV-PARAM").is_empty());
    let _ = std::fs::remove_dir_all(&tmp);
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

// ── REQ-TRS-CFGVAL-015: a staged decision is closed for every descendant ─────

#[test]
fn an_unstaged_child_of_a_staged_base_cannot_reopen_a_decision() {
    let r = validate(&fixture("staged"));
    assert_eq!(codes_of(&r, "CONF-OVS-FEAT"), ["E754"], "{r:?}");
    assert_eq!(codes_of(&r, "CONF-OVS-REBIND"), ["E754"], "{r:?}");
    assert!(codes_of(&r, "CONF-OVS-SAME").is_empty(), "{r:?}");
}

#[test]
fn overrides_does_not_reopen_a_staged_decision() {
    let r = validate(&fixture("staged"));
    assert_eq!(codes_of(&r, "CONF-OVS-DECL"), ["E754"], "{r:?}");
}

#[test]
fn a_staged_child_of_an_unstaged_base_gets_w234() {
    let r = validate(&fixture("staged"));
    assert_eq!(codes_of(&r, "CONF-OVS-SU"), ["W234"], "{r:?}");
}

// ── REQ-TRS-CFGVAL-016: bindings follow the effective selection ──────────────

#[test]
fn an_inherited_binding_follows_the_effective_selection() {
    let m = fixture("model");
    let r = validate(&m);
    // Map off: Nav is no longer implied, its mandatory Gps follows it, the inherited Gps.rate goes.
    assert!(codes_of(&r, "CONF-OV-ORPHAN").is_empty(), "{r:?}");
    assert!(!has_param(&m, "CONF-OV-ORPHAN", "Features::Nav::Gps.rate"));
    let show = text(&run(&m, &["show", "CONF-OV-ORPHAN"]).stdout);
    assert!(!show.contains("Features::Nav::Gps.rate"), "{show}");
    // Nav off explicitly: the binding goes with it; the E244 of the inherited Map stays.
    assert_eq!(codes_of(&r, "CONF-OV-NAVOFF"), ["E244"], "{r:?}");
}

#[test]
fn an_own_binding_of_a_deselected_feature_stays_e203() {
    let r = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-OV-ORPHANOWN"), ["E203"], "{r:?}");
}

#[test]
fn contradicting_an_implied_entry_stays_e244_or_e216() {
    // Implied entries are not inherited and cannot be overridden: the child's own violation.
    let r = validate(&fixture("model"));
    assert_eq!(codes_of(&r, "CONF-OV-NAVOFF"), ["E244"], "{r:?}");
    assert_eq!(codes_of(&r, "CONF-OV-GPSOFF"), ["E216"], "{r:?}");
}

// ── REQ-TRS-CFGVAL-017: provenance ───────────────────────────────────────────

#[test]
fn provenance_marks_an_override_with_the_ancestor_and_its_value() {
    let m = fixture("model");
    let s = source(&m, "CONF-OV-PARAM", "parameters", "Features::Wdt.timeoutMs");
    assert_eq!(s["kind"], "override", "{s}");
    assert_eq!(s["from"], "CONF-OV-BASE", "{s}");
    assert_eq!(s["was"], 100, "{s}");
    let s = source(&m, "CONF-OV-FEAT", "selections", "Features::Log");
    assert_eq!((s["kind"].as_str(), s["from"].as_str(), s["was"].as_bool()), (Some("override"), Some("CONF-OV-BASE"), Some(true)), "{s}");
    // A declared override is reported the same way.
    assert_eq!(source(&m, "CONF-OV-DECL", "selections", "Features::Log")["kind"], "override");
    // show: the text form and the JSON form.
    let show = text(&run(&m, &["show", "CONF-OV-FEAT"]).stdout);
    assert!(show.contains("(overrides CONF-OV-BASE: true)"), "{show}");
    let show = text(&run(&m, &["show", "CONF-OV-PARAM"]).stdout);
    assert!(show.contains("overrides CONF-OV-BASE: 100"), "{show}");
    let v = json(&m, &["show", "CONF-OV-FEAT", "--json"]);
    let log = v["featureSelections"].as_array().unwrap().iter().find(|s| s["feature"] == "Features::Log").cloned().unwrap();
    assert_eq!(log["source"]["kind"], "override", "{log}");
    assert_eq!(log["source"]["was"], true, "{log}");
}

#[test]
fn an_own_entry_that_overrides_nothing_stays_own() {
    let m = fixture("model");
    assert_eq!(source(&m, "CONF-OV-NEW", "selections", "Features::Nav")["kind"], "own");
    // A restatement is not an override.
    assert_eq!(source(&m, "CONF-OV-SAME", "parameters", "Features::Wdt.timeoutMs")["kind"], "own");
}
