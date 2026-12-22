//! TC-TRS-USAGE-014 (REQ-TRS-USAGE-013, -014, GH #627, `ADR-SYS-USAGE-002` rules 4 and 6): in the base model a usage
//! gated by `appliesWhen:` counts toward a feature's lower bound (`W685`) but not its upper bound (`W686`), while
//! `validate --config`/`--all-configs` count the projected model exactly; `--deny W686` fails the run; and
//! `explain`, `help`, the spec and the validation catalogue document `W686` and the wider `W685`.
//!
//! Written before the implementation.

mod varval;

use varval::{rows, Model};

const PUMP: &str = "---\ntype: PartDef\nname: Pump\nfeatures:\n  - {name: supply, type: Part, isReference: true, typedBy: Defs::Supply, multiplicity: \"1\"}\n  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: \"1..2\"}\n---\n\nA pump.\n";

fn defs(m: &Model) {
    m.write("Defs/_index.md", "---\ntype: Package\nname: Defs\n---\n\nDefinitions.\n");
    m.write("Defs/Supply.md", "---\ntype: PartDef\nname: Supply\n---\n\nA supply.\n");
    m.write("Defs/Filter.md", "---\ntype: PartDef\nname: Filter\n---\n\nA filter.\n");
    m.write("Defs/Pump.md", PUMP);
    m.write("Site/_index.md", "---\ntype: Package\nname: Site\nisComplete: true\n---\n\nComplete.\n");
    m.write("Site/s1.md", "---\ntype: Part\nname: s1\ntypedBy: Defs::Supply\n---\n\nA supply.\n");
    m.write("Proto/_index.md", "---\ntype: Package\nname: Proto\n---\n\nNot complete.\n");
}

fn part(name: &str, body: &str) -> String {
    format!("---\ntype: Part\nname: {name}\n{body}---\n\nA usage.\n")
}

fn in_file<'a>(rows: &[&'a str], file: &str) -> Vec<&'a str> {
    rows.iter().copied().filter(|l| l.contains(file)).collect()
}

/// A gated usage counts toward the lower bound in the base model and only in the products that select it.
#[test]
fn a_gated_usage_counts_toward_the_lower_bound_only_where_selected() {
    let m = Model::new("usage-mult-lower");
    defs(&m);
    m.write("Site/p.md", &part("p", "typedBy: Defs::Pump\nfeatures:\n  - {name: supply, value: Site::s1}\n"));
    m.write("Site/p/f1.md", &part("f1", "typedBy: Defs::Filter\nsubsets: [filter]\nappliesWhen: Features::Extra\n"));
    let (out, _) = m.run(&["validate"]);
    assert!(in_file(&rows(&out, "W685"), "p.md").is_empty(), "the base model counts a usage some product has: {out}");
    let (out, _) = m.run(&["validate", "--config", "CONF-EU"]);
    let w = in_file(&rows(&out, "W685"), "p.md");
    assert_eq!(w.len(), 1, "CONF-EU has no filter: {out}");
    assert!(w[0].contains("'filter' of 'Defs::Pump' (1..2: 0 usages)"), "{}", w[0]);
    let (out, _) = m.run(&["validate", "--config", "CONF-USX"]);
    assert!(in_file(&rows(&out, "W685"), "p.md").is_empty(), "CONF-USX has its filter: {out}");
}

/// A gated usage does not count toward the upper bound in the base model, only in the products that select it.
#[test]
fn a_gated_usage_counts_toward_the_upper_bound_only_where_selected() {
    let m = Model::new("usage-mult-upper");
    defs(&m);
    m.write("Proto/p.md", &part("p", "typedBy: Defs::Pump\n"));
    m.write("Proto/p/f1.md", &part("f1", "typedBy: Defs::Filter\nsubsets: [filter]\nmultiplicity: \"1\"\n"));
    m.write("Proto/p/f2.md", &part("f2", "typedBy: Defs::Filter\nsubsets: [filter]\nmultiplicity: \"1\"\n"));
    m.write("Proto/p/f3.md", &part("f3", "typedBy: Defs::Filter\nsubsets: [filter]\nmultiplicity: \"1\"\nappliesWhen: Features::Extra\n"));
    let (out, _) = m.run(&["validate"]);
    assert!(rows(&out, "W686").is_empty(), "the base model counts only usages every product has: {out}");
    let (out, _) = m.run(&["validate", "--config", "CONF-EU"]);
    assert!(rows(&out, "W686").is_empty(), "{out}");
    let (out, _) = m.run(&["validate", "--config", "CONF-USX"]);
    let w = in_file(&rows(&out, "W686"), "p.md");
    assert_eq!(w.len(), 1, "CONF-USX has three filters: {out}");
    assert!(w[0].contains("Proto::p::f3"), "{}", w[0]);
    let (out, _) = m.run(&["validate", "--all-configs", "--deny", "W686"]);
    let row = |c: &str| out.lines().find(|l| l.starts_with(&format!("| {c} |"))).unwrap_or_else(|| panic!("{c}: {out}")).to_string();
    assert!(row("CONF-USX").ends_with("| gate |"), "--all-configs gates CONF-USX's excess: {out}");
    assert!(row("CONF-EU").ends_with("| pass |") && row("CONF-US").ends_with("| pass |"), "{out}");
}

#[test]
fn deny_w686_fails_the_run() {
    let m = Model::new("usage-mult-deny");
    m.remove("Arch/Inverter.md");
    defs(&m);
    m.write("Proto/p.md", &part("p", "typedBy: Defs::Pump\n"));
    for f in ["f1", "f2", "f3"] {
        m.write(&format!("Proto/p/{f}.md"), &part(f, "typedBy: Defs::Filter\nsubsets: [filter]\nmultiplicity: \"1\"\n"));
    }
    let (out, code) = m.run(&["validate"]);
    assert_eq!(in_file(&rows(&out, "W686"), "p.md").len(), 1, "{out}");
    assert_ne!(code, 2, "a warning alone does not trip a gate: {out}");
    let (out, code) = m.run(&["validate", "--deny", "W686"]);
    assert_eq!(code, 2, "--deny W686 trips the gate: {out}");
}

#[test]
fn w686_and_the_wider_w685_are_documented() {
    let m = Model::new("usage-mult-docs");
    let (explain, code) = m.run(&["explain", "W686"]);
    assert_eq!(code, 0, "{explain}");
    for word in ["multiplicity", "subsets", "--deny W686"] {
        assert!(explain.contains(word), "explain W686 mentions {word}: {explain}");
    }
    let (w685, _) = m.run(&["explain", "W685"]);
    for word in ["reference", "subsets: ["] {
        assert!(w685.contains(word), "explain W685 mentions {word}: {w685}");
    }
    for ty in ["Part", "PartDef"] {
        let (help, _) = m.run(&["help", ty]);
        assert!(help.contains("W686"), "help {ty} names W686: {help}");
    }
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    for doc in ["spec/markdown-sysml-format.md", "prompts/spec/validation.md", "docs/validation/rules.md", "docs/model-guide/definitions-and-usages.md", "prompts/create-model.md"] {
        let text = std::fs::read_to_string(format!("{root}/{doc}")).unwrap();
        assert!(text.contains("W686"), "{doc} documents W686");
    }
}
