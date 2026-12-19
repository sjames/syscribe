//! GH #485 (`REQ-TRS-NEXT-001`, `REQ-TRS-DONE-001`): `syscribe next` and `syscribe done <PI>`.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct M {
    root: PathBuf,
}

impl M {
    fn new(toml: &str) -> M {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-nd-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
        std::fs::create_dir_all(&root).unwrap();
        let m = M { root };
        m.w("_index.md", "---\ntype: Package\nname: Root\n---\n");
        m.w("Req/REQ-TST-001.md", "---\ntype: Requirement\nid: REQ-TST-001\nname: R\nstatus: draft\nreqDomain: software\nreqClass: system\n---\nThe tool shall do it.\n");
        m.w("Test/TC-TST-001.md", "---\nid: TC-TST-001\ntype: TestCase\ntestLevel: L3\nstatus: active\nname: T\nverifies:\n  - REQ-TST-001\n---\n\n```gherkin\nFeature: F\n  Scenario: S\n    Given a\n    When b\n    Then c\n```\n");
        if !toml.is_empty() {
            m.w(".syscribe.toml", toml);
        }
        m
    }
    fn pi(&self, id: &str, extra: &str) {
        self.w(&format!("Plan/{id}.md"), &format!("---\ntype: PlanningItem\nid: {id}\nname: {id}\nitemType: task\n{extra}---\n"));
    }
    fn w(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    }
    fn json(&self, args: &[&str]) -> (serde_json::Value, i32) {
        let (out, code) = self.run(args);
        (serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}")), code)
    }
}

fn board() -> M {
    // A lease long enough that PI-TST-003's dated claim still holds (GH #485: claims expire after claim_ttl).
    let m = M::new("[agents]\nclaim_ttl = \"36500d\"\n");
    m.pi("PI-TST-001", "status: todo\nachieves: [REQ-TST-001]\n");
    m.pi("PI-TST-002", "status: in_progress\nachieves: [REQ-TST-001]\n");
    m.pi("PI-TST-003", "status: todo\nachieves: [REQ-TST-001]\nclaimedBy: agent-x\nclaimedAt: 2026-11-17T00:00:00Z\n");
    m.pi("PI-TST-004", "status: todo\nachieves: [REQ-TST-001]\nblockedBy: [PI-TST-005]\n");
    m.pi("PI-TST-005", "status: todo\nachieves: [REQ-TST-001]\n");
    m.pi("PI-TST-006", "status: todo\nachieves: [REQ-TST-001]\n");
    m.pi("PI-TST-007", "status: todo\nparent: PI-TST-006\n");
    m.pi("PI-TST-008", "status: todo\nachieves: [REQ-TST-001]\nquestions:\n  - { id: Q1, text: \"Which?\", status: open, answerBy: human }\n");
    m.pi("PI-TST-009", "status: todo\nachieves: [REQ-TST-001]\nquestions:\n  - { id: Q1, text: \"Which?\", status: open, answerBy: any }\n");
    m.pi("PI-TST-010", "status: done\nachieves: [REQ-TST-001]\nevidence:\n  - { ref: TC-TST-001 }\n");
    m
}

#[test]
fn next_offers_unblocked_unclaimed_leaves_resumable_first() {
    let (v, code) = board().json(&["next", "--json", "--limit", "20"]);
    assert_eq!(code, 0);
    let ids: Vec<&str> = v["candidates"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    // The unclaimed in_progress item first; then by id. PI-TST-004 waits on PI-TST-005.
    assert_eq!(ids, ["PI-TST-002", "PI-TST-001", "PI-TST-005", "PI-TST-007", "PI-TST-009"], "{v}");
    assert_eq!(v["next"]["id"], "PI-TST-002");
    let skipped = |id: &str| v["skipped"].as_array().unwrap().iter().find(|s| s["id"] == id).map(|s| s["reason"].as_str().unwrap().to_string()).unwrap_or_default();
    assert!(skipped("PI-TST-003").contains("claimed by agent-x"));
    assert!(skipped("PI-TST-004").contains("blocked by PI-TST-005 (todo)"));
    assert!(skipped("PI-TST-006").contains("composite"));
    assert!(skipped("PI-TST-008").contains("waiting on a person") && skipped("PI-TST-008").contains("PI-TST-008#Q1"));
    assert!(v["skipped"].as_array().unwrap().iter().all(|s| s["id"] != "PI-TST-010"), "a done item is not listed");
}

#[test]
fn next_reports_hazards_and_exits_2_when_nothing_is_offered() {
    let m = board();
    let (v, _) = m.json(&["next", "--json", "--limit", "20"]);
    let hz = |id: &str| v["candidates"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap()["hazards"].to_string();
    assert!(hz("PI-TST-001").contains("overlaps active PI-TST-002") && hz("PI-TST-001").contains("W311"), "{}", hz("PI-TST-001"));
    assert!(hz("PI-TST-009").contains("PI-TST-009#Q1"), "{}", hz("PI-TST-009"));
    let empty = M::new("");
    empty.pi("PI-EMP-001", "status: done\nachieves: [REQ-TST-001]\nevidence:\n  - { ref: TC-TST-001 }\n");
    let (out, code) = empty.run(&["next"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("Nothing to take"), "{out}");
    let (_, code) = empty.run(&["next", "--bogus"]);
    assert_eq!(code, 1);
}

#[test]
fn done_names_exactly_what_is_missing() {
    let m = M::new("");
    m.pi("PI-DNE-001", "status: in_progress\nachieves: [REQ-TST-001]\nquestions:\n  - { id: Q1, text: \"Which?\", status: open }\nblockedBy: [PI-DNE-002]\n");
    m.pi("PI-DNE-002", "status: todo\nachieves: [REQ-TST-001]\n");
    let (v, code) = m.json(&["done", "PI-DNE-001", "--json"]);
    assert_eq!(code, 2);
    assert_eq!(v["ready"], false);
    let result = |c: &str| v["checks"].as_array().unwrap().iter().find(|x| x["check"] == c).unwrap()["result"].as_str().unwrap().to_string();
    assert_eq!(result("questions"), "fail");
    assert_eq!(result("blockers"), "fail");
    assert_eq!(result("evidence"), "fail");
    let missing = v["missing"].to_string();
    assert!(missing.contains("PI-DNE-001#Q1") && missing.contains("PI-DNE-002") && missing.contains("E719"), "{missing}");
    // The evidence failure is not counted a second time under validate.
    assert_eq!(result("validate"), "pass");
}

#[test]
fn done_passes_when_everything_holds_and_never_writes() {
    let m = M::new("");
    m.pi("PI-DNE-001", "status: in_progress\nachieves: [REQ-TST-001]\nevidence:\n  - { ref: TC-TST-001 }\n");
    let before = std::fs::read_to_string(m.root.join("Plan/PI-DNE-001.md")).unwrap();
    let (out, code) = m.run(&["done", "PI-DNE-001"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("ready to be done") && out.contains("status=done"), "{out}");
    assert_eq!(before, std::fs::read_to_string(m.root.join("Plan/PI-DNE-001.md")).unwrap());
    let (v, code) = m.json(&["done", "PI-DNE-001", "--json"]);
    assert_eq!((v["ready"].clone(), v["needsPerson"].clone(), code), (serde_json::json!(true), serde_json::json!(false), 0), "{v}");
}

#[test]
fn done_judges_a_composite_by_its_steps() {
    let m = M::new("");
    m.pi("PI-DNE-001", "status: in_progress\nachieves: [REQ-TST-001]\nevidence:\n  - { ref: TC-TST-001 }\n");
    m.pi("PI-DNE-002", "status: todo\nparent: PI-DNE-001\n");
    let (v, code) = m.json(&["done", "PI-DNE-001", "--json"]);
    assert_eq!(code, 2);
    assert!(v["missing"].to_string().contains("steps: 1 step(s) not done: PI-DNE-002"), "{v}");
}

#[test]
fn done_reports_a_handoff_when_the_policy_reserves_done_for_a_person() {
    let m = M::new("[agents]\nhuman_only_status = { PlanningItem = [\"done\"] }\n");
    m.pi("PI-DNE-001", "status: in_progress\nachieves: [REQ-TST-001]\nevidence:\n  - { ref: TC-TST-001 }\n");
    let (v, code) = m.json(&["--by", "agent-7", "done", "PI-DNE-001", "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!((v["ready"].clone(), v["needsPerson"].clone()), (serde_json::json!(true), serde_json::json!(true)), "{v}");
    let (out, _) = m.run(&["--by", "agent-7", "done", "PI-DNE-001"]);
    assert!(out.contains("a person sets `status: done`"), "{out}");
    // A person is not handed off.
    let (v, _) = m.json(&["--as-human", "done", "PI-DNE-001", "--json"]);
    assert_eq!(v["needsPerson"], false, "{v}");
}

#[test]
fn done_rejects_an_unknown_item_and_a_non_planning_item() {
    let m = M::new("");
    for r in ["NOPE", "REQ-TST-001"] {
        let (out, code) = m.run(&["done", r]);
        assert_eq!(code, 1, "{r}: {out}");
        assert!(out.contains("is not a PlanningItem"), "{r}: {out}");
    }
    let (_, code) = m.run(&["done"]);
    assert_eq!(code, 1);
}

/// TC-TRS-PIBQ-001 (GH #595): a `blockedBy:` entry may cite a question. The item waits (`next` skips it, `steps`
/// shows the question open) until the question is answered or deferred, when it is met silently. A cited question
/// never raises `W308`, open or settled; a question the item does not have is `E720`.
#[test]
fn blocked_by_a_question_waits_for_its_answer() {
    let m = M::new("");
    let goal = |status: &str| {
        format!("status: todo\nachieves: [REQ-TST-001]\nquestions:\n  - {{ id: Q1, text: \"Approve the plan?\", status: {status}{} }}\n", if status == "answered" { ", answer: \"yes\"" } else { "" })
    };
    m.pi("PI-BQ-001", &goal("open"));
    m.pi("PI-BQ-002", "status: todo\nparent: PI-BQ-001\nblockedBy: [PI-BQ-001#Q1]\n");
    m.pi("PI-BQ-003", "status: todo\nparent: PI-BQ-001\nblockedBy: [PI-BQ-001#Q7]\n");

    let (out, _) = m.run(&["validate"]);
    assert!(!out.contains("PI-BQ-001#Q1'"), "a cited question resolves: {out}");
    assert!(out.contains("E720") && out.contains("PI-BQ-001#Q7") && out.contains("has no question Q7"), "{out}");
    assert!(!out.contains("W308"), "an open question on a todo item is the intended wait: {out}");

    let (v, _) = m.json(&["next", "--json", "--limit", "20"]);
    let skipped = |v: &serde_json::Value, id: &str| v["skipped"].as_array().unwrap().iter().find(|s| s["id"] == id).map(|s| s["reason"].as_str().unwrap().to_string()).unwrap_or_default();
    assert!(skipped(&v, "PI-BQ-002").contains("blocked by PI-BQ-001#Q1 (open question)"), "{v}");
    let (steps, _) = m.run(&["steps", "PI-BQ-001"]);
    assert!(steps.contains("blocked by PI-BQ-001#Q1 (open)"), "{steps}");

    // Answered or deferred: the item is offered and the entry is met silently (no W308).
    for settled in ["answered", "deferred"] {
        m.pi("PI-BQ-001", &goal(settled));
        let (v, _) = m.json(&["next", "--json", "--limit", "20"]);
        assert!(v["candidates"].as_array().unwrap().iter().any(|c| c["id"] == "PI-BQ-002"), "{settled}: {v}");
        let (out, _) = m.run(&["validate"]);
        assert!(!out.contains("W308"), "{settled}: {out}");
    }
}

/// TC-TRS-NEXT-003 (GH #604, REQ-TRS-NEXT-002): a composite whose steps are all done is offered as work to close
/// (`kind: "close"`), not skipped as "work its 0 open step(s)"; a composite with open steps is still skipped, and
/// every candidate and skip carries a machine-readable `kind`.
#[test]
fn next_offers_a_composite_whose_steps_are_all_done_as_work_to_close() {
    let m = M::new("[agents]\nclaim_ttl = \"36500d\"\n");
    m.pi("PI-CMP-001", "status: todo\nachieves: [REQ-TST-001]\n");
    m.pi("PI-CMP-002", "status: done\nparent: PI-CMP-001\nevidence:\n  - { ref: TC-TST-001 }\n");
    m.pi("PI-CMP-003", "status: done\nparent: PI-CMP-001\nevidence:\n  - { ref: TC-TST-001 }\n");
    m.pi("PI-CMP-010", "status: todo\nachieves: [REQ-TST-001]\n");
    m.pi("PI-CMP-011", "status: done\nparent: PI-CMP-010\nevidence:\n  - { ref: TC-TST-001 }\n");
    m.pi("PI-CMP-012", "status: todo\nparent: PI-CMP-010\n");
    m.pi("PI-CMP-020", "status: todo\nachieves: [REQ-TST-001]\nclaimedBy: agent-x\nclaimedAt: 2026-11-17T00:00:00Z\n");

    let (v, code) = m.json(&["next", "--json", "--limit", "20"]);
    assert_eq!(code, 0, "{v}");
    let cand = |id: &str| v["candidates"].as_array().unwrap().iter().find(|c| c["id"] == id).cloned();
    let skip = |id: &str| v["skipped"].as_array().unwrap().iter().find(|s| s["id"] == id).cloned();

    let close = cand("PI-CMP-001").unwrap_or_else(|| panic!("the finished composite is offered: {v}"));
    assert_eq!(close["kind"], "close", "{close}");
    assert_eq!(close["stepsDone"], 2, "{close}");
    assert!(close["note"].as_str().unwrap().contains("all 2 step(s) done — close it or add steps"), "{close}");
    assert!(skip("PI-CMP-001").is_none(), "{v}");

    // A composite with an open step is unchanged: skipped, with the old text, and its kind.
    let open = skip("PI-CMP-010").unwrap();
    assert_eq!(open["reason"], "composite: work its 1 open step(s)", "{open}");
    assert_eq!(open["kind"], "openSteps", "{open}");
    // A leaf is offered as work; the other skip reasons carry their kind.
    assert_eq!(cand("PI-CMP-012").unwrap()["kind"], "work");
    assert!(cand("PI-CMP-012").unwrap()["note"].is_null());
    assert_eq!(skip("PI-CMP-020").unwrap()["kind"], "claimed");

    let (out, code) = m.run(&["next", "--limit", "20"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("PI-CMP-001") && out.contains("all 2 step(s) done — close it or add steps"), "{out}");
    assert!(!out.contains("work its 0 open step(s)"), "{out}");

    // `done` on the finished composite: its steps pass, and with its own proof (an active TestCase verifies the
    // requirement it achieves) it is ready.
    let (d, code) = m.json(&["done", "PI-CMP-001", "--json"]);
    assert_eq!(code, 0, "{d}");
    assert_eq!(d["ready"], true, "{d}");
    let steps = d["checks"].as_array().unwrap().iter().find(|c| c["check"] == "steps").unwrap().clone();
    assert_eq!((steps["result"].as_str(), steps["detail"].as_str()), (Some("pass"), Some("all 2 step(s) are done")), "{d}");
    // `steps` notes the finished composite too.
    let (s, _) = m.run(&["steps", "PI-CMP-001"]);
    assert!(s.contains("all 2 leaves are done but the item is `todo`"), "{s}");
}

/// REQ-TRS-NEXT-002: every skip reason has a stable `kind`.
#[test]
fn next_gives_every_skip_a_stable_kind() {
    let (v, _) = board().json(&["next", "--json", "--limit", "20"]);
    let kind = |id: &str| v["skipped"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["kind"].as_str().unwrap().to_string();
    assert_eq!(kind("PI-TST-003"), "claimed");
    assert_eq!(kind("PI-TST-004"), "blocked");
    assert_eq!(kind("PI-TST-006"), "openSteps");
    assert_eq!(kind("PI-TST-008"), "waitingOnPerson");
    let m = M::new("");
    m.pi("PI-ST-001", "status: blocked\nachieves: [REQ-TST-001]\n");
    let (v, _) = m.json(&["next", "--json"]);
    assert_eq!(v["skipped"][0]["kind"], "status", "{v}");
}
