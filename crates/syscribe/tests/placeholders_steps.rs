//! TC-TRS-PHOLD-004 (REQ-TRS-PHOLD-004, GH #609): feature-parameter placeholders `{{Features::F.p}}` in the
//! executable scenario steps of a TestCase take the projected value under `--config`, as the machine does; titles
//! never; validate checks the steps at the values the machines are checked at (no parse error at the braces); the
//! placeholder diagnostics apply; knockout's scenario detector treats such a step as a reader.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

struct Model {
    root: PathBuf,
}

/// `holdMs` (default 50, bound 80 / 200), `req` (no default), `gapMs` (unit ms, default 10).
const FAST: &str = "---\nid: FEAT-XX-FAST\ntype: FeatureDef\nname: Fast\nparameters:\n  - {name: holdMs, type: ScalarValues::Integer, default: 50}\n  - {name: req, type: ScalarValues::Integer, isRequired: true}\n  - {name: gapMs, type: ScalarValues::Integer, unit: ms, default: 10}\n---\n\nFast profile.\n";

/// Waits `holdMs` before Done.
const HOLD: &str = "---\ntype: StateDef\nname: Hold\nappliesWhen: Features::Fast\nsubStates:\n  - name: Waiting\n    isInitial: true\n    transitions:\n      - {target: Done, accept: {after: \"{{Features::Fast.holdMs}} ms\"}}\n  - name: Done\n    isFinal: true\n---\n\nHolds.\n";

/// The same machine with the delay hard-coded.
const HOLD80: &str = "---\ntype: StateDef\nname: Hold80\nappliesWhen: Features::Fast\nsubStates:\n  - name: Waiting\n    isInitial: true\n    transitions:\n      - {target: Done, accept: {after: \"80 ms\"}}\n  - name: Done\n    isFinal: true\n---\n\nHolds 80 ms.\n";

const STEPS: &str = "```gherkin\nFeature: Hold\n\n  Scenario: holds {{Features::Fast.holdMs}}\n    When {{Features::Fast.holdMs}} ms elapses\n    Then Hold is in state Done\n\n  Scenario: not before\n    When {{Features::Fast.holdMs}} ms - 1 ms elapses\n    Then Hold is in state Waiting\n\n  Scenario: with its unit\n    When {{Features::Fast.holdMs}} ms - {{Features::Fast.gapMs|unit}} elapses\n    Then Hold is in state Waiting\n\n  Scenario Outline: outline\n    When <wait> elapses\n    Then Hold is in state <state>\n\n    Examples:\n      | wait | state |\n      | {{Features::Fast.holdMs}} ms | Done |\n      | 1 ms | Waiting |\n```\n";

impl Model {
    fn new() -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-phold-steps-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let m = Model { root };
        m.write("_index.md", "---\ntype: Package\nname: Root\n---\n");
        m.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe feature model.\n");
        m.write("Features/Fast.md", FAST);
        m.write("Features/Slow.md", "---\nid: FEAT-XX-SLOW\ntype: FeatureDef\nname: Slow\n---\n\nSlow profile.\n");
        for (id, hold) in [("CONF-XX-A", 80), ("CONF-XX-B", 200)] {
            m.write(
                &format!("Configurations/{id}.md"),
                &format!("---\ntype: Configuration\nid: {id}\nname: \"{id}\"\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Fast: true\n  Features::Slow: false\nparameterBindings:\n  Features::Fast.holdMs: {hold}\n  Features::Fast.req: 5\n---\n\nA product.\n"),
            );
        }
        m.write("Behavior/Hold.md", HOLD);
        m.write("Verification/TC-XX-001.md", &tc("TC-XX-001", "Behavior::Hold", STEPS));
        m
    }
    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
    }
    fn simulate(&self, args: &[&str]) -> (Value, i32, String) {
        let mut a = vec!["simulate"];
        a.extend_from_slice(args);
        a.push("--json");
        let (o, c) = self.run(&a);
        (serde_json::from_str(&o).unwrap_or(Value::Null), c, o)
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn tc(id: &str, subject: &str, body: &str) -> String {
    format!("---\ntype: TestCase\nid: {id}\nname: \"{id}\"\nstatus: active\ntestLevel: L2\nsubject: {subject}\nappliesWhen: Features::Fast\n---\n\n{body}")
}

fn verdicts(v: &Value) -> Vec<(String, String)> {
    v["verdicts"].as_array().unwrap_or(&Vec::new()).iter().map(|x| (x["scenario"].as_str().or(x["title"].as_str()).unwrap_or("").to_string(), x["status"].as_str().unwrap_or("").to_string())).collect()
}

fn codes<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).collect()
}

#[test]
fn steps_read_the_projected_value_and_titles_keep_the_placeholder() {
    let m = Model::new();
    for conf in ["CONF-XX-A", "CONF-XX-B"] {
        let (v, c, o) = m.simulate(&["TC-XX-001", "--config", conf]);
        assert_eq!(c, 0, "{conf}: {o}");
        let vs = verdicts(&v);
        assert!(vs.len() >= 4 && vs.iter().all(|(_, s)| s == "pass"), "{conf}: {o}");
        // the title is never substituted, so the scenario keeps its title (and its recorded results) across products
        assert!(vs.iter().any(|(t, _)| t == "holds {{Features::Fast.holdMs}}"), "{conf}: {vs:?}");
    }
}

#[test]
fn a_step_checks_the_machine_against_the_projected_value() {
    let m = Model::new();
    // the machine hard-codes 80 ms; the step waits the product's hold time
    m.write("Behavior/Hold80.md", HOLD80);
    m.write(
        "Verification/TC-XX-002.md",
        &tc("TC-XX-002", "Behavior::Hold80", "```gherkin\nFeature: Hold80\n\n  Scenario: done at the hold time\n    When {{Features::Fast.holdMs}} ms elapses\n    Then Hold80 is in state Done\n\n  Scenario: waiting just before\n    When {{Features::Fast.holdMs}} ms - 1 ms elapses\n    Then Hold80 is in state Waiting\n```\n"),
    );
    let (v, c, o) = m.simulate(&["TC-XX-002", "--config", "CONF-XX-A"]);
    assert_eq!(c, 0, "{o}");
    assert!(verdicts(&v).iter().all(|(_, s)| s == "pass"), "{o}");
    // 200 ms: waiting at 199 ms fails against the 80 ms machine
    let (v, c, o) = m.simulate(&["TC-XX-002", "--config", "CONF-XX-B"]);
    assert_eq!(c, 2, "{o}");
    assert!(verdicts(&v).iter().any(|(t, s)| t == "waiting just before" && s == "fail"), "{o}");
}

#[test]
fn validate_checks_steps_at_defaults_without_a_parse_error() {
    let m = Model::new();
    let (out, _) = m.run(&["validate"]);
    for code in ["E886", "E241", "E240", "E242", "W248"] {
        assert!(codes(&out, code).is_empty(), "{code}: {out}");
    }
    let (out, _) = m.run(&["validate", "--config", "CONF-XX-B"]);
    assert!(codes(&out, "E886").is_empty(), "{out}");
    // a step-only use of a parameter with no default: checked with a stand-in, W248 names the TestCase
    m.write(
        "Verification/TC-XX-003.md",
        &tc("TC-XX-003", "Behavior::Hold", "```gherkin\nFeature: Req\n\n  Scenario: req\n    When {{Features::Fast.req}} ms elapses\n    Then Hold is in state Waiting\n```\n"),
    );
    let (out, _) = m.run(&["validate"]);
    assert!(codes(&out, "E886").is_empty(), "{out}");
    assert!(codes(&out, "W248").iter().any(|l| l.contains("Features::Fast.req") && l.contains("TC-XX-003")), "{out}");
    // an executable step is a real E886 still: the placeholder is not a free pass
    m.write(
        "Verification/TC-XX-004.md",
        &tc("TC-XX-004", "Behavior::Hold", "```gherkin\nFeature: Bad\n\n  Scenario: bad\n    When {{Features::Fast.holdMs}} parsecs elapses\n    Then Hold is in state Waiting\n```\n"),
    );
    let (out, _) = m.run(&["validate"]);
    assert!(codes(&out, "E886").iter().any(|l| l.contains("TC-XX-004")), "{out}");
}

#[test]
fn placeholder_diagnostics_apply_to_steps() {
    let m = Model::new();
    // E241: an unknown parameter, reported once and not also as a parse error
    m.write(
        "Verification/TC-XX-005.md",
        &tc("TC-XX-005", "Behavior::Hold", "```gherkin\nFeature: Unknown\n\n  Scenario: unknown\n    When {{Features::Fast.nope}} ms elapses\n    Then Hold is in state Waiting\n```\n"),
    );
    // E242: active in a product that does not select the feature
    m.write(
        "Verification/TC-XX-006.md",
        &tc("TC-XX-006", "Behavior::Hold", "```gherkin\nFeature: Ungated\n\n  Scenario: ungated\n    When {{Features::Fast.holdMs}} ms elapses\n    Then Hold is in state Done\n```\n").replace("appliesWhen: Features::Fast\n", ""),
    );
    m.write(
        "Configurations/CONF-XX-C.md",
        "---\ntype: Configuration\nid: CONF-XX-C\nname: \"C\"\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Fast: false\n  Features::Slow: true\n---\n\nNo fast.\n",
    );
    let (out, _) = m.run(&["validate"]);
    assert!(codes(&out, "E241").iter().any(|l| l.contains("TC-XX-005") && l.contains("Features::Fast.nope")), "{out}");
    assert!(codes(&out, "E886").iter().all(|l| !l.contains("TC-XX-005")), "{out}");
    assert!(codes(&out, "E242").iter().any(|l| l.contains("TC-XX-006") && l.contains("CONF-XX-C")), "{out}");
    // a gherkin block of a TestCase with no subject documents the syntax: never a placeholder use
    m.write(
        "Verification/TC-XX-007.md",
        "---\ntype: TestCase\nid: TC-XX-007\nname: \"Doc\"\nstatus: active\ntestLevel: L2\n---\n\n```gherkin\nFeature: Doc\n\n  Scenario: doc\n    Given a value {{Features::Nowhere.x}}\n```\n",
    );
    let (out, _) = m.run(&["validate"]);
    assert!(codes(&out, "E241").iter().all(|l| !l.contains("TC-XX-007")), "{out}");
}

#[test]
fn without_a_configuration_the_step_keeps_the_placeholder_as_the_machine_does() {
    let m = Model::new();
    m.write("Behavior/Hold80.md", HOLD80);
    m.write(
        "Verification/TC-XX-002.md",
        &tc("TC-XX-002", "Behavior::Hold80", "```gherkin\nFeature: Hold80\n\n  Scenario: done\n    When {{Features::Fast.holdMs}} ms elapses\n    Then Hold80 is in state Done\n```\n"),
    );
    let (v, c, o) = m.simulate(&["TC-XX-002"]);
    assert_ne!(c, 0, "{o}");
    assert!(verdicts(&v).iter().all(|(_, s)| s == "error"), "{o}");
    assert!(o.contains("{{Features::Fast.holdMs}}"), "{o}");
    assert!(!o.contains("panicked"), "{o}");
}

#[test]
fn feature_lists_the_test_case_as_a_consumer() {
    let m = Model::new();
    let (o, _) = m.run(&["feature", "Features::Fast", "--json"]);
    assert!(o.contains("Verification::TC-XX-001"), "{o}");
}

// ── knockout D4 (GH #609): a step that reads a feature parameter makes its subject a reader ──

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == ".syscribe") {
                continue;
            }
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// The knockout worked example: `MpptTracker` hard-codes its 600 s scan period, `Features::Mppt.scanPeriodS` is
/// bound to 600 in `CONF-KO-US`.
fn knockout_model() -> Model {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-phold-ko-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/knockout/model"), &root);
    Model { root }
}

fn scan_tc(id: &str, subject: &str, steps: &str) -> String {
    let m = subject.rsplit("::").next().unwrap();
    format!("---\ntype: TestCase\nid: {id}\nname: \"Scan\"\nstatus: active\ntestLevel: L2\nsubject: {subject}\nverifies: [REQ-KO-005]\n---\n\n```gherkin\nFeature: Scan\n\n  Scenario: the scan starts at the period\n    When {steps} elapses\n    Then {m} is in state Scanning\n```\n")
}

const KEY: &str = "Features::Mppt.scanPeriodS";

fn screen(m: &Model) -> Value {
    let (o, c) = m.run(&["knockout", "--config", "CONF-KO-US", KEY, "--json"]);
    assert_eq!(c, 0, "{o}");
    serde_json::from_str(&o).unwrap_or_else(|e| panic!("{e}: {o}"))
}

fn subject(v: &Value) -> &Value {
    v["subjects"].as_array().unwrap().iter().find(|s| s["subject"] == KEY).unwrap_or_else(|| panic!("{v:#}"))
}

fn detector_ids(v: &Value) -> Vec<String> {
    subject(v)["detectors"].as_array().map(|d| d.iter().filter_map(|x| x["id"].as_str().map(String::from)).collect()).unwrap_or_default()
}

#[test]
fn a_step_that_reads_a_feature_parameter_kills_it_in_knockout() {
    let m = knockout_model();
    // the machine hard-codes 600 s; the step waits the product's scan period
    m.write("Verification/TC-KO-020.md", &scan_tc("TC-KO-020", "Behavior::MpptTracker", "{{Features::Mppt.scanPeriodS}} s"));
    let v = screen(&m);
    assert_eq!(subject(&v)["grade"], "killed", "{v:#}");
    assert!(detector_ids(&v).iter().any(|d| d.starts_with("TC-KO-020#")), "{v:#}");
}

#[test]
fn a_step_that_reads_the_same_parameter_as_the_machine_cannot_kill_it() {
    let m = knockout_model();
    // machine and step both read the parameter: they change together, so the scenario passes under every probe
    let tracker = std::fs::read_to_string(m.root.join("Behavior/MpptTracker.md")).unwrap();
    assert!(tracker.contains("after: \"600 s\""), "{tracker}");
    m.write("Behavior/MpptTracker.md", &tracker.replace("after: \"600 s\"", "after: \"{{Features::Mppt.scanPeriodS}} s\""));
    m.write("Verification/TC-KO-021.md", &scan_tc("TC-KO-021", "Behavior::MpptTracker", "{{Features::Mppt.scanPeriodS}} s"));
    // the worked example's own scan TestCase writes the expected period as a number: without it nothing independent
    // is left to notice a change
    std::fs::remove_file(m.root.join("Verification/TC-KO-002.md")).unwrap();
    let v = screen(&m);
    assert_ne!(subject(&v)["grade"], "killed", "{v:#}");
    // with an independent expected value back (TC-KO-002's `599 s`), the same machine is killed
    m.write("Verification/TC-KO-002.md", &std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/knockout/model/Verification/TC-KO-002.md")).unwrap());
    let v = screen(&m);
    assert_eq!(subject(&v)["grade"], "killed", "{v:#}");
    assert!(detector_ids(&v).iter().any(|d| d.starts_with("TC-KO-002#")), "{v:#}");
}

// ── GH #611: without --config, a placeholder an execution reads says so instead of a parse error ──

const NEEDS: &str = "reads feature parameter Features::Fast.holdMs: run with --config <CONF>";

/// `Model::new()` plus everything the execution paths need: `Hold` (whose `after:` reads `holdMs`) exhibited by
/// `Ctl`, a part of composite `Sys`; `Hold80` (hard-coded) tested by a step that reads `holdMs`; a requirement, an
/// FMEA with an injection and a design value for knockout.
fn exec_model() -> Model {
    let m = Model::new();
    m.write("REQ-XX-001.md", "---\ntype: Requirement\nid: REQ-XX-001\nname: hold\nstatus: approved\nreqDomain: software\n---\n\nThe controller shall hold.\n");
    m.write("Ctl.md", "---\ntype: PartDef\nname: Ctl\ndomain: software\nexhibitsStates: [Behavior::Hold]\nsatisfies: [REQ-XX-001]\n---\n\nThe controller.\n");
    m.write("Sys.md", "---\ntype: PartDef\nname: Sys\nfeatures:\n  - {name: c, typedBy: Ctl}\n---\n\nThe system.\n");
    m.write("Grid.md", "---\ntype: PartDef\nname: Grid\nfeatures:\n  - {name: maxV, value: 230, unit: V}\n---\n\nGrid limits.\n");
    m.write("FMEA-XX-001.md", "---\ntype: FMEASheet\nid: FMEA-XX-001\nname: \"FMEA\"\nstatus: draft\nentries:\n  - {id: FM-XX-001, ref: Ctl, failureMode: \"dead\", injection: [{kind: silent}]}\n---\n");
    m.write("Behavior/Hold80.md", HOLD80);
    let verifies = |s: String| s.replace("appliesWhen: Features::Fast\n", "appliesWhen: Features::Fast\nverifies: [REQ-XX-001]\n");
    m.write("Verification/TC-XX-001.md", &verifies(tc("TC-XX-001", "Behavior::Hold", "```gherkin\nFeature: Hold\n\n  Scenario: holds\n    When 300 ms elapses\n    Then Hold is in state Done\n```\n")));
    m.write("Verification/TC-XX-002.md", &verifies(tc("TC-XX-002", "Behavior::Hold80", "```gherkin\nFeature: Hold80\n\n  Scenario: done at the hold time\n    When {{Features::Fast.holdMs}} ms elapses\n    Then Hold80 is in state Done\n```\n")));
    m.write("Verification/TC-XX-003.md", &verifies(tc("TC-XX-003", "Sys", "```gherkin\nFeature: Sys\n\n  @invariant\n  Scenario: the controller holds\n    When 300 ms elapses\n    Then c is in state Done\n```\n").replace("testLevel: L2", "testLevel: L3")));
    m
}

/// `out` says the placeholder needs a Configuration and lists the two of them, and no parse error points at the braces.
fn says_run_with_config(out: &str, what: &str) {
    assert!(out.contains(NEEDS), "{what}: {out}");
    let line = out.lines().find(|l| l.contains(NEEDS)).unwrap();
    assert!(line.contains("CONF-XX-A") && line.contains("CONF-XX-B"), "{what}: the Configurations are listed: {out}");
    assert!(!out.contains("unexpected character"), "{what}: {out}");
    assert!(!out.contains("panicked"), "{what}: {out}");
}

#[test]
fn without_a_configuration_every_execution_path_asks_for_one() {
    let m = exec_model();
    // the machine reads the parameter
    for args in [&["simulate", "TC-XX-001"][..], &["simulate", "Behavior::Hold"], &["simulate", "TC-XX-003"], &["compile", "Behavior::Hold"], &["mutate", "Behavior::Hold"], &["inject", "Sys"]] {
        let (o, c) = m.run(args);
        assert_ne!(c, 0, "{args:?}: {o}");
        says_run_with_config(&o, &format!("{args:?}"));
    }
    // a step reads it (the machine is hard-coded)
    for args in [&["simulate", "TC-XX-002"][..], &["mutate", "Behavior::Hold80"]] {
        let (o, c) = m.run(args);
        assert_ne!(c, 0, "{args:?}: {o}");
        says_run_with_config(&o, &format!("{args:?}"));
    }
    for cmd in ["requirement-coverage", "exec-coverage"] {
        let (o, _) = m.run(&[cmd]);
        assert!(o.contains("could not run"), "{cmd}: {o}");
        says_run_with_config(&o, cmd);
        assert!(!o.contains("it uses feature parameters"), "{cmd}: said once: {o}");
        // TC-XX-002: the step's error is its scenario's
        let (o, _) = m.run(&[cmd, "--json"]);
        assert!(!o.contains("unexpected character"), "{cmd}: {o}");
    }
    let (o, _) = m.run(&["knockout", "Grid.maxV"]);
    assert!(o.contains("failing before any probe"), "{o}");
    for tc in ["TC-XX-001", "TC-XX-002", "TC-XX-003"] {
        assert!(o.lines().any(|l| l.contains(tc) && l.contains(NEEDS) && l.contains("CONF-XX-A, CONF-XX-B")), "knockout {tc}: {o}");
    }
    assert!(!o.contains("unexpected character"), "{o}");
    // validate is unaffected: it checks at the defaults
    let (o, _) = m.run(&["validate"]);
    assert!(!o.contains(NEEDS) && !o.contains("unexpected character"), "{o}");
}

#[test]
fn with_a_configuration_the_paths_run() {
    let m = exec_model();
    for args in [&["simulate", "TC-XX-001", "--config", "CONF-XX-A"][..], &["simulate", "TC-XX-002", "--config", "CONF-XX-A"], &["simulate", "TC-XX-003", "--config", "CONF-XX-A"]] {
        let (o, c) = m.run(args);
        assert_eq!(c, 0, "{args:?}: {o}");
        assert!(!o.contains("reads feature parameter"), "{args:?}: {o}");
    }
}

#[test]
fn many_configurations_are_pointed_to_not_listed() {
    let m = exec_model();
    for n in ["C", "D", "E", "F"] {
        let id = format!("CONF-XX-{n}");
        m.write(&format!("Configurations/{id}.md"), &format!("---\ntype: Configuration\nid: {id}\nname: \"{id}\"\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Fast: true\n  Features::Slow: false\nparameterBindings:\n  Features::Fast.req: 5\n---\n\nA product.\n"));
    }
    for args in [&["simulate", "TC-XX-001"][..], &["simulate", "TC-XX-002"]] {
        let (o, _) = m.run(args);
        let line = o.lines().find(|l| l.contains(NEEDS)).unwrap_or_else(|| panic!("{args:?}: {o}"));
        assert!(line.contains("list Configuration") && line.contains('6'), "{args:?}: {o}");
        assert!(!line.contains("CONF-XX-A"), "{args:?}: six are not listed: {o}");
    }
}
