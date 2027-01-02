//! TC-TRS-SMVAR-001..004 (GH #649, `ADR-SYS-SMVAR-001`): a sub-state or a transition of a state machine with
//! `appliesWhen:` is part of the products in which its condition holds.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Model(PathBuf);

impl Model {
    fn new() -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-smvar-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        let m = Model(root);
        m.w("_index.md", "---\ntype: Package\nname: Demo\n---\n");
        m.w("D/_index.md", "---\ntype: Package\nname: D\n---\nDesign.\n");
        m.w("F/_index.md", "---\ntype: FeatureModel\nname: F\nfeatureTree:\n  - name: AutoClose\n    groupKind: optional\n---\n");
        m.w("C/_index.md", "---\ntype: Package\nname: C\n---\n");
        for (id, on) in [("CONF-WITH", true), ("CONF-WITHOUT", false)] {
            m.w(&format!("C/{id}.md"), &format!("---\ntype: Configuration\nid: {id}\nname: {id}\nstatus: draft\nfeatureModel: F\nfeatures:\n  F::AutoClose: {on}\n---\n"));
        }
        m
    }
    fn w(&self, rel: &str, c: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn out(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.0).args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
    }
    fn run(&self, args: &[&str]) -> String {
        let (o, e, _) = self.out(args);
        format!("{o}{e}")
    }
    /// The findings of `validate <args>` on the state machines (the `W104`/`W007` of an unused, untested
    /// definition are not the subject).
    fn findings(&self, args: &[&str]) -> Vec<String> {
        let mut a = vec!["validate"];
        a.extend(args);
        self.run(&a).lines().filter(|l| l.starts_with("| E") || l.starts_with("| W")).filter(|l| !l.contains("W104") && !l.contains("W007")).map(String::from).collect()
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A door that closes itself after five minutes in the products with `F::AutoClose`.
const DOOR: &str = "---\ntype: StateDef\nname: Door\nsubStates:\n  - name: open\n    isInitial: true\n    transitions:\n      - {target: closed, accept: Button}\n      - {target: closing, accept: {after: 5 min}, appliesWhen: F::AutoClose}\n  - name: closing\n    appliesWhen: F::AutoClose\n    transitions:\n      - {target: closed, accept: Done}\n  - name: closed\n    transitions:\n      - {target: open, accept: Button}\n---\nThe door.\n";

fn door() -> Model {
    let m = Model::new();
    m.w("D/Door.md", DOOR);
    m
}

/// TC-TRS-SMVAR-001: the entries are in the product that selects the feature and in no other; the machine that
/// runs is the product's.
#[test]
fn a_gated_sub_state_and_transition_are_in_the_products_that_select_the_feature() {
    let m = door();
    for args in [&[][..], &["--config", "CONF-WITH"], &["--config", "CONF-WITHOUT"]] {
        assert_eq!(m.findings(args), Vec::<String>::new(), "{args:?}");
    }
    let with = m.run(&["simulate", "D::Door", "--do", "advance 6 min", "--config", "CONF-WITH"]);
    assert!(with.contains("open → closing") && with.contains("active: closing"), "{with}");
    let without = m.run(&["simulate", "D::Door", "--do", "advance 6 min", "--config", "CONF-WITHOUT"]);
    assert!(!without.contains("closing") && without.contains("active: open"), "{without}");
    let scxml = m.run(&["compile", "D::Door", "--json", "--config", "CONF-WITHOUT"]);
    assert!(scxml.contains("closed") && !scxml.contains("closing"), "{scxml}");
}

/// TC-TRS-SMVAR-001: a sub-state that is left out takes its nested sub-states and transitions; a transition
/// elsewhere that still names it stays and is `W076` in that product only.
#[test]
fn a_transition_left_dangling_is_reported_in_that_product() {
    let m = Model::new();
    m.w("D/Door.md", &DOOR.replace(", appliesWhen: F::AutoClose}", "}"));
    assert_eq!(m.findings(&[]), Vec::<String>::new());
    assert_eq!(m.findings(&["--config", "CONF-WITH"]), Vec::<String>::new());
    let f = m.findings(&["--config", "CONF-WITHOUT"]);
    assert!(f.len() == 1 && f[0].contains("W076") && f[0].contains("'closing'"), "{f:?}");
    let (_, _, code) = m.out(&["validate", "--all-configs", "--deny", "W076"]);
    assert_eq!(code, 2, "the all-configurations gate trips on the dangling transition");

    // Nested: `moving` goes with its sub-states and their transitions, so nothing of it is left to dangle.
    m.w(
        "D/Door.md",
        "---\ntype: StateDef\nname: Door\nsubStates:\n  - name: open\n    isInitial: true\n    transitions:\n      - {target: closed, accept: Button}\n      - {target: moving, accept: Auto, appliesWhen: F::AutoClose}\n  - name: moving\n    appliesWhen: F::AutoClose\n    subStates:\n      - name: slow\n        isInitial: true\n        transitions:\n          - {target: fast, accept: Clear}\n      - name: fast\n        transitions:\n          - {target: slow, accept: Obstacle}\n    transitions:\n      - {target: closed, accept: Done}\n  - name: closed\n    transitions:\n      - {target: open, accept: Button}\n---\nThe door.\n",
    );
    assert_eq!(m.findings(&["--config", "CONF-WITHOUT"]), Vec::<String>::new());
    let scxml = m.run(&["compile", "D::Door", "--json", "--config", "CONF-WITHOUT"]);
    assert!(!scxml.contains("moving") && !scxml.contains("slow") && !scxml.contains("fast"), "{scxml}");
    let scxml = m.run(&["compile", "D::Door", "--json", "--config", "CONF-WITH"]);
    assert!(scxml.contains("moving") && scxml.contains("slow"), "{scxml}");
}

/// TC-TRS-SMVAR-002: `E209` names the entry; no `W047` for the key.
#[test]
fn a_condition_that_names_no_feature_is_e209_on_the_entry() {
    let m = Model::new();
    m.w("D/Door.md", &DOOR.replace("appliesWhen: F::AutoClose}", "appliesWhen: F::Nope}").replace("    appliesWhen: F::AutoClose\n", "    appliesWhen: F::Missing\n"));
    let f = m.findings(&[]);
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f.iter().any(|l| l.contains("E209") && l.contains("transition `open → closing` (open.transitions[1])") && l.contains("'F::Nope'")), "{f:?}");
    assert!(f.iter().any(|l| l.contains("E209") && l.contains("sub-state `closing`") && l.contains("'F::Missing'")), "{f:?}");
    assert!(!m.run(&["validate"]).contains("W047"));
}

/// TC-TRS-SMVAR-002: conditioned initial states and transitions are alternatives in the base model and are
/// counted in each product.
#[test]
fn alternatives_are_judged_per_product() {
    let two = |second: &str| {
        format!(
            "---\ntype: StateDef\nname: Two\nsubStates:\n  - name: a\n    isInitial: true\n    appliesWhen: F::AutoClose\n    transitions:\n      - {{target: b, accept: Go}}\n  - name: a2\n    isInitial: true\n    appliesWhen: {second}\n    transitions:\n      - {{target: b, accept: Go}}\n  - name: b\n    isFinal: true\n    transitions:\n      - {{target: b, accept: Tick, appliesWhen: F::AutoClose}}\n      - {{target: b, accept: Tick, appliesWhen: {second}}}\n---\nTwo.\n"
        )
    };
    let m = Model::new();
    m.w("D/Two.md", &two("not F::AutoClose"));
    for args in [&[][..], &["--config", "CONF-WITH"], &["--config", "CONF-WITHOUT"]] {
        assert_eq!(m.findings(args), Vec::<String>::new(), "{args:?}");
    }
    // Not exclusive: both hold in CONF-WITH, which then has two initial states and two equal transitions.
    m.w("D/Two.md", &two("F::AutoClose"));
    assert_eq!(m.findings(&[]), Vec::<String>::new());
    let f = m.findings(&["--config", "CONF-WITH"]);
    assert!(f.iter().any(|l| l.contains("W074")) && f.iter().any(|l| l.contains("W072")), "{f:?}");
    // And CONF-WITHOUT has no initial state.
    let f = m.findings(&["--config", "CONF-WITHOUT"]);
    assert!(f.iter().any(|l| l.contains("W073")), "{f:?}");
    // An ungated second initial state is still W074 in the base model.
    m.w("D/Two.md", &two("F::AutoClose").replacen("    isInitial: true\n    appliesWhen: F::AutoClose\n", "    isInitial: true\n", 2));
    assert!(m.findings(&[]).iter().any(|l| l.contains("W074")), "{:?}", m.findings(&[]));
}

/// TC-TRS-SMVAR-003: the feature lists the entries, the diff names them, simulate says the machine is a superset,
/// and the model declares the capability.
#[test]
fn the_entries_are_listed_compared_and_announced() {
    let m = door();
    let feature = m.run(&["feature", "F::AutoClose"]);
    for gate in ["D::Door.closing", "D::Door.open.transitions[1]", "D::Door.closing.transitions[0]"] {
        assert!(feature.contains(gate), "{gate}: {feature}");
    }
    assert!(m.run(&["list", "StateDef", "--feature", "F::AutoClose"]).contains("D::Door"));
    let diff = m.run(&["diff", "--config", "CONF-WITH", "--config", "CONF-WITHOUT"]);
    assert!(diff.contains("subStates:closing") && diff.contains("transition open → closing (open.transitions[1])"), "{diff}");

    let (stdout, stderr, code) = m.out(&["simulate", "D::Door", "--do", "advance 6 min"]);
    assert_eq!(code, 0);
    assert!(stderr.contains("note: 'D::Door'") && stderr.contains("no single product") && !stdout.contains("note:"), "{stderr}");
    let (_, stderr, _) = m.out(&["simulate", "D::Door", "--do", "advance 6 min", "--config", "CONF-WITH"]);
    assert!(!stderr.contains("note:"), "{stderr}");

    let caps = m.run(&["capabilities", "--json"]);
    assert!(caps.contains("stateEntryConditions"), "{caps}");
}

/// TC-TRS-SMVAR-004: the condition is read from SysML text and written back to it.
#[test]
fn the_condition_round_trips_through_sysml_text() {
    const GATE: &str = "@SyscribeFeature { featureId = 'F::AutoClose'; }";
    let m = Model::new();
    m.w("S/_index.md", "---\ntype: Package\nname: S\nsysmlSubmodel: true\n---\n");
    m.w(
        "S/s.sysml",
        &format!(
            "state def Door {{\n    entry; then open;\n    state open {{\n        accept Button then closed;\n        accept after 5 [min] then closing {{\n            {GATE}\n            @SyscribeStep {{ 'after' = '5 min'; }}\n        }}\n    }}\n    state closing {{\n        {GATE}\n        accept Done then closed;\n    }}\n    state closed {{\n        accept Button then open;\n    }}\n}}\n"
        ),
    );
    let v = m.run(&["validate"]);
    assert!(!v.contains("with no effect") && !v.contains("| E"), "{v}");
    let without = m.run(&["simulate", "S::Door", "--do", "advance 6 min", "--config", "CONF-WITHOUT"]);
    assert!(!without.contains("closing") && without.contains("active: open"), "{without}");
    let with = m.run(&["simulate", "S::Door", "--do", "advance 6 min", "--config", "CONF-WITH"]);
    assert!(with.contains("active: closing"), "{with}");

    // Native → SysML text → read as a submodel: the same entries with the same conditions.
    let n = door();
    let out = std::env::temp_dir().join(format!("syscribe-smvar-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    let report = n.run(&["export-sysml", "--out", out.to_str().unwrap()]);
    assert!(report.contains("degraded to comments: 0"), "{report}");
    let text = std::fs::read_to_string(out.join("D.sysml")).unwrap();
    assert_eq!(text.matches(GATE).count(), 2, "{text}");
    let back = Model::new();
    back.w("S/_index.md", "---\ntype: Package\nname: S\nsysmlSubmodel: true\n---\n");
    back.w("S/s.sysml", &text.replace("package D", "package Inner"));
    let diff = back.run(&["diff", "--config", "CONF-WITH", "--config", "CONF-WITHOUT"]);
    assert!(diff.contains("subStates:closing") && diff.contains("open → closing"), "{diff}\n{text}");

    // A condition that is a list has no text form: the entry is a comment and is counted.
    n.w("D/Door.md", &DOOR.replace("    appliesWhen: F::AutoClose\n", "    appliesWhen: [F::AutoClose]\n"));
    let report = n.run(&["export-sysml", "--out", out.to_str().unwrap()]);
    assert!(report.contains("degraded to comments: 1"), "{report}");
    let _ = std::fs::remove_dir_all(&out);
}
