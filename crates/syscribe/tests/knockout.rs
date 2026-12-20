//! TC-TRS-KNOCKOUT-001..009 (REQ-TRS-KNOCKOUT-002..010, GH #585, ADR-SYS-KNOCKOUT-001): knockout screens for
//! design values. Each test copies `examples/knockout/model` to a scratch directory and adds what it needs.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

struct M {
    root: PathBuf,
}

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

/// Files every test adds to the worked example: a task only a finding checks (E693), a budget, a boolean, values
/// that are not screened, a derived parameter, an optional feature that gates a part, an ambiguous name and a
/// scenario that fails before any probe.
const EXTRA: &[(&str, &str)] = &[
    ("Software/_index.md", "---\ntype: Package\nname: Software\n---\n\nSoftware.\n"),
    ("Software/Task.md", "---\ntype: PartDef\nname: Task\ndomain: software\nperiod: \"10 ms\"\nwcet: \"4 ms\"\ndeadline: \"4.2 ms\"\n---\n\nA periodic task.\n"),
    ("Software/App.md", "---\ntype: PartDef\nname: App\ndomain: software\nallocatedTo: [Hardware::Mcu]\nram: \"75 kB\"\n---\n\nThe application.\n"),
    ("Hardware/_index.md", "---\ntype: Package\nname: Hardware\n---\n\nHardware.\n"),
    ("Hardware/Mcu.md", "---\ntype: PartDef\nname: Mcu\ndomain: hardware\nramCapacity: \"100 kB\"\nmargin: 80\n---\n\nThe microcontroller.\n"),
    (
        "Architecture/Panel.md",
        "---\ntype: PartDef\nname: Panel\nfeatures:\n  - {name: label, value: \"front panel\"}\n  - {name: formula, value: \"a + b\"}\n  - {name: mass, unit: kg}\n  - {name: hasDisplay, value: true}\n---\n\nThe front panel.\n",
    ),
    ("Architecture/Camera.md", "---\ntype: PartDef\nname: Camera\nappliesWhen: Features::Camera\nfeatures:\n  - {name: fps, value: 30}\n---\n\nThe optional camera.\n"),
    ("Architecture/Fan.md", "---\ntype: PartDef\nname: Fan\nfeatures:\n  - {name: rpm, value: 1200}\n---\n\nA fan.\n"),
    ("Behavior/Fan.md", "---\ntype: PartDef\nname: Fan\nfeatures:\n  - {name: rpm, value: 1300}\n---\n\nAnother fan.\n"),
    (
        "Features/Camera.md",
        "---\nid: FEAT-KO-CAM\ntype: FeatureDef\nname: Camera\nparameters:\n  - {name: fps, type: ScalarValues::Integer, default: 30}\n  - {name: frameMs, type: ScalarValues::Integer, derivedFrom: \"1000 / Features::Camera.fps\"}\n---\n\nAn optional camera.\n",
    ),
    (
        "Verification/TC-KO-003.md",
        "---\ntype: TestCase\nid: TC-KO-003\nname: \"Red\"\nstatus: active\ntestLevel: L2\nsubject: Behavior::GridMonitor\nverifies: [REQ-KO-004]\n---\n\n```gherkin\nFeature: Red\n\n  Scenario: a wrong expectation\n    When Sample is injected with v = 1.05\n    Then GridMonitor is in state Tripped\n```\n",
    ),
];

impl M {
    fn new() -> M {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-knockout-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
        let _ = std::fs::remove_dir_all(&root);
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/knockout/model"), &root);
        let m = M { root };
        for (p, c) in EXTRA {
            m.w(p, c);
        }
        // the camera feature is off in both products
        for c in ["US", "IN"] {
            let p = format!("Configurations/CONF-KO-{c}.md");
            let t = m.r(&p).replace("  Features::Mppt: true\n", "  Features::Mppt: true\n  Features::Camera: false\n");
            m.w(&p, &t);
        }
        m
    }

    fn w(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    fn r(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap()
    }

    fn sy(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
    }

    fn json(&self, args: &[&str]) -> Value {
        let mut a = vec!["knockout", "--json"];
        a.extend_from_slice(args);
        let (o, e, c) = self.sy(&a);
        assert_eq!(c, 0, "{o}{e}");
        serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}"))
    }

    fn w333(&self) -> Vec<String> {
        let (o, _, _) = self.sy(&["validate"]);
        o.lines().filter(|l| l.contains("| W333 |")).map(str::to_string).collect()
    }

    /// Every file under the root with its content.
    fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(d: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else {
                    out.insert(p.clone(), std::fs::read(&p).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.root, &mut out);
        out
    }
}

fn subject<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["subjects"].as_array().unwrap().iter().find(|s| s["subject"] == key).unwrap_or_else(|| panic!("{key} not in {v:#}"))
}

fn grade(v: &Value, key: &str) -> String {
    subject(v, key)["grade"].as_str().unwrap().to_string()
}

fn kinds(v: &Value, key: &str) -> Vec<String> {
    let mut k: Vec<String> = subject(v, key)["detectors"].as_array().unwrap().iter().map(|d| d["kind"].as_str().unwrap().to_string()).collect();
    k.dedup();
    k
}

fn probes(v: &Value, key: &str) -> Vec<String> {
    subject(v, key)["probes"].as_array().unwrap().iter().map(|p| p["value"].as_str().unwrap().to_string()).collect()
}

// ── TC-TRS-KNOCKOUT-001: subjects and probes (REQ-TRS-KNOCKOUT-002) ─────────

#[test]
fn ladder_is_the_documented_decimal_ladder() {
    let m = M::new();
    let v = m.json(&["Battery.capacityWh", "Panel.hasDisplay", "Features::Grid.reconnectDelayS", "Features::Grid.overVoltagePu"]);
    assert_eq!(probes(&v, "Architecture::Battery.capacityWh"), ["146.916", "120.204", "267.12", "66.78", "0", "-133.56"]);
    let rings: Vec<&str> = subject(&v, "Architecture::Battery.capacityWh")["probes"].as_array().unwrap().iter().map(|p| p["ring"].as_str().unwrap()).collect();
    assert_eq!(rings, ["near", "near", "far", "far", "knockout", "knockout"]);
    assert_eq!(probes(&v, "Architecture::Panel.hasDisplay"), ["false"]);
    // integer, inside 0..=900: 330, 270, 600, 150, the bounds 0 and 900; no sign flip on a non-negative range
    assert_eq!(probes(&v, "Features::Grid.reconnectDelayS"), ["330", "270", "600", "150", "0", "900"]);
    // clamped to 1.0..1.3; duplicates dropped
    assert_eq!(probes(&v, "Features::Grid.overVoltagePu"), ["1.21", "1", "1.3"]);
    // --rings near stops at the near ring
    let v = m.json(&["Battery.capacityWh", "--rings", "near"]);
    assert_eq!(probes(&v, "Architecture::Battery.capacityWh"), ["146.916", "120.204"]);
}

#[test]
fn values_that_are_not_numbers_booleans_or_literals_are_not_screened_with_the_reason() {
    let m = M::new();
    let v = m.json(&["Panel.label", "Panel.formula"]);
    for k in ["Architecture::Panel.label", "Architecture::Panel.formula"] {
        assert_eq!(grade(&v, k), "not-screened");
        assert!(subject(&v, k)["reason"].as_str().unwrap().contains("not a plain number"), "{v:#}");
    }
    // an attribute with no value is counted in the summary, not listed
    let v = m.json(&["--under", "Architecture"]);
    assert!(v["noValue"].as_u64().unwrap() >= 1, "{v:#}");
    assert!(v["subjects"].as_array().unwrap().iter().all(|s| s["subject"] != "Architecture::Panel.mass"));
    // a derived parameter is not a subject
    let (o, e, c) = m.sy(&["knockout", "Features::Camera.frameMs"]);
    assert_eq!(c, 1, "{o}{e}");
    assert!(e.contains("derived"), "{e}");
}

#[test]
fn whole_model_screen_reports_every_value_and_counts_cited_ones_and_parameters() {
    let m = M::new();
    let v = m.json(&[]);
    assert_eq!(subject(&v, "Architecture::Battery.capacityWh")["counted"], true);
    assert_eq!(subject(&v, "Architecture::Heatsink.junctionLimitC")["counted"], false);
    assert_eq!(subject(&v, "Features::Grid.islandClearS")["counted"], true);
    assert_eq!(subject(&v, "Software::Task.deadline")["counted"], false);
    let counted = v["subjects"].as_array().unwrap().iter().filter(|s| s["counted"] == true && s["grade"] != "not-screened").count();
    assert_eq!(v["counted"].as_u64().unwrap() as usize, counted);
}

#[test]
fn a_screen_writes_no_model_file() {
    let m = M::new();
    let before = m.snapshot();
    m.sy(&["knockout", "--config", "CONF-KO-US", "--findings", "--slack"]);
    m.sy(&["knockout", "--all-configs"]);
    assert_eq!(before, m.snapshot());
}

// ── TC-TRS-KNOCKOUT-002: D1–D3 and the indicators (REQ-TRS-KNOCKOUT-003) ────

#[test]
fn constraint_budget_and_parameter_constraint_detectors() {
    let m = M::new();
    let v = m.json(&["--config", "CONF-KO-US", "Heatsink.maxTempC", "Battery.capacityWh", "App.ram", "Features::Grid.reconnectDelayS"]);
    assert_eq!(grade(&v, "Architecture::Heatsink.maxTempC"), "killed");
    assert_eq!(kinds(&v, "Architecture::Heatsink.maxTempC"), ["constraint"]);
    // a one-sided loose bound: only the knockout probe (0) breaks it
    assert_eq!(grade(&v, "Architecture::Battery.capacityWh"), "loose");
    assert_eq!(subject(&v, "Architecture::Battery.capacityWh")["detectors"][0]["down"], "0");
    // 75 kB of 100 kB under an 80 % margin: +10 % is over the limit
    assert_eq!(grade(&v, "Software::App.ram"), "killed");
    assert_eq!(kinds(&v, "Software::App.ram"), ["budget"]);
    assert_eq!(grade(&v, "Features::Grid.reconnectDelayS"), "killed");
    assert_eq!(kinds(&v, "Features::Grid.reconnectDelayS"), ["parameterConstraint"]);
}

#[test]
fn indicators_grade_mentioned_exported_and_list_unwired_copies() {
    let m = M::new();
    let v = m.json(&["--config", "CONF-KO-US", "--detectors", "constraints,budgets,params"]);
    assert_eq!(grade(&v, "Features::Grid.nominalFrequencyHz"), "mentioned-only");
    assert_eq!(subject(&v, "Features::Grid.nominalFrequencyHz")["indicators"]["mentions"][0]["element"], "REQ-KO-003");
    assert_eq!(grade(&v, "Features::Grid.maxPowerW"), "exported");
    assert_eq!(subject(&v, "Features::Grid.maxPowerW")["indicators"]["exportedVars"], json!(["MAX_POWER_W"]));
    assert_eq!(grade(&v, "Features::Mppt.scanPeriodS"), "unnoticed");
    let copies = &subject(&v, "Features::Mppt.scanPeriodS")["indicators"]["copies"];
    assert!(copies.as_array().unwrap().iter().any(|c| c["element"] == "Behavior::MpptTracker" && c["in"] == "machine" && c["literal"] == "600"), "{copies:#}");
    assert!(copies.as_array().unwrap().iter().any(|c| c["element"] == "TC-KO-002" && c["in"] == "scenario"), "{copies:#}");
}

// ── TC-TRS-KNOCKOUT-003: D4 scenarios (REQ-TRS-KNOCKOUT-004) ────────────────

#[test]
fn a_scenario_of_a_machine_that_reads_the_parameter_kills_it() {
    let m = M::new();
    let v = m.json(&["--config", "CONF-KO-US", "Features::Grid.overVoltagePu", "Features::Mppt.scanPeriodS"]);
    assert_eq!(grade(&v, "Features::Grid.overVoltagePu"), "killed");
    assert_eq!(kinds(&v, "Features::Grid.overVoltagePu"), ["scenario"]);
    assert!(subject(&v, "Features::Grid.overVoltagePu")["detectors"].as_array().unwrap().iter().any(|d| d["id"].as_str().unwrap().starts_with("TC-KO-001#")));
    // the tracker hard-codes 600 s: its scenarios never read the parameter
    assert_eq!(grade(&v, "Features::Mppt.scanPeriodS"), "unnoticed");
    assert!(kinds(&v, "Features::Mppt.scanPeriodS").is_empty());
    // the red scenario is listed and excluded, and the screen goes on
    let red = v["baselineFailing"].as_array().unwrap();
    assert!(red.iter().any(|n| n["testCase"] == "TC-KO-003" && n["status"] == "fail"), "{red:#?}");
    let (o, _, c) = m.sy(&["knockout", "--config", "CONF-KO-US", "Features::Grid.overVoltagePu"]);
    assert_eq!(c, 0);
    assert!(o.contains("Scenarios failing before any probe") && o.contains("TC-KO-003"), "{o}");
}

// ── TC-TRS-KNOCKOUT-011: design values read by machines and steps (REQ-TRS-KNOCKOUT-011, GH #590) ──

/// A tracker whose scan period is a design value (`Tracker.scanPeriodS`, 600 s), mirroring model_gti's MPPT machine
/// with the literal `600 s` replaced by the reference.
const TRACKER: &str = "---\ntype: PartDef\nname: Tracker\nfeatures:\n  - {name: scanPeriodS, value: 600, unit: s}\n---\n\nThe MPPT tracker.\n";

/// The subject key of the tracker's scan period.
const K: &str = "Architecture::Tracker.scanPeriodS";

fn scan_tc(id: &str, subject: &str, wait: &str) -> String {
    format!(
        "---\ntype: TestCase\nid: {id}\nname: \"Scan\"\nstatus: active\ntestLevel: L2\nsubject: {subject}\nverifies: [REQ-KO-005]\n---\n\n```gherkin\nFeature: Scan\n\n  Scenario: no scan before the period\n    When 599 s elapses\n    Then {m} is in state Tracking\n\n  Scenario: the scan starts at the period\n    When {wait} elapses\n    Then {m} is in state Scanning\n```\n",
        m = subject.rsplit("::").next().unwrap()
    )
}

#[test]
fn a_machine_that_reads_a_design_value_kills_it_on_the_base_model() {
    let m = M::new();
    m.w("Architecture/Tracker.md", TRACKER);
    m.w(
        "Behavior/ScanTimer.md",
        "---\ntype: StateDef\nname: ScanTimer\nsubStates:\n  - name: Tracking\n    isInitial: true\n    transitions:\n      - {target: Scanning, accept: {after: \"{{Tracker.scanPeriodS}}\"}}\n  - name: Scanning\n---\n\nScans every {{Tracker.scanPeriodS}}.\n",
    );
    m.w("Verification/TC-KO-010.md", &scan_tc("TC-KO-010", "Behavior::ScanTimer", "600 s"));
    let v = m.json(&["Tracker.scanPeriodS"]);
    assert_eq!(grade(&v, K), "killed", "{v:#}");
    assert_eq!(kinds(&v, K), ["scenario"]);
    assert!(subject(&v, K)["detectors"].as_array().unwrap().iter().any(|d| d["id"].as_str().unwrap().starts_with("TC-KO-010#")), "{v:#}");
}

#[test]
fn a_scenario_step_that_reads_a_design_value_kills_it() {
    let m = M::new();
    m.w("Architecture/Tracker.md", TRACKER);
    // the machine hard-codes 600 s (as MpptTracker does); the step waits the design value
    m.w("Verification/TC-KO-011.md", &scan_tc("TC-KO-011", "Behavior::MpptTracker", "{{Tracker.scanPeriodS}}"));
    let v = m.json(&["Tracker.scanPeriodS"]);
    assert_eq!(grade(&v, K), "killed", "{v:#}");
    assert_eq!(kinds(&v, K), ["scenario"]);
    assert!(subject(&v, K)["detectors"].as_array().unwrap().iter().any(|d| d["id"].as_str().unwrap().starts_with("TC-KO-011#")), "{v:#}");
}

#[test]
fn a_machine_that_hard_codes_the_number_does_not_kill_the_design_value() {
    let m = M::new();
    m.w("Architecture/Tracker.md", TRACKER);
    let v = m.json(&["Tracker.scanPeriodS"]);
    assert_ne!(grade(&v, K), "killed", "{v:#}");
    assert!(!kinds(&v, K).contains(&"scenario".to_string()), "{v:#}");
}

// ── TC-TRS-KNOCKOUT-004: D5 findings (REQ-TRS-KNOCKOUT-005) ─────────────────

#[test]
fn findings_detector_is_opt_in_and_lists_its_excluded_codes() {
    let m = M::new();
    let v = m.json(&["Task.deadline"]);
    assert_eq!(grade(&v, "Software::Task.deadline"), "unnoticed");
    let v = m.json(&["Task.deadline", "--findings"]);
    assert_eq!(grade(&v, "Software::Task.deadline"), "killed", "{v:#}");
    assert_eq!(kinds(&v, "Software::Task.deadline"), ["finding"]);
    let ids: Vec<&str> = subject(&v, "Software::Task.deadline")["detectors"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
    // the down probes 3.78 ms and 2.1 ms raise the same finding: one detector
    assert_eq!(ids.iter().filter(|i| i.starts_with("E693")).count(), 1, "{ids:?}");
    for code in ["W090", "W095", "W096", "E331", "W333"] {
        assert!(v["excludedCodes"].as_array().unwrap().iter().any(|c| c == code), "{code}");
    }
    let (o, _, _) = m.sy(&["knockout", "Task.deadline", "--findings"]);
    assert!(o.contains("never counted") && o.contains("W090"), "{o}");
}

// ── TC-TRS-KNOCKOUT-005: grades, report, score, gate (REQ-TRS-KNOCKOUT-006) ─

#[test]
fn report_puts_survivors_first_with_detectors_and_brackets() {
    let m = M::new();
    let (o, _, c) = m.sy(&["knockout", "--config", "CONF-KO-US", "--detectors", "constraints,budgets,params"]);
    assert_eq!(c, 0);
    let rows: Vec<&str> = o.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| Subject")).collect();
    let first_non_survivor = rows.iter().position(|r| !(r.contains("| unnoticed |") || r.contains("| mentioned-only |"))).unwrap();
    assert!(rows[first_non_survivor..].iter().all(|r| !r.contains("| unnoticed |") && !r.contains("| mentioned-only |")), "{o}");
    assert!(o.contains("Architecture::Heatsink.maxTempC | 85 | killed | yes | constraint REQ-KO-002#requires[0]"), "{o}");
    assert!(o.contains("up [—, 94]"), "{o}");
    let v = m.json(&["--config", "CONF-KO-US"]);
    for k in ["lens", "subjects", "baselineFailing", "score", "counted", "verified", "truncated"] {
        assert!(v.get(k).is_some(), "{k}: {v:#}");
    }
    assert_eq!(v["lens"], "CONF-KO-US");
}

#[test]
fn slack_bisects_the_bracket_to_the_flip_value() {
    let m = M::new();
    let v = m.json(&["Heatsink.maxTempC", "--slack"]);
    let up = &subject(&v, "Architecture::Heatsink.maxTempC")["bracket"]["up"];
    // maxTempC <= junctionLimitC (90): the first integer value that flips is 91
    assert_eq!(up["flip"], "91", "{up:#}");
    assert!(up["bisections"].as_u64().unwrap() <= 20);
}

#[test]
fn min_score_gates_and_knockout_ring_near_stops_counting_loose() {
    let m = M::new();
    let v = m.json(&["--config", "CONF-KO-US", "--detectors", "constraints,budgets,params"]);
    let all = v["score"].as_f64().unwrap();
    assert!(all < 100.0);
    let (_, e, c) = m.sy(&["knockout", "--config", "CONF-KO-US", "--detectors", "constraints,budgets,params", "--min-score", "100"]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("below the required"), "{e}");
    let (_, _, c) = m.sy(&["knockout", "--config", "CONF-KO-US", "--detectors", "constraints,budgets,params", "--min-score", "1"]);
    assert_eq!(c, 0);
    m.w(".syscribe.toml", "[references]\nknockout = true\nknockout_ring = \"near\"\n");
    let v = m.json(&["--config", "CONF-KO-US", "--detectors", "constraints,budgets,params"]);
    assert!(v["score"].as_f64().unwrap() < all, "loose stops counting: {} vs {all}", v["score"]);
    // a malformed knockout_ring is W094 and the default applies
    m.w(".syscribe.toml", "[references]\nknockout_ring = \"far\"\n");
    let (o, _, _) = m.sy(&["validate"]);
    assert!(o.lines().any(|l| l.contains("W094") && l.contains("knockout_ring")), "{o}");
}

#[test]
fn an_ambiguous_or_unknown_subject_is_a_usage_error() {
    let m = M::new();
    let (o, e, c) = m.sy(&["knockout", "Fan.rpm"]);
    assert_eq!(c, 1, "{o}{e}");
    assert!(e.contains("Architecture::Fan") && e.contains("Behavior::Fan"), "{e}");
    let (_, e, c) = m.sy(&["knockout", "Nope.x"]);
    assert_eq!(c, 1);
    assert!(e.contains("does not resolve"), "{e}");
    let (_, e, c) = m.sy(&["knockout", "Battery.nothing"]);
    assert_eq!(c, 1);
    assert!(e.contains("capacityWh"), "{e}");
    let (_, e, c) = m.sy(&["knockout", "--rings", "middle"]);
    assert_eq!(c, 1);
    assert!(e.contains("--rings"), "{e}");
}

// ── TC-TRS-KNOCKOUT-006: product lines (REQ-TRS-KNOCKOUT-007) ───────────────

#[test]
fn a_holder_gated_out_of_the_configuration_is_inactive() {
    let m = M::new();
    let v = m.json(&["--config", "CONF-KO-US", "Architecture::Camera.fps", "Features::Camera.fps"]);
    for k in ["Architecture::Camera.fps", "Features::Camera.fps"] {
        assert_eq!(grade(&v, k), "not-screened");
        assert!(subject(&v, k)["reason"].as_str().unwrap().starts_with("inactive"), "{v:#}");
    }
}

#[test]
fn all_configs_prints_a_matrix_and_the_worst_grade() {
    let m = M::new();
    // in India the reconnection delay is 600 s: only the knockout probe breaks `>= 300`
    let p = "Configurations/CONF-KO-IN.md";
    m.w(p, &m.r(p).replace("Features::Grid.reconnectDelayS: 300", "Features::Grid.reconnectDelayS: 600"));
    let (o, _, c) = m.sy(&["knockout", "--all-configs", "--detectors", "constraints,budgets,params"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains("| Subject | CONF-KO-IN | CONF-KO-US | Overall |"), "{o}");
    assert!(o.contains("| Features::Grid.reconnectDelayS | loose | killed | loose |"), "{o}");
    let a = vec!["knockout", "--json", "--all-configs", "--detectors", "constraints,budgets,params"];
    let (o, _, _) = m.sy(&a);
    let v: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["overall"]["Features::Grid.reconnectDelayS"]["grade"], "loose");
    assert_eq!(v["configurations"].as_array().unwrap().len(), 2);
}

// ── TC-TRS-KNOCKOUT-007: the record (REQ-TRS-KNOCKOUT-008) ──────────────────

#[test]
fn record_keeps_one_entry_per_subject_lens_and_hash() {
    let m = M::new();
    for _ in 0..2 {
        let (_, e, c) = m.sy(&["knockout", "--config", "CONF-KO-US", "Features::Grid.overVoltagePu", "--record"]);
        assert_eq!(c, 0, "{e}");
        assert!(e.contains("Recorded 1 grade"), "{e}");
    }
    let v: Value = serde_json::from_str(&m.r(".syscribe/knockout.json")).unwrap();
    let list = v["Features::Grid.overVoltagePu"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{v:#}");
    let r = &list[0];
    assert_eq!(r["lens"], "CONF-KO-US");
    assert_eq!(r["grade"], "killed");
    assert!(r["hash"].as_str().unwrap().starts_with("blake3:"));
    for member in ["Behavior::GridMonitor", "Configurations::CONF-KO-US", "Features::Grid"] {
        assert!(r["members"].as_array().unwrap().iter().any(|x| x == member), "{member}: {r:#}");
    }
}

#[test]
fn an_edit_to_a_member_makes_the_record_stale() {
    let m = M::new();
    let before = m.w333();
    assert!(before.iter().any(|l| l.contains("Features::Grid.overVoltagePu") && l.contains("CONF-KO-US")), "{before:#?}");
    m.sy(&["knockout", "--config", "CONF-KO-US", "Features::Grid.overVoltagePu", "--record"]);
    let after = m.w333();
    assert!(!after.iter().any(|l| l.contains("Features::Grid.overVoltagePu") && l.contains("CONF-KO-US")), "{after:#?}");
    // an edit to the machine the record rests on
    let p = "Behavior/GridMonitor.md";
    m.w(p, &m.r(p).replace("Trips when", "It trips when"));
    let stale = m.w333();
    assert!(stale.iter().any(|l| l.contains("Features::Grid.overVoltagePu") && l.contains("CONF-KO-US")), "{stale:#?}");
}

#[test]
fn an_unreadable_record_is_never_overwritten() {
    let m = M::new();
    m.w(".syscribe/knockout.json", "{ not json");
    let (_, e, c) = m.sy(&["knockout", "Heatsink.maxTempC", "--record"]);
    assert_eq!(c, 1, "{e}");
    assert!(e.contains("cannot be read"), "{e}");
    assert_eq!(m.r(".syscribe/knockout.json"), "{ not json");
}

// ── TC-TRS-KNOCKOUT-008: W333 (REQ-TRS-KNOCKOUT-009) ────────────────────────

#[test]
fn w333_is_dormant_without_the_key() {
    let m = M::new();
    std::fs::remove_file(m.root.join(".syscribe.toml")).unwrap();
    assert!(m.w333().is_empty());
}

#[test]
fn w333_names_cited_unnoticed_values_and_bound_parameters() {
    let m = M::new();
    m.w(
        "Requirements/REQ-KO-006.md",
        "---\ntype: Requirement\nid: REQ-KO-006\nname: \"Minimum capacity\"\nstatus: approved\nreqDomain: system\n---\n\nThe battery shall never be sized below {{Battery.minCapacityWh}}.\n",
    );
    // a draft requirement's citation is no claim
    m.w("Requirements/REQ-KO-007.md", "---\ntype: Requirement\nid: REQ-KO-007\nname: \"Draft\"\nstatus: draft\nreqDomain: system\n---\n\nThe deadline is {{Task.deadline}}.\n");
    let w = m.w333();
    let has = |s: &str, lens: &str| w.iter().any(|l| l.contains(&format!("{s} (")) && l.contains(lens));
    assert!(has("Architecture::Battery.minCapacityWh", "the base model"), "{w:#?}");
    assert!(w.iter().any(|l| l.contains("Features::Grid.nominalFrequencyHz") && l.contains("mentioned-only in Configuration CONF-KO-US") && l.contains("mentioned by REQ-KO-003")), "{w:#?}");
    assert!(w.iter().any(|l| l.contains("Features::Mppt.scanPeriodS (600)") && l.contains("Behavior::MpptTracker (machine `600`)")), "{w:#?}");
    // the parameter W333 is on the Configuration; the design-value one on the holder
    assert!(w.iter().any(|l| l.contains("CONF-KO-US.md") && l.contains("scanPeriodS")));
    assert!(w.iter().any(|l| l.contains("Battery.md") && l.contains("minCapacityWh")));
    for cleared in ["Heatsink.maxTempC", "Battery.capacityWh (", "maxPowerW", "reconnectDelayS", "Task.deadline"] {
        assert!(!w.iter().any(|l| l.contains(cleared)), "{cleared}: {w:#?}");
    }
    // knockout_ring = "near": a loose value warns
    m.w(".syscribe.toml", "[references]\nknockout = true\nknockout_ring = \"near\"\n");
    assert!(m.w333().iter().any(|l| l.contains("Architecture::Battery.capacityWh") && l.contains("loose")));
}

#[test]
fn w333_trips_the_deny_gate() {
    let m = M::new();
    let (o, _, c) = m.sy(&["validate", "--deny", "W333"]);
    assert_ne!(c, 0, "{o}");
    let (_, _, c) = m.sy(&["explain", "W333"]);
    assert_eq!(c, 0);
}

// ── TC-TRS-KNOCKOUT-009: readers and MCP (REQ-TRS-KNOCKOUT-010) ─────────────

#[test]
fn refs_trace_and_coverage_show_grades_without_changing_verdicts() {
    let m = M::new();
    let (o, _, _) = m.sy(&["refs", "Battery.capacityWh"]);
    assert!(o.contains("Knockout: loose in the base model"), "{o}");
    let (o, _, _) = m.sy(&["refs", "Heatsink.maxTempC", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["knockout"]["grade"], "killed");
    let (o, _, _) = m.sy(&["trace", "REQ-KO-003"]);
    assert!(o.contains("## Knockout grades of cited values") && o.contains("| Features::Grid.nominalFrequencyHz | base | mentioned-only | checks |"), "{o}");
    let cov = |m: &M| {
        let (o, _, _) = m.sy(&["requirement-coverage", "--json", "--config", "CONF-KO-US"]);
        serde_json::from_str::<Value>(&o).unwrap()
    };
    let v = cov(&m);
    let r = v["requirements"].as_array().unwrap().iter().find(|r| r["id"] == "REQ-KO-001").unwrap();
    assert_eq!(r["knockout"][0]["grade"], "loose");
    let verdicts = |v: &Value| v["requirements"].as_array().unwrap().iter().map(|r| (r["id"].to_string(), r["verdict"].to_string())).collect::<Vec<_>>();
    let with = verdicts(&v);
    // a fresh record raises the grade shown, never the verdict
    m.sy(&["knockout", "--config", "CONF-KO-US", "--record"]);
    let (o, _, _) = m.sy(&["requirement-coverage", "REQ-KO-001", "--config", "CONF-KO-US"]);
    assert!(o.contains("knockout  Architecture::Battery.capacityWh: loose"), "{o}");
    std::fs::remove_file(m.root.join(".syscribe.toml")).unwrap();
    assert_eq!(with, verdicts(&cov(&m)));
}

#[test]
fn mcp_knockout_is_read_only_and_capped() {
    let m = M::new();
    let before = m.snapshot();
    let mut mcp = common::Mcp::start(&m.root);
    mcp.initialize();
    let res = mcp.call_tool("knockout", json!({"config": "CONF-KO-US", "max_subjects": 2, "detectors": "constraints,budgets,params"}));
    assert_eq!(res["lens"], "CONF-KO-US");
    assert_eq!(res["truncated"], true);
    assert!(res["subjects"].as_array().unwrap().iter().any(|s| s["reason"] == "beyond the subject cap"), "{res:#}");
    let res = mcp.call_tool("knockout", json!({"subjects": ["Heatsink.maxTempC"]}));
    assert_eq!(res["subjects"][0]["grade"], "killed");
    drop(mcp);
    assert_eq!(before, m.snapshot());
}

#[test]
fn knockout_is_discoverable() {
    let m = M::new();
    for kw in ["knockout", "unnoticed value", "W333"] {
        let (o, _, _) = m.sy(&["help", "--search", kw]);
        assert!(o.contains("knockout"), "{kw}: {o}");
    }
    let (o, _, c) = m.sy(&["help", "knockout"]);
    assert_eq!(c, 0);
    assert!(o.contains("--record") && o.contains("W333"), "{o}");
    let (o, _, _) = m.sy(&["help", "tasks"]);
    assert!(o.contains("knockout"), "{o}");
    let (o, _, _) = m.sy(&["explain", "W333"]);
    assert!(o.contains("knockout"), "{o}");
}
