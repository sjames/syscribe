//! TC-TRS-VARVAL-007 (REQ-TRS-VARVAL-007, GH #601, `ADR-SYS-VARVAL-001` rule 7 and owner decision 8): the knockout
//! screen addresses a design value by the position of its entry, so the probe, the projected view and D5's file
//! overlay change the same entry; on the base model each alternative of a group is its own subject, keyed
//! `Elem.attr[when <condition>]`, and the checks read that alternative; a value bound to a feature parameter is
//! listed as `bound to <Feature>.<param>` and the parameter is probed instead.

mod varval;

use serde_json::Value;
use varval::Model;

const EU: &str = "Arch::Inverter.maxV[when Features::Grid::EU]";
const US: &str = "Arch::Inverter.maxV[when Features::Grid::US]";

/// The GH #601 fixture plus: a grid whose limits two constraints check `Inverter.maxV` and `Inverter.limit`
/// against; a meter whose `capV` alternatives are typed by ranged data types (E682 notices a change); a timing whose
/// `waitMs` alternatives a machine reads, with a TestCase whose steps state the EU value.
fn model() -> Model {
    let m = Model::new("ko");
    m.write("Arch/Grid.md", "---\ntype: PartDef\nname: Grid\nfeatures:\n  - {name: capV, value: 260, unit: V}\n  - {name: limCap, value: 135, unit: V}\n---\n\nGrid limits.\n");
    m.write(
        "Requirements/REQ-VV-001.md",
        "---\ntype: Requirement\nid: REQ-VV-001\nname: \"Trip below the grid cap\"\nstatus: approved\nreqDomain: system\nrequires:\n  - expression: \"Arch::Inverter::maxV <= Arch::Grid::capV\"\n---\n\nThe inverter shall trip at {{Inverter.maxV}} at most.\n",
    );
    m.write(
        "Requirements/REQ-VV-002.md",
        "---\ntype: Requirement\nid: REQ-VV-002\nname: \"Limit below the cap\"\nstatus: approved\nreqDomain: system\nrequires:\n  - expression: \"Arch::Inverter::limit <= Arch::Grid::limCap\"\n---\n\nThe inverter shall limit at {{Inverter.limit}} at most.\n",
    );
    m.write("Arch/EuCap.md", "---\ntype: AttributeDef\nname: EuCap\nrange: \"0..400\"\n---\n\nEU cap.\n");
    m.write("Arch/UsCap.md", "---\ntype: AttributeDef\nname: UsCap\nrange: \"0..140\"\n---\n\nUS cap.\n");
    m.write(
        "Arch/Meter.md",
        "---\ntype: PartDef\nname: Meter\nfeatures:\n  - {name: capV, value: 253, typedBy: Arch::EuCap, appliesWhen: Features::Grid::EU}\n  - {name: capV, value: 132, typedBy: Arch::UsCap, appliesWhen: Features::Grid::US}\n---\n\nA meter.\n",
    );
    m.write(
        "Arch/Timing.md",
        "---\ntype: PartDef\nname: Timing\nfeatures:\n  - {name: waitMs, value: 10, unit: ms, appliesWhen: Features::Grid::EU}\n  - {name: waitMs, value: 20, unit: ms, appliesWhen: Features::Grid::US}\n---\n\nTimings.\n",
    );
    m.write(
        "Behavior/Wait.md",
        "---\ntype: StateDef\nname: Wait\nsubStates:\n  - name: Waiting\n    isInitial: true\n    transitions:\n      - {target: Done, accept: {after: \"{{Timing.waitMs}}\"}}\n  - name: Done\n    isFinal: true\n---\n\nWaits.\n",
    );
    m.write(
        "Verification/TC-VV-010.md",
        "---\ntype: TestCase\nid: TC-VV-010\nname: \"EU wait\"\nstatus: active\ntestLevel: L2\nsubject: Behavior::Wait\nverifiesElement: [Behavior::Wait]\n---\n\n```gherkin\nFeature: Wait\n\n  Scenario: done at the EU time\n    When 10 ms elapses\n    Then Wait is in state Done\n\n  Scenario: waiting just before\n    When 9 ms elapses\n    Then Wait is in state Waiting\n```\n",
    );
    m
}

fn knockout(m: &Model, args: &[&str]) -> Value {
    let mut a = vec!["knockout", "--json"];
    a.extend_from_slice(args);
    m.json(&a)
}

fn subjects(v: &Value) -> Vec<String> {
    v["subjects"].as_array().unwrap().iter().map(|s| s["subject"].as_str().unwrap().to_string()).collect()
}

fn subject<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["subjects"].as_array().unwrap().iter().find(|s| s["subject"] == key).unwrap_or_else(|| panic!("{key} not in {v:#}"))
}

fn kinds(v: &Value, key: &str) -> Vec<String> {
    let mut k: Vec<String> = subject(v, key)["detectors"].as_array().unwrap().iter().map(|d| d["kind"].as_str().unwrap().to_string()).collect();
    k.dedup();
    k
}

#[test]
fn the_base_model_screens_each_alternative_with_its_own_value() {
    let m = model();
    let v = knockout(&m, &["--detectors", "constraints", "Inverter.maxV"]);
    let s = subjects(&v);
    assert!(s.contains(&EU.to_string()) && s.contains(&US.to_string()), "{s:?}");
    assert!(!s.contains(&"Arch::Inverter.maxV".to_string()), "{s:?}");
    assert_eq!(subject(&v, EU)["value"], "253");
    assert_eq!(subject(&v, US)["value"], "132");
    // 253 V: +10 % is over the 260 V cap; 132 V: only doubling is
    assert_eq!(subject(&v, EU)["grade"], "killed", "{v:#}");
    assert_eq!(kinds(&v, EU), ["constraint"]);
    assert_eq!(subject(&v, US)["grade"], "loose", "{v:#}");
    // one alternative by its key
    let v = knockout(&m, &["--detectors", "constraints", US]);
    assert_eq!(subjects(&v), [US.to_string()], "{v:#}");
    assert_eq!(subject(&v, US)["grade"], "loose");
    // the whole-model screen lists both alternatives too
    let v = knockout(&m, &["--detectors", "constraints"]);
    let s = subjects(&v);
    assert!(s.contains(&EU.to_string()) && s.contains(&US.to_string()), "{s:?}");
    assert!(s.contains(&"Arch::Meter.capV[when Features::Grid::EU]".to_string()), "{s:?}");
    // the text report names them the same way
    let (o, c) = m.run(&["knockout", "--detectors", "constraints", "Inverter.maxV"]);
    assert_eq!(c, 0, "{o}");
    assert!(o.contains(EU) && o.contains(US), "{o}");
}

#[test]
fn a_configuration_lens_probes_the_projected_entry_in_memory_and_on_file() {
    let m = model();
    // D5 edits the file: the US entry must be the one changed (E682: 145.2 is outside UsCap's 0..140)
    let v = knockout(&m, &["--config", "CONF-US", "--detectors", "constraints", "--findings", "Meter.capV"]);
    let k = "Arch::Meter.capV";
    assert_eq!(subject(&v, k)["value"], "132", "{v:#}");
    assert_eq!(subject(&v, k)["grade"], "killed", "{v:#}");
    assert!(subject(&v, k)["detectors"].as_array().unwrap().iter().any(|d| d["kind"] == "finding" && d["id"].as_str().unwrap().contains("E682")), "{v:#}");
    // and the in-memory probe of the projected maxV
    let v = knockout(&m, &["--config", "CONF-EU", "--detectors", "constraints", "Inverter.maxV"]);
    assert_eq!(subject(&v, "Arch::Inverter.maxV")["value"], "253");
    assert_eq!(subject(&v, "Arch::Inverter.maxV")["grade"], "killed", "{v:#}");
}

#[test]
fn a_bound_value_is_listed_as_bound_and_its_parameter_is_probed() {
    let m = model();
    let v = knockout(&m, &["--config", "CONF-US", "--detectors", "constraints", "Inverter.limit", "Features::Inv.limitV"]);
    let b = subject(&v, "Arch::Inverter.limit");
    assert_eq!(b["grade"], "not-screened", "{v:#}");
    assert!(b["reason"].as_str().unwrap().contains("bound to Features::Inv.limitV"), "{v:#}");
    // 130 V in CONF-US: +10 % is over the 135 V cap, read through the substituted entry
    assert_eq!(subject(&v, "Features::Inv.limitV")["grade"], "killed", "{v:#}");
    assert_eq!(kinds(&v, "Features::Inv.limitV"), ["constraint"]);
    // on the base model too, it is not a subject of its own
    let v = knockout(&m, &["--detectors", "constraints", "Inverter.limit"]);
    assert!(subject(&v, "Arch::Inverter.limit")["reason"].as_str().unwrap().contains("bound to Features::Inv.limitV"), "{v:#}");
}

#[test]
fn a_machine_that_reads_a_variant_dependent_value_reads_the_probed_alternative() {
    let m = model();
    let v = knockout(&m, &["--detectors", "scenarios", "Timing.waitMs"]);
    let eu = "Arch::Timing.waitMs[when Features::Grid::EU]";
    assert_eq!(subject(&v, eu)["grade"], "killed", "{v:#}");
    assert_eq!(kinds(&v, eu), ["scenario"]);
    assert!(subject(&v, eu)["detectors"].as_array().unwrap().iter().any(|d| d["id"].as_str().unwrap().starts_with("TC-VV-010#")), "{v:#}");
    // the steps state the EU time: under the US alternative (20 ms) only "waiting just before" passes, and only the
    // knockout probe (0 ms) breaks it
    let us = "Arch::Timing.waitMs[when Features::Grid::US]";
    assert_eq!(subject(&v, us)["value"], "20");
    assert_eq!(subject(&v, us)["grade"], "loose", "{v:#}");
    assert_eq!(subject(&v, us)["bracket"]["down"]["killed"], "0", "{v:#}");
    // without a Configuration the scenarios cannot run as written: they are listed, with the reason
    let red = v["baselineFailing"].as_array().unwrap();
    assert!(red.iter().any(|n| n["testCase"] == "TC-VV-010" && n["message"].as_str().unwrap().contains("variant-dependent")), "{red:#?}");
    // under --config the projected entry is the subject, as before
    let v = knockout(&m, &["--config", "CONF-EU", "--detectors", "scenarios", "Timing.waitMs"]);
    assert_eq!(subject(&v, "Arch::Timing.waitMs")["grade"], "killed", "{v:#}");
}
