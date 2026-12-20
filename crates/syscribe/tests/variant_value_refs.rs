//! TC-TRS-VARVAL-004 (REQ-TRS-VARVAL-006, GH #601, `ADR-SYS-VARVAL-001` rule 6 and owner decision 5): a value
//! reference `{{Elem.attr}}` to an attribute held by a gated alternative group, or bound to a feature parameter,
//! reads the product's value under `--config`; without one it stays as written in prose and an execution asks for
//! a Configuration; `refs` lists every alternative with its condition and the parameter a bound one reads.

mod varval;

use varval::{rows, Model};

/// `Hold` waits `Inverter.hold` (bound to `Features::Inv.holdMs`, default 50 ms); `Wait` waits `Timing.waitMs`
/// (10 ms in EU, 20 ms in US). Their TestCases read the same references in their steps.
fn exec_model() -> Model {
    let m = Model::new("exec");
    m.write(
        "Arch/Timing.md",
        "---\ntype: PartDef\nname: Timing\nfeatures:\n  - {name: waitMs, value: 10, unit: ms, appliesWhen: Features::Grid::EU}\n  - {name: waitMs, value: 20, unit: ms, appliesWhen: Features::Grid::US}\n---\n\nTimings.\n",
    );
    let machine = |name: &str, after: &str| {
        format!("---\ntype: StateDef\nname: {name}\nsubStates:\n  - name: Waiting\n    isInitial: true\n    transitions:\n      - {{target: Done, accept: {{after: \"{after}\"}}}}\n  - name: Done\n    isFinal: true\n---\n\nWaits.\n")
    };
    m.write("Behavior/Hold.md", &machine("Hold", "{{Inverter.hold}}"));
    m.write("Behavior/Wait.md", &machine("Wait", "{{Timing.waitMs}}"));
    let tc = |id: &str, subject: &str, r: &str, state: &str| {
        format!("---\ntype: TestCase\nid: {id}\nname: \"{id}\"\nstatus: active\ntestLevel: L2\nsubject: {subject}\nverifiesElement: [{subject}]\n---\n\n```gherkin\nFeature: {state}\n\n  Scenario: done at the time\n    When {r} elapses\n    Then {state} is in state Done\n\n  Scenario: waiting just before\n    When {r} - 1 ms elapses\n    Then {state} is in state Waiting\n```\n")
    };
    m.write("Verification/TC-VV-001.md", &tc("TC-VV-001", "Behavior::Hold", "{{Inverter.hold}}", "Hold"));
    m.write("Verification/TC-VV-002.md", &tc("TC-VV-002", "Behavior::Wait", "{{Timing.waitMs}}", "Wait"));
    m
}

#[test]
fn prose_reads_the_product_value_and_stays_as_written_without_one() {
    let m = Model::new("prose");
    let base = m.exported("Arch::Inverter", &["--resolved"]);
    let r = base["body"]["rendered"].as_str().unwrap();
    assert!(r.contains("{{Inverter.maxV}}") && r.contains("{{Inverter.limit}}"), "left as written: {r}");
    assert!(r.contains("fixed 100 ms"), "an ordinary reference still renders: {r}");
    let us = m.exported("Arch::Inverter", &["--resolved", "--config", "CONF-US"]);
    let r = us["body"]["rendered"].as_str().unwrap();
    assert!(r.contains("Trips at 132 V") && r.contains("limited to 130 V"), "{r}");
    let eu = m.exported("Arch::Inverter", &["--resolved", "--config", "CONF-EU"]);
    let r = eu["body"]["rendered"].as_str().unwrap();
    assert!(r.contains("Trips at 253 V") && r.contains("limited to 250 V"), "{r}");
    let (show, _) = m.run(&["show", "Arch::Inverter"]);
    assert!(show.contains("{{Inverter.maxV}}") && !show.contains("Trips at 253 V"), "{show}");
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 0, "{out}");
    assert!(rows(&out, "E331").is_empty(), "{out}");
}

#[test]
fn refs_lists_every_alternative_and_the_bound_parameter() {
    let m = Model::new("refs");
    let v = m.json(&["refs", "Inverter.maxV", "--json"]);
    let alts = v["alternatives"].as_array().unwrap_or_else(|| panic!("{v}"));
    assert_eq!(alts.len(), 2, "{v}");
    assert_eq!(alts[0]["value"], "253");
    assert_eq!(alts[0]["when"], "Features::Grid::EU");
    assert_eq!(alts[1]["value"], "132");
    assert_eq!(alts[1]["when"], "Features::Grid::US");
    assert_eq!(v["uses"].as_array().map(|u| u.len()), Some(1), "the body's use counts: {v}");
    let (text, _) = m.run(&["refs", "Inverter.maxV"]);
    assert!(text.contains("253 V") && text.contains("when Features::Grid::EU") && text.contains("132 V") && text.contains("when Features::Grid::US"), "{text}");
    let v = m.json(&["refs", "Inverter.limit", "--json"]);
    assert_eq!(v["alternatives"][0]["boundTo"], "Features::Inv.limitV", "{v}");
    let (text, _) = m.run(&["refs", "Inverter.limit"]);
    assert!(text.contains("bound to Features::Inv.limitV"), "{text}");
}

#[test]
fn machines_and_steps_read_the_product_value() {
    let m = exec_model();
    for conf in ["CONF-EU", "CONF-US"] {
        for tc in ["TC-VV-001", "TC-VV-002"] {
            let (o, c) = m.run(&["simulate", tc, "--config", conf, "--json"]);
            assert_eq!(c, 0, "{tc} {conf}: {o}");
        }
    }
    // validate checks them, in the base model and in each product, with no E331
    for args in [&["validate"][..], &["validate", "--config", "CONF-EU"], &["validate", "--config", "CONF-US"]] {
        let (o, c) = m.run(args);
        assert!(rows(&o, "E331").is_empty() && rows(&o, "E886").is_empty(), "{args:?}: {o}");
        assert_eq!(c, 0, "{args:?}: {o}");
    }
}

#[test]
fn without_a_configuration_an_execution_asks_for_one() {
    let m = exec_model();
    // bound: the placeholder it holds is reported as the parameter it reads
    for args in [&["simulate", "TC-VV-001"][..], &["simulate", "Behavior::Hold"]] {
        let (o, c) = m.run(args);
        assert_ne!(c, 0, "{args:?}: {o}");
        assert!(o.contains("reads feature parameter Features::Inv.holdMs: run with --config <CONF>"), "{args:?}: {o}");
        assert!(!o.contains("unexpected character"), "{args:?}: {o}");
    }
    // gated: the reference is variant-dependent
    for args in [&["simulate", "TC-VV-002"][..], &["simulate", "Behavior::Wait"]] {
        let (o, c) = m.run(args);
        assert_ne!(c, 0, "{args:?}: {o}");
        assert!(o.contains("{{Timing.waitMs}}") && o.contains("variant-dependent") && o.contains("run with --config <CONF>"), "{args:?}: {o}");
        assert!(o.contains("CONF-EU"), "the Configurations are listed: {o}");
        assert!(!o.contains("unexpected character"), "{args:?}: {o}");
    }
}

#[test]
fn a_literal_copy_of_any_alternative_is_reported() {
    let m = Model::new("copies");
    m.write(".syscribe.toml", "[references]\ncopied_values = true\n");
    m.write("Arch/User.md", "---\ntype: Part\nname: User\ntypedBy: Arch::Inverter\n---\n\nThe US product trips at 132 V.\n");
    let (out, _) = m.run(&["validate"]);
    assert!(rows(&out, "W095").iter().any(|l| l.contains("User.md") && l.contains("Inverter.maxV")), "{out}");
}
