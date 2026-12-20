//! TC-TRS-VARVAL-001 (REQ-TRS-VARVAL-002, GH #601, `ADR-SYS-VARVAL-001` rule 2): an `appliesWhen:` on an inline
//! `features:` entry is checked (`E209`, naming the entry by its path) and conjoined with the owner's condition and
//! every gated ancestor entry; `feature <F>` lists the entry under Gates and `list --feature <F>` its owner; the
//! documentation describes entry gates.

mod varval;

use varval::{entries, rows, Model};

#[test]
fn an_unresolved_or_malformed_entry_gate_is_e209_naming_the_entry() {
    let m = Model::new("e209");
    m.write(
        "Arch/Bad.md",
        "---\ntype: PartDef\nname: Bad\nfeatures:\n  - {name: a, value: 1, appliesWhen: Features::Nope}\n  - name: b\n    features:\n      - {name: c, value: 2, appliesWhen: \"Features::Extra and (\"}\n  - {name: d, value: 3, appliesWhen: Arch::Inverter}\nconnections:\n  - {from: a, to: b, appliesWhen: Features::Missing}\n---\n\nBad gates.\n",
    );
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 1, "{out}");
    let e209: Vec<&str> = rows(&out, "E209").into_iter().filter(|l| l.contains("Bad.md")).collect();
    assert!(e209.iter().any(|l| l.contains("`a`") && l.contains("Features::Nope")), "{out}");
    assert!(e209.iter().any(|l| l.contains("`b.c`")), "nested entry named by its path: {out}");
    assert!(e209.iter().any(|l| l.contains("`d`") && l.contains("not a FeatureDef")), "{out}");
    assert!(e209.iter().any(|l| l.contains("connections") && l.contains("Features::Missing")), "{out}");
    // E228 (placement) does not apply to entries
    assert!(rows(&out, "E228").is_empty(), "{out}");
    // the well-formed gates of the fixture raise nothing
    assert!(!rows(&out, "E209").iter().any(|l| l.contains("Inverter.md")), "{out}");
}

#[test]
fn a_nested_entry_is_gated_by_its_ancestor_entries_and_the_owner() {
    let m = Model::new("nested");
    m.write(
        "Arch/Box.md",
        "---\ntype: PartDef\nname: Box\nfeatures:\n  - name: outer\n    appliesWhen: Features::Grid::US\n    features:\n      - {name: inner, value: 1, appliesWhen: Features::Extra}\n      - {name: always, value: 2}\n---\n\nA box.\n",
    );
    let outer = |conf: &str| -> Option<serde_json::Value> { entries(&m.exported("Arch::Box", &["--config", conf]), "outer").into_iter().next() };
    let names = |v: &serde_json::Value| -> Vec<String> {
        v["features"].as_array().map(|l| l.iter().filter_map(|f| f["name"].as_str().map(String::from)).collect()).unwrap_or_default()
    };
    assert!(outer("CONF-EU").is_none(), "outer is US only");
    assert_eq!(names(&outer("CONF-US").unwrap()), ["always"], "inner needs Extra");
    assert_eq!(names(&outer("CONF-USX").unwrap()), ["inner", "always"]);
    let (out, code) = m.run(&["validate", "--config", "CONF-USX"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn feature_lists_entry_gates_and_list_feature_lists_their_owners() {
    let m = Model::new("discover");
    let v = m.json(&["feature", "Features::Grid::EU", "--json"]);
    let gates = v["gates"].as_array().unwrap();
    assert!(
        gates.iter().any(|g| g["qualifiedName"] == "Arch::Inverter" && g["entry"] == "maxV"),
        "the gated entry is a gate: {v}"
    );
    let (text, _) = m.run(&["feature", "Features::Grid::US"]);
    assert!(text.contains("Arch::Inverter.maxV"), "{text}");
    // a feature above the operand lists it too
    let (text, _) = m.run(&["feature", "Features::Grid"]);
    assert!(text.contains("Arch::Inverter.maxV"), "{text}");
    // by FEAT- id
    let (text, _) = m.run(&["feature", "FEAT-GRID-US"]);
    assert!(text.contains("Arch::Inverter.maxV"), "{text}");
    let (list, code) = m.run(&["list", "PartDef", "--feature", "Features::Grid::US"]);
    assert_eq!(code, 0, "{list}");
    assert!(list.contains("Arch::Inverter"), "{list}");
    let (list, _) = m.run(&["list", "PartDef", "--feature", "Features::Extra"]);
    assert!(!list.contains("Arch::Inverter"), "{list}");
}

#[test]
fn the_documentation_describes_entry_gates() {
    let (explain, code) = Model::new("docs").run(&["explain", "E209"]);
    assert_eq!(code, 0, "{explain}");
    assert!(explain.contains("features:") && explain.contains("entry"), "{explain}");
    let (help, _) = Model::new("docs2").run(&["help", "applies-when"]);
    assert!(help.contains("features:") && help.contains("entry"), "{help}");
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/markdown-sysml-format.md")).unwrap();
    assert!(!spec.contains("does not project inline features"), "§12.13 corrected");
    let prompt = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../prompts/create-model.md")).unwrap();
    assert!(prompt.contains("E252") && prompt.contains("{{Features::"), "authoring prompt covers gated entries and bound values");
}
