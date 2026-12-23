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

// ── REQ-TRS-CFGVAL-014: `bind --override` declares the override in the same write ──

/// A private copy of the unstaged fixture model.
fn scratch(tag: &str) -> PathBuf {
    let tmp = std::env::temp_dir().join(format!("syscribe-cfg-ovr-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    copy_dir(&fixture("model"), &tmp);
    tmp
}

#[test]
fn bind_override_writes_the_value_and_declares_it() {
    let tmp = scratch("bind-ovr");
    let o = run(&tmp, &["bind", "CONF-OV-SAME", "Features::Wdt.timeoutMs", "300", "--override"]);
    assert_eq!(o.status.code(), Some(0), "{}{}", text(&o.stdout), text(&o.stderr));
    let out = text(&o.stdout);
    assert!(!out.contains("W234"), "a declared override raises no W234: {out}");
    let file = std::fs::read_to_string(tmp.join("Configurations/CONF-OV-SAME.md")).unwrap();
    assert!(file.contains("Features::Wdt.timeoutMs: 300"), "{file}");
    assert!(file.contains("overrides:\n  - Features::Wdt.timeoutMs"), "{file}");
    assert!(codes_of(&validate(&tmp), "CONF-OV-SAME").is_empty());
    // A feature selection, in the --json report: the override and its declaration.
    let v = json(&tmp, &["bind", "CONF-OV-NEW", "FEAT-OV-LOG", "false", "--override", "--json"]);
    assert_eq!(v["written"], true, "{v}");
    assert_eq!(v["override"]["from"], "CONF-OV-BASE", "{v}");
    assert_eq!(v["override"]["was"], true, "{v}");
    assert_eq!(v["override"]["declared"], true, "{v}");
    assert!(v["newWarnings"].as_array().unwrap().is_empty(), "{v}");
    let file = std::fs::read_to_string(tmp.join("Configurations/CONF-OV-NEW.md")).unwrap();
    assert!(file.contains("overrides:\n  - Features::Log"), "{file}");
    assert!(codes_of(&validate(&tmp), "CONF-OV-NEW").is_empty());
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn bind_without_override_lists_the_new_w234_and_names_the_flag() {
    let tmp = scratch("bind-noovr");
    let o = run(&tmp, &["bind", "CONF-OV-SAME", "Features::Wdt.timeoutMs", "300"]);
    assert_eq!(o.status.code(), Some(0), "W234 does not block the write: {}{}", text(&o.stdout), text(&o.stderr));
    let out = text(&o.stdout);
    assert!(out.contains("new warning W234"), "{out}");
    assert!(out.contains("--override"), "the report names the flag that declares it: {out}");
    let file = std::fs::read_to_string(tmp.join("Configurations/CONF-OV-SAME.md")).unwrap();
    assert!(!file.contains("overrides:"), "{file}");
    assert_eq!(codes_of(&validate(&tmp), "CONF-OV-SAME"), ["W234"]);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn bind_override_of_a_value_that_overrides_nothing_is_refused() {
    let tmp = scratch("bind-ovr-none");
    let before = std::fs::read_to_string(tmp.join("Configurations/CONF-OV-NEW.md")).unwrap();
    // The base's own value, and a key no ancestor authors: neither is an override.
    for (key, value) in [("Features::Wdt.timeoutMs", "100"), ("Features::Nav", "true")] {
        let o = run(&tmp, &["bind", "CONF-OV-NEW", key, value, "--override"]);
        assert_eq!(o.status.code(), Some(1), "{key}: {}{}", text(&o.stdout), text(&o.stderr));
        assert!(text(&o.stderr).contains("overrides nothing"), "{}", text(&o.stderr));
    }
    assert_eq!(std::fs::read_to_string(tmp.join("Configurations/CONF-OV-NEW.md")).unwrap(), before);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn bind_override_keeps_an_existing_declaration_single() {
    let tmp = scratch("bind-ovr-again");
    let o = run(&tmp, &["bind", "CONF-OV-DECL", "Features::Wdt.timeoutMs", "300", "--override"]);
    assert_eq!(o.status.code(), Some(0), "{}{}", text(&o.stdout), text(&o.stderr));
    let file = std::fs::read_to_string(tmp.join("Configurations/CONF-OV-DECL.md")).unwrap();
    assert!(file.contains("Features::Wdt.timeoutMs: 300"), "{file}");
    assert_eq!(file.matches("timeoutMs").count(), 2, "the binding and the one existing overrides: entry: {file}");
    assert!(codes_of(&validate(&tmp), "CONF-OV-DECL").is_empty());
    let _ = std::fs::remove_dir_all(&tmp);
}

// ── REQ-TRS-CFGVAL-017: the generator contract reports an override ───────────

/// The `variability` object of `generate --print-request --config <cfg>` on a copy of the fixture.
fn contract(cfg: &str) -> Value {
    let tmp = scratch(&format!("gen-{cfg}"));
    std::fs::write(tmp.join(".syscribe.toml"), "[plugins.probe]\nkind = \"generator\"\ncommand = \"./does-not-exist\"\n").unwrap();
    let v = json(&tmp, &["generate", "probe", "--print-request", "--config", cfg]);
    let _ = std::fs::remove_dir_all(&tmp);
    v["variability"].clone()
}

fn entry<'a>(v: &'a Value, list: &str, qname: &str, name: Option<&str>) -> &'a Value {
    let field = if list == "features" { "qualifiedName" } else { "featureQualifiedName" };
    v[list].as_array().unwrap().iter().find(|e| e[field] == qname && name.is_none_or(|n| e["name"] == n)).unwrap_or_else(|| panic!("no {list} {qname}: {v}"))
}

#[test]
fn the_generator_contract_reports_an_override_with_the_ancestor_and_its_value() {
    let v = contract("CONF-OV-PARAM");
    let p = entry(&v, "parameters", "Features::Wdt", Some("timeoutMs"));
    assert_eq!(p["source"], "override", "{p}");
    assert_eq!(p["decidedBy"], "CONF-OV-PARAM", "{p}");
    assert_eq!(p["overrides"]["from"], "CONF-OV-BASE", "{p}");
    assert_eq!(p["overrides"]["was"], 100, "{p}");
    // A restated selection stays own; an inherited one stays inherited, with no overrides object.
    let wdt = entry(&v, "features", "Features::Wdt", None);
    assert_eq!(wdt["source"], "own", "{wdt}");
    assert!(wdt.get("overrides").is_none(), "{wdt}");
    let log = entry(&v, "parameters", "Features::Log", Some("level"));
    assert_eq!((log["source"].as_str(), log.get("overrides")), (Some("inherited"), None), "{log}");

    let v = contract("CONF-OV-FEAT");
    let f = entry(&v, "features", "Features::Log", None);
    assert_eq!(f["source"], "override", "{f}");
    assert_eq!(f["decidedBy"], "CONF-OV-FEAT", "{f}");
    assert_eq!(f["overrides"]["from"], "CONF-OV-BASE", "{f}");
    assert_eq!(f["overrides"]["was"], true, "{f}");
}

#[test]
fn the_generator_request_schema_lists_the_override_source() {
    let o = run(&fixture("model"), &["schema", "generator-request"]);
    let s = text(&o.stdout);
    assert!(s.contains("\"override\""), "{s}");
    assert!(s.contains("\"overrides\""), "{s}");
}

// ── REQ-TRS-CFGVAL-017: the HTML export marks an override ────────────────────

#[test]
fn export_html_marks_an_override_and_an_inherited_entry() {
    let m = fixture("model");
    let out = std::env::temp_dir().join(format!("syscribe-cfg-ovr-html-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let o = run(&m, &["export-html", "--out", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}{}", text(&o.stdout), text(&o.stderr));
    let page = std::fs::read_to_string(out.join("elements/Configurations__CONF-OV-FEAT.html")).unwrap();
    assert!(page.contains("overrides CONF-OV-BASE: true"), "{page}");
    assert!(page.contains("inherited from CONF-OV-BASE"), "{page}");
    let page = std::fs::read_to_string(out.join("elements/Configurations__CONF-OV-PARAM.html")).unwrap();
    assert!(page.contains("overrides CONF-OV-BASE: 100"), "{page}");
    // A Configuration with no override shows no override mark.
    let page = std::fs::read_to_string(out.join("elements/Configurations__CONF-OV-NEW.html")).unwrap();
    assert!(!page.contains("overrides CONF-OV-BASE"), "{page}");
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn bind_override_cannot_reopen_a_staged_decision() {
    // A staged ancestor's decision is closed (E754): --override is refused like any other rebind.
    let tmp = std::env::temp_dir().join(format!("syscribe-cfg-ovr-bind-staged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    copy_dir(&fixture("staged"), &tmp);
    let before = std::fs::read_to_string(tmp.join("Configurations/CONF-OVS-SAME.md")).unwrap();
    let o = run(&tmp, &["bind", "CONF-OVS-SAME", "Features::Motor.kv", "1100", "--override", "--json"]);
    assert_eq!(o.status.code(), Some(1), "{}{}", text(&o.stdout), text(&o.stderr));
    let v: Value = serde_json::from_str(&text(&o.stdout)).unwrap();
    assert_eq!(v["written"], false, "{v}");
    assert_eq!(v["override"]["from"], "CONF-OVS-BASE", "{v}");
    assert_eq!(v["override"]["closed"], true, "{v}");
    assert!(v["newErrors"].as_array().unwrap().iter().any(|e| e["code"] == "E754"), "{v}");
    assert_eq!(std::fs::read_to_string(tmp.join("Configurations/CONF-OVS-SAME.md")).unwrap(), before);
    let _ = std::fs::remove_dir_all(&tmp);
}
