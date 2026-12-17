//! TC-TRS-DATA-004 / REQ-TRS-DATA-004 (GH #571): a literal event-payload value is checked against the `range:` of the
//! `AttributeDef` typing its `ItemDef` field — a state machine's `send` through a typed port, and a composite
//! scenario's `receives … via … with` step — and reported as `E935`.
//!
//! Written before the implementation.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// `Src` sends `Sample{d: Level}` (`Level`: `0..250` m) through a typed port to `Mon`, joined in `Sys`; a composite
/// TestCase drives `Mon` directly. Clean.
fn base() -> BTreeMap<&'static str, String> {
    let mut m = BTreeMap::new();
    m.insert("_index.md", "---\ntype: Package\nname: Root\n---\n".to_string());
    m.insert("Ifc/Level.md", "---\ntype: AttributeDef\nname: Level\nrange: \"0..250\"\nunit: m\n---\nA level.\n".to_string());
    m.insert("Ifc/Sample.md", "---\ntype: ItemDef\nname: Sample\nfeatures:\n  - {name: d, typedBy: Ifc::Level, unit: m}\n---\nA sample.\n".to_string());
    m.insert("Ifc/SamplePort.md", "---\ntype: PortDef\nname: SamplePort\nfeatures:\n  - {name: sample, typedBy: Ifc::Sample, direction: out}\n---\nSamples out.\n".to_string());
    m.insert("P/Mon.md", "---\ntype: PartDef\nname: Mon\nexhibitsStates: [P::MonM]\nfeatures:\n  - {name: inp, type: Port, direction: inout, typedBy: Ifc::SamplePort, isConjugated: true}\n---\n".to_string());
    m.insert("P/MonM.md", "---\ntype: StateDef\nname: MonM\nvariables:\n  - {name: last, value: \"0 m\"}\nsubStates:\n  - name: A\n    isInitial: true\n    transitions:\n      - {target: A, accept: {payload: Sample, via: inp, as: s}, assign: \"last := s.d\"}\n---\n".to_string());
    m.insert("P/Src.md", "---\ntype: PartDef\nname: Src\nexhibitsStates: [P::SrcM]\nfeatures:\n  - {name: out, type: Port, direction: inout, typedBy: Ifc::SamplePort}\n---\n".to_string());
    m.insert("P/SrcM.md", "---\ntype: StateDef\nname: SrcM\nvariables:\n  - {name: n, value: \"10 m\"}\nsubStates:\n  - name: A\n    isInitial: true\n    transitions:\n      - {target: A, accept: Tick, effect: {send: Sample, via: out, payload: {d: \"120 m\"}}}\n---\n".to_string());
    m.insert("P/Sys.md", "---\ntype: PartDef\nname: Sys\nfeatures:\n  - {name: src, typedBy: P::Src}\n  - {name: mon, typedBy: P::Mon}\nconnections:\n  - {from: src.out, to: mon.inp}\n---\n".to_string());
    m.insert(
        "V/TC-SYS-001.md",
        "---\ntype: TestCase\nid: TC-SYS-001\nname: levels\nstatus: draft\ntestLevel: L3\nsubject: P::Sys\n---\n\n```gherkin\nFeature: levels\n\n  Scenario: a level arrives\n    When mon receives Sample via inp with d = 200 m\n    Then mon.last == 200 m\n```\n"
            .to_string(),
    );
    m
}

fn run(files: &BTreeMap<&'static str, String>) -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let r: PathBuf = std::env::temp_dir().join(format!("syscribe-prange-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&r);
    for (k, v) in files {
        let p = r.join(k);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, v).unwrap();
    }
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&r).output().unwrap();
    let _ = std::fs::remove_dir_all(&r);
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn lines<'a>(out: &'a str, code: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.starts_with(&format!("| {code} |"))).collect()
}

fn edit(f: &mut BTreeMap<&'static str, String>, k: &'static str, from: &str, to: &str) {
    let v = f.get_mut(k).unwrap();
    assert!(v.contains(from), "{k} has no {from:?}");
    *v = v.replace(from, to);
}

fn has(out: &str, code: &str, needle: &str) {
    assert!(lines(out, code).iter().any(|l| l.contains(needle)), "no {code} containing {needle:?}:\n{out}");
}

fn send(value: &str) -> String {
    let mut f = base();
    edit(&mut f, "P/SrcM.md", "payload: {d: \"120 m\"}", &format!("payload: {{d: \"{value}\"}}"));
    run(&f)
}

#[test]
fn in_range_values_are_silent() {
    let out = run(&base());
    for c in ["E935", "E932", "E886", "E682"] {
        assert!(lines(&out, c).is_empty(), "{c}:\n{out}");
    }
    // the closed ends are in range
    for v in ["0 m", "250 m", "0.25 km"] {
        assert!(lines(&send(v), "E935").is_empty(), "{v}");
    }
}

#[test]
fn below_and_above_the_range_are_e935() {
    has(&send("-1 m"), "E935", "P::Src: transition 'A' → 'A': payload 'd' of Sample: `-1 m` is outside the range 0..250 of Ifc::Level");
    has(&send("251 m"), "E935", "payload 'd' of Sample: `251 m` is outside the range 0..250 of Ifc::Level");
}

#[test]
fn a_value_in_another_unit_is_converted() {
    has(&send("0.3 km"), "E935", "payload 'd' of Sample: `0.3 km` is 300 m, outside the range 0..250 of Ifc::Level");
    assert!(lines(&send("25000 cm"), "E935").is_empty());
}

#[test]
fn a_range_inherited_from_the_supertype_applies() {
    let mut f = base();
    f.insert("Ifc/Level.md", "---\ntype: AttributeDef\nname: Level\nrange: \"[0, 250)\"\nunit: m\n---\nA level.\n".to_string());
    f.insert("Ifc/Depth.md", "---\ntype: AttributeDef\nname: Depth\nsupertype: Ifc::Level\n---\nA depth.\n".to_string());
    edit(&mut f, "Ifc/Sample.md", "typedBy: Ifc::Level", "typedBy: Ifc::Depth");
    edit(&mut f, "P/SrcM.md", "payload: {d: \"120 m\"}", "payload: {d: \"250 m\"}");
    has(&run(&f), "E935", "payload 'd' of Sample: `250 m` is outside the range [0, 250) of Ifc::Level");
}

#[test]
fn expressions_and_placeholders_are_not_checked() {
    for v in ["n * 100", "300 m + n", "100 m * 3", "{{FEAT-X.depth}}"] {
        let out = send(v);
        assert!(!lines(&out, "E935").iter().any(|l| l.contains("outside the range")), "{v}:\n{out}");
    }
}

#[test]
fn a_field_without_a_range_is_not_checked() {
    let mut f = base();
    edit(&mut f, "Ifc/Level.md", "range: \"0..250\"\n", "");
    edit(&mut f, "P/SrcM.md", "payload: {d: \"120 m\"}", "payload: {d: \"9000 m\"}");
    assert!(lines(&run(&f), "E935").is_empty());
}

#[test]
fn a_scenario_payload_outside_the_range_is_e935() {
    let mut f = base();
    edit(&mut f, "V/TC-SYS-001.md", "with d = 200 m", "with d = 0.3 km");
    let out = run(&f);
    has(&out, "E935", "line 5 of the body: mon receives Sample via inp: payload 'd': `0.3 km` is 300 m, outside the range 0..250 of Ifc::Level");
    let mut f = base();
    edit(&mut f, "V/TC-SYS-001.md", "with d = 200 m", "with d = -5 m");
    has(&run(&f), "E935", "payload 'd': `-5 m` is outside the range 0..250 of Ifc::Level");
    // an expression is a run-time value, not checked here
    let mut f = base();
    edit(&mut f, "V/TC-SYS-001.md", "with d = 200 m", "with d = 100 m * 3");
    assert!(lines(&run(&f), "E935").is_empty());
}
