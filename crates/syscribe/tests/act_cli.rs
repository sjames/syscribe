//! TC-TRS-ACTEXEC-001 / REQ-TRS-ACTEXEC-001 (GH #276): simulate, scenarios, coverage and evidence for action flows.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const A: &str = "---
type: ActionDef
name: A
parameters:
  - {name: n, direction: in}
  - {name: result, direction: out}
variables:
  - {name: acc, value: \"0\"}
subActions:
  - {name: init, kind: AssignmentAction, assign: \"acc := n\"}
  - {name: dbl, kind: AssignmentAction, assign: \"acc := acc * 3\"}
  - {name: big, kind: AssignmentAction, assign: \"result := acc\"}
  - {name: small, kind: AssignmentAction, assign: \"result := 0 - 1\"}
controlNodes:
  - {name: d, kind: DecisionNode}
successionConnections:
  - {after: init, before: dbl}
  - {after: dbl, before: d}
  - {after: d, before: big, guard: \"acc > 10 and n > 0\"}
  - {after: d, before: small, guard: else}
---
";

const W: &str = "---
type: ActionDef
name: W
variables:
  - {name: got, value: \"0\"}
subActions:
  - {name: wait, kind: AcceptAction, payload: Pkg::Go, as: g}
  - {name: take, kind: AssignmentAction, assign: \"got := g.v\"}
successionConnections:
  - {after: wait, before: take}
---
";

fn tc(subject: &str, scenarios: &str) -> String {
    format!("---\ntype: TestCase\nid: TC-ACT-001\nname: scenarios\nstatus: active\ntestLevel: L2\nsubject: {subject}\nverifies: [REQ-ACT-001]\n---\n\n```gherkin\nFeature: f\n\n{scenarios}```\n")
}

fn model(files: &[(&str, &str)]) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-actcli-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    std::fs::write(root.join("REQ-ACT-001.md"), "---\ntype: Requirement\nid: REQ-ACT-001\nname: act\nstatus: approved\nreqDomain: software\n---\n\nThe action shall work.\n").unwrap();
    for (n, c) in files {
        std::fs::write(root.join(format!("{n}.md")), c).unwrap();
    }
    root
}

fn run(root: &PathBuf, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

const BIG: &str = "  Scenario: big branch
    Given n is 5
    When the action runs
    Then result == 15
    And big ran
    And small did not run
    And the action completed
";
const SMALL: &str = "  Scenario: small branch
    Given n is 2
    When the action runs
    Then result == -1
    And small ran
    And big did not run
";

#[test]
fn script_mode_runs_the_action_and_prints_outputs() {
    let root = model(&[("A", A)]);
    let (c, t) = run(&root, &["simulate", "A", "--do", "set n=5; run", "--json"]);
    assert_eq!(c, 0, "{t}");
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert_eq!(j["status"], "completed");
    assert_eq!(j["outputs"]["result"], "15");
    assert_eq!(j["machineHash"].as_str().unwrap().len(), 64);
    let (c, t) = run(&root, &["simulate", "A", "--do", "set n=5; run"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("result = 15"), "{t}");
    let (c, _) = run(&root, &["simulate", "A", "--do", "frobnicate"]);
    assert_eq!(c, 1);
    let (c, _) = run(&root, &["simulate", "A", "--do", "run"]);
    assert_eq!(c, 2, "n has no value");
}

#[test]
fn scenarios_pass_fail_and_error_like_state_machine_scenarios() {
    let root = model(&[("A", A), ("TC-ACT-001", &tc("A", &format!("{BIG}\n{SMALL}")))]);
    let (c, t) = run(&root, &["simulate", "TC-ACT-001", "--json"]);
    assert_eq!(c, 0, "{t}");
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert!(j["verdicts"].as_array().unwrap().iter().all(|v| v["status"] == "pass"), "{t}");
    let wrong = model(&[("A", A), ("TC-ACT-001", &tc("A", "  Scenario: wrong\n    Given n is 5\n    When the action runs\n    Then small ran\n"))]);
    let (c, t) = run(&wrong, &["simulate", "TC-ACT-001", "--json"]);
    assert_eq!(c, 2);
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert_eq!(j["verdicts"][0]["status"], "fail");
    assert!(j["verdicts"][0]["message"].as_str().unwrap().contains("small"), "{t}");
    let err = model(&[("A", A), ("TC-ACT-001", &tc("A", "  Scenario: unset\n    When the action runs\n"))]);
    let (c, t) = run(&err, &["simulate", "TC-ACT-001", "--json"]);
    assert_eq!(c, 2);
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert_eq!(j["verdicts"][0]["status"], "error", "n has no value: {t}");
}

#[test]
fn events_and_waiting_in_scenarios() {
    let root = model(&[("W", W), ("TC-ACT-001", &tc("W", "  Scenario: waits\n    When the action runs\n    Then the action is waiting\n    When Pkg::Go is injected with v = 7\n    Then got == 7\n    And the action completed\n"))]);
    let (c, t) = run(&root, &["simulate", "TC-ACT-001", "--json"]);
    assert_eq!(c, 0, "{t}");
}

#[test]
fn steps_outside_the_vocabulary_are_e886() {
    let root = model(&[("A", A), ("TC-ACT-001", &tc("A", "  Scenario: prose\n    Given the tank is full\n    When the action runs\n    Then the pilot is happy\n"))]);
    let (_, v) = run(&root, &["validate"]);
    assert!(v.contains("E886"), "{v}");
}

#[test]
fn a_machine_name_runs_all_its_scenario_testcases_and_records_evidence() {
    let root = model(&[("A", A), ("TC-ACT-001", &tc("A", &format!("{BIG}\n{SMALL}")))]);
    let (c, t) = run(&root, &["simulate", "A", "--record", "--run", "r1"]);
    assert_eq!(c, 0, "{t}");
    let sidecar = std::fs::read_to_string(root.join(".syscribe/results.json")).unwrap();
    assert!(sidecar.contains("TC-ACT-001::big branch") && sidecar.contains("TC-ACT-001::small branch"), "{sidecar}");
}

#[test]
fn coverage_counts_nodes_edges_decision_branches_and_guard_conditions() {
    let one = model(&[("A", A), ("TC-ACT-001", &tc("A", BIG))]);
    let (c, t) = run(&one, &["simulate", "A", "--all", "--coverage", "--json"]);
    assert_eq!(c, 0, "{t}");
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    let r = &j["coverage"];
    assert_eq!((r["nodes"]["covered"].as_u64(), r["nodes"]["total"].as_u64()), (Some(4), Some(5)), "{t}");
    assert_eq!(r["nodes"]["uncovered"][0], "small");
    assert_eq!((r["edges"]["covered"].as_u64(), r["edges"]["total"].as_u64()), (Some(3), Some(4)));
    assert_eq!((r["decisions"]["covered"].as_u64(), r["decisions"]["total"].as_u64()), (Some(1), Some(2)));
    // `acc > 10 and n > 0`: both atoms seen true only
    assert_eq!((r["guards"]["covered"].as_u64(), r["guards"]["total"].as_u64()), (Some(2), Some(4)), "{t}");
    assert_eq!(r["requirements"]["covered"][0], "REQ-ACT-001");
    assert_eq!(r["basis"]["machineHash"].as_str().unwrap().len(), 64);

    let both = model(&[("A", A), ("TC-ACT-001", &tc("A", &format!("{BIG}\n{SMALL}")))]);
    let (_, t) = run(&both, &["simulate", "A", "--all", "--coverage", "--json"]);
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    let r = &j["coverage"];
    assert_eq!(r["nodes"]["covered"], 5);
    assert_eq!(r["decisions"]["covered"], 2);
    // n = 5: (T,T)→T ; n = 2: acc = 6, (F,T)→F : acc is independent
    assert_eq!(r["guards"]["expressions"][0]["mcdc"][0]["independent"], true, "{t}");
}

#[test]
fn coverage_gates_decide_the_exit_code() {
    let one = model(&[("A", A), ("TC-ACT-001", &tc("A", BIG))]);
    assert_eq!(run(&one, &["simulate", "A", "--all", "--coverage", "--min-nodes", "80"]).0, 0, "4/5 = 80%");
    assert_eq!(run(&one, &["simulate", "A", "--all", "--coverage", "--min-nodes", "81"]).0, 2);
    assert_eq!(run(&one, &["simulate", "A", "--all", "--coverage", "--min-edges", "76"]).0, 2, "3/4 = 75%");
    assert_eq!(run(&one, &["simulate", "A", "--min-nodes", "50"]).0, 1, "needs --coverage");
}

const M1: &str = "---
type: ActionDef
name: M1
parameters:
  - {name: n, direction: in}
  - {name: result, direction: out}
variables:
  - {name: acc, value: \"0\"}
subActions:
  - {name: init, kind: AssignmentAction, assign: \"acc := n\"}
  - {name: big, kind: AssignmentAction, assign: \"result := 1\"}
  - {name: small, kind: AssignmentAction, assign: \"result := 0\"}
controlNodes:
  - {name: d, kind: DecisionNode}
successionConnections:
  - {after: init, before: d}
  - {after: d, before: big, guard: \"acc > 10\"}
  - {after: d, before: small, guard: else}
---
";
const S_BIG: &str = "  Scenario: eleven
    Given n is 11
    When the action runs
    Then result == 1
    And big ran
    And small did not run
";
const S_EDGE: &str = "
  Scenario: ten
    Given n is 10
    When the action runs
    Then result == 0
    And small ran
    And big did not run
";

fn mutate(scenarios: &str, extra: &[&str]) -> (i32, serde_json::Value, String) {
    let root = model(&[("M1", M1), ("TC-ACT-001", &tc("M1", scenarios))]);
    let (c, t) = run(&root, &[&["mutate", "M1", "--json"][..], extra].concat());
    (c, serde_json::from_str(&t).unwrap_or(serde_json::Value::Null), t)
}

#[test]
fn a_thorough_scenario_set_kills_every_action_mutant() {
    let (c, j, t) = mutate(&format!("{S_BIG}{S_EDGE}"), &[]);
    assert_eq!(c, 0, "{t}");
    // Removing or redirecting `init → d` survives by construction: `init` is declared before `d`, so the
    // document-order tie-break runs it first anyway. Mutation analysis exposes this reliance on ordering;
    // every other mutant is killed.
    let survivors: Vec<_> = j["mutants"].as_array().unwrap().iter().filter(|m| m["fate"] == "survived").collect();
    assert!(survivors.iter().all(|m| m["origin"]["path"] == "successionConnections[0]"), "{t}");
    assert_eq!(survivors.len(), 3, "{t}");
    assert!(j["score"].as_f64().unwrap() > 85.0);
    let ops: Vec<_> = j["mutants"].as_array().unwrap().iter().map(|m| m["operator"].as_str().unwrap().to_string()).collect();
    for want in ["negate-condition", "relational-operator", "literal-shift", "remove-succession", "retarget", "swap-branches", "remove-assignment", "assign-self", "remove-action"] {
        assert!(ops.iter().any(|o| o == want), "{want} not generated: {ops:?}");
    }
}

#[test]
fn a_weak_scenario_set_leaves_survivors_and_min_score_gates() {
    let (c, j, t) = mutate(S_BIG, &[]);
    assert_eq!(c, 0, "{t}");
    assert!(j["survived"].as_u64().unwrap() > 0, "{t}");
    let surv: Vec<_> = j["mutants"].as_array().unwrap().iter().filter(|m| m["fate"] == "survived").collect();
    assert!(surv.iter().any(|m| m["description"].as_str().unwrap().contains(">=")), "{t}");
    assert_eq!(mutate(S_BIG, &["--min-score", "99"]).0, 2);
    assert_eq!(mutate(&format!("{S_BIG}{S_EDGE}"), &["--min-score", "85"]).0, 0);
}

#[test]
fn step_parsing_is_not_fooled_by_keywords_and_names_must_exist() {
    let root = model(&[("A", A), ("TC-ACT-001", &tc("A", "  Scenario: typo\n    Given n is 5\n    When the action runs\n    Then Zzz did not run\n"))]);
    let (c, t) = run(&root, &["simulate", "TC-ACT-001", "--json"]);
    assert_eq!(c, 2, "{t}");
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    assert_eq!(j["verdicts"][0]["status"], "error", "a node that does not exist is an error, not a vacuous pass: {t}");
}

#[test]
fn compile_and_validate_agree() {
    let callee = "---\ntype: ActionDef\nname: Callee\nsubActions:\n  - {name: p, kind: Action}\n  - {name: q, kind: Action}\nsuccessionConnections:\n  - {after: p, before: q, guard: \"operator confirms\"}\n---\n";
    let top = "---\ntype: ActionDef\nname: Top\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: c, kind: PerformAction, typedBy: Callee}\n---\n";
    let root = model(&[("Callee", callee), ("Top", top)]);
    let (_, v) = run(&root, &["validate"]);
    assert!(v.contains("W935") && v.contains("Callee"), "validate must see what compile will refuse: {v}");
    let (c, _) = run(&root, &["compile", "Top"]);
    assert_eq!(c, 2);
    let unknown = "---\ntype: ActionDef\nname: U\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: a, kind: Action}\nsuccessionConnections:\n  - {after: a, before: ghost}\n---\n";
    let (_, v) = run(&model(&[("U", unknown)]), &["validate"]);
    assert!(v.contains("E887") && v.contains("ghost"), "{v}");
    let noc = "---\ntype: ActionDef\nname: N\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: i, kind: IfAction}\n---\n";
    let (_, v) = run(&model(&[("N", noc)]), &["validate"]);
    assert!(v.contains("E887"), "an IfAction without a condition: {v}");
    let bare = "---\ntype: ActionDef\nname: Bare\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: a, kind: Action}\n  - {name: b, kind: AssignmentAction, assign: \"v := a\"}\n---\n";
    let (_, v) = run(&model(&[("Bare", bare)]), &["validate"]);
    assert!(v.contains("W935"), "a bare sub-action name is not a value: {v}");
}

// ── GH #608: lowering runs the schema check of every action it lowers, callees included ───────────────────────

/// `Top` performs `Callee` (which may perform `Inner`); `Top` is also the effect of machine `M`, exhibited by `Ctl`,
/// a part of composite `Sys`. TestCases exercise `Top`, `M` and `Sys`; `Grid` carries a design value to knock out.
fn callee_model(callee: &str, inner: Option<&str>) -> PathBuf {
    let top = "---\ntype: ActionDef\nname: Top\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: c, kind: PerformAction, typedBy: Callee}\n  - {name: done1, kind: AssignmentAction, assign: \"v := 1\"}\nsuccessionConnections:\n  - {after: c, before: done1}\n---\n";
    let m = "---\ntype: StateDef\nname: M\nsubStates:\n  - name: A\n    isInitial: true\n    transitions: [{target: B, accept: {after: \"1 s\"}, effect: Top}]\n  - {name: B, isFinal: true}\n---\n\nThe machine.\n";
    let ctl = "---\ntype: PartDef\nname: Ctl\ndomain: software\nexhibitsStates: [M]\nsatisfies: [REQ-ACT-001]\n---\n\nThe controller.\n";
    let sys = "---\ntype: PartDef\nname: Sys\nfeatures:\n  - {name: c, typedBy: Ctl}\n---\n\nThe system.\n";
    let grid = "---\ntype: PartDef\nname: Grid\nfeatures:\n  - {name: maxV, value: 230, unit: V}\n---\n\nGrid limits.\n";
    let fmea = "---\ntype: FMEASheet\nid: FMEA-ACT-001\nname: \"FMEA of the controller\"\nstatus: draft\nentries:\n  - {id: FM-ACT-001, ref: Ctl, failureMode: \"dead\", injection: [{kind: silent}]}\n---\n";
    let tc_act = tc("Top", "  Scenario: runs\n    When the action runs\n    Then the action completed\n");
    let tc_m = "---\ntype: TestCase\nid: TC-ACT-002\nname: machine\nstatus: active\ntestLevel: L2\nsubject: M\nverifies: [REQ-ACT-001]\n---\n\n```gherkin\nFeature: m\n\n  Scenario: leaves A\n    When 1 s elapses\n    Then M is in state B\n```\n";
    let tc_sys = "---\ntype: TestCase\nid: TC-ACT-003\nname: system\nstatus: active\ntestLevel: L3\nsubject: Sys\nverifies: [REQ-ACT-001]\n---\n\n```gherkin\nFeature: s\n\n  @invariant\n  Scenario: the controller leaves A\n    When 1 s elapses\n    Then c is in state B\n```\n";
    let mut files: Vec<(&str, &str)> = vec![("Callee", callee), ("Top", top), ("M", m), ("Ctl", ctl), ("Sys", sys), ("Grid", grid), ("FMEA-ACT-001", fmea), ("TC-ACT-001", &tc_act), ("TC-ACT-002", tc_m), ("TC-ACT-003", tc_sys)];
    if let Some(i) = inner {
        files.push(("Inner", i));
    }
    model(&files)
}

/// Every path that lowers `Top` must refuse with `code` and a message naming `culprit` and containing `msg`;
/// `validate` reports the callee's error exactly once.
fn assert_callee_refused(callee: &str, inner: Option<&str>, code: &str, culprit: &str, msg: &str) {
    let root = callee_model(callee, inner);
    let ctx = format!("{code} in {culprit}");
    let (_, v) = run(&root, &["validate"]);
    let lines: Vec<&str> = v.lines().filter(|l| l.contains(&format!("| {code} |")) && l.contains(msg)).collect();
    assert_eq!(lines.len(), 1, "validate reports the callee's error once, {ctx}: {v}");
    assert!(lines[0].contains(culprit), "validate names the callee, {ctx}: {v}");
    let named = |t: &str| t.lines().any(|l| l.contains(code) && l.contains(msg) && l.contains(&format!("performed action {culprit}")));
    let (c, t) = run(&root, &["compile", "Top"]);
    assert_eq!(c, 2, "compile must refuse, {ctx}: {t}");
    assert!(named(&t), "compile, {ctx}: {t}");
    for tcid in ["TC-ACT-001", "TC-ACT-002"] {
        let (c, t) = run(&root, &["simulate", tcid]);
        assert_ne!(c, 0, "simulate {tcid} must refuse, {ctx}: {t}");
        assert!(named(&t) && !t.contains("PASS"), "simulate {tcid}, {ctx}: {t}");
    }
    let (c, t) = run(&root, &["simulate", "TC-ACT-003"]);
    assert_ne!(c, 0, "a composite must refuse, {ctx}: {t}");
    assert!(t.contains(code) && t.contains(culprit) && !t.contains("PASS"), "composite simulate, {ctx}: {t}");
    for cmd in ["requirement-coverage", "exec-coverage"] {
        let (_, t) = run(&root, &[cmd]);
        assert!(t.contains("could not run") && named(&t), "{cmd}, {ctx}: {t}");
    }
    let (_, t) = run(&root, &["requirement-coverage", "--json"]);
    let j: serde_json::Value = serde_json::from_str(&t).unwrap_or_else(|e| panic!("{e}: {t}"));
    assert_ne!(j["requirements"][0]["verdict"], "executable", "{ctx}: {t}");
    for subject in ["Top", "M"] {
        let (c, t) = run(&root, &["mutate", subject]);
        assert_ne!(c, 0, "mutate {subject}, {ctx}: {t}");
        assert!(named(&t) && !t.contains("mutation score"), "mutate {subject}, {ctx}: {t}");
    }
    let (c, t) = run(&root, &["inject", "Sys"]);
    assert_ne!(c, 0, "inject, {ctx}: {t}");
    assert!(t.contains(code) && t.contains(culprit), "inject, {ctx}: {t}");
    let (_, t) = run(&root, &["knockout", "Grid.maxV"]);
    assert!(t.contains("failing before any probe") && t.contains(code) && t.contains(culprit), "knockout, {ctx}: {t}");
    let _ = std::fs::remove_dir_all(&root);
}

const CALLEE_HEAD: &str = "---\ntype: ActionDef\nname: Callee\nvariables:\n  - {name: x, value: \"0\"}\n";

#[test]
fn a_callee_assigning_an_undeclared_name_is_refused_on_every_path() {
    let callee = format!("{CALLEE_HEAD}subActions:\n  - {{name: set, kind: AssignmentAction, assign: \"zz := 1\"}}\n---\n");
    assert_callee_refused(&callee, None, "E884", "Callee", "assigns 'zz', which is not a declared variable or parameter");
}

#[test]
fn a_callee_with_a_for_loop_is_refused_on_every_path() {
    let callee = format!("{CALLEE_HEAD}subActions:\n  - {{name: l, kind: LoopAction, loopKind: for, condition: \"x < 3\", body: [{{name: inc, kind: AssignmentAction, assign: \"x := x + 1\"}}]}}\n---\n");
    assert_callee_refused(&callee, None, "E887", "Callee", "`loopKind: for` is not supported");
}

#[test]
fn a_callee_decision_with_two_elses_is_refused_on_every_path() {
    let callee = format!(
        "{CALLEE_HEAD}subActions:\n  - {{name: a, kind: AssignmentAction, assign: \"x := 1\"}}\n  - {{name: b, kind: AssignmentAction, assign: \"x := 2\"}}\n  - {{name: c, kind: AssignmentAction, assign: \"x := 3\"}}\ncontrolNodes:\n  - {{name: d, kind: DecisionNode}}\nsuccessionConnections:\n  - {{after: a, before: d}}\n  - {{after: d, before: b, guard: else}}\n  - {{after: d, before: c, guard: else}}\n---\n"
    );
    assert_callee_refused(&callee, None, "E887", "Callee", "decision 'd' has 2 `else` successions");
}

#[test]
fn a_non_executable_callee_is_checked_as_performed() {
    // no variables and no assign: validate checks it only as performed by Top (REQ-TRS-ACTSCHEMA-001)
    let callee = "---\ntype: ActionDef\nname: Callee\nsubActions:\n  - {name: l, kind: LoopAction, loopKind: for, condition: \"true\", body: [{name: p, kind: Action}]}\n---\n";
    assert_callee_refused(callee, None, "E887", "Callee", "`loopKind: for` is not supported");
}

#[test]
fn a_transitive_callee_is_checked_and_named() {
    let callee = format!("{CALLEE_HEAD}subActions:\n  - {{name: i, kind: PerformAction, typedBy: Inner}}\n  - {{name: j, kind: PerformAction, typedBy: Inner}}\n---\n");
    let inner = "---\ntype: ActionDef\nname: Inner\nvariables:\n  - {name: y, value: \"0\"}\nsubActions:\n  - {name: bad, kind: AssignmentAction, assign: \"y := := 1\"}\n---\n";
    assert_callee_refused(&callee, Some(inner), "E884", "Inner", "sub-action 'bad': `assign:`");
}

#[test]
fn a_recursive_callee_is_checked_once_and_lowering_terminates() {
    let callee = format!("{CALLEE_HEAD}subActions:\n  - {{name: back, kind: PerformAction, typedBy: Top}}\n  - {{name: set, kind: AssignmentAction, assign: \"zz := 1\"}}\n---\n");
    let root = callee_model(&callee, None);
    let (c, t) = run(&root, &["compile", "Top"]);
    assert_eq!(c, 2, "{t}");
    assert!(t.contains("recursive call"), "{t}");
    assert_eq!(t.matches("assigns 'zz'").count(), 1, "the callee is checked once: {t}");
    assert!(t.contains("performed action Callee"), "{t}");
    let _ = std::fs::remove_dir_all(&root);
}

// ── GH #610: validate checks a draft action that a non-draft one performs ─────────────────────────────────────

const DRAFT_BAD: &str = "---\ntype: ActionDef\nname: Callee\nstatus: draft\nvariables:\n  - {name: x, value: \"0\"}\nsubActions:\n  - {name: set, kind: AssignmentAction, assign: \"zz := 1\"}\n---\n";

/// The lines of `validate` output carrying `code` and `msg`.
fn finding_lines<'a>(v: &'a str, code: &str, msg: &str) -> Vec<&'a str> {
    v.lines().filter(|l| l.contains(&format!("| {code} |")) && l.contains(msg)).collect()
}

#[test]
fn a_draft_callee_of_a_non_draft_action_is_reported_on_the_caller() {
    let top = "---\ntype: ActionDef\nname: Top\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: c, kind: PerformAction, typedBy: Callee}\n---\n";
    let root = model(&[("Callee", DRAFT_BAD), ("Top", top)]);
    let (code, v) = run(&root, &["validate"]);
    let lines = finding_lines(&v, "E884", "assigns 'zz'");
    assert_eq!(lines.len(), 1, "the draft callee's error is reported once: {v}");
    assert!(lines[0].contains("performed action Callee: "), "named as lowering names it: {v}");
    assert!(lines[0].contains("Top.md") && !lines[0].contains("Callee.md"), "on the caller: {v}");
    assert_ne!(code, 0, "{v}");
    // the wording is the one compile uses
    let (_, t) = run(&root, &["compile", "Top"]);
    assert!(t.lines().any(|l| l.contains("E884") && l.contains("performed action Callee: ") && l.contains("assigns 'zz'")), "{t}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_draft_callee_performed_only_by_draft_actions_stays_silent() {
    let top = "---\ntype: ActionDef\nname: Top\nstatus: draft\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: c, kind: PerformAction, typedBy: Callee}\n---\n";
    let root = model(&[("Callee", DRAFT_BAD), ("Top", top)]);
    let (_, v) = run(&root, &["validate"]);
    assert!(finding_lines(&v, "E884", "assigns 'zz'").is_empty(), "{v}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_draft_callee_two_calls_deep_is_reported_once_on_its_nearest_non_draft_caller() {
    // Top (non-draft) → Mid (non-draft, executable) → Callee (draft): Mid is validated on its own, so Top does not
    // repeat what Mid reports
    let top = "---\ntype: ActionDef\nname: Top\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: m, kind: PerformAction, typedBy: Mid}\n---\n";
    let mid = "---\ntype: ActionDef\nname: Mid\nvariables:\n  - {name: w, value: \"0\"}\nsubActions:\n  - {name: c, kind: PerformAction, typedBy: Callee}\n---\n";
    let root = model(&[("Callee", DRAFT_BAD), ("Mid", mid), ("Top", top)]);
    let (_, v) = run(&root, &["validate"]);
    let lines = finding_lines(&v, "E884", "assigns 'zz'");
    assert_eq!(lines.len(), 1, "{v}");
    assert!(lines[0].contains("Mid.md") && lines[0].contains("performed action Callee: "), "{v}");
    // through a draft middle, the non-draft root reports it
    let draft_mid = mid.replace("name: Mid\n", "name: Mid\nstatus: draft\n");
    let root2 = model(&[("Callee", DRAFT_BAD), ("Mid", &draft_mid), ("Top", top)]);
    let (_, v) = run(&root2, &["validate"]);
    let lines = finding_lines(&v, "E884", "assigns 'zz'");
    assert_eq!(lines.len(), 1, "{v}");
    assert!(lines[0].contains("Top.md") && lines[0].contains("performed action Callee: "), "{v}");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&root2);
}

#[test]
fn a_non_draft_callee_is_reported_once_however_many_paths_reach_it() {
    // an executable non-draft callee is validated on its own and never repeated on a caller; a non-executable one
    // reached through an executable non-draft middle is reported on the middle only
    let bad = "---\ntype: ActionDef\nname: Callee\nvariables:\n  - {name: x, value: \"0\"}\nsubActions:\n  - {name: set, kind: AssignmentAction, assign: \"zz := 1\"}\n---\n";
    let top = "---\ntype: ActionDef\nname: Top\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: m, kind: PerformAction, typedBy: Mid}\n  - {name: c, kind: PerformAction, typedBy: Callee}\n---\n";
    let mid = "---\ntype: ActionDef\nname: Mid\nvariables:\n  - {name: w, value: \"0\"}\nsubActions:\n  - {name: c, kind: PerformAction, typedBy: Callee}\n---\n";
    let root = model(&[("Callee", bad), ("Mid", mid), ("Top", top)]);
    let (_, v) = run(&root, &["validate"]);
    let lines = finding_lines(&v, "E884", "assigns 'zz'");
    assert_eq!(lines.len(), 1, "{v}");
    assert!(lines[0].contains("Callee.md"), "{v}");
    let plain = "---\ntype: ActionDef\nname: Callee\nsubActions:\n  - {name: l, kind: LoopAction, loopKind: for, condition: \"true\", body: [{name: p, kind: Action}]}\n---\n";
    let top2 = "---\ntype: ActionDef\nname: Top\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: m, kind: PerformAction, typedBy: Mid}\n---\n";
    let root2 = model(&[("Callee", plain), ("Mid", mid), ("Top", top2)]);
    let (_, v) = run(&root2, &["validate"]);
    let lines = finding_lines(&v, "E887", "`loopKind: for`");
    assert_eq!(lines.len(), 1, "{v}");
    assert!(lines[0].contains("Mid.md") && lines[0].contains("performed action Callee: "), "{v}");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&root2);
}
