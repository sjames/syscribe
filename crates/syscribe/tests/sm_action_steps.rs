//! TC-TRS-SMSCEN-002 / REQ-TRS-SMSCEN-002 (GH #635): a state-machine scenario can say that an action ran, did not
//! run, ran a number of times, or ran in a given order, so `mutate`'s `remove-action` mutants can be killed.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn model(files: &[(&str, &str)]) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-smact-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    for (path, content) in files {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }
    root
}

fn run(root: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn run_json(root: &Path, args: &[&str]) -> (i32, String, Result<serde_json::Value, serde_json::Error>) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (o.status.code().unwrap_or(-1), text, serde_json::from_slice(&o.stdout))
}

fn tc(subject: &str, scenarios: &str) -> String {
    format!("---\ntype: TestCase\nid: TC-DOOR-001\nname: Door\nstatus: active\ntestLevel: L2\nsubject: {subject}\n---\n\n```gherkin\nFeature: door\n\n{scenarios}```\n")
}

// ── the issue's example ───────────────────────────────────────────────────────

const ISSUE_DOOR: &str = "---\ntype: StateDef\nname: Door\nsubStates:\n  - name: Closed\n    isInitial: true\n    transitions:\n      - {name: open, target: Open, accept: Open, effect: RingBell}\n  - name: Open\n---\n";
const RING_BELL: &str = "---\ntype: ActionDef\nname: RingBell\n---\n\nRings the bell.\n";

fn issue_model(then: &str) -> PathBuf {
    let scenario = format!("  Scenario: It rings\n    When Open is injected\n    Then Door is in state Open\n{then}");
    model(&[("Door.md", ISSUE_DOOR), ("RingBell.md", RING_BELL), ("TC-DOOR-001.md", &tc("Door", &scenario))])
}

#[test]
fn the_issue_example_survives_without_the_step_and_scores_100_with_it() {
    let (c, t) = run(&issue_model(""), &["mutate", "Door"]);
    assert!(t.contains("SURVIVED") && t.contains("remove action `RingBell`"), "{c}: {t}");
    let root = issue_model("    And action RingBell ran\n");
    let (c, t) = run(&root, &["simulate", "TC-DOOR-001"]);
    assert_eq!(c, 0, "{t}");
    let (c, t, j) = run_json(&root, &["mutate", "Door", "--json"]);
    let j: serde_json::Value = j.unwrap_or_else(|e| panic!("{e}: {t}"));
    assert_eq!(j["score"], 100.0, "{c}: {t}");
    assert_eq!(j["survived"], 0, "{t}");
    let ra = j["mutants"].as_array().unwrap().iter().find(|m| m["operator"] == "remove-action").expect("a remove-action mutant");
    assert_eq!(ra["fate"], "killed", "{ra}");
    assert_eq!(ra["killedBy"], "It rings", "{ra}");
}

// ── every kind of action a machine runs ───────────────────────────────────────

/// Entry, exit and do actions, effects of external and internal transitions, a nested state's entry, and an
/// executable `ActionDef` that performs another.
const DOOR: &str = "---
type: StateDef
name: Door
variables:
  - {name: n, value: \"0\"}
subStates:
  - name: Closed
    isInitial: true
    entryAction: LockBolt
    exitAction: UnlockBolt
    transitions:
      - {target: Open, accept: Open, effect: RingBell}
  - name: Open
    subStates:
      - name: Swinging
        isInitial: true
        doAction: Hum
        transitions:
          - {target: Held, accept: Hold}
      - name: Held
        entryAction: Count
    transitions:
      - {target: Closed, accept: Close, effect: RingBell}
      - {internal: true, accept: Knock, effect: RingBell}
---
";

const COUNT: &str = "---\ntype: ActionDef\nname: Count\nvariables:\n  - {name: k, value: \"0\"}\nsubActions:\n  - {name: t, kind: PerformAction, typedBy: Tick}\n  - {name: inc, kind: AssignmentAction, assign: \"k := k + 1\"}\nsuccessionConnections:\n  - {after: t, before: inc}\n---\n";
const TICK: &str = "---\ntype: ActionDef\nname: Tick\nvariables:\n  - {name: z, value: \"0\"}\nsubActions:\n  - {name: s, kind: AssignmentAction, assign: \"z := 1\"}\n---\n";

fn door(scenarios: &str) -> PathBuf {
    let plain = |n: &str| format!("---\ntype: ActionDef\nname: {n}\n---\n\nThe {n} action.\n");
    let (lock, unlock, ring, hum) = (plain("LockBolt"), plain("UnlockBolt"), plain("RingBell"), plain("Hum"));
    model(&[
        ("Door.md", DOOR),
        ("Actions/LockBolt.md", &lock),
        ("Actions/UnlockBolt.md", &unlock),
        ("Actions/RingBell.md", &ring),
        ("Actions/Hum.md", &hum),
        ("Actions/Count.md", COUNT),
        ("Actions/Tick.md", TICK),
        ("TC-DOOR-001.md", &tc("Door", scenarios)),
    ])
}

const PASSING: &str = "  Scenario: at start
    Then action LockBolt ran
    And action RingBell did not run
    And action LockBolt ran 1 time

  Scenario: opening
    When Open is injected
    Then Door is in state Open.Swinging
    And action RingBell ran
    And action UnlockBolt ran
    And action Hum ran
    And action LockBolt did not run
    And action LockBolt ran since the start
    And action RingBell ran 1 time
    And action Actions::RingBell ran once
    And the actions UnlockBolt, RingBell, Hum ran in this order
    And the actions LockBolt, UnlockBolt, RingBell ran in this order since the start

  Scenario: a nested state runs an executable action that performs another
    Given Door is in state Open.Swinging
    When Hold is injected
    Then Door is in state Open.Held
    And action Count ran
    And action Tick ran
    And the actions Count, Tick ran in this order
    And action RingBell did not run since the start

  Scenario: consecutive When steps are one stimulus
    Given Door is in state Open.Held
    When Knock is injected
    And Knock is injected
    Then action RingBell ran 2 times
    And action Count did not run
    When Knock is injected
    Then action RingBell ran 1 time
    And action RingBell ran 3 times since the start

  Scenario: closing runs the effect before the entry
    Given Door is in state Open.Swinging
    When Close is injected
    Then Door is in state Closed
    And the actions RingBell, LockBolt ran in this order
";

#[test]
fn every_kind_of_action_counts_in_the_window_since_the_last_when() {
    let root = door(PASSING);
    let (c, v) = run(&root, &["validate"]);
    assert!(!v.contains("E886"), "{c}: {v}");
    let (c, t) = run(&root, &["simulate", "TC-DOOR-001"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("5/5 scenario(s) pass"), "{t}");
}

fn fails(then: &str, expect: &[&str]) {
    let root = door(&format!("  Scenario: s\n    When Open is injected\n{then}"));
    let (c, t) = run(&root, &["simulate", "TC-DOOR-001"]);
    assert_eq!(c, 2, "{then}: {t}");
    for e in expect {
        assert!(t.contains(e), "{then}: expected `{e}` in {t}");
    }
}

#[test]
fn a_false_action_step_fails_and_says_what_ran() {
    fails("    Then action LockBolt ran\n", &["FAIL", "LockBolt", "did not run", "RingBell"]);
    fails("    Then action RingBell did not run\n", &["FAIL", "RingBell", "ran 1 time"]);
    fails("    Then action RingBell ran 2 times\n", &["FAIL", "ran 1 time"]);
    fails("    Then the actions Hum, RingBell ran in this order\n", &["FAIL", "in this order", "UnlockBolt, RingBell, Hum"]);
    fails("    Then action Count ran since the start\n", &["FAIL", "since the start"]);
}

#[test]
fn an_action_the_machine_never_runs_is_an_error_not_a_vacuous_pass() {
    let root = door("  Scenario: typo\n    When Open is injected\n    Then action RingBel did not run\n");
    let (c, t) = run(&root, &["simulate", "TC-DOOR-001"]);
    assert_eq!(c, 2, "{t}");
    assert!(t.contains("ERROR") && t.contains("RingBel") && t.contains("RingBell"), "the error names the actions it can run: {t}");
}

#[test]
fn an_ambiguous_basic_name_is_an_error_naming_the_qualified_names() {
    let m = "---\ntype: StateDef\nname: M\nsubStates:\n  - name: A\n    isInitial: true\n    transitions:\n      - {target: B, accept: Go, effect: A1::Ping}\n  - name: B\n    entryAction: B1::Ping\n---\n";
    let ping = "---\ntype: ActionDef\nname: Ping\n---\n\nPing.\n";
    let root = model(&[
        ("M.md", m),
        ("A1/_index.md", "---\ntype: Package\nname: A1\n---\n"),
        ("A1/Ping.md", ping),
        ("B1/_index.md", "---\ntype: Package\nname: B1\n---\n"),
        ("B1/Ping.md", ping),
        ("TC-DOOR-001.md", &tc("M", "  Scenario: s\n    When Go is injected\n    Then action Ping ran\n\n  Scenario: q\n    When Go is injected\n    Then action A1::Ping ran 1 time\n    And action B1::Ping ran\n")),
    ]);
    let (c, t) = run(&root, &["simulate", "TC-DOOR-001", "--scenario", "s"]);
    assert_eq!(c, 2, "{t}");
    assert!(t.contains("ERROR") && t.contains("A1::Ping") && t.contains("B1::Ping"), "{t}");
    let (c, t) = run(&root, &["simulate", "TC-DOOR-001", "--scenario", "q"]);
    assert_eq!(c, 0, "{t}");
}

#[test]
fn the_step_is_a_then_step_and_malformed_forms_are_e886() {
    for bad in ["    When action RingBell ran\n", "    Given action RingBell ran\n", "    Then action RingBell ran -1 times\n", "    Then the actions RingBell ran in this order\n", "    Then action ran\n"] {
        let root = door(&format!("  Scenario: s\n    When Open is injected\n{bad}"));
        let (_, v) = run(&root, &["validate"]);
        assert!(v.contains("E886"), "{bad}: {v}");
    }
}

#[test]
fn remove_action_mutants_of_every_kind_are_killed() {
    let root = door(PASSING);
    let (c, t, j) = run_json(&root, &["mutate", "Door", "--json"]);
    let j: serde_json::Value = j.unwrap_or_else(|e| panic!("{c} {e}: {t}"));
    let removes: Vec<&serde_json::Value> = j["mutants"].as_array().unwrap().iter().filter(|m| m["operator"] == "remove-action").collect();
    assert!(removes.len() >= 6, "{t}");
    for m in removes {
        assert_eq!(m["fate"], "killed", "{m}");
    }
}

#[test]
fn the_capability_is_registered_and_detected() {
    let (c, t) = run(Path::new("."), &["capabilities", "--json"]);
    assert_eq!(c, 0, "{t}");
    let v: serde_json::Value = serde_json::from_str(&t).unwrap();
    let cap = &v["modelFormat"]["actionRanSteps"];
    assert_eq!(cap["since"], "0.67.0", "{v}");
    assert_eq!(cap["ref"], "GH #635", "{v}");
    let root = issue_model("    And action RingBell ran\n");
    std::fs::write(root.join(".syscribe.toml"), "[syscribe]\nminVersion = \"0.59.0\"\n").unwrap();
    let (_, t) = run(&root, &["validate"]);
    assert!(t.contains("W329") && t.contains("actionRanSteps"), "{t}");
    std::fs::write(root.join(".syscribe.toml"), "[syscribe]\nminVersion = \"0.59.0\"\nrequires = [\"actionRanSteps\"]\n").unwrap();
    let (_, t) = run(&root, &["validate"]);
    assert!(!t.contains("W329"), "{t}");
    // a model whose scenarios say nothing about actions does not use it
    let root = issue_model("");
    std::fs::write(root.join(".syscribe.toml"), "[syscribe]\nminVersion = \"0.59.0\"\n").unwrap();
    let (_, t) = run(&root, &["validate"]);
    assert!(!t.contains("actionRanSteps"), "{t}");
}

// ── composites: a part-qualified action step (GH #635 follow-up) ──────────────

/// Two doors of the same machine and a controller that opens the front door: `ctl` runs `Beep` and sends `Open` to
/// `front`, whose machine runs `UnlockBolt` (exit) then `RingBell` (effect); `LockBolt` is the entry of `Closed`.
const SYS_DOOR_M: &str = "---
type: StateDef
name: DoorM
variables:
  - {name: n, value: \"0\"}
subStates:
  - name: Closed
    isInitial: true
    entryAction: LockBolt
    exitAction: UnlockBolt
    transitions:
      - {target: Open, accept: Open, effect: RingBell}
  - name: Open
    transitions:
      - {target: Closed, accept: Close, effect: RingBell}
---
";
const SYS_CTL_M: &str = "---
type: StateDef
name: CtlM
variables:
  - {name: n, value: \"0\"}
subStates:
  - name: Idle
    isInitial: true
    transitions:
      - {target: Armed, accept: Go, effect: Beep}
  - name: Armed
    entryAction: {send: Open, via: out}
---
";
const SYS_DOOR_P: &str = "---\ntype: PartDef\nname: DoorP\nexhibitsStates: [DoorM]\nfeatures:\n  - {name: inp, type: Port, direction: in}\n---\nA door.\n";
const SYS_CTL_P: &str = "---\ntype: PartDef\nname: CtlP\nexhibitsStates: [CtlM]\nfeatures:\n  - {name: out, type: Port, direction: out}\n---\nThe controller.\n";
const SYS: &str = "---\ntype: PartDef\nname: Sys\nfeatures:\n  - {name: ctl, typedBy: CtlP}\n  - {name: front, typedBy: DoorP}\n  - {name: back, typedBy: DoorP}\nconnections:\n  - {from: ctl.out, to: front.inp}\n---\nTwo doors and a controller.\n";

fn sys(scenarios: &str) -> PathBuf {
    let plain = |n: &str| format!("---\ntype: ActionDef\nname: {n}\n---\n\nThe {n} action.\n");
    let (lock, unlock, ring, beep) = (plain("LockBolt"), plain("UnlockBolt"), plain("RingBell"), plain("Beep"));
    model(&[
        ("DoorM.md", SYS_DOOR_M),
        ("CtlM.md", SYS_CTL_M),
        ("DoorP.md", SYS_DOOR_P),
        ("CtlP.md", SYS_CTL_P),
        ("Sys.md", SYS),
        ("Actions/LockBolt.md", &lock),
        ("Actions/UnlockBolt.md", &unlock),
        ("Actions/RingBell.md", &ring),
        ("Actions/Beep.md", &beep),
        ("TC-DOOR-001.md", &tc("Sys", scenarios).replace("testLevel: L2", "testLevel: L3")),
    ])
}

const SYS_PASSING: &str = "  Scenario: at start
    Then front ran action LockBolt
    And back ran action LockBolt once
    And front did not run action RingBell
    And ctl did not run action Beep

  Scenario: the controller opens the front door
    When ctl receives Go
    Then front is in state Open
    And ctl ran action Beep
    And front ran action RingBell
    And front ran action Actions::RingBell 1 time
    And back did not run action RingBell
    And front did not run action LockBolt
    And front ran action LockBolt since the start
    And front ran the actions UnlockBolt, RingBell in this order
    And front ran the actions LockBolt, UnlockBolt and RingBell in this order since the start
    And action Beep ran
    And action Beep ran once since the start

  Scenario: each part's window opens at the latest group of When steps
    When front receives Open
    And front receives Close
    Then front ran action RingBell 2 times
    And front ran the actions UnlockBolt, RingBell, RingBell, LockBolt in this order
    When back receives Open
    Then front did not run action RingBell
    And back ran action RingBell once
    And back ran the actions UnlockBolt, RingBell in this order
    And front ran action RingBell twice since the start
    When back receives Close
    Then back ran the actions RingBell, LockBolt in this order
    And back ran action LockBolt 2 times since the start
";

#[test]
fn a_part_qualified_action_step_judges_that_parts_actions_in_the_window() {
    let root = sys(SYS_PASSING);
    let (c, v) = run(&root, &["validate"]);
    assert!(!v.contains("E886"), "{c}: {v}");
    let (c, t) = run(&root, &["simulate", "TC-DOOR-001"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("3/3 scenario(s) pass"), "{t}");
}

fn sys_verdict(then: &str) -> (i32, String) {
    let root = sys(&format!("  Scenario: s\n    When ctl receives Go\n{then}"));
    run(&root, &["simulate", "TC-DOOR-001"])
}

#[test]
fn a_false_part_qualified_step_fails_and_says_what_that_part_ran() {
    for (then, expect) in [
        ("    Then back ran action RingBell\n", &["FAIL", "back", "RingBell", "did not run", "no action ran"][..]),
        ("    Then front did not run action RingBell\n", &["FAIL", "front", "RingBell", "ran 1 time"][..]),
        ("    Then front ran action RingBell 2 times\n", &["FAIL", "front", "ran 1 time"][..]),
        ("    Then front ran the actions RingBell, UnlockBolt in this order\n", &["FAIL", "front", "in this order", "UnlockBolt, RingBell"][..]),
        ("    Then ctl ran action Beep twice since the start\n", &["FAIL", "ctl", "since the start", "ran 1 time"][..]),
        ("    Then action Beep did not run\n", &["FAIL", "ctl", "Beep", "ran 1 time"][..]),
    ] {
        let (c, t) = sys_verdict(then);
        assert_eq!(c, 2, "{then}: {t}");
        for e in expect {
            assert!(t.contains(e), "{then}: expected `{e}` in {t}");
        }
    }
}

#[test]
fn an_unknown_action_part_or_ambiguous_part_is_an_error_listing_candidates() {
    for (then, expect) in [
        // a typo never passes `did not run`: the error names what the part's machine runs
        ("    Then front did not run action RingBel\n", &["ERROR", "RingBel", "RingBell", "LockBolt"][..]),
        // an action of another part's machine is not one of this part's
        ("    Then ctl did not run action RingBell\n", &["ERROR", "ctl", "Beep"][..]),
        ("    Then door ran action RingBell\n", &["ERROR", "door", "front", "back", "ctl"][..]),
        // unqualified: resolved across every part; one run by two parts is ambiguous
        ("    Then action RingBell ran\n", &["ERROR", "RingBell", "front", "back", "<part> ran action"][..]),
        ("    Then action Bep ran\n", &["ERROR", "Bep", "Beep", "RingBell"][..]),
        // an order is judged within one part
        ("    Then the actions Beep, LockBolt ran in this order since the start\n", &["ERROR", "Beep", "LockBolt", "one part"][..]),
    ] {
        let (c, t) = sys_verdict(then);
        assert_eq!(c, 2, "{then}: {t}");
        for e in expect {
            assert!(t.contains(e), "{then}: expected `{e}` in {t}");
        }
    }
}

#[test]
fn malformed_part_qualified_steps_are_e886_and_the_unqualified_form_is_accepted() {
    for bad in [
        "    When front ran action RingBell\n",
        "    Given front ran action RingBell\n",
        "    Then front ran action RingBell -1 times\n",
        "    Then front ran action\n",
        "    Then front did not run action RingBell 2 times\n",
        "    Then front ran the actions RingBell in this order\n",
        "    Then front ran the actions RingBell, LockBolt\n",
        "    Then front ran action RingBell, LockBolt\n",
    ] {
        let root = sys(&format!("  Scenario: s\n    When ctl receives Go\n{bad}"));
        let (_, v) = run(&root, &["validate"]);
        assert!(v.contains("E886"), "{bad}: {v}");
    }
    let root = sys("  Scenario: s\n    When ctl receives Go\n    Then action Beep ran\n    And the actions UnlockBolt, RingBell ran in this order\n");
    let (_, v) = run(&root, &["validate"]);
    assert!(!v.contains("E886"), "{v}");
}

#[test]
fn remove_action_mutants_of_a_parts_machine_are_killed_by_the_part_qualified_step() {
    // without action steps, removing the controller's `Beep` changes nothing a scenario observes
    let weak = "  Scenario: opens\n    When ctl receives Go\n    Then front is in state Open\n";
    let (c, t, j) = run_json(&sys(weak), &["mutate", "Sys", "--json", "--part", "ctl"]);
    let j: serde_json::Value = j.unwrap_or_else(|e| panic!("{c} {e}: {t}"));
    let beep = |j: &serde_json::Value| -> serde_json::Value {
        j["parts"][0]["mutants"].as_array().unwrap().iter().find(|m| m["operator"] == "remove-action" && m["description"].as_str().unwrap().contains("Beep")).cloned().unwrap_or_else(|| panic!("a remove-action Beep mutant: {j}"))
    };
    assert_eq!(beep(&j)["fate"], "survived", "{t}");
    // with them, every remove-action mutant of every part is killed
    let (c, t, j) = run_json(&sys(SYS_PASSING), &["mutate", "Sys", "--json"]);
    let j: serde_json::Value = j.unwrap_or_else(|e| panic!("{c} {e}: {t}"));
    let mut n = 0;
    for p in j["parts"].as_array().unwrap() {
        for m in p["mutants"].as_array().unwrap().iter().filter(|m| m["operator"] == "remove-action") {
            assert_eq!(m["fate"], "killed", "{}: {m}", p["part"]);
            n += 1;
        }
    }
    assert!(n >= 7, "remove-action mutants on ctl, front and back: {t}");
    let (_, t, j) = run_json(&sys(SYS_PASSING), &["mutate", "Sys", "--json", "--part", "ctl"]);
    let j: serde_json::Value = j.unwrap_or_else(|e| panic!("{e}: {t}"));
    assert_eq!(beep(&j)["fate"], "killed", "{t}");
}

#[test]
fn the_capability_detects_the_part_qualified_step() {
    let root = sys("  Scenario: s\n    When ctl receives Go\n    Then ctl ran action Beep\n");
    std::fs::write(root.join(".syscribe.toml"), "[syscribe]\nminVersion = \"0.59.0\"\n").unwrap();
    let (_, t) = run(&root, &["validate"]);
    assert!(t.contains("W329") && t.contains("actionRanSteps"), "{t}");
}
