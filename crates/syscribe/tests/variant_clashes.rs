//! TC-TRS-VARVAL-002 (REQ-TRS-VARVAL-003, GH #601, `ADR-SYS-VARVAL-001` rule 3 and owner decisions 2 and 3):
//! same-name `features:` entries of one list form an alternative group; two of them active in a stored
//! Configuration, one at least gated, is `E252`; an ungated duplicate is `W252`; `feature-check --deep` reports
//! `W253` for any valid product with two active entries or none.

mod varval;

use varval::{rows, Model};

#[test]
fn an_ungated_duplicate_is_a_warning_only() {
    let m = Model::new("w252");
    m.write(
        "Arch/Board.md",
        "---\ntype: PartDef\nname: Board\nfeatures:\n  - {name: comms, typedBy: Arch::Inverter}\n  - {name: adcIn, type: Port, direction: in}\n  - {name: comms, type: Port, direction: inout}\n---\n\nA board.\n",
    );
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 0, "a plain duplicate stays valid: {out}");
    let w = rows(&out, "W252");
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].contains("Board.md") && w[0].contains("`comms`"), "{out}");
    assert!(rows(&out, "E252").is_empty(), "{out}");
    // the gated EU/US alternatives of the fixture are exclusive: neither finding
    assert!(!out.contains("Inverter.md | ") || (!rows(&out, "W252").iter().any(|l| l.contains("Inverter.md")) && !rows(&out, "E252").iter().any(|l| l.contains("Inverter.md"))), "{out}");
}

#[test]
fn two_active_gated_entries_in_a_configuration_are_e252() {
    let m = Model::new("e252");
    m.write(
        "Arch/Inv2.md",
        "---\ntype: PartDef\nname: Inv2\nfeatures:\n  - {name: x, value: 1, appliesWhen: Features::Extra}\n  - {name: x, value: 2, appliesWhen: Features::Grid::US}\n---\n\nTwo gates that overlap.\n",
    );
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 1, "{out}");
    let e = rows(&out, "E252");
    assert_eq!(e.len(), 1, "only CONF-USX selects both: {out}");
    assert!(e[0].contains("Inv2.md") && e[0].contains("CONF-USX") && e[0].contains("`x`"), "{out}");
    assert!(e[0].contains("Features::Extra") && e[0].contains("Features::Grid::US"), "both conditions: {out}");
    let (out, code) = m.run(&["validate", "--config", "CONF-USX"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(rows(&out, "E252").len(), 1, "{out}");
    let (out, code) = m.run(&["validate", "--config", "CONF-US"]);
    assert!(rows(&out, "E252").is_empty(), "{out}");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_gated_entry_beside_an_ungated_one_clashes_where_it_is_active() {
    let m = Model::new("mixed");
    m.write(
        "Arch/Inv3.md",
        "---\ntype: PartDef\nname: Inv3\nfeatures:\n  - {name: y, value: 1}\n  - {name: y, value: 2, appliesWhen: Features::Grid::EU}\n---\n\nAn override that is not exclusive.\n",
    );
    let (out, _) = m.run(&["validate"]);
    let e = rows(&out, "E252");
    assert_eq!(e.len(), 1, "{out}");
    assert!(e[0].contains("CONF-EU"), "{out}");
    assert!(rows(&out, "W252").is_empty(), "a gated group is not a plain duplicate: {out}");
}

#[test]
fn inherited_and_nested_names_are_not_a_group() {
    let m = Model::new("nogroup");
    m.write(
        "Arch/Sub.md",
        "---\ntype: PartDef\nname: Sub\nsupertype: Arch::Inverter\nfeatures:\n  - {name: maxV, value: 300, unit: V}\n  - name: a\n    features:\n      - {name: z, value: 1}\n  - name: b\n    features:\n      - {name: z, value: 2}\n---\n\nA redefinition, and the same name at different places.\n",
    );
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 0, "{out}");
    assert!(rows(&out, "W252").is_empty() && rows(&out, "E252").is_empty(), "{out}");
}

#[test]
fn deep_reports_w253_for_two_active_entries_or_none() {
    let m = Model::new("w253");
    m.write(
        "Arch/Inv2.md",
        "---\ntype: PartDef\nname: Inv2\nfeatures:\n  - {name: x, value: 1, appliesWhen: Features::Extra}\n  - {name: x, value: 2, appliesWhen: Features::Grid::US}\n---\n\nTwo gates that overlap.\n",
    );
    let (out, _) = m.run(&["feature-check", "--deep"]);
    let w: Vec<&str> = out.lines().filter(|l| l.contains("W253")).collect();
    assert!(w.iter().any(|l| l.contains("Inv2") && l.contains("`x`") && l.contains("two") && l.contains("Features::Extra")), "{out}");
    assert!(w.iter().any(|l| l.contains("Inv2") && l.contains("`x`") && l.contains("none")), "EU without Extra has no x: {out}");
    // the exclusive and exhaustive EU/US alternatives are fine
    assert!(!w.iter().any(|l| l.contains("Inverter") && l.contains("maxV")), "{out}");
    // validate never raises W253
    let (out, _) = m.run(&["validate"]);
    assert!(rows(&out, "W253").is_empty(), "{out}");
}

#[test]
fn the_new_codes_are_explained() {
    let m = Model::new("explain");
    for code in ["E252", "W252", "W253", "E254"] {
        let (out, c) = m.run(&["explain", code]);
        assert_eq!(c, 0, "{code}: {out}");
    }
}
