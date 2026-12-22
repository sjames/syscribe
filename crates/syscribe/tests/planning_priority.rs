//! GH #622 (`ADR-SYS-PLANITEM-002`, `REQ-TRS-PLANITEM-011..014`): a PlanningItem's `priority:`, the
//! effective priority it inherits from the open work that waits on it, and `next` ordered by it.
//!
//! The fixture `tests/fixtures/priority/model` holds the ADR's worked example (an urgent bug blocked by a
//! low composite with one open step) beside items at each level, an unmet ADR blocker, a cited question,
//! a met blocker and a done waiter.

mod common;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn fixture() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let base = std::env::temp_dir().join(format!("syscribe-prio-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let dst = base.join("model");
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/priority/model"), &dst);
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

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

fn pi(root: &Path, id: &str, status: &str, extra: &str) {
    write(root, &format!("Plan/{id}.md"), &format!("---\ntype: PlanningItem\nid: {id}\nname: {id}\nstatus: {status}\n{extra}---\n\n{id}\n"));
}

fn ids(list: &Value) -> Vec<String> {
    list.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_string()).collect()
}

fn find<'a>(list: &'a Value, id: &str) -> &'a Value {
    list.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("{id} not in {list}"))
}

// ── REQ-TRS-PLANITEM-011: the field, E729, type-specific key, set, MCP, discoverability ───────────

#[test]
fn priority_is_checked_on_a_planning_item_and_keeps_its_meaning_elsewhere() {
    let m = fixture();
    let (out, err, code) = run(&m, &["validate"]);
    assert_eq!(code, 0, "the fixture validates: {out}{err}");
    assert!(!out.contains("W047"), "priority: on a PlanningItem is a schema field: {out}");
    assert!(!out.contains("E729"), "{out}");

    pi(&m, "PI-BAD-001", "todo", "priority: normal\nachieves: [REQ-PRI-001]\n");
    pi(&m, "PI-BAD-002", "todo", "priority: 1\nachieves: [REQ-PRI-001]\n");
    pi(&m, "PI-BAD-003", "todo", "priority: P0\nachieves: [REQ-PRI-001]\n");
    // On a Requirement the key stays unknown (W047); on a software Part it stays the integer priority.
    write(&m, "Req/REQ-PRI-003.md", "---\ntype: Requirement\nid: REQ-PRI-003\nname: R\nstatus: draft\nreqDomain: software\nreqClass: system\npriority: high\n---\n\nThe tool shall do it within 1 s.\n");
    write(&m, "Sw/Task.md", "---\ntype: PartDef\nname: Task\ndomain: software\npriority: 5\n---\n\nA task.\n");
    let (out, _, code) = run(&m, &["validate"]);
    assert_eq!(code, 1, "{out}");
    let line = |file: &str| out.lines().filter(|l| l.contains(file) && l.contains("E729")).collect::<Vec<_>>().join("\n");
    let bad1 = line("PI-BAD-001");
    assert!(bad1.contains("'normal'") && bad1.contains("urgent, high, medium, low") && bad1.contains("did you mean 'medium'"), "{out}");
    assert!(!line("PI-BAD-002").is_empty(), "an integer is not a PlanningItem priority: {out}");
    assert!(line("PI-BAD-003").contains("did you mean 'urgent'"), "{out}");
    assert!(out.lines().any(|l| l.contains("REQ-PRI-003") && l.contains("W047") && l.contains("priority")), "{out}");
    assert!(!out.lines().any(|l| l.contains("Task.md") && (l.contains("W047") || l.contains("E691"))), "{out}");
}

#[test]
fn set_writes_a_priority_and_refuses_a_bad_one() {
    let m = fixture();
    let file = m.join("Plan/PI-REL-004.md");
    let (out, err, code) = run(&m, &["set", "PI-REL-004", "priority=urgent"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("priority: urgent") && !text.contains("priority: medium"), "{text}");
    let (out, err, code) = run(&m, &["set", "PI-REL-004", "priority=normal"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("E729") && err.contains("medium"), "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "nothing is written");
}

#[test]
fn mcp_lists_the_field_and_refuses_a_bad_priority() {
    let m = fixture();
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let d = mcp.call_tool("describe_type", json!({"type": "PlanningItem"}));
    let f = d["fields"].as_array().unwrap().iter().find(|f| f["name"] == "priority").unwrap_or_else(|| panic!("{d}"));
    assert_eq!(f["enum"], json!(["urgent", "high", "medium", "low"]), "{f}");
    let before = std::fs::read_to_string(m.join("Plan/PI-REL-004.md")).unwrap();
    let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-REL-004", "fields": {"priority": "normal"}, "dry_run": false}));
    assert!(r.to_string().contains("E729"), "{r}");
    assert!(r.to_string().contains("refused"), "a bad priority is refused, not only reported: {r}");
    assert_eq!(std::fs::read_to_string(m.join("Plan/PI-REL-004.md")).unwrap(), before);
    let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-REL-004", "fields": {"priority": "high"}, "dry_run": false}));
    assert_ne!(r["isError"], true, "{r}");
    assert!(std::fs::read_to_string(m.join("Plan/PI-REL-004.md")).unwrap().contains("priority: high"));
}

#[test]
fn priority_is_discoverable() {
    let (t, code) = run_bare(&["template", "PlanningItem"]);
    assert_eq!(code, 0, "{t}");
    assert!(t.contains("# priority: urgent | high | medium | low"), "{t}");
    let (e, code) = run_bare(&["explain", "E729"]);
    assert_eq!(code, 0, "{e}");
    assert!(e.contains("urgent") && e.contains("medium") && e.contains("E691"), "{e}");
    let (h, _) = run_bare(&["help", "PlanningItem"]);
    assert!(h.contains("priority"), "{h}");
    let (s, _) = run_bare(&["help", "--search", "priority"]);
    assert!(s.contains("PlanningItem") || s.contains("next"), "{s}");
    let (tasks, _) = run_bare(&["help", "tasks"]);
    assert!(tasks.contains("pressing"), "{tasks}");
    let (n, _) = run_bare(&["help", "next"]);
    assert!(n.contains("priority"), "{n}");
}

// ── REQ-TRS-PLANITEM-012: the effective priority ────────────────────────────────────────────────

#[test]
fn effective_priority_is_inherited_from_open_waiters_and_never_written() {
    let m = fixture();
    let before = common::dir_hash(&m);
    let v = json_of(&m, &["next", "--json", "--limit", "50"]);
    assert_eq!(common::dir_hash(&m), before, "next writes nothing");
    let all: Vec<Value> = v["candidates"].as_array().unwrap().iter().chain(v["skipped"].as_array().unwrap()).cloned().collect();
    let all = Value::Array(all);
    let eff = |id: &str| {
        let x = find(&all, id);
        (x["priority"].clone(), x["effectivePriority"].clone(), x["raisedBy"].clone(), x["raisedVia"].clone())
    };
    // The ADR's worked example: blockedBy, then parent → open child.
    assert_eq!(eff("PI-REL-008"), (Value::Null, json!("urgent"), json!("PI-REL-012"), json!(["PI-REL-012", "PI-REL-007"])));
    assert_eq!(eff("PI-REL-007"), (json!("low"), json!("urgent"), json!("PI-REL-012"), json!(["PI-REL-012"])));
    assert_eq!(eff("PI-REL-012"), (json!("urgent"), json!("urgent"), Value::Null, Value::Null));
    // An unmet ADR blocker raises the open item that achieves it.
    assert_eq!(eff("PI-ADR-002"), (Value::Null, json!("high"), json!("PI-ADR-001"), json!(["PI-ADR-001"])));
    // A cited question raises nothing; a met blocker raises nothing; a done waiter raises nothing.
    assert_eq!(eff("PI-QST-002"), (json!("low"), json!("low"), Value::Null, Value::Null));
    assert_eq!(eff("PI-DONE-002"), (Value::Null, json!("medium"), Value::Null, Value::Null));
    // Never lower than the own priority: urgent stays urgent though nothing waits on it.
    assert_eq!(eff("PI-MET-001"), (json!("urgent"), json!("urgent"), Value::Null, Value::Null));
    // Absent and medium are both medium, and not "raised".
    assert_eq!(eff("PI-REL-004"), (json!("medium"), json!("medium"), Value::Null, Value::Null));

    // Done, the waiter no longer raises anything, and no file was edited for it.
    let f = m.join("Plan/PI-REL-012.md");
    let t = std::fs::read_to_string(&f).unwrap().replace("status: blocked", "status: done\nevidence:\n  - ref: TC-PRI-001");
    std::fs::write(&f, t).unwrap();
    let v = json_of(&m, &["next", "--json", "--limit", "50"]);
    let c = find(&v["candidates"], "PI-REL-008");
    assert_eq!((c["effectivePriority"].clone(), c["raisedBy"].clone(), c["raisedVia"].clone()), (json!("medium"), Value::Null, Value::Null), "{c}");
}

#[test]
fn a_cycle_is_harmless_and_the_nearest_origin_wins_ties_by_id() {
    let m = fixture();
    // A blockedBy cycle (E721) holding urgent work.
    pi(&m, "PI-CYC-001", "blocked", "priority: urgent\nachieves: [REQ-PRI-001]\nblockedBy: [PI-CYC-002]\n");
    pi(&m, "PI-CYC-002", "blocked", "priority: low\nachieves: [REQ-PRI-001]\nblockedBy: [PI-CYC-001]\n");
    // Two high waiters at one edge and one urgent further away: the urgent one is the origin.
    pi(&m, "PI-TIE-001", "todo", "achieves: [REQ-PRI-001]\n");
    pi(&m, "PI-TIE-003", "blocked", "priority: high\nachieves: [REQ-PRI-001]\nblockedBy: [PI-TIE-001]\n");
    pi(&m, "PI-TIE-002", "blocked", "priority: high\nachieves: [REQ-PRI-001]\nblockedBy: [PI-TIE-001]\n");
    pi(&m, "PI-TIE-004", "todo", "achieves: [REQ-PRI-001]\n");
    pi(&m, "PI-TIE-006", "blocked", "priority: urgent\nachieves: [REQ-PRI-001]\nblockedBy: [PI-TIE-005]\n");
    pi(&m, "PI-TIE-005", "blocked", "achieves: [REQ-PRI-001]\nblockedBy: [PI-TIE-004]\n");
    pi(&m, "PI-TIE-007", "blocked", "priority: urgent\nachieves: [REQ-PRI-001]\nblockedBy: [PI-TIE-004]\n");
    let v = json_of(&m, &["next", "--json", "--limit", "50"]);
    let all = Value::Array(v["candidates"].as_array().unwrap().iter().chain(v["skipped"].as_array().unwrap()).cloned().collect());
    let c2 = find(&all, "PI-CYC-002");
    assert_eq!((c2["effectivePriority"].clone(), c2["raisedBy"].clone()), (json!("urgent"), json!("PI-CYC-001")), "{c2}");
    let c1 = find(&all, "PI-CYC-001");
    assert_eq!((c1["effectivePriority"].clone(), c1["raisedBy"].clone()), (json!("urgent"), Value::Null), "{c1}");
    let t1 = find(&all, "PI-TIE-001");
    assert_eq!((t1["effectivePriority"].clone(), t1["raisedBy"].clone(), t1["raisedVia"].clone()), (json!("high"), json!("PI-TIE-002"), json!(["PI-TIE-002"])), "{t1}");
    // PI-TIE-004: urgent from PI-TIE-007 (one edge) rather than PI-TIE-006 (two edges).
    let t4 = find(&all, "PI-TIE-004");
    assert_eq!((t4["effectivePriority"].clone(), t4["raisedBy"].clone(), t4["raisedVia"].clone()), (json!("urgent"), json!("PI-TIE-007"), json!(["PI-TIE-007"])), "{t4}");
    let t5 = find(&all, "PI-TIE-005");
    assert_eq!(t5["raisedVia"], json!(["PI-TIE-006"]), "{t5}");
}

// ── REQ-TRS-PLANITEM-013 / REQ-TRS-NEXT-001: next and next_item order ───────────────────────────

#[test]
fn next_offers_the_most_pressing_item_first() {
    let m = fixture();
    let (out, err, code) = run(&m, &["next", "--json", "--limit", "50"]);
    assert_eq!(code, 0, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    // urgent, high, medium (resumable first), low; within a level, today's resumable-then-id order.
    assert_eq!(
        ids(&v["candidates"]),
        ["PI-MET-001", "PI-REL-008", "PI-ADR-002", "PI-REL-001", "PI-REL-002", "PI-DONE-002", "PI-REL-004", "PI-QST-002", "PI-REL-003"],
        "{v}"
    );
    assert_eq!(v["next"]["id"], "PI-MET-001");
    // The candidate set is unchanged: blocked and composite items stay out, whatever their priority.
    for id in ["PI-REL-012", "PI-REL-007", "PI-ADR-001", "PI-QST-001"] {
        assert!(!ids(&v["candidates"]).contains(&id.to_string()), "{id} must not be offered: {v}");
        assert!(ids(&v["skipped"]).contains(&id.to_string()), "{id} is listed as skipped: {v}");
    }
    let c = find(&v["candidates"], "PI-REL-008");
    assert_eq!(c["kind"], "work");
    assert_eq!(c["raisedVia"], json!(["PI-REL-012", "PI-REL-007"]));

    let (text, _, code) = run(&m, &["next", "--limit", "50"]);
    assert_eq!(code, 0, "{text}");
    let line = text.lines().find(|l| l.contains("PI-REL-008")).unwrap();
    assert!(line.contains("urgent") && line.contains("raised by PI-REL-012"), "{text}");
    let line = text.lines().find(|l| l.contains("PI-REL-001 ")).unwrap();
    assert!(line.contains("high") && !line.contains("raised by"), "{text}");
}

#[test]
fn without_any_priority_the_order_is_unchanged() {
    let m = fixture();
    for e in std::fs::read_dir(m.join("Plan")).unwrap() {
        let p = e.unwrap().path();
        let t = std::fs::read_to_string(&p).unwrap();
        let t: String = t.lines().filter(|l| !l.starts_with("priority:")).map(|l| format!("{l}\n")).collect();
        std::fs::write(&p, t).unwrap();
    }
    let v = json_of(&m, &["next", "--json", "--limit", "50"]);
    // Resumable first, then id — exactly REQ-TRS-NEXT-001's order.
    assert_eq!(ids(&v["candidates"]), ["PI-REL-002", "PI-ADR-002", "PI-DONE-002", "PI-MET-001", "PI-QST-002", "PI-REL-001", "PI-REL-003", "PI-REL-004", "PI-REL-008"], "{v}");
    for c in v["candidates"].as_array().unwrap() {
        assert_eq!((c["effectivePriority"].clone(), c["raisedBy"].clone()), (json!("medium"), Value::Null), "{c}");
    }
}

#[test]
fn next_item_carries_the_priority_and_gains_no_parameter() {
    let m = fixture();
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let n = mcp.call_tool("next_item", json!({"limit": 50}));
    assert_eq!(n["next"]["id"], "PI-MET-001", "{n}");
    let c = find(&n["candidates"], "PI-REL-008");
    assert_eq!((c["priority"].clone(), c["effectivePriority"].clone(), c["raisedBy"].clone()), (Value::Null, json!("urgent"), json!("PI-REL-012")), "{c}");
    let s = find(&n["skipped"], "PI-REL-007");
    assert_eq!((s["priority"].clone(), s["effectivePriority"].clone()), (json!("low"), json!("urgent")), "{s}");
    let tools = mcp.tools_list();
    let t = tools["tools"].as_array().unwrap().iter().find(|t| t["name"] == "next_item");
    if let Some(t) = t {
        let props: Vec<&String> = t["inputSchema"]["properties"].as_object().map(|o| o.keys().collect()).unwrap_or_default();
        assert!(props.iter().all(|p| p.as_str() == "limit"), "next_item gains no parameter: {props:?}");
    }
}

// ── REQ-TRS-PLANITEM-014: list, steps, show, context ────────────────────────────────────────────

#[test]
fn list_filters_on_the_own_priority() {
    let m = fixture();
    let v = json_of(&m, &["list", "PlanningItem", "--priority", "medium", "--json"]);
    let got = ids(&v);
    // medium matches an absent priority too, done items included (the filter is on what is written).
    for id in ["PI-REL-004", "PI-REL-002", "PI-REL-008", "PI-ADR-002", "PI-DONE-002", "PI-MET-002"] {
        assert!(got.contains(&id.to_string()), "{id}: {got:?}");
    }
    assert!(!got.contains(&"PI-REL-001".to_string()) && !got.contains(&"PI-REL-007".to_string()), "{got:?}");
    // The own priority, not the effective one: PI-REL-008 is effectively urgent but matches medium.
    let r8 = find(&v, "PI-REL-008");
    assert_eq!((r8["priority"].clone(), r8["effectivePriority"].clone()), (Value::Null, json!("urgent")), "{r8}");
    let v = json_of(&m, &["list", "PlanningItem", "--priority", "urgent,high", "--json"]);
    let mut got = ids(&v);
    got.sort();
    assert_eq!(got, ["PI-ADR-001", "PI-DONE-001", "PI-MET-001", "PI-QST-001", "PI-REL-001", "PI-REL-012"]);
    let (out, err, code) = run(&m, &["list", "PlanningItem", "--priority", "normal"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("urgent, high, medium, low"), "{err}");
}

#[test]
fn steps_show_and_context_display_it() {
    let m = fixture();
    let (out, err, code) = run(&m, &["steps", "PI-REL-007"]);
    assert_eq!(code, 0, "{out}{err}");
    let root = out.lines().find(|l| l.starts_with("PI-REL-007  ")).unwrap();
    assert!(root.contains("[urgent, raised by PI-REL-012]"), "{out}");
    let step = out.lines().find(|l| l.contains("PI-REL-008")).unwrap();
    assert!(step.contains("[urgent, raised by PI-REL-012]"), "{out}");
    let v = json_of(&m, &["steps", "PI-REL-007", "--json"]);
    let tree = &v["tree"];
    assert_eq!((tree["priority"].clone(), tree["effectivePriority"].clone(), tree["raisedBy"].clone()), (json!("low"), json!("urgent"), json!("PI-REL-012")), "{v}");
    let (out, _, _) = run(&m, &["steps", "PI-REL-001"]);
    assert!(out.lines().find(|l| l.starts_with("PI-REL-001  ")).unwrap().contains("[high]"), "{out}");
    let (out, _, _) = run(&m, &["steps", "PI-REL-004"]);
    assert!(!out.contains("[medium"), "medium is not marked: {out}");

    let (out, _, code) = run(&m, &["show", "PI-REL-008"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("| **priority** | medium (not set) |"), "{out}");
    assert!(out.contains("| **effectivePriority** | urgent (raised by PI-REL-012 via PI-REL-012, PI-REL-007) |"), "{out}");
    let (out, _, _) = run(&m, &["show", "PI-REL-001"]);
    assert!(out.contains("| **priority** | high |") && out.contains("| **effectivePriority** | high |"), "{out}");

    let (out, _, code) = run(&m, &["context", "PI-REL-008"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("priority") && out.contains("effective urgent") && out.contains("raised by PI-REL-012"), "{out}");
    let v = json_of(&m, &["context", "PI-REL-008", "--format", "json"]);
    let p = v["planning"].as_array().unwrap().iter().find(|p| p["role"] == "priority").unwrap_or_else(|| panic!("{v}"));
    assert_eq!((p["priority"].clone(), p["effectivePriority"].clone(), p["raisedBy"].clone()), (Value::Null, json!("urgent"), json!("PI-REL-012")), "{p}");
}
