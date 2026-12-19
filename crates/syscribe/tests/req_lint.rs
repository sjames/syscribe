//! The requirement quality lint and the project glossary on the command line (GH #586,
//! `ADR-SYS-REQLINT-001`). Realises TC-TRS-REQLINT-001 .. TC-TRS-REQLINT-007 and TC-TRS-REQLINT-010.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static N: AtomicU64 = AtomicU64::new(0);

/// A scratch model holding `files` (path, content) plus a root package.
fn model(files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("syscribe-reqlint-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("_index.md"), "---\ntype: Package\nname: Root\n---\n\nRoot.\n").unwrap();
    for (p, c) in files {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, c).unwrap();
    }
    dir
}

fn req(id: &str, status: &str, extra: &str, body: &str) -> String {
    format!("---\ntype: Requirement\nid: {id}\nname: {id}\nstatus: {status}\nreqDomain: system\nverificationMethod: test\n{extra}---\n\n{body}\n")
}

fn run(m: &Path, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(m).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn run_bare(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
}

/// `req-lint --json` rows.
fn lint(m: &Path, args: &[&str]) -> Vec<Value> {
    let mut a = vec!["req-lint", "--json"];
    a.extend_from_slice(args);
    let (code, out, err) = run(m, &a);
    assert!(code == 0 || code == 2, "req-lint exit {code}: {err}");
    serde_json::from_str::<Value>(&out).unwrap_or_else(|e| panic!("{e}: {out}")).as_array().cloned().unwrap()
}

/// `(code, matched)` of every unwaived row.
fn hits(rows: &[Value]) -> Vec<(String, String)> {
    rows.iter().filter(|r| r["waived"] == false).map(|r| (r["code"].as_str().unwrap().to_string(), r["matched"].as_str().unwrap_or("").to_string())).collect()
}

fn has(rows: &[Value], code: &str, matched: &str) -> bool {
    hits(rows).iter().any(|(c, m)| c == code && m.eq_ignore_ascii_case(matched))
}

/// `validate --json` findings `(code, message)`.
fn validate(m: &Path) -> Vec<(String, String)> {
    let (_, out, err) = run(m, &["validate", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    let mut all = Vec::new();
    for f in v.as_array().cloned().unwrap_or_default() {
        all.push((f["code"].as_str().unwrap_or("").to_string(), f["message"].as_str().unwrap_or("").to_string()));
    }
    all
}

fn codes(v: &[(String, String)]) -> Vec<String> {
    v.iter().map(|(c, _)| c.clone()).collect()
}

// ── TC-TRS-REQLINT-001: the default rules ───────────────────────────────────────────────────

#[test]
fn default_rules_report_the_word_with_its_location() {
    let m = model(&[(
        "R/REQ-TS-001.md",
        &req(
            "REQ-TS-001",
            "draft",
            "",
            "The display shall show a clear status if possible.\nThe unit must stop within 30.\nThe limit is TBD.\nShould the grid fail, the inverter shall disconnect within 2 s.",
        ),
    )]);
    let rows = lint(&m, &[]);
    assert!(has(&rows, "W110", "clear"), "{rows:#?}");
    assert!(has(&rows, "W111", "if possible"));
    assert!(has(&rows, "W113", "must"));
    assert!(has(&rows, "W115", "within 30"));
    assert!(has(&rows, "W112", "TBD"), "W112 reads every sentence, not only obligations");
    assert!(!has(&rows, "W113", "Should"), "a sentence-initial Should is a condition");
    assert!(!hits(&rows).iter().any(|(c, m)| c == "W115" && m.contains('2')), "a bound with a unit is not reported");
    let clear = rows.iter().find(|r| r["code"] == "W110").unwrap();
    assert_eq!(clear["line"], 10, "1-based file line");
    assert_eq!(clear["col"], 26, "1-based column of the word");
    assert!(clear["sentence"].as_str().unwrap().starts_with("The display shall show"));
    assert_eq!(clear["file"], "R/REQ-TS-001.md");
    // Deterministic: the same output twice.
    assert_eq!(run(&m, &["req-lint", "--json"]).1, run(&m, &["req-lint", "--json"]).1);
}

#[test]
fn masked_text_and_verbs_are_not_read() {
    let m = model(&[(
        "R/REQ-TS-002.md",
        &req(
            "REQ-TS-002",
            "draft",
            "",
            "The tool shall print `fast` mode, quote \"sufficient\" wording, link [docs](http://x/clear) and shall clear the flag.\n\n1. {#robust} The tool shall log each event.",
        ),
    )]);
    let rows = lint(&m, &[]);
    assert!(hits(&rows).is_empty(), "code, quotes, links, anchors and the verb 'clear' are not read: {rows:#?}");
}

#[test]
fn items_are_named_in_the_finding() {
    let m = model(&[("R/REQ-TS-003.md", &req("REQ-TS-003", "draft", "", "The tool shall:\n\n1. {#keys} Hold the keys in a suitable store.\n2. Rotate them quickly."))]);
    let rows = lint(&m, &[]);
    let suitable = rows.iter().find(|r| r["matched"] == "suitable").expect("W110 in item 1");
    assert_eq!(suitable["item"], "keys");
    let quickly = rows.iter().find(|r| r["matched"] == "quickly").expect("W110 in item 2");
    assert_eq!(quickly["item"], "2");
}

// ── TC-TRS-REQLINT-002: opt-in rules and the [reqLint] table ─────────────────────────────────

#[test]
fn opt_in_rules_need_enabling() {
    let body = "The unit shall stop the pump and shall raise the BMS alarm.\nThe unit shall log the fault, otherwise it shall halt.";
    let m = model(&[("R/REQ-TS-010.md", &req("REQ-TS-010", "draft", "", body))]);
    let rows = lint(&m, &[]);
    assert!(!hits(&rows).iter().any(|(c, _)| c == "W114" || c == "W116"), "off by default: {rows:#?}");
    let rows = lint(&m, &["--enable", "W114,W116"]);
    assert_eq!(hits(&rows).iter().filter(|(c, _)| c == "W114").count(), 1, "the 'otherwise' shall is not counted: {rows:#?}");
    assert!(has(&rows, "W116", "BMS"));
    // From the table, and --only narrows.
    std::fs::write(m.join(".syscribe.toml"), "[reqLint]\nenable = [\"W114\"]\n").unwrap();
    assert!(hits(&lint(&m, &[])).iter().any(|(c, _)| c == "W114"));
    let only = lint(&m, &["--only", "W116"]);
    assert!(hits(&only).iter().all(|(c, _)| c == "W116") && has(&only, "W116", "BMS"));
}

#[test]
fn acronyms_are_defined_by_expansion_or_units() {
    let m = model(&[(
        "R/REQ-TS-011.md",
        &req("REQ-TS-011", "draft", "", "The battery management system (BMS) shall report the BMS state at 5 V and 2 MW over CAN."),
    )]);
    let rows = lint(&m, &["--enable", "W116"]);
    assert_eq!(hits(&rows), vec![("W116".to_string(), "CAN".to_string())], "{rows:#?}");
}

#[test]
fn disable_takes_a_reason_and_a_malformed_table_is_w119() {
    let m = model(&[
        (".syscribe.toml", "[reqLint]\ndisable = { W115 = \"bounds are value references\" }\nextra_vague_words = [\"high quality\"]\n"),
        ("R/REQ-TS-012.md", &req("REQ-TS-012", "draft", "", "The unit shall stop within 30 and give high quality output.")),
    ]);
    let rows = lint(&m, &[]);
    assert!(!hits(&rows).iter().any(|(c, _)| c == "W115"));
    assert!(has(&rows, "W110", "high quality"));
    std::fs::write(m.join(".syscribe.toml"), "[reqLint]\ndisable = [\"W115\"]\nbogus = 1\n").unwrap();
    let (code, _, err) = run(&m, &["req-lint"]);
    assert_eq!(code, 1, "a malformed table is a configuration error: {err}");
    let v = validate(&m);
    let w119: Vec<_> = v.iter().filter(|(c, _)| c == "W119").collect();
    assert!(w119.len() >= 2, "bare-list disable and unknown key: {v:#?}");
}

// ── TC-TRS-REQLINT-003: the glossary ─────────────────────────────────────────────────────────

const TERM: &str = "---\ntype: Term\nid: TERM-NORMAL-BAND\nname: normal band\nsynonyms: [normal operating band]\nacronym: NB\navoid: [nominal range]\n---\n\nThe range inside which the unit stays connected.\n";
const SHEET: &str = "---\ntype: Glossary\nname: Sheet\ntags: [power]\nterms:\n  - name: maximum power point tracking\n    acronym: MPPT\n    definition: Tracking the maximum power point.\n  - name: suitable connector\n    id: TERM-CONNECTOR\n    definition: A connector listed to UL 6703.\n  - name: old word\n    status: deprecated\n    replacedBy: TERM-NORMAL-BAND\n    definition: Replaced.\n---\n\nTerms.\n";

#[test]
fn terms_quieten_their_words_and_avoid_words_are_w117() {
    let m = model(&[
        ("G/TERM-NORMAL-BAND.md", TERM),
        ("G/Sheet.md", SHEET),
        (
            "R/REQ-TS-020.md",
            &req("REQ-TS-020", "draft", "", "The unit shall run MPPT in the normal bands and use a suitable connector.\nThe unit shall stay in the nominal range and log the old word."),
        ),
    ]);
    let rows = lint(&m, &["--enable", "W116"]);
    assert!(!has(&rows, "W110", "suitable"), "inside a Term: {rows:#?}");
    assert!(!has(&rows, "W116", "MPPT"), "an acronym Term");
    assert!(has(&rows, "W117", "nominal range"));
    let w117: Vec<_> = rows.iter().filter(|r| r["code"] == "W117").map(|r| r["message"].as_str().unwrap().to_string()).collect();
    assert!(w117.iter().any(|m| m.contains("normal band")), "names the preferred term: {w117:?}");
    assert!(has(&rows, "W117", "old word"), "a deprecated term with a successor");
    // The sheet explodes into Terms with derived ids and the sheet's tags.
    let (_, out, _) = run(&m, &["glossary", "list", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    let ids: Vec<&str> = v.as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
    for id in ["TERM-NORMAL-BAND", "TERM-MAXIMUM-POWER-POINT-TRACKING", "TERM-CONNECTOR", "TERM-OLD-WORD"] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    let mppt = v.as_array().unwrap().iter().find(|t| t["id"] == "TERM-MAXIMUM-POWER-POINT-TRACKING").unwrap();
    assert_eq!(mppt["qualifiedName"], "G::Sheet::TERM-MAXIMUM-POWER-POINT-TRACKING", "{mppt}");
    let (_, out, _) = run(&m, &["list", "Term", "--tag", "power"]);
    assert!(out.contains("TERM-CONNECTOR"), "the sheet's tags are inherited: {out}");
    assert!(validate(&m).iter().all(|(c, _)| !c.starts_with("E13")), "{:?}", validate(&m));
}

#[test]
fn malformed_and_duplicate_terms_are_errors() {
    let m = model(&[
        ("G/TERM-A.md", "---\ntype: Term\nid: TERM-A\nname: alpha\nacronym: two words\nstatus: final\n---\n\n"),
        ("G/TERM-B.md", "---\ntype: Term\nid: TERM-B\nname: beta\nsynonyms: [alpha]\n---\n\nBeta.\n"),
        ("G/S.md", "---\ntype: Glossary\nname: S\nterms:\n  - definition: no name\n  - name: gamma\n    id: TERM-B\n    definition: taken id\n---\n\nS.\n"),
        ("P/Part.md", "---\ntype: PartDef\nname: Part\nterms:\n  - name: x\n    definition: y\n---\n\nP.\n"),
    ]);
    let v = validate(&m);
    let c = codes(&v);
    assert!(v.iter().filter(|(c, _)| c == "E130").count() >= 3, "empty definition, acronym, status, nameless entry: {v:#?}");
    assert!(v.iter().any(|(c, m)| c == "E131" && m.contains("alpha")), "a phrase of two Terms: {v:#?}");
    assert!(v.iter().any(|(c, m)| c == "E131" && m.contains("TERM-B")), "a taken id: {v:#?}");
    assert!(c.contains(&"W048".to_string()), "terms: on a PartDef: {v:#?}");
}

// ── TC-TRS-REQLINT-004: waivers ──────────────────────────────────────────────────────────────

#[test]
fn waivers_cover_by_code_match_and_item_and_stale_ones_are_w119() {
    let extra = "lintWaivers:\n  - code: W110\n    match: suitable\n    reason: the standard's word\n    by: alice\n  - code: W110\n    item: two\n    reason: item two is quoted\n  - code: W112\n    reason: nothing to waive\n";
    let m = model(&[("R/REQ-TS-030.md", &req("REQ-TS-030", "review", extra, "The tool shall:\n\n1. Use a suitable and robust store.\n2. {#two} Be fast."))]);
    let rows = lint(&m, &["--show-waived"]);
    let waived: Vec<_> = rows.iter().filter(|r| r["waived"] == true).map(|r| r["matched"].as_str().unwrap()).collect();
    assert_eq!(waived.len(), 2, "suitable (match) and fast (item): {rows:#?}");
    assert!(rows.iter().any(|r| r["waived"] == true && r["waiverReason"] == "the standard's word"));
    assert!(has(&rows, "W110", "robust"), "the match limits the waiver");
    assert!(rows.iter().any(|r| r["code"] == "W119" && r["message"].as_str().unwrap().contains("W112")), "the stale waiver: {rows:#?}");
    assert!(!lint(&m, &[]).iter().any(|r| r["waived"] == true), "waived rows only with --show-waived");
    // validate reports the stale waiver even without [reqLint].
    assert!(codes(&validate(&m)).contains(&"W119".to_string()));
}

#[test]
fn malformed_waivers_are_w119() {
    let extra = "lintWaivers:\n  - code: W200\n    reason: x\n  - code: W110\n  - code: W110\n    reason: y\n    when: always\n";
    let m = model(&[("R/REQ-TS-031.md", &req("REQ-TS-031", "draft", extra, "The tool shall be fast."))]);
    let v = validate(&m);
    assert!(v.iter().filter(|(c, _)| c == "W119").count() >= 3, "bad code, no reason, unknown key: {v:#?}");
}

#[test]
fn lint_waiver_add_writes_an_entry_and_human_waivers_refuses_an_agent() {
    let m = model(&[("R/REQ-TS-032.md", &req("REQ-TS-032", "draft", "", "The tool shall use a suitable store."))]);
    let (code, _, err) = run(&m, &["set", "REQ-TS-032", "lintWaiver.add", "code=W999", "reason=x"]);
    assert_eq!(code, 1, "an unknown code is refused: {err}");
    let (code, _, err) = run(&m, &["set", "REQ-TS-032", "lintWaiver.add", "code=W110"]);
    assert_eq!(code, 1, "a reason is required: {err}");
    let (code, _, err) = run(&m, &["set", "REQ-TS-032", "lintWaiver.add", "code=W110", "match=suitable", "reason=the standard's word", "--by", "alice"]);
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(m.join("R/REQ-TS-032.md")).unwrap();
    assert!(text.contains("lintWaivers:") && text.contains("by: alice") && text.contains("match: suitable"), "{text}");
    assert!(hits(&lint(&m, &[])).is_empty());
    // A Requirement only.
    std::fs::write(m.join("R/Part.md"), "---\ntype: PartDef\nname: Part\n---\n\nP.\n").unwrap();
    assert_eq!(run(&m, &["set", "R::Part", "lintWaiver.add", "code=W110", "reason=x"]).0, 1);
    // human_waivers: an agent is refused, a person is not, a removal is allowed.
    std::fs::write(m.join(".syscribe.toml"), "[reqLint]\nhuman_waivers = true\n").unwrap();
    std::fs::write(m.join("R/REQ-TS-033.md"), req("REQ-TS-033", "draft", "", "The tool shall be fast.")).unwrap();
    let (code, _, err) = run(&m, &["set", "REQ-TS-033", "lintWaiver.add", "code=W110", "reason=x", "--by", "agent-7"]);
    assert_eq!(code, 1, "an agent's waiver is refused");
    assert!(err.contains("--as-human") || err.contains("person"), "{err}");
    assert!(!std::fs::read_to_string(m.join("R/REQ-TS-033.md")).unwrap().contains("lintWaivers"));
    let (code, _, err) = run(&m, &["set", "REQ-TS-033", "lintWaiver.add", "code=W110", "reason=x", "--by", "alice", "--as-human"]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn a_waiver_never_makes_a_link_suspect() {
    let m = model(&[
        ("R/REQ-TS-034.md", &req("REQ-TS-034", "review", "", "The tool shall use a suitable store.")),
        ("V/TC-TS-034.md", "---\ntype: TestCase\nid: TC-TS-034\nname: t\nstatus: draft\ntestLevel: L2\nverifies: [REQ-TS-034]\n---\n\nt\n"),
    ]);
    assert_eq!(run(&m, &["suspect", "accept", "TC-TS-034", "REQ-TS-034"]).0, 0);
    assert_eq!(run(&m, &["set", "REQ-TS-034", "lintWaiver.add", "code=W110", "reason=x", "--by", "alice"]).0, 0);
    assert!(!codes(&validate(&m)).contains(&"W090".to_string()));
    // Whereas a change to the text does.
    let p = m.join("R/REQ-TS-034.md");
    std::fs::write(&p, std::fs::read_to_string(&p).unwrap().replace("suitable store", "listed store")).unwrap();
    assert!(codes(&validate(&m)).contains(&"W090".to_string()));
}

// ── TC-TRS-REQLINT-005: EARS ─────────────────────────────────────────────────────────────────

#[test]
fn ears_pattern_is_checked_and_classified() {
    let m = model(&[
        ("R/REQ-TS-040.md", &req("REQ-TS-040", "draft", "earsPattern: event\n", "When the grid is lost, the inverter shall disconnect within 2 s.\nThe inverter shall log it.")),
        ("R/REQ-TS-041.md", &req("REQ-TS-041", "draft", "earsPattern: sometimes\n", "While running, the pump shall hold pressure.")),
        ("R/REQ-TS-042.md", &req("REQ-TS-042", "draft", "", "If the fan fails, then the controller shall derate. Where a heater is fitted, the unit shall preheat.")),
    ]);
    let rows = lint(&m, &[]);
    let w118: Vec<_> = rows.iter().filter(|r| r["code"] == "W118").collect();
    assert_eq!(w118.len(), 1, "only the ubiquitous sentence differs: {rows:#?}");
    assert_eq!(w118[0]["id"], "REQ-TS-040");
    assert!(codes(&validate(&m)).contains(&"E132".to_string()), "a malformed earsPattern, always checked");
    let (_, out, _) = run(&m, &["req-lint", "--ears", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    let classes: Vec<&str> = v["sentences"].as_array().unwrap().iter().map(|s| s["ears"].as_str().unwrap()).collect();
    for c in ["event", "ubiquitous", "state", "unwanted", "optional"] {
        assert!(classes.contains(&c), "{c} in {classes:?}");
    }
    assert_eq!(v["earsCounts"]["event"], 1);
    // set earsPattern= checks the value.
    assert_eq!(run(&m, &["set", "REQ-TS-042", "earsPattern=often"]).0, 1);
    assert_eq!(run(&m, &["set", "REQ-TS-042", "earsPattern=complex"]).0, 0);
}

// ── TC-TRS-REQLINT-006: validate ─────────────────────────────────────────────────────────────

#[test]
fn validate_lints_only_when_enabled_and_only_past_draft() {
    let body = "The display shall show a clear status.";
    let m = model(&[("R/REQ-TS-050.md", &req("REQ-TS-050", "review", "", body)), ("R/REQ-TS-051.md", &req("REQ-TS-051", "draft", "", body))]);
    assert!(!codes(&validate(&m)).contains(&"W110".to_string()), "off by default");
    std::fs::write(m.join(".syscribe.toml"), "[reqLint]\nvalidate = true\n").unwrap();
    let v = validate(&m);
    let w110: Vec<_> = v.iter().filter(|(c, _)| c == "W110").collect();
    assert_eq!(w110.len(), 1, "the draft is not reported: {v:#?}");
    assert!(w110[0].1.contains("REQ-TS-050 line 10") && w110[0].1.contains("clear status"), "{w110:?}");
    let (code, _, _) = run(&m, &["validate"]);
    assert_eq!(code, 0, "a warning");
    let (code, _, _) = run(&m, &["validate", "--deny", "W110"]);
    assert_eq!(code, 2, "--deny makes it a gate");
    // req-lint reports the draft too.
    assert_eq!(lint(&m, &[]).iter().filter(|r| r["code"] == "W110").count(), 2);
    assert_eq!(lint(&m, &["--status", "draft"]).iter().filter(|r| r["code"] == "W110").count(), 1);
}

#[test]
fn imported_requirements_are_linted_by_validate_only_with_imported() {
    let m = model(&[
        (".syscribe.toml", "[reqLint]\nvalidate = true\n"),
        ("Imp/_index.md", "---\ntype: Package\nname: Imp\nimportedFrom: reqif\n---\n\nImported.\n"),
        ("Imp/REQ-TS-060.md", "---\ntype: Requirement\nid: REQ-TS-060\nname: Imported\n---\n\nThe tool shall be fast.\n"),
        ("Overlays/Imp/REQ-TS-060.md", "---\ntype: Overlay\noverlays: REQ-TS-060\nstatus: review\n---\n\nLocal notes.\n"),
    ]);
    assert!(!codes(&validate(&m)).contains(&"W110".to_string()), "imported: not linted by validate");
    assert!(has(&lint(&m, &[]), "W110", "fast"), "req-lint reports it");
    std::fs::write(m.join(".syscribe.toml"), "[reqLint]\nvalidate = true\nimported = true\n").unwrap();
    assert!(codes(&validate(&m)).contains(&"W110".to_string()));
}

// ── TC-TRS-REQLINT-007: the commands ─────────────────────────────────────────────────────────

#[test]
fn req_lint_targets_exit_codes_and_json_shape() {
    let m = model(&[
        ("A/REQ-TS-070.md", &req("REQ-TS-070", "draft", "", "The tool shall be fast.")),
        ("B/REQ-TS-071.md", &req("REQ-TS-071", "approved", "", "The tool shall be robust.")),
    ]);
    let rows = lint(&m, &["REQ-TS-070"]);
    assert!(rows.iter().all(|r| r["id"] == "REQ-TS-070") && !rows.is_empty());
    let rows = lint(&m, &["B"]);
    assert!(rows.iter().all(|r| r["id"] == "REQ-TS-071") && !rows.is_empty(), "a package target");
    let r = &rows[0];
    for k in ["id", "file", "line", "col", "item", "code", "matched", "sentence", "message", "waived", "ears", "status"] {
        assert!(r.get(k).is_some(), "{k} in {r}");
    }
    assert_eq!(r["status"], "approved");
    assert_eq!(run(&m, &["req-lint"]).0, 0, "findings are reported, not failures");
    assert_eq!(run(&m, &["req-lint", "--deny", "W110"]).0, 2);
    assert_eq!(run(&m, &["req-lint", "--deny", "W112"]).0, 0);
    assert_eq!(run(&m, &["req-lint", "--only", "W999"]).0, 1, "an unknown code is a usage error");
    assert_eq!(run(&m, &["req-lint", "--bogus"]).0, 1);
    let (_, text, _) = run(&m, &["req-lint", "REQ-TS-070"]);
    assert!(text.contains("A/REQ-TS-070.md:10:") && text.contains("W110 REQ-TS-070"), "{text}");
}

#[test]
fn glossary_subcommands() {
    let m = model(&[
        ("G/TERM-NORMAL-BAND.md", TERM),
        ("R/REQ-TS-080.md", &req("REQ-TS-080", "draft", "", "The unit shall stay in the normal band and report the BMS and BMS state quickly.")),
        ("R/REQ-TS-081.md", &req("REQ-TS-081", "draft", "", "The unit shall log BMS faults.")),
    ]);
    let (code, out, _) = run(&m, &["glossary", "show", "NB", "--json"]);
    assert_eq!(code, 0);
    assert!(out.contains("TERM-NORMAL-BAND") && out.contains("acronym"), "{out}");
    let (_, out, _) = run(&m, &["glossary", "show", "nominal range", "--json"]);
    assert!(out.contains("avoid"), "found by an avoided word: {out}");
    assert_eq!(run(&m, &["glossary", "show", "nothing"]).0, 1);
    let (_, out, _) = run(&m, &["glossary", "uses", "normal band", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["uses"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["uses"][0]["id"], "REQ-TS-080");
    let (_, out, _) = run(&m, &["glossary", "candidates", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    let bms = v["acronyms"].as_array().unwrap().iter().find(|a| a["word"] == "BMS").expect("BMS a candidate");
    assert_eq!(bms["requirements"].as_array().unwrap().len(), 2, "counted by requirement: {bms}");
    assert!(v["vagueWords"].as_array().unwrap().iter().any(|a| a["word"] == "quickly"));
}

// ── TC-TRS-REQLINT-010: discoverability ──────────────────────────────────────────────────────

#[test]
fn templates_validate_and_help_explain_cover_the_feature() {
    for ty in ["Term", "Glossary"] {
        let (code, t) = run_bare(&["template", ty]);
        assert_eq!(code, 0, "template {ty}");
        let file = if ty == "Term" { "G/TERM-PREFIX-WORD.md" } else { "G/Glossary.md" };
        let m = model(&[(file, &t)]);
        let v = validate(&m);
        assert!(!v.iter().any(|(c, _)| c.starts_with('E') || c == "W047"), "template {ty}: {v:#?}");
    }
    for page in ["Term", "Glossary", "req-lint", "glossary"] {
        let (code, out) = run_bare(&["help", page]);
        assert_eq!(code, 0, "help {page}");
        assert!(out.len() > 200, "help {page}: {out}");
    }
    for kw in ["glossary", "vague", "EARS"] {
        let (_, out) = run_bare(&["help", "--search", kw]);
        assert!(out.contains("req-lint") || out.contains("glossary"), "help --search {kw}: {out}");
    }
    assert!(run_bare(&["help", "tasks"]).1.contains("req-lint"));
    for code in ["W110", "W111", "W112", "W113", "W114", "W115", "W116", "W117", "W118", "W119", "E130", "E131", "E132"] {
        let (c, out) = run_bare(&["explain", code]);
        assert_eq!(c, 0, "explain {code}: {out}");
    }
    // The agent guide speaks of the lint only when the project has a [reqLint] table.
    let m = model(&[("R/REQ-TS-090.md", &req("REQ-TS-090", "draft", "", "The tool shall log."))]);
    assert!(!run(&m, &["agent-guide"]).1.contains("req-lint"));
    std::fs::write(m.join(".syscribe.toml"), "[reqLint]\nvalidate = true\n").unwrap();
    let g = run(&m, &["agent-guide"]).1;
    assert!(g.contains("req-lint") && g.contains("Term"), "{g}");
    assert!(run(&m, &["next-id", "TERM-POWER"]).1.contains("TERM-POWER"));
}
