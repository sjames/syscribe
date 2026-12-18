//! GH #579 (`REQ-TRS-SYSMLV2-115`): `export-sysml` writes an executable machine's `variables:` as
//! attribute usages of the state def (`attribute x [: T] = <value>;`, the unit bracketed) marked with
//! `@SyscribeStep { variable = 'true'; }`, and its `initialEffect:` as `@SyscribeStep { initialEffect =
//! '<JSON>'; }` beside the initial `then S;` (SysML v2 gives the initial transition no effect).
//! Ingestion reads a marked attribute back as a `variables:` entry and the annotation as
//! `initialEffect:`; a plain attribute of a foreign state def stays its child `Attribute`. What does
//! not read back is a `// dropped:` line, never a silent drop. GH #582: an `ActionDef`'s or `Action`'s
//! `variables:` take the same marked-attribute form in the action body.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-sysmlv2-variables-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn native(files: &[(&str, &str)]) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "B/_index.md", "---\ntype: Package\nname: B\n---\n");
    for (p, c) in files {
        write(&r, p, c);
    }
    walk_model(&r).unwrap()
}

fn reimport(text: &str) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "Imp/_index.md", "---\ntype: Package\nname: Imp\nsysmlSubmodel: true\n---\n");
    write(&r, "Imp/out.sysml", text);
    let els = walk_model(&r).unwrap();
    let bad: Vec<_> = els.iter().flat_map(|e| e.derive_findings.iter()).filter(|(c, _, _)| c == "W541").collect();
    assert!(bad.is_empty(), "parse-back failed: {bad:?}\n{text}");
    els
}

fn find<'a>(els: &'a [RawElement], q: &str) -> &'a RawElement {
    els.iter().find(|e| e.qualified_name == q).unwrap_or_else(|| panic!("no {q}"))
}

/// Every `variables:` shape: a plain number, a decimal, a quantity in the value, a separate `unit:`, a
/// `typedBy:`, an expression value; an `initialEffect:` with an assignment and a send.
const COUNTER: &str = r#"---
type: StateDef
name: Counter
variables:
  - {name: vRef, value: "600"}
  - {name: vSet, value: "1.0"}
  - {name: dv, value: "0 SI::V"}
  - {name: iInj, value: "0", unit: A}
  - {name: n, value: "0", typedBy: ScalarValues::Integer}
  - {name: span, value: "2 * 3"}
initialEffect: {assign: "n := 1; vSet := 0.5", send: Hello, via: out, payload: {k: "n"}}
subStates:
  - name: Idle
    isInitial: true
    transitions:
      - {target: Idle, accept: Tick, assign: "n := n + 1"}
---
"#;

#[test]
fn variables_and_the_initial_effect_export_with_nothing_dropped() {
    let out = export_sysml(&native(&[("B/Counter.md", COUNTER)]), None).unwrap();
    assert_eq!(out.report.dropped_total(), 0, "{:?}\n{}", out.report.dropped_fields, out.text);
    assert_eq!(out.report.degraded_behaviour, 0, "{}", out.text);
    for needle in [
        "attribute vRef = 600 {",
        "attribute vSet = 1.0 {",
        "attribute dv = 0 [SI::V] {",
        "attribute iInj = 0 [A] {",
        "unit = 'A';",
        "attribute n : ScalarValues::Integer = 0 {",
        "attribute span = 2 * 3 {",
        "variable = 'true';",
        "then Idle;",
        r#"initialEffect = '{"assign":"n := 1; vSet := 0.5","send":"Hello","via":"out","payload":{"k":"n"}}';"#,
    ] {
        assert!(out.text.contains(needle), "missing `{needle}`:\n{}", out.text);
    }
    // The initial effect's annotation is next to the initial transition it belongs to.
    let then = out.text.find("then Idle;").unwrap();
    let ann = out.text.find("initialEffect = ").unwrap();
    assert!(ann > then && out.text[then..ann].lines().count() <= 3, "{}", out.text);
}

#[test]
fn variables_and_the_initial_effect_read_back_to_the_same_fields() {
    let els = native(&[("B/Counter.md", COUNTER)]);
    let text = export_sysml(&els, None).unwrap().text;
    let back = reimport(&text);
    let (a, b) = (find(&els, "B::Counter"), find(&back, "Imp::B::Counter"));
    assert_eq!(b.frontmatter.variables, a.frontmatter.variables, "{text}");
    assert_eq!(b.frontmatter.initial_effect, a.frontmatter.initial_effect, "{text}");
    assert_eq!(b.frontmatter.transitions, a.frontmatter.transitions, "{text}");
    // A variable is not also the state def's child element.
    assert!(!back.iter().any(|e| e.qualified_name.starts_with("Imp::B::Counter::")), "{text}");
}

#[test]
fn a_plain_state_def_attribute_stays_a_child_attribute() {
    let els = reimport("package Q {\n  state def X {\n    attribute a : Real = 0;\n    state s;\n    then s;\n  }\n}\n");
    let x = find(&els, "Imp::Q::X");
    assert!(x.frontmatter.variables.is_none(), "{:?}", x.frontmatter.variables);
    assert!(x.frontmatter.initial_effect.is_none());
    assert!(matches!(find(&els, "Imp::Q::X::a").frontmatter.element_type, Some(ElementType::Attribute)));
}

#[test]
fn a_variable_or_initial_effect_that_cannot_be_written_is_reported_dropped() {
    let sm = "---\ntype: StateDef\nname: Odd\nvariables:\n  - {name: ok, value: \"1\"}\n  - {name: odd, value: \"1\", note: x}\n\
              initialEffect: [x]\nsubStates:\n  - {name: s, isInitial: true}\n---\n";
    let out = export_sysml(&native(&[("B/Odd.md", sm)]), None).unwrap();
    assert!(out.text.contains("attribute ok = 1 {"), "{}", out.text);
    assert!(out.text.contains("// dropped: variables[odd] on B::Odd"), "{}", out.text);
    assert!(out.text.contains("// dropped: initialEffect on B::Odd"), "{}", out.text);
    assert_eq!(out.report.dropped_total(), 2, "{:?}", out.report.dropped_fields);
}

/// GH #582: an executable action's typed, untyped and unit-carrying variables, beside its steps.
const ACT: &str = r#"---
type: ActionDef
name: Act
variables:
  - {name: retries, value: "0"}
  - {name: gain, value: "1.5"}
  - {name: n, value: "0", typedBy: ScalarValues::Integer}
  - {name: iMax, value: "0", unit: A}
  - {name: dv, value: "0 SI::V"}
  - {name: span, value: "2 * 3"}
subActions:
  - {name: a, kind: AssignmentAction, target: retries, value: "retries + 1"}
---
"#;

#[test]
fn action_def_variables_export_with_nothing_dropped() {
    let out = export_sysml(&native(&[("B/Act.md", ACT)]), None).unwrap();
    assert_eq!(out.report.dropped_total(), 0, "{:?}\n{}", out.report.dropped_fields, out.text);
    assert_eq!(out.report.degraded_behaviour, 0, "{}", out.text);
    for needle in [
        "attribute retries = 0 {",
        "attribute gain = 1.5 {",
        "attribute n : ScalarValues::Integer = 0 {",
        "attribute iMax = 0 [A] {",
        "unit = 'A';",
        "attribute dv = 0 [SI::V] {",
        "attribute span = 2 * 3 {",
        "variable = 'true';",
    ] {
        assert!(out.text.contains(needle), "missing `{needle}`:\n{}", out.text);
    }
    assert!(!out.text.contains("// dropped:"), "{}", out.text);
}

#[test]
fn action_def_variables_read_back_to_the_same_fields() {
    let els = native(&[("B/Act.md", ACT)]);
    let text = export_sysml(&els, None).unwrap().text;
    let back = reimport(&text);
    let (a, b) = (find(&els, "B::Act"), find(&back, "Imp::B::Act"));
    assert_eq!(b.frontmatter.variables, a.frontmatter.variables, "{text}");
    assert_eq!(b.frontmatter.sub_actions, a.frontmatter.sub_actions, "{text}");
    assert!(b.frontmatter.parameters.is_none(), "a variable is not a parameter: {:?}", b.frontmatter.parameters);
    // A variable is not also the action def's child element.
    assert!(!back.iter().any(|e| e.qualified_name.starts_with("Imp::B::Act::")), "{text}");
}

#[test]
fn action_usage_variables_read_back_to_the_same_fields() {
    let act = "---\ntype: Action\nname: Go\nvariables:\n  - {name: k, value: \"3\", typedBy: ScalarValues::Integer}\n  - {name: t, value: \"0\", unit: s}\n\
               subActions:\n  - {name: a, kind: AssignmentAction, target: k, value: \"k - 1\"}\n---\n";
    let els = native(&[("B/Go.md", act)]);
    let out = export_sysml(&els, None).unwrap();
    assert_eq!(out.report.dropped_total(), 0, "{:?}\n{}", out.report.dropped_fields, out.text);
    let back = reimport(&out.text);
    let (a, b) = (find(&els, "B::Go"), find(&back, "Imp::B::Go"));
    assert_eq!(b.frontmatter.variables, a.frontmatter.variables, "{}", out.text);
    assert!(!back.iter().any(|e| e.qualified_name.starts_with("Imp::B::Go::")), "{}", out.text);
}

#[test]
fn a_plain_action_def_attribute_stays_a_child_attribute() {
    let els = reimport("package Q {\n  action def X {\n    attribute a : Real = 0;\n    in attribute p : Real;\n    assign a := 1;\n  }\n}\n");
    let x = find(&els, "Imp::Q::X");
    assert!(x.frontmatter.variables.is_none(), "{:?}", x.frontmatter.variables);
    assert!(matches!(find(&els, "Imp::Q::X::a").frontmatter.element_type, Some(ElementType::Attribute)));
    assert_eq!(x.frontmatter.parameters.as_ref().map(Vec::len), Some(1), "the directed attribute stays a parameter");
}

#[test]
fn an_action_variable_that_cannot_be_written_is_reported_dropped() {
    let act = "---\ntype: ActionDef\nname: Odd\nvariables:\n  - {name: ok, value: \"1\"}\n  - {name: odd, value: \"1\", note: x}\n---\n";
    let out = export_sysml(&native(&[("B/Odd.md", act)]), None).unwrap();
    assert!(out.text.contains("attribute ok = 1 {"), "{}", out.text);
    assert!(out.text.contains("// dropped: variables[odd] on B::Odd"), "{}", out.text);
    assert_eq!(out.report.dropped_total(), 1, "{:?}", out.report.dropped_fields);
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

#[test]
fn model_gti_machine_variables_read_back_to_the_same_fields() {
    let els = walk_model(&repo_root().join("model_gti")).unwrap();
    let out = export_sysml(&els, None).unwrap();
    // No machine's or action's variables or initial effect is dropped (GH #582: ActionDefs too).
    let machine_drops: Vec<&(String, String)> =
        out.report.dropped_fields.iter().filter(|(_, f)| f.starts_with("variables") || f == "initialEffect").collect();
    assert!(machine_drops.is_empty(), "{machine_drops:?}");
    let back = reimport(&out.text);
    let machines: Vec<&RawElement> = els
        .iter()
        .filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::StateDef)) && e.frontmatter.variables.is_some())
        .collect();
    assert!(machines.len() >= 6, "model_gti's machines with variables (saw {})", machines.len());
    for m in machines {
        let b = find(&back, &format!("Imp::{}", m.qualified_name));
        assert_eq!(b.frontmatter.variables, m.frontmatter.variables, "{}", m.qualified_name);
        assert_eq!(b.frontmatter.initial_effect, m.frontmatter.initial_effect, "{}", m.qualified_name);
        let stray: Vec<&str> = back
            .iter()
            .filter(|e| e.qualified_name.starts_with(&format!("Imp::{}::", m.qualified_name)))
            .map(|e| e.qualified_name.as_str())
            .collect();
        assert!(stray.is_empty(), "variables also read as child elements: {stray:?}");
    }
}

/// GH #582: the repository's executable actions (`model_gti` `Behavior::ReportFault`; `model/`
/// `WaypointNavAction`, `MissionExecution`) export their `variables:` with no drop line and read them
/// back unchanged, not as child elements.
#[test]
fn repository_action_variables_export_and_read_back() {
    for (root, qnames) in [
        ("model_gti", &["Behavior::ReportFault"][..]),
        ("model", &["Behavior::WaypointNavAction", "Behavior::MissionExecution"][..]),
    ] {
        let els = walk_model(&repo_root().join(root)).unwrap();
        let out = export_sysml(&els, None).unwrap();
        assert!(!out.text.contains("// dropped: variables"), "{root}: {:?}", out.report.dropped_fields);
        let back = reimport(&out.text);
        for q in qnames {
            let a = find(&els, q);
            assert!(matches!(a.frontmatter.element_type, Some(ElementType::ActionDef)), "{q}");
            assert!(a.frontmatter.variables.is_some(), "{root} {q} has variables");
            let b = find(&back, &format!("Imp::{q}"));
            assert_eq!(b.frontmatter.variables, a.frontmatter.variables, "{root} {q}");
            let stray: Vec<&str> = a
                .frontmatter
                .variables
                .iter()
                .flatten()
                .filter_map(|v| v.get("name").and_then(|n| n.as_str()))
                .filter(|n| back.iter().any(|e| e.qualified_name == format!("Imp::{q}::{n}")))
                .collect();
            assert!(stray.is_empty(), "{root} {q}: variables also read as child elements: {stray:?}");
        }
    }
}
