//! GH #511 / ADR-SYS-AFTER-001: `after:` takes an expression over the machine's variables, read when the timer is armed.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn model(machine: &str, scenarios: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-afterexpr-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    std::fs::write(root.join("M.md"), format!("---\ntype: StateDef\nname: M\n{machine}---\n")).unwrap();
    std::fs::write(
        root.join("TC-T-001.md"),
        format!("---\ntype: TestCase\nid: TC-T-001\nname: t\nstatus: active\ntestLevel: L2\nsubject: M\n---\n\n```gherkin\nFeature: t\n\n{scenarios}```\n"),
    )
    .unwrap();
    root
}

fn run(root: &PathBuf, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn machine(var: &str, after: &str) -> String {
    format!("variables:\n  - {var}\nsubStates:\n  - name: A\n    isInitial: true\n    transitions: [{{target: B, accept: {{after: \"{after}\"}}}}]\n  - name: B\n")
}

const TIMED: &str = "  Scenario: fires at the deadline
    Given M is in state A
    When 1.9 s elapses
    Then M is in state A
    When 0.2 s elapses
    Then M is in state B
";

#[test]
fn a_variable_deadline_runs_in_simulate_and_validates_clean() {
    let root = model(&machine("{name: deadline, value: \"2 s\"}", "deadline"), TIMED);
    let (c, t) = run(&root, &["simulate", "TC-T-001"]);
    assert_eq!(c, 0, "{t}");
    let (_, v) = run(&root, &["validate"]);
    assert!(!v.contains("E882") && !v.contains("E935") && !v.contains("W933"), "{v}");
}

#[test]
fn a_dimensionless_variable_is_not_a_duration_e935() {
    let (_, v) = run(&model(&machine("{name: deadline, value: \"2\"}", "deadline"), TIMED), &["validate"]);
    assert!(v.contains("E935") && v.contains("not a duration"), "{v}");
}

#[test]
fn a_name_that_is_not_a_variable_is_w933_and_a_bad_literal_is_still_e882() {
    let (_, v) = run(&model(&machine("{name: deadline, value: \"2 s\"}", "missing"), TIMED), &["validate"]);
    assert!(v.contains("W933") && v.contains("missing"), "{v}");
    let (_, v) = run(&model(&machine("{name: deadline, value: \"2 s\"}", "0 s - 1 s"), TIMED), &["validate"]);
    assert!(v.contains("E882"), "{v}");
}

#[test]
fn mutate_scales_an_expression_timer_and_the_timing_scenario_kills_both() {
    let root = model(&machine("{name: deadline, value: \"2 s\"}", "deadline"), TIMED);
    let (c, t) = run(&root, &["mutate", "M", "--json"]);
    assert_eq!(c, 0, "{t}");
    let j: serde_json::Value = serde_json::from_str(&t).unwrap_or_else(|e| panic!("{e}: {t}"));
    let scaled: Vec<&serde_json::Value> = j["mutants"].as_array().unwrap().iter().filter(|m| m["operator"] == "scale-after").collect();
    assert_eq!(scaled.len(), 2, "{t}");
    assert!(scaled.iter().all(|m| m["fate"] == "killed" && m["description"].as_str().unwrap().contains("deadline")), "{t}");
}

#[test]
fn coverage_labels_the_timer_with_its_expression() {
    let root = model(&machine("{name: deadline, value: \"2 s\"}", "deadline"), TIMED);
    let (_, t) = run(&root, &["simulate", "TC-T-001", "--coverage", "--json"]);
    assert!(t.contains("after deadline"), "{t}");
}

#[test]
fn scxml_export_carries_the_expression_as_delayexpr() {
    let root = model(&machine("{name: deadline, value: \"2 s\"}", "deadline"), TIMED);
    let (c, t) = run(&root, &["export-scxml", "M"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("delayexpr=\"((deadline) * 1000) + &apos;ms&apos;\"") || t.contains("delayexpr=\"((deadline) * 1000) + 'ms'\""), "{t}");
    assert!(!t.contains("no SCXML form"), "{t}");
}

// ── GH #607: a constant `after:` whose dimension is not time is refused on every path ────────────────────────

/// A controller part exhibiting `M` (one timer of `after`), in a composite `Sys`, satisfying a requirement that a
/// machine-level and a composite TestCase verify; `Grid` carries design values of several dimensions.
fn dim_model(after: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-afterdim-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let files: &[(&str, String)] = &[
        ("_index.md", "---\ntype: Package\nname: Root\n---\n".into()),
        ("Grid.md", "---\ntype: PartDef\nname: Grid\nfeatures:\n  - {name: maxV, value: 230, unit: V}\n  - {name: ratio, value: 5}\n  - {name: holdMs, value: 5000, unit: ms}\n---\n\nGrid limits.\n".into()),
        ("M.md", format!("---\ntype: StateDef\nname: M\nsubStates:\n  - name: A\n    isInitial: true\n    transitions: [{{target: B, accept: {{after: \"{after}\"}}}}]\n  - {{name: B, isFinal: true}}\n---\n\nThe timer.\n")),
        ("Ctl.md", "---\ntype: PartDef\nname: Ctl\ndomain: software\nexhibitsStates: [M]\nsatisfies: [REQ-AFT-001]\n---\n\nThe controller.\n".into()),
        ("Sys.md", "---\ntype: PartDef\nname: Sys\nfeatures:\n  - {name: c, typedBy: Ctl}\n---\n\nThe system.\n".into()),
        ("FMEA-AFT-001.md", "---\ntype: FMEASheet\nid: FMEA-AFT-001\nname: \"FMEA of the controller\"\nstatus: draft\nentries:\n  - {id: FM-AFT-001, ref: Ctl, failureMode: \"dead\", injection: [{kind: silent}]}\n---\n".into()),
        ("REQ-AFT-001.md", "---\ntype: Requirement\nid: REQ-AFT-001\nname: times out\nstatus: approved\nreqDomain: software\n---\n\nThe controller shall leave A 5 s after start.\n".into()),
        (
            "TC-AFT-001.md",
            "---\ntype: TestCase\nid: TC-AFT-001\nname: machine\nstatus: active\ntestLevel: L2\nsubject: M\nverifies: [REQ-AFT-001]\n---\n\n```gherkin\nFeature: m\n\n  Scenario: leaves A at 5 s\n    When 4.9 s elapses\n    Then M is in state A\n    When 0.1 s elapses\n    Then M is in state B\n```\n".into(),
        ),
        (
            "TC-AFT-002.md",
            "---\ntype: TestCase\nid: TC-AFT-002\nname: system\nstatus: active\ntestLevel: L3\nsubject: Sys\nverifies: [REQ-AFT-001]\n---\n\n```gherkin\nFeature: s\n\n  @invariant\n  Scenario: the controller times out\n    When 5 s elapses\n    Then c is in state B\n```\n".into(),
        ),
    ];
    for (n, c) in files {
        std::fs::write(root.join(n), c).unwrap();
    }
    root
}

/// Every execution path over `dim_model(after)`: each must refuse with `E882` and never run the value as seconds.
fn assert_refused_everywhere(after: &str, shown: &str) {
    let root = dim_model(after);
    let e882 = format!("`after: {shown}` is not a non-negative duration");
    let (_, v) = run(&root, &["validate"]);
    assert!(v.contains("| E882 |") && v.contains(&e882), "validate, after: {after}: {v}");
    assert!(!v.contains("| E935 |"), "a constant is E882, not E935: {v}");
    let (c, t) = run(&root, &["simulate", "TC-AFT-001"]);
    assert_eq!(c, 2, "simulate must not run after: {after}: {t}");
    assert!(t.contains("E882") && t.contains(&e882) && !t.contains("PASS"), "simulate, after: {after}: {t}");
    let (c, t) = run(&root, &["simulate", "TC-AFT-002"]);
    assert_ne!(c, 0, "a composite must not run after: {after}: {t}");
    assert!(t.contains("E882") && !t.contains("PASS"), "composite simulate, after: {after}: {t}");
    for cmd in ["requirement-coverage", "exec-coverage"] {
        let (_, t) = run(&root, &[cmd]);
        assert!(t.contains("could not run") && t.contains(&e882), "{cmd}, after: {after}: {t}");
    }
    let (_, t) = run(&root, &["requirement-coverage", "--json"]);
    let j: serde_json::Value = serde_json::from_str(&t).unwrap_or_else(|e| panic!("{e}: {t}"));
    assert_ne!(j["requirements"][0]["verdict"], "executable", "no requirement is executable on a refused machine, after: {after}: {t}");
    let (c, t) = run(&root, &["mutate", "M"]);
    assert_ne!(c, 0, "mutate, after: {after}: {t}");
    assert!(t.contains(&e882) && !t.contains("mutation score"), "mutate, after: {after}: {t}");
    let (c, t) = run(&root, &["inject", "Sys"]);
    assert_ne!(c, 0, "inject, after: {after}: {t}");
    assert!(t.contains(&e882), "inject, after: {after}: {t}");
    let (_, t) = run(&root, &["knockout", "Grid.maxV"]);
    assert!(t.contains("failing before any probe") && t.contains(&e882), "knockout, after: {after}: {t}");
}

#[test]
fn a_constant_of_another_dimension_is_refused_on_every_path_written_or_referenced() {
    assert_refused_everywhere("5 V", "5 V");
    assert_refused_everywhere("{{Grid.maxV}}", "(230 V)");
}

#[test]
fn a_dimensionless_constant_stays_e882_written_or_referenced() {
    assert_refused_everywhere("5", "5");
    // a unitless design value is a plain number (GH #607 owner decision)
    assert_refused_everywhere("{{Grid.ratio}}", "5");
}

#[test]
fn a_time_valued_reference_still_runs_on_every_path() {
    for after in ["5 s", "{{Grid.holdMs}}"] {
        let root = dim_model(after);
        let (_, v) = run(&root, &["validate"]);
        assert!(!v.contains("| E882 |") && !v.contains("| E935 |") && !v.contains("| E331 |"), "after: {after}: {v}");
        for tc in ["TC-AFT-001", "TC-AFT-002"] {
            let (c, t) = run(&root, &["simulate", tc]);
            assert_eq!(c, 0, "{tc}, after: {after}: {t}");
        }
        let (c, t) = run(&root, &["mutate", "M"]);
        assert_eq!(c, 0, "after: {after}: {t}");
        assert!(t.contains("mutation score"), "{t}");
        // the invariant holds without faults (else the campaign stops); the silent controller defeats it
        let (_, t) = run(&root, &["inject", "Sys", "--json"]);
        let j: serde_json::Value = serde_json::from_str(&t).unwrap_or_else(|e| panic!("after: {after}: {e}: {t}"));
        assert_eq!(j["invariants"], 1, "{t}");
        assert_eq!(j["sets"][0]["status"], "defeated", "{t}");
        let (_, t) = run(&root, &["requirement-coverage", "--json"]);
        let j: serde_json::Value = serde_json::from_str(&t).unwrap_or_else(|e| panic!("{e}: {t}"));
        assert_eq!(j["requirements"][0]["verdict"], "executable", "after: {after}: {t}");
    }
}

#[test]
fn a_called_action_cannot_compile_a_timer_of_another_dimension() {
    // lowering itself refuses, not only the schema check of the action named on the command line
    let root = std::env::temp_dir().join(format!("syscribe-afterdim-act-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    std::fs::write(
        root.join("Callee.md"),
        "---\ntype: ActionDef\nname: Callee\nvariables:\n  - {name: x, value: \"0\"}\nsubActions:\n  - {name: timeout, kind: AcceptAction, after: \"5 V\"}\n  - {name: set, kind: AssignmentAction, assign: \"x := 1\"}\nsuccessionConnections:\n  - {after: timeout, before: set}\n---\n",
    )
    .unwrap();
    std::fs::write(root.join("Top.md"), "---\ntype: ActionDef\nname: Top\nvariables:\n  - {name: v, value: \"0\"}\nsubActions:\n  - {name: c, kind: PerformAction, typedBy: Callee}\n---\n").unwrap();
    let (_, v) = run(&root, &["validate"]);
    assert!(v.contains("| E887 |") && v.contains("`after: 5 V` is not a non-negative duration"), "{v}");
    let (c, t) = run(&root, &["compile", "Top"]);
    assert_eq!(c, 2, "compile must refuse what validate rejects: {t}");
    assert!(t.contains("E887") && t.contains("`after: 5 V` is not a non-negative duration"), "{t}");
    let _ = std::fs::remove_dir_all(&root);
}
