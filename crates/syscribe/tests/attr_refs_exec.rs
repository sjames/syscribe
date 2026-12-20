//! TC-TRS-ATTRREF-006 (REQ-TRS-ATTRREF-006, GH #590): executable state machines and scenario steps read
//! `{{Elem.attr}}` design values — units become quantities, feature parameters keep precedence, a product
//! line reads the projected value, and an unresolvable reference is `E331`, never a crash.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

struct Model {
    root: PathBuf,
}

const GRID: &str = "---\ntype: PartDef\nname: Grid\nfeatures:\n  - {name: clearingMs, value: CLEARING, unit: ms}\n  - {name: maxV, value: 253, unit: V}\n  - {name: limitPu, value: 1.1}\n  - {name: holdMs, value: 100, unit: ms, appliesWhen: Features::Fast}\n  - {name: holdMs, value: 300, unit: ms, appliesWhen: Features::Slow}\n---\n\nGrid limits.\n";

/// Normal -(pu above the limit)-> Excursion -(after the clearing time)-> Tripped; Normal -(u above maxV)-> Over.
const MONITOR: &str = "---\ntype: StateDef\nname: Monitor\nvariables:\n  - {name: u, value: \"230\", unit: V}\nsubStates:\n  - name: Normal\n    isInitial: true\n    transitions:\n      - {target: Excursion, accept: {payload: Sample, as: s}, guard: \"s.pu > {{Grid.limitPu}}\"}\n      - {target: Over, accept: {when: \"u > {{Grid.maxV}}\"}}\n  - name: Excursion\n    transitions:\n      - {target: Tripped, accept: {after: \"{{Grid.clearingMs}}\"}}\n  - name: Tripped\n  - name: Over\n---\n\nThe grid monitor.\n";

const SCENARIOS: &str = "```gherkin\nFeature: Monitor\n\n  Scenario: trips at the clearing time\n    When Sample is injected with pu = 1.2\n    Then Monitor is in state Excursion\n    When 599 ms elapses\n    Then Monitor is in state Excursion\n    When 1 ms elapses\n    Then Monitor is in state Tripped\n\n  Scenario: waits {{Grid.clearingMs}}\n    When Sample is injected with pu = {{Grid.limitPu}} + 0.05\n    And {{Grid.clearingMs}} elapses\n    Then Monitor is in state Tripped\n\n  Scenario: over voltage\n    Then u < {{Grid.maxV}}\n    When u becomes 260 V\n    Then Monitor is in state Over\n```\n";

impl Model {
    fn new(clearing: &str) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-attrref-exec-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let m = Model { root };
        m.write("_index.md", "---\ntype: Package\nname: Root\n---\n");
        m.write("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nThe feature model.\n");
        m.write("Features/Fast.md", "---\nid: FEAT-X-FAST\ntype: FeatureDef\nname: Fast\nparameters:\n  - {name: holdMs, type: ScalarValues::Integer, default: 50}\n---\n\nFast profile.\n");
        m.write("Features/Slow.md", "---\nid: FEAT-X-SLOW\ntype: FeatureDef\nname: Slow\n---\n\nSlow profile.\n");
        for (id, fast) in [("CONF-X-FAST", true), ("CONF-X-SLOW", false)] {
            m.write(
                &format!("Configurations/{id}.md"),
                &format!("---\ntype: Configuration\nid: {id}\nname: \"{id}\"\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Fast: {fast}\n  Features::Slow: {}\n---\n\nA product.\n", !fast),
            );
        }
        m.write("Design/Grid.md", &GRID.replace("CLEARING", clearing));
        m.write("Behavior/Monitor.md", MONITOR);
        m.write("Verification/TC-X-001.md", &tc("TC-X-001", "Behavior::Monitor", SCENARIOS));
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
    format!("---\ntype: TestCase\nid: {id}\nname: \"{id}\"\nstatus: active\ntestLevel: L2\nsubject: {subject}\n---\n\n{body}")
}

fn verdicts(v: &Value) -> Vec<(String, String)> {
    v["verdicts"].as_array().unwrap_or(&Vec::new()).iter().map(|x| (x["scenario"].as_str().or(x["title"].as_str()).unwrap_or("").to_string(), x["status"].as_str().unwrap_or("").to_string())).collect()
}

fn codes<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).collect()
}

#[test]
fn a_timer_reads_a_value_with_its_unit_and_the_hash_follows_the_value() {
    let m = Model::new("600");
    let (v, c, o) = m.simulate(&["TC-X-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(verdicts(&v).iter().all(|(_, s)| s == "pass"), "{o}");
    let hash = v["machineHash"].as_str().unwrap().to_string();

    // 700 ms: the scenario that expects the trip at 600 ms fails, and the machine is another machine
    let m2 = Model::new("700");
    let (v2, c2, o2) = m2.simulate(&["TC-X-001"]);
    assert_eq!(c2, 2, "{o2}");
    let vs = verdicts(&v2);
    assert!(vs.iter().any(|(t, s)| t == "trips at the clearing time" && s == "fail"), "{o2}");
    // the step waits the referenced value, so it still passes
    assert!(vs.iter().any(|(t, s)| t == "waits {{Grid.clearingMs}}" && s == "pass"), "{o2}");
    assert_ne!(v2["machineHash"].as_str().unwrap(), hash);
}

#[test]
fn guards_and_steps_read_dimensioned_and_plain_values_and_titles_keep_the_reference() {
    let m = Model::new("600");
    let (v, c, o) = m.simulate(&["TC-X-001"]);
    assert_eq!(c, 0, "{o}");
    let titles: Vec<String> = verdicts(&v).into_iter().map(|(t, _)| t).collect();
    assert!(titles.contains(&"waits {{Grid.clearingMs}}".to_string()), "{titles:?}");
    assert!(titles.contains(&"over voltage".to_string()), "{titles:?}");
    // validate: no parse error at the braces (E882/E886/E935) and no E331
    let (out, _) = m.run(&["validate"]);
    for code in ["E331", "E882", "E886", "E935"] {
        assert!(codes(&out, code).is_empty(), "{code}: {out}");
    }
}

#[test]
fn a_feature_parameter_reference_is_left_to_the_projection() {
    let m = Model::new("600");
    m.write(
        "Behavior/Hold.md",
        "---\ntype: StateDef\nname: Hold\nappliesWhen: Features::Fast\nsubStates:\n  - name: Waiting\n    isInitial: true\n    transitions:\n      - {target: Done, accept: {after: \"{{Features::Fast.holdMs}} ms\"}}\n  - name: Done\n---\n\nHolds.\n",
    );
    m.write(
        "Verification/TC-X-002.md",
        &(tc("TC-X-002", "Behavior::Hold", "```gherkin\nFeature: Hold\n\n  Scenario: holds\n    When 50 ms elapses\n    Then Hold is in state Done\n```\n").replace("status: active", "status: active\nappliesWhen: Features::Fast")),
    );
    // the base model leaves the placeholder: the machine does not lower
    let (o, c) = m.run(&["simulate", "TC-X-002"]);
    assert_ne!(c, 0, "{o}");
    assert!(o.contains("{{Features::Fast.holdMs}}"), "{o}");
    assert!(!o.contains("E331"), "{o}");
    // the projection substitutes it
    let (v, c, o) = m.simulate(&["TC-X-002", "--config", "CONF-X-FAST"]);
    assert_eq!(c, 0, "{o}");
    assert!(verdicts(&v).iter().all(|(_, s)| s == "pass"), "{o}");
}

#[test]
fn simulate_with_a_configuration_reads_the_projected_value() {
    let m = Model::new("600");
    m.write(
        "Behavior/Holder.md",
        "---\ntype: StateDef\nname: Holder\nsubStates:\n  - name: Waiting\n    isInitial: true\n    transitions:\n      - {target: Done, accept: {after: \"{{Grid.holdMs}}\"}}\n  - name: Done\n---\n\nHolds for the product's hold time.\n",
    );
    m.write(
        "Verification/TC-X-003.md",
        &tc("TC-X-003", "Behavior::Holder", "```gherkin\nFeature: Holder\n\n  Scenario: still holding at 250 ms\n    When 250 ms elapses\n    Then Holder is in state Waiting\n```\n"),
    );
    let (v, c, o) = m.simulate(&["TC-X-003", "--config", "CONF-X-SLOW"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(verdicts(&v), [("still holding at 250 ms".to_string(), "pass".to_string())], "{o}");
    let (v, c, o) = m.simulate(&["TC-X-003", "--config", "CONF-X-FAST"]);
    assert_eq!(c, 2, "{o}");
    assert_eq!(verdicts(&v), [("still holding at 250 ms".to_string(), "fail".to_string())], "{o}");
}

#[test]
fn unresolvable_references_in_machines_are_e331_never_a_crash() {
    let m = Model::new("600");
    m.write(
        "Design/Bad.md",
        "---\ntype: PartDef\nname: Bad\nfeatures:\n  - {name: viaParam, value: \"{{Features::Fast.holdMs}}\"}\n---\n\nA value bound to a feature parameter.\n",
    );
    m.write(
        "Behavior/Broken.md",
        "---\ntype: StateDef\nname: Broken\nsubStates:\n  - name: A\n    isInitial: true\n    transitions:\n      - {target: B, accept: {payload: Go, as: g}, guard: \"g.x > {{Grid.noSuchAttr}}\"}\n      - {target: B, accept: {after: \"{{Grid.clearingMs}} ms\"}}\n      - {target: B, accept: {payload: Stop, as: s}, guard: \"s.x > {{Bad.viaParam}}\"}\n  - name: B\n---\n\nBroken references.\n",
    );
    m.write(
        "Verification/TC-X-004.md",
        &tc("TC-X-004", "Behavior::Broken", "```gherkin\nFeature: Broken\n\n  Scenario: go\n    When Go is injected with x = 1\n    Then Broken is in state B\n```\n"),
    );
    let (out, c) = m.run(&["validate"]);
    assert_eq!(c, 1, "{out}");
    let e331 = codes(&out, "E331");
    assert!(e331.iter().any(|l| l.contains("Grid.noSuchAttr") && l.contains("Broken")), "{out}");
    assert!(e331.iter().any(|l| l.contains("Grid.clearingMs") && l.contains("ms")), "{out}");
    // GH #601 (REQ-TRS-VARVAL-006 #bound): an attribute bound to a parameter reads as its placeholder, not E331
    assert!(e331.iter().all(|l| !l.contains("Bad.viaParam")), "{out}");
    // the machine is checked with a stand-in: no parse error points at the braces
    for code in ["E882", "E935"] {
        assert!(codes(&out, code).iter().all(|l| !l.contains("Broken")), "{code}: {out}");
    }
    let (o, c) = m.run(&["simulate", "TC-X-004"]);
    assert_ne!(c, 0, "{o}");
    assert!(o.contains("E331") && o.contains("Grid.noSuchAttr"), "{o}");
    assert!(!o.contains("panicked"), "{o}");
}

#[test]
fn an_unresolvable_reference_in_a_step_is_e331_and_not_e886() {
    let m = Model::new("600");
    m.write(
        "Verification/TC-X-005.md",
        &tc("TC-X-005", "Behavior::Monitor", "```gherkin\nFeature: Steps\n\n  Scenario: bad step\n    When {{Grid.nope}} elapses\n    Then Monitor is in state Normal\n```\n"),
    );
    let (out, _) = m.run(&["validate"]);
    assert!(codes(&out, "E331").iter().any(|l| l.contains("Grid.nope")), "{out}");
    assert!(codes(&out, "E886").iter().all(|l| !l.contains("TC-X-005")), "{out}");
    let (v, c, o) = m.simulate(&["TC-X-005"]);
    assert_ne!(c, 0, "{o}");
    assert!(verdicts(&v).iter().all(|(_, s)| s == "error"), "{o}");
    assert!(o.contains("{{Grid.nope}}"), "{o}");
}

#[test]
fn refs_lists_a_machine_that_reads_the_value() {
    let m = Model::new("600");
    let (o, c) = m.run(&["refs", "Grid.clearingMs", "--json"]);
    assert_eq!(c, 0, "{o}");
    let v: Value = serde_json::from_str(&o).unwrap();
    let uses = v["uses"].as_array().unwrap();
    assert!(uses.iter().any(|u| u["element"] == "Behavior::Monitor" && u["in"] == "machine"), "{o}");
    assert!(uses.iter().any(|u| u["element"] == "TC-X-001" && u["in"] == "body"), "{o}");
    let (o, _) = m.run(&["refs", "Grid.clearingMs"]);
    assert!(o.contains("| Behavior::Monitor | StateDef | state machine |"), "{o}");
}
