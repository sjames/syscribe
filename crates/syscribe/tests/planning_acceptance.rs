//! GH #624 (`ADR-SYS-PLANITEM-003`, `REQ-TRS-PLANITEM-015..020`): PlanningItem acceptance criteria, evidence
//! attributed to them with `criterion:`, and a done item held to every criterion.
//!
//! The fixture `tests/fixtures/acceptance/model` holds the ADR's worked example: a done leaf (PI-ACC-002) with
//! three criteria — one met by two TestCases, one by a file, one waived — plus an unattributed entry; a composite
//! (PI-ACC-001) whose criterion is met by that step; and a todo step (PI-ACC-003) with a criterion and no evidence.

mod common;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn fixture() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let base = std::env::temp_dir().join(format!("syscribe-acc-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let dst = base.join("model");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/acceptance/model"), &dst);
    dst
}

fn copy(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn run(root: &Path, args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn run_bare(args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn json_of(root: &Path, args: &[&str]) -> Value {
    let (out, err, _) = run(root, args);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"))
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

/// Replace `from` by `to` in a fixture file (which must contain it).
fn edit(root: &Path, rel: &str, from: &str, to: &str) {
    let t = read(root, rel);
    assert!(t.contains(from), "{rel} lacks {from:?}:\n{t}");
    write(root, rel, &t.replacen(from, to, 1));
}

/// The `| CODE | file | message |` rows of a validate report.
fn rows(out: &str) -> Vec<(String, String)> {
    out.lines()
        .filter_map(|l| {
            let mut cells = l.split('|').map(str::trim);
            cells.next()?;
            let code = cells.next()?.to_string();
            let file = cells.next()?.to_string();
            let msg = cells.next().unwrap_or("").to_string();
            (code.len() >= 4 && code.chars().skip(1).all(|c| c.is_ascii_digit())).then_some((code, format!("{file} {msg}")))
        })
        .collect()
}

fn with_code(out: &str, code: &str) -> Vec<String> {
    rows(out).into_iter().filter(|(c, _)| c == code).map(|(_, m)| m).collect()
}

const NEW_CODES: &[&str] = &["E734", "E735", "E736", "E737", "W335", "I914"];

// ── TC-TRS-PLANITEM-005 (REQ-TRS-PLANITEM-015): the field ────────────────────────────────────────────

#[test]
fn the_worked_example_validates_clean() {
    let m = fixture();
    let (out, err, code) = run(&m, &["validate", "--hints"]);
    for c in NEW_CODES {
        assert!(with_code(&out, c).is_empty(), "{c}:\n{out}{err}");
    }
    assert!(!out.contains("W047"), "acceptance is a schema field:\n{out}");
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn malformed_acceptance_is_e734_and_a_duplicate_id_e735() {
    let m = fixture();
    edit(
        &m,
        "Plan/PI-ACC-003.md",
        "acceptance:\n  - id: A1\n    text: \"The README names the routing configuration\"\n",
        "acceptance:\n  - id: A1\n    text: ok\n  - id: A1\n    text: again\n  - id: B2\n    text: bad id\n  - id: A3\n  - just text\n",
    );
    let (out, _e, code) = run(&m, &["validate"]);
    assert_eq!(with_code(&out, "E735").len(), 1, "{out}");
    let e734 = with_code(&out, "E734");
    assert_eq!(e734.len(), 3, "bad id, no text, not a mapping:\n{out}");
    assert!(e734.iter().any(|l| l.contains("`B2`")), "{e734:?}");
    assert_eq!(code, 1);
    edit(&m, "Plan/PI-ACC-003.md", "acceptance:\n", "acceptance: some prose\nx:\n");
    let (out, _e, _c) = run(&m, &["validate"]);
    assert!(with_code(&out, "E734").iter().any(|l| l.contains("must be a list")), "{out}");
}

#[test]
fn acceptance_on_another_type_is_w335_and_ignored() {
    let m = fixture();
    edit(&m, "Req/REQ-ACC-001.md", "reqClass: system\n", "reqClass: system\nacceptance:\n  - id: A1\n    text: x\n");
    let (out, _e, _c) = run(&m, &["validate"]);
    let w = with_code(&out, "W335");
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].contains("REQ-ACC-001") && w[0].contains("Requirement"), "{w:?}");
    assert!(with_code(&out, "W047").is_empty(), "{out}");
}

#[test]
fn citations_in_criterion_text_are_checked_like_the_body() {
    let m = fixture();
    let (out, _e, _c) = run(&m, &["validate"]);
    assert!(with_code(&out, "W092").is_empty(), "REQ-ACC-001#route resolves:\n{out}");
    edit(&m, "Plan/PI-ACC-001.md", "REQ-ACC-001#route", "REQ-ACC-001#nope and PI-ACC-002#A9");
    let (out, _e, _c) = run(&m, &["validate"]);
    let w = with_code(&out, "W092");
    assert!(w.iter().any(|l| l.contains("REQ-ACC-001#nope")), "{out}");
    assert!(w.iter().any(|l| l.contains("PI-ACC-002#A9") && l.contains("A1, A2, A3")), "{out}");
}

#[test]
fn a_prose_acceptance_section_or_task_list_without_the_field_is_hint_i914() {
    let m = fixture();
    let body = |b: &str| format!("---\ntype: PlanningItem\nid: PI-ACC-004\nname: Prose\nstatus: todo\nparent: PI-ACC-001\n---\n\n{b}\n");
    write(&m, "Plan/PI-ACC-004.md", &body("## Acceptance criteria\n\nThe README is done."));
    let (out, _e, _c) = run(&m, &["validate", "--hints"]);
    let h = with_code(&out, "I914");
    assert!(h.len() == 1 && h[0].contains("acceptance.add"), "{out}");
    write(&m, "Plan/PI-ACC-004.md", &body("Steps:\n\n- [ ] write it\n- [x] plan it"));
    assert_eq!(with_code(&run(&m, &["validate", "--hints"]).0, "I914").len(), 1);
    write(&m, "Plan/PI-ACC-004.md", &body("## Definition of done\n\nShipped."));
    assert_eq!(with_code(&run(&m, &["validate", "--hints"]).0, "I914").len(), 1);
    write(&m, "Plan/PI-ACC-004.md", &body("Plain prose."));
    assert!(with_code(&run(&m, &["validate", "--hints"]).0, "I914").is_empty());
    // With the field, the prose is fine.
    write(
        &m,
        "Plan/PI-ACC-004.md",
        "---\ntype: PlanningItem\nid: PI-ACC-004\nname: Prose\nstatus: todo\nparent: PI-ACC-001\nacceptance:\n  - id: A1\n    text: x\n---\n\n## Acceptance criteria\n\n- [ ] x\n",
    );
    assert!(with_code(&run(&m, &["validate", "--hints"]).0, "I914").is_empty());
}

#[test]
fn an_item_without_acceptance_is_unaffected() {
    let m = fixture();
    // Strip every acceptance: and criterion: from the model; the remaining report must carry none of the new codes,
    // and `done` reports the new check as not applicable.
    for f in ["Plan/PI-ACC-001.md", "Plan/PI-ACC-002.md", "Plan/PI-ACC-003.md"] {
        let t = read(&m, f);
        let (fm, body) = t[4..].split_once("\n---\n").unwrap();
        let v: serde_yaml::Value = serde_yaml::from_str(fm).unwrap();
        let mut map = v.as_mapping().unwrap().clone();
        map.remove("acceptance");
        if let Some(serde_yaml::Value::Sequence(ev)) = map.get_mut("evidence") {
            for e in ev.iter_mut() {
                if let Some(em) = e.as_mapping_mut() {
                    em.remove("criterion");
                }
            }
        }
        write(&m, f, &format!("---\n{}---\n{body}", serde_yaml::to_string(&map).unwrap()));
    }
    let (out, _e, code) = run(&m, &["validate", "--hints"]);
    for c in NEW_CODES {
        assert!(with_code(&out, c).is_empty(), "{c}:\n{out}");
    }
    assert_eq!(code, 0, "{out}");
    let d = json_of(&m, &["done", "PI-ACC-003", "--json"]);
    let acc = d["checks"].as_array().unwrap().iter().find(|c| c["check"] == "acceptance").unwrap();
    assert_eq!(acc["result"], "skip", "{d}");
}

#[test]
fn the_field_is_discoverable() {
    let (t, code) = run_bare(&["template", "PlanningItem"]);
    assert_eq!(code, 0);
    assert!(t.contains("acceptance:") && t.contains("criterion:"), "{t}");
    let (h, _) = run_bare(&["help", "PlanningItem"]);
    assert!(h.contains("acceptance") && h.contains("criterion"), "{h}");
    let (s, _) = run_bare(&["help", "--search", "acceptance"]);
    assert!(s.contains("PlanningItem") || s.contains("set"), "{s}");
    let (tasks, _) = run_bare(&["help", "tasks"]);
    assert!(tasks.contains("must deliver"), "{tasks}");
    for c in NEW_CODES {
        let (e, code) = run_bare(&["explain", c]);
        assert_eq!(code, 0, "explain {c}: {e}");
        assert!(e.contains(c), "{e}");
    }
    for topic in ["done", "set", "steps", "check-ref"] {
        let (h, _) = run_bare(&["help", topic]);
        assert!(h.contains("acceptance") || h.contains("criterion"), "help {topic}:\n{h}");
    }
}

// ── TC-TRS-PLANITEM-006 (REQ-TRS-PLANITEM-016): criterion: on evidence ───────────────────────────────

#[test]
fn a_criterion_naming_an_undefined_id_is_e736_listing_the_defined_ids() {
    let m = fixture();
    edit(&m, "Plan/PI-ACC-002.md", "  - path: docs/package_page.txt\n    criterion: A2\n", "  - path: docs/package_page.txt\n    criterion: [A2, A7]\n");
    let (out, _e, code) = run(&m, &["validate"]);
    let e = with_code(&out, "E736");
    assert_eq!(e.len(), 1, "{out}");
    assert!(e[0].contains("A7") && e[0].contains("A1, A2, A3"), "{e:?}");
    assert_eq!(code, 1);
    // A malformed value, and a criterion on an item with no acceptance:.
    let m = fixture();
    edit(&m, "Plan/PI-ACC-002.md", "    criterion: A2\n", "    criterion: two\n");
    assert!(with_code(&run(&m, &["validate"]).0, "E736").iter().any(|l| l.contains("two")));
    let m = fixture();
    write(&m, "Plan/PI-ACC-004.md", "---\ntype: PlanningItem\nid: PI-ACC-004\nname: N\nstatus: todo\nparent: PI-ACC-001\nevidence:\n  - ref: TC-ACC-001\n    criterion: A1\n---\n\nx\n");
    let e = with_code(&run(&m, &["validate"]).0, "E736");
    assert!(e.len() == 1 && e[0].contains("declares no `acceptance:`"), "{e:?}");
}

#[test]
fn waived_entries_meet_a_criterion_and_unresolved_ones_do_not() {
    let m = fixture();
    let (out, _e, _c) = run(&m, &["show", "PI-ACC-002"]);
    assert!(out.contains("A3 (waived)") && out.contains("The README section moves to PI-ACC-003"), "{out}");
    // An unwaived entry that does not resolve does not meet its criterion (E717 for the entry, E737 for the item).
    edit(&m, "Plan/PI-ACC-002.md", "path: docs/package_page.txt", "path: docs/missing.txt");
    let (out, _e, _c) = run(&m, &["validate"]);
    assert_eq!(with_code(&out, "E717").len(), 1, "{out}");
    let e = with_code(&out, "E737");
    assert!(e.len() == 1 && e[0].contains("A2") && e[0].contains("does not resolve"), "{out}");
}

#[test]
fn a_ref_to_a_planning_item_counts_only_once_that_item_is_done() {
    let m = fixture();
    edit(&m, "Plan/PI-ACC-001.md", "status: in_progress", "status: done");
    let (out, _e, _c) = run(&m, &["validate"]);
    assert!(with_code(&out, "E737").is_empty(), "PI-ACC-002 is done, so A1 is met:\n{out}");
    edit(&m, "Plan/PI-ACC-002.md", "status: done", "status: in_progress");
    let (out, _e, _c) = run(&m, &["validate"]);
    let e = with_code(&out, "E737");
    assert!(e.len() == 1 && e[0].contains("PI-ACC-001") && e[0].contains("PI-ACC-002 is in_progress"), "{out}");
}

#[test]
fn evidence_without_a_criterion_is_allowed_and_silent() {
    let m = fixture();
    // PI-ACC-002's `ref: REQ-ACC-001` names no criterion; nothing is said about it.
    let (out, _e, _c) = run(&m, &["validate", "--hints"]);
    assert!(!out.contains("REQ-ACC-001`") || with_code(&out, "E736").is_empty(), "{out}");
    for c in NEW_CODES {
        assert!(with_code(&out, c).is_empty(), "{c}: {out}");
    }
}

// ── TC-TRS-PLANITEM-007 (REQ-TRS-PLANITEM-017): E737, done, require_before_done ───────────────────────

#[test]
fn a_done_item_with_an_unmet_criterion_raises_one_e737_naming_each() {
    let m = fixture();
    edit(&m, "Plan/PI-ACC-002.md", "  - path: docs/package_page.txt\n    criterion: A2\n", "");
    edit(&m, "Plan/PI-ACC-002.md", "  - ref: TC-ACC-002\n    criterion: A1\n", "");
    edit(&m, "Plan/PI-ACC-002.md", "  - ref: TC-ACC-001\n    criterion: A1\n", "");
    let (out, _e, code) = run(&m, &["validate"]);
    let e = with_code(&out, "E737");
    assert_eq!(e.len(), 1, "one finding per item:\n{out}");
    assert!(e[0].contains("A1") && e[0].contains("Each routing service has an L1 TestCase"), "{e:?}");
    assert!(e[0].contains("A2") && e[0].contains("The package page lists every specification item"), "{e:?}");
    assert!(!e[0].contains("criterion A3"), "A3 is waived, so met: {e:?}");
    assert!(e[0].contains("syscribe set PI-ACC-002 evidence.add") && e[0].contains("criterion="), "{e:?}");
    assert_eq!(code, 1);
    // A single unmet criterion names it in the command.
    let m = fixture();
    edit(&m, "Plan/PI-ACC-002.md", "  - path: docs/package_page.txt\n    criterion: A2\n", "");
    let e = with_code(&run(&m, &["validate"]).0, "E737");
    assert!(e.len() == 1 && e[0].contains("criterion=A2") && e[0].contains("has no evidence"), "{e:?}");
}

#[test]
fn a_composite_is_held_to_its_own_criteria_and_not_to_its_childrens() {
    let m = fixture();
    // PI-ACC-003 (a step) has an unmet criterion; marking the composite done does not report it.
    edit(&m, "Plan/PI-ACC-001.md", "status: in_progress", "status: done");
    let e = with_code(&run(&m, &["validate"]).0, "E737");
    assert!(e.is_empty(), "{e:?}");
    // The composite's own criterion, unmet, is reported although it has children (no roll-up, no exemption).
    edit(&m, "Plan/PI-ACC-001.md", "  - ref: PI-ACC-002\n    criterion: A1\n", "  - ref: PI-ACC-003\n    criterion: A1\n");
    let e = with_code(&run(&m, &["validate"]).0, "E737");
    assert!(e.len() == 1 && e[0].contains("PI-ACC-001") && e[0].contains("PI-ACC-003 is todo"), "{e:?}");
}

#[test]
fn e719_is_unchanged_when_every_criterion_is_waived() {
    let m = fixture();
    write(
        &m,
        "Plan/PI-ACC-004.md",
        "---\ntype: PlanningItem\nid: PI-ACC-004\nname: W\nstatus: done\nparent: PI-ACC-001\nacceptance:\n  - id: A1\n    text: x\nevidence:\n  - path: nowhere.txt\n    criterion: A1\n    rationale: not needed\n---\n\nx\n",
    );
    let (out, _e, _c) = run(&m, &["validate"]);
    assert_eq!(with_code(&out, "E719").len(), 1, "{out}");
    assert!(with_code(&out, "E737").is_empty(), "A1 is met by its waiver:\n{out}");
}

#[test]
fn done_reports_the_acceptance_check() {
    let m = fixture();
    let d = json_of(&m, &["done", "PI-ACC-002", "--json"]);
    let acc = d["checks"].as_array().unwrap().iter().find(|c| c["check"] == "acceptance").unwrap_or_else(|| panic!("{d}")).clone();
    assert_eq!(acc["result"], "pass", "{d}");
    assert!(acc["detail"].as_str().unwrap().contains("all 3 criteria met (A3 waived: The README section moves to PI-ACC-003)"), "{acc}");
    // An item with an unmet criterion fails the check, lists each criterion in `missing`, and the validate
    // check does not count the item's E737 a second time.
    let d = json_of(&m, &["done", "PI-ACC-003", "--json"]);
    let acc = d["checks"].as_array().unwrap().iter().find(|c| c["check"] == "acceptance").unwrap().clone();
    assert_eq!(acc["result"], "fail", "{d}");
    assert!(acc["detail"].as_str().unwrap().contains("A1") && acc["detail"].as_str().unwrap().contains("The README names the routing configuration"), "{acc}");
    let missing: Vec<String> = d["missing"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert!(missing.iter().any(|x| x.starts_with("acceptance: A1")), "{missing:?}");
    let val = d["checks"].as_array().unwrap().iter().find(|c| c["check"] == "validate").unwrap().clone();
    assert!(!val["detail"].as_str().unwrap().contains("E737"), "{val}");
    let (txt, _e, code) = run(&m, &["done", "PI-ACC-003"]);
    assert_eq!(code, 2, "{txt}");
    assert!(txt.contains("acceptance") && txt.contains("MISS"), "{txt}");
}

#[test]
fn require_before_done_refuses_a_done_that_leaves_e737() {
    let m = fixture();
    write(&m, ".syscribe.toml", "[agents]\nrequire_before_done = [\"evidence\"]\n");
    // Proof enough for E719, but A1 is unmet.
    edit(&m, "Plan/PI-ACC-003.md", "    text: \"The README names the routing configuration\"\n", "    text: \"The README names the routing configuration\"\nevidence:\n  - ref: TC-ACC-001\n");
    let before = read(&m, "Plan/PI-ACC-003.md");
    let (out, err, code) = run(&m, &["set", "PI-ACC-003", "status=done", "--by", "agent-1"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("E737") && err.contains("A1"), "{err}");
    assert_eq!(read(&m, "Plan/PI-ACC-003.md"), before, "nothing is written");
    // Attributing the evidence lets it through.
    let (out, err, code) = run(&m, &["set", "PI-ACC-003", "evidence.add", "ref=TC-ACC-001", "criterion=A1", "--by", "agent-1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (out, err, code) = run(&m, &["set", "PI-ACC-003", "status=done", "--by", "agent-1"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn require_before_done_refuses_a_write_that_unmeets_a_criterion_of_a_done_item() {
    let m = fixture();
    write(&m, ".syscribe.toml", "[agents]\nrequire_before_done = [\"evidence\"]\n");
    let before = read(&m, "Plan/PI-ACC-002.md");
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    // Drop the evidence that meets A2; the commit-free `ref: REQ-ACC-001` keeps E719 satisfied.
    let ev = json!([
        {"ref": "TC-ACC-001", "criterion": "A1"},
        {"path": "README.md", "criterion": "A3", "rationale": "The README section moves to PI-ACC-003"},
        {"ref": "REQ-ACC-001"}
    ]);
    let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-ACC-002", "fields": {"evidence": ev}, "dry_run": false}));
    let t = r.to_string();
    assert!(t.contains("E737") && t.contains("A2") && t.contains("require_before_done"), "{r}");
    assert_eq!(read(&m, "Plan/PI-ACC-002.md"), before);
}

// ── TC-TRS-PLANITEM-008 (REQ-TRS-PLANITEM-018): set and the MCP gate ─────────────────────────────────

#[test]
fn acceptance_add_appends_the_next_id_and_refuses_bad_input() {
    let m = fixture();
    let f = "Plan/PI-ACC-002.md";
    let before = read(&m, f);
    let (out, err, code) = run(&m, &["set", "PI-ACC-002", "acceptance.add", "text=The changelog names the release", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(read(&m, f), before, "a dry run writes nothing");
    let (out, err, code) = run(&m, &["set", "PI-ACC-002", "acceptance.add", "text=The changelog names the release"]);
    assert_eq!(code, 0, "{out}{err}");
    let after = read(&m, f);
    assert!(after.contains("    text: \"The README names the routing configuration\"\n  - id: A4\n    text: The changelog names the release\nevidence:"), "{after}");
    // Every byte outside the list is unchanged.
    assert_eq!(after.replace("  - id: A4\n    text: The changelog names the release\n", ""), before);
    // An explicit id, an id in use, an empty text, a non-PlanningItem: refused, nothing written.
    let (_o, err, code) = run(&m, &["set", "PI-ACC-002", "acceptance.add", "id=A9", "text=Nine"]);
    assert_eq!(code, 0, "{err}");
    assert!(read(&m, f).contains("  - id: A9\n    text: Nine\n"));
    let now = read(&m, f);
    for args in [
        vec!["set", "PI-ACC-002", "acceptance.add", "id=A1", "text=again"],
        vec!["set", "PI-ACC-002", "acceptance.add", "id=Q1", "text=bad"],
        vec!["set", "PI-ACC-002", "acceptance.add", "text="],
        vec!["set", "PI-ACC-002", "acceptance.add"],
    ] {
        let (_o, err, code) = run(&m, &args);
        assert_eq!(code, 1, "{args:?}: {err}");
        assert_eq!(read(&m, f), now, "{args:?}");
    }
    let (_o, err, code) = run(&m, &["set", "REQ-ACC-001", "acceptance.add", "text=x"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("PlanningItem"), "{err}");
    // A new id is above every id in use (A10 after A9), so a removed id is never reused.
    run(&m, &["set", "PI-ACC-002", "acceptance.add", "text=Ten"]);
    assert!(read(&m, f).contains("  - id: A10\n    text: Ten\n"));
    let (out, _e, code) = run(&m, &["validate"]);
    assert!(with_code(&out, "E734").is_empty() && with_code(&out, "E735").is_empty(), "{out}");
    // The new criteria have no evidence yet, and the item is done: E737 is what remains.
    assert_eq!(with_code(&out, "E737").len(), 1, "{out}");
    assert_eq!(code, 1);
}

#[test]
fn evidence_add_writes_criterion_and_refuses_an_undefined_id() {
    let m = fixture();
    let f = "Plan/PI-ACC-003.md";
    let before = read(&m, f);
    let (_o, err, code) = run(&m, &["set", "PI-ACC-003", "evidence.add", "ref=TC-ACC-001", "criterion=A5"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("E736") && err.contains("A5") && err.contains("A1"), "{err}");
    assert_eq!(read(&m, f), before);
    let (_o, err, code) = run(&m, &["set", "PI-ACC-003", "evidence.add", "ref=TC-ACC-001", "criterion=A1"]);
    assert_eq!(code, 0, "{err}");
    assert!(read(&m, f).ends_with("evidence:\n  - ref: TC-ACC-001\n    criterion: A1\n---\n\nNot started.\n"), "{}", read(&m, f));
    // Several ids on a new entry: a flow list.
    let m = fixture();
    let (_o, err, code) = run(&m, &["set", "PI-ACC-002", "evidence.add", "ref=PI-ACC-003", "criterion=A1,A2"]);
    assert_eq!(code, 0, "{err}");
    assert!(read(&m, "Plan/PI-ACC-002.md").contains("  - ref: PI-ACC-003\n    criterion: [A1, A2]\n---"), "{}", read(&m, "Plan/PI-ACC-002.md"));
    // Several ids on an existing entry: merged into a flow list.
    let m = fixture();
    let (_o, err, code) = run(&m, &["set", "PI-ACC-002", "evidence.add", "path=docs/package_page.txt", "criterion=A1,A3"]);
    assert_eq!(code, 0, "{err}");
    assert!(read(&m, "Plan/PI-ACC-002.md").contains("  - path: docs/package_page.txt\n    criterion: [A2, A1, A3]\n"), "{}", read(&m, "Plan/PI-ACC-002.md"));
}

#[test]
fn evidence_add_merges_criteria_into_an_existing_entry() {
    let m = fixture();
    let f = "Plan/PI-ACC-002.md";
    let before = read(&m, f);
    // The unattributed `ref: REQ-ACC-001` gains a criterion; nothing else changes.
    let (_o, err, code) = run(&m, &["set", "PI-ACC-002", "evidence.add", "ref=REQ-ACC-001", "criterion=A2"]);
    assert_eq!(code, 0, "{err}");
    let after = read(&m, f);
    assert_eq!(after, before.replace("  - ref: REQ-ACC-001\n", "  - ref: REQ-ACC-001\n    criterion: A2\n"), "{after}");
    // An entry already naming a criterion: the ids are merged into a list, the rationale kept.
    let (_o, err, code) = run(&m, &["set", "PI-ACC-002", "evidence.add", "path=README.md", "criterion=A1", "--dry-run"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(read(&m, f), after, "dry run");
    let (_o, err, code) = run(&m, &["set", "PI-ACC-002", "evidence.add", "path=README.md", "criterion=A1"]);
    assert_eq!(code, 0, "{err}");
    let t = read(&m, f);
    assert!(t.contains("  - path: README.md\n    criterion: [A3, A1]\n    rationale: \"The README section moves to PI-ACC-003\"\n"), "{t}");
    // Naming ids it already has, or no criterion at all: the reported no-op of before.
    for args in [vec!["set", "PI-ACC-002", "evidence.add", "path=README.md", "criterion=A1"], vec!["set", "PI-ACC-002", "evidence.add", "ref=TC-ACC-001"]] {
        let (out, err, code) = run(&m, &args);
        assert_eq!(code, 0, "{err}");
        assert!(format!("{out}{err}").contains("nothing to do"), "{args:?}: {out}{err}");
        assert_eq!(read(&m, f), t);
    }
}

#[test]
fn mcp_lists_the_fields_and_refuses_e734_to_e736() {
    let m = fixture();
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let d = mcp.call_tool("describe_type", json!({"type": "PlanningItem"}));
    let fields = d["fields"].as_array().unwrap();
    let acc = fields.iter().find(|f| f["name"] == "acceptance").unwrap_or_else(|| panic!("{d}"));
    assert!(acc.to_string().contains("A<n>"), "{acc}");
    let ev = fields.iter().find(|f| f["name"] == "evidence").unwrap();
    assert!(ev.to_string().contains("criterion?"), "{ev}");
    let before = read(&m, "Plan/PI-ACC-003.md");
    for fields in [
        json!({"evidence": [{"ref": "TC-ACC-001", "criterion": "A7"}]}),
        json!({"acceptance": [{"id": "A1", "text": "The README names the routing configuration"}, {"id": "A1", "text": "dup"}]}),
        json!({"acceptance": [{"id": "A1", "text": "The README names the routing configuration"}, {"id": "X", "text": "bad"}]}),
    ] {
        let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-ACC-003", "fields": fields, "dry_run": false}));
        let s = r.to_string();
        assert!(s.contains("refused") && (s.contains("E734") || s.contains("E735") || s.contains("E736")), "{fields}: {r}");
        assert_eq!(read(&m, "Plan/PI-ACC-003.md"), before);
    }
    let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-ACC-003", "fields": {"evidence": [{"ref": "TC-ACC-001", "criterion": "A1"}]}, "dry_run": false}));
    assert_ne!(r["isError"], true, "{r}");
    assert!(read(&m, "Plan/PI-ACC-003.md").contains("criterion: A1"));
}

// ── TC-TRS-PLANITEM-009 (REQ-TRS-PLANITEM-019): display and citations ────────────────────────────────

#[test]
fn check_ref_resolves_a_criterion_with_its_state() {
    let m = fixture();
    let (out, _e, code) = run(&m, &["check-ref", "PI-ACC-002#A3"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("PlanningItem acceptance criterion") && out.contains("The README names the routing configuration"), "{out}");
    assert!(out.contains("waived: The README section moves to PI-ACC-003"), "{out}");
    let (out, _e, _c) = run(&m, &["check-ref", "PI-ACC-002#A1"]);
    assert!(out.contains("state     met"), "{out}");
    edit(&m, "Plan/PI-ACC-002.md", "status: done", "status: in_progress");
    let (out, _e, _c) = run(&m, &["check-ref", "PI-ACC-001#A1"]);
    assert!(out.contains("unmet") && out.contains("PI-ACC-002 is in_progress"), "{out}");
    let (out, _e, code) = run(&m, &["check-ref", "PI-ACC-002#A9"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("no acceptance criterion A9"), "{out}");
}

#[test]
fn a_criterion_is_not_a_blocked_by_target() {
    let m = fixture();
    edit(&m, "Plan/PI-ACC-003.md", "status: todo", "status: blocked\nblockedBy: [PI-ACC-002#A1]");
    let (out, _e, _c) = run(&m, &["validate"]);
    assert_eq!(with_code(&out, "E720").len(), 1, "{out}");
}

#[test]
fn show_lists_each_criterion_with_its_state_then_the_unattributed_evidence() {
    let m = fixture();
    let (out, _e, _c) = run(&m, &["show", "PI-ACC-002"]);
    let a1 = out.lines().find(|l| l.contains("**A1 (met)**")).unwrap_or_else(|| panic!("{out}"));
    assert!(a1.contains("ref: TC-ACC-001") && a1.contains("ref: TC-ACC-002"), "{a1}");
    assert!(out.contains("**A2 (met)**") && out.contains("**A3 (waived)**"), "{out}");
    let rest = out.lines().find(|l| l.contains("evidence (no criterion)")).unwrap_or_else(|| panic!("{out}"));
    assert!(rest.contains("ref: REQ-ACC-001") && !rest.contains("TC-ACC-001"), "{rest}");
    let p1 = out.find("**A1 (met)**").unwrap();
    assert!(out.find("evidence (no criterion)").unwrap() > p1);
    let (out, _e, _c) = run(&m, &["show", "PI-ACC-003"]);
    assert!(out.contains("**A1 (unmet)**") && out.contains("has no evidence"), "{out}");
}

#[test]
fn context_states_the_criteria_first() {
    let m = fixture();
    let (out, _e, code) = run(&m, &["context", "PI-ACC-001"]);
    assert_eq!(code, 0, "{out}");
    let a = out.find("## Acceptance").unwrap_or_else(|| panic!("{out}"));
    let r = out.find("## Requirements (achieves)").unwrap_or_else(|| panic!("{out}"));
    assert!(a < r, "{out}");
    assert!(out.contains("**A1** · met"), "{out}");
    let j = json_of(&m, &["context", "PI-ACC-002", "--format", "json"]);
    assert_eq!(j["acceptance"][2]["state"], "waived", "{j}");
    assert_eq!(j["acceptance"][0]["evidence"], json!(["ref: TC-ACC-001", "ref: TC-ACC-002"]), "{j}");
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let c = mcp.call_tool("context", json!({"element": "PI-ACC-001"}));
    assert_eq!(c["acceptance"][0]["id"], "A1", "{c}");
    assert_eq!(c["acceptance"][0]["state"], "met", "{c}");
}

#[test]
fn steps_shows_acceptance_progress_on_each_node() {
    let m = fixture();
    let (out, _e, _c) = run(&m, &["steps", "PI-ACC-001"]);
    assert!(out.lines().any(|l| l.contains("PI-ACC-002") && l.contains("acceptance 3/3")), "{out}");
    assert!(out.lines().any(|l| l.contains("PI-ACC-003") && l.contains("acceptance 0/1")), "{out}");
    let j = json_of(&m, &["steps", "PI-ACC-001", "--json"]);
    assert_eq!(j["tree"]["acceptance"][0]["id"], "A1", "{j}");
    let kid = j["tree"]["children"].as_array().unwrap().iter().find(|c| c["id"] == "PI-ACC-002").unwrap();
    let states: Vec<&str> = kid["acceptance"].as_array().unwrap().iter().map(|a| a["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["met", "met", "waived"], "{kid}");
    assert_eq!(kid["acceptance"][1]["evidence"], json!(["path: docs/package_page.txt"]));
}

#[test]
fn list_json_carries_the_counts() {
    let m = fixture();
    let j = json_of(&m, &["list", "PlanningItem", "--json"]);
    let rows = j.as_array().cloned().unwrap_or_else(|| j["elements"].as_array().cloned().unwrap_or_default());
    let row = |id: &str| rows.iter().find(|r| r["id"] == id).cloned().unwrap_or_else(|| panic!("{j}"));
    assert_eq!(row("PI-ACC-002")["acceptance"], json!({"total": 3, "met": 2, "waived": 1}));
    assert_eq!(row("PI-ACC-003")["acceptance"], json!({"total": 1, "met": 0, "waived": 0}));
}

#[test]
fn next_is_unchanged_by_acceptance() {
    let m = fixture();
    let with = json_of(&m, &["next", "--json", "--limit", "20"]);
    let n = fixture();
    for f in ["Plan/PI-ACC-001.md", "Plan/PI-ACC-002.md", "Plan/PI-ACC-003.md"] {
        let t = read(&n, f);
        let (fm, body) = t[4..].split_once("\n---\n").unwrap();
        let v: serde_yaml::Value = serde_yaml::from_str(fm).unwrap();
        let mut map = v.as_mapping().unwrap().clone();
        map.remove("acceptance");
        if let Some(serde_yaml::Value::Sequence(ev)) = map.get_mut("evidence") {
            for e in ev.iter_mut() {
                if let Some(em) = e.as_mapping_mut() {
                    em.remove("criterion");
                }
            }
        }
        write(&n, f, &format!("---\n{}---\n{body}", serde_yaml::to_string(&map).unwrap()));
    }
    let without = json_of(&n, &["next", "--json", "--limit", "20"]);
    let ids = |v: &Value| v["candidates"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect::<Vec<_>>();
    assert_eq!(ids(&with), ids(&without));
    assert_eq!(with["skipped"], without["skipped"]);
}

// ── TC-TRS-PLANITEM-010 (REQ-TRS-PLANITEM-020): an agent adds, a person removes or rewords ───────────

fn with_policy() -> PathBuf {
    let m = fixture();
    write(&m, ".syscribe.toml", "[agents]\nactors = [\"bot-*\"]\n");
    m
}

#[test]
fn an_agent_write_that_removes_or_rewords_a_criterion_is_refused() {
    let m = with_policy();
    let f = "Plan/PI-ACC-002.md";
    let before = read(&m, f);
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let crit = |id: &str, t: &str| json!({"id": id, "text": t});
    let a1 = "Each routing service has an L1 TestCase";
    let a2 = "The package page lists every specification item";
    let a3 = "The README names the routing configuration";
    for (what, acceptance) in [
        ("removed", json!([crit("A1", a1), crit("A2", a2)])),
        ("reworded", json!([crit("A1", a1), crit("A2", "The package page lists some items"), crit("A3", a3)])),
    ] {
        let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-ACC-002", "fields": {"acceptance": acceptance}, "dry_run": false}));
        let s = r.to_string();
        assert!(s.contains(what) && s.contains("a person removes or rewords a criterion") && s.contains("question.add"), "{what}: {r}");
        assert_eq!(read(&m, f), before, "{what}: nothing written");
        // Refused under a dry run too.
        let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-ACC-002", "fields": {"acceptance": acceptance}}));
        assert!(r.to_string().contains(what), "{r}");
    }
    // Adding one and reordering are free.
    let r = mcp.call_tool_raw(
        "update_element",
        json!({"ref": "PI-ACC-002", "fields": {"acceptance": [crit("A3", a3), crit("A1", a1), crit("A2", a2), crit("A4", "The changelog names it")]}, "dry_run": false}),
    );
    assert!(!r.to_string().contains("person removes"), "{r}");
    assert!(read(&m, f).contains("A4"), "{r}");
}

#[test]
fn an_agent_may_add_criteria_and_move_the_item() {
    let m = with_policy();
    let (out, err, code) = run(&m, &["set", "PI-ACC-003", "acceptance.add", "text=The changelog names it", "--by", "bot-1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (out, err, code) = run(&m, &["move", "Plan::PI-ACC-003", "Plan::Moved::PI-ACC-003", "--by", "bot-1"]);
    assert_eq!(code, 0, "{out}{err}");
    let (out, _e, _c) = run(&m, &["show", "PI-ACC-003"]);
    assert!(out.contains("**A2 (unmet)**"), "{out}");
}

#[test]
fn without_the_policy_an_agent_may_edit_the_list() {
    let m = fixture();
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let r = mcp.call_tool_raw(
        "update_element",
        json!({"ref": "PI-ACC-003", "fields": {"acceptance": [{"id": "A1", "text": "Reworded"}]}, "dry_run": false}),
    );
    assert!(!r.to_string().contains("person removes"), "{r}");
    assert!(read(&m, "Plan/PI-ACC-003.md").contains("Reworded"));
}
