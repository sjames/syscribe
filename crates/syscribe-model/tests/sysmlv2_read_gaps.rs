//! Integration tests for `REQ-TRS-SYSMLV2-101`..`-104` (`PI-SYSMLV2-READ-001`, GH #555..#558):
//! redefinition shorthand, keyword-less directed features, action parameters and flows, and
//! `perform action n :> T` read by the SysML v2 reader.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_yaml::Value;
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-sysmlv2-read-gaps-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn load(sysml: &str) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "S/_index.md", "---\ntype: Package\nname: S\nsysmlSubmodel: true\n---\n");
    write(&root, "S/A.sysml", sysml);
    walk_model(&root).unwrap()
}

fn find<'a>(els: &'a [RawElement], q: &str) -> &'a RawElement {
    els.iter().find(|e| e.qualified_name == q).unwrap_or_else(|| {
        let all: Vec<&str> = els.iter().map(|e| e.qualified_name.as_str()).collect();
        panic!("missing {q}; have {all:?}")
    })
}

fn codes(els: &[RawElement], code: &str) -> Vec<String> {
    validate(els).findings.iter().filter(|f| f.code == code).map(|f| f.message.clone()).collect()
}

/// Export a native model to SysML v2 and read the text back through `sysmlSubmodel:`.
fn round_trip(native: &[(&str, &str)]) -> (String, Vec<RawElement>) {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for (rel, content) in native {
        write(&root, rel, content);
    }
    let text = export_sysml(&walk_model(&root).unwrap(), None).unwrap().text;
    let back = tempdir();
    write(&back, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&back, "Imp/_index.md", "---\ntype: Package\nname: Imp\nsysmlSubmodel: true\n---\n");
    write(&back, "Imp/out.sysml", &text);
    let els = walk_model(&back).unwrap();
    assert!(codes(&els, "W541").is_empty(), "parse-back failed: {:?}\n{text}", codes(&els, "W541"));
    (text, els)
}

fn s(v: &Option<Value>) -> Option<&str> {
    v.as_ref().and_then(|v| v.as_str())
}

fn yaml(text: &str) -> Value {
    serde_yaml::from_str(text).unwrap()
}

// ---- REQ-TRS-SYSMLV2-101 (GH #555) ----

const REDEFINITIONS: &str = "package P {\n\
    private import ScalarValues::*;\n\
    part def Base { attribute mass : Real; part engine : Base; }\n\
    part def Car :> Base {\n\
        attribute :>> mass = 1000 [kg];\n\
        part :>> engine;\n\
    }\n\
    part def Truck :> Base {\n\
        redefines mass = 5000 [kg];\n\
        part redefines engine { attribute rpm : Real; }\n\
    }\n\
}\n";

#[test]
fn symbolic_redefinition_shorthand_becomes_an_owned_usage_named_after_the_redefined_feature() {
    let els = load(REDEFINITIONS);
    let mass = find(&els, "S::P::Car::mass");
    assert_eq!(mass.frontmatter.element_type, Some(ElementType::Attribute));
    assert_eq!(s(&mass.frontmatter.redefines), Some("mass"));
    assert_eq!(mass.frontmatter.value, Some(yaml("1000")));
    assert_eq!(mass.frontmatter.unit.as_deref(), Some("kg"));
    let engine = find(&els, "S::P::Car::engine");
    assert_eq!(engine.frontmatter.element_type, Some(ElementType::Part));
    assert_eq!(s(&engine.frontmatter.redefines), Some("engine"));
}

#[test]
fn keyword_redefinition_shorthand_is_read_instead_of_failing_to_parse() {
    let els = load(REDEFINITIONS);
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    let mass = find(&els, "S::P::Truck::mass");
    assert_eq!(mass.frontmatter.element_type, Some(ElementType::Attribute));
    assert_eq!(s(&mass.frontmatter.redefines), Some("mass"));
    assert_eq!(mass.frontmatter.value, Some(yaml("5000")));
    assert_eq!(mass.frontmatter.unit.as_deref(), Some("kg"));
    let engine = find(&els, "S::P::Truck::engine");
    assert_eq!(engine.frontmatter.element_type, Some(ElementType::Part));
    assert_eq!(s(&engine.frontmatter.redefines), Some("engine"));
    find(&els, "S::P::Truck::engine::rpm");
    assert!(codes(&els, "W543").is_empty(), "{:?}", codes(&els, "W543"));
}

#[test]
fn keyword_redefinition_in_an_item_def_body_is_read() {
    let els = load("package P {\n item def Box { attribute size : Real; }\n item def Crate :> Box { redefines size = 3; }\n}\n");
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    let size = find(&els, "S::P::Crate::size");
    assert_eq!(s(&size.frontmatter.redefines), Some("size"));
    assert_eq!(size.frontmatter.value, Some(yaml("3")));
}

// ---- REQ-TRS-SYSMLV2-102 (GH #556) ----

#[test]
fn keyword_less_directed_feature_in_a_port_def_is_read_with_its_direction() {
    // `state` is a reserved word in the 0.58+ grammar, so the feature name is quoted.
    let els = load("package P {\n attribute def Cmd;\n port def CmdPort {\n out cmd : Cmd;\n in attribute ack : Cmd;\n inout 'state'[0..1] : Cmd;\n }\n}\n");
    let cmd = find(&els, "S::P::CmdPort::cmd");
    assert_eq!(cmd.frontmatter.element_type, Some(ElementType::Attribute));
    assert_eq!(s(&cmd.frontmatter.typed_by), Some("Cmd"));
    assert_eq!(cmd.frontmatter.direction.as_deref(), Some("out"));
    let ack = find(&els, "S::P::CmdPort::ack");
    assert_eq!(s(&ack.frontmatter.typed_by), Some("Cmd"));
    assert_eq!(ack.frontmatter.direction.as_deref(), Some("in"));
    let state = find(&els, "S::P::CmdPort::state");
    assert_eq!(state.frontmatter.direction.as_deref(), Some("inout"));
    assert_eq!(state.frontmatter.multiplicity.as_deref(), Some("0..1"));
    assert!(codes(&els, "W543").is_empty(), "{:?}", codes(&els, "W543"));
}

// ---- REQ-TRS-SYSMLV2-103 (GH #557) ----

const ACTIONS: &str = "package P {\n\
    attribute def Cmd;\n\
    action def Run {\n\
        in attribute level : Cmd;\n\
        out verdict : Cmd;\n\
        action a { out x : Cmd; }\n\
        action b { in x : Cmd; }\n\
        flow f from a.x to b.x;\n\
    }\n\
    action act2 {\n\
        action a { out x : Cmd; }\n\
        action b { in x : Cmd; }\n\
        succession flow g from a.x to b.x;\n\
    }\n\
    port def CmdPort { out attribute cmd : Cmd; }\n\
    interface def CmdIf { end p : CmdPort; end q : ~CmdPort; flow of Cmd from p.cmd to q.cmd; }\n\
}\n";

#[test]
fn action_and_sub_action_parameters_are_read() {
    let els = load(ACTIONS);
    let run = find(&els, "S::P::Run");
    assert_eq!(
        run.frontmatter.parameters,
        Some(vec![
            yaml("{name: level, typedBy: Cmd, direction: in}"),
            yaml("{name: verdict, typedBy: Cmd, direction: out}"),
        ])
    );
    let subs = run.frontmatter.sub_actions.as_ref().expect("subActions");
    assert_eq!(subs[0]["name"].as_str(), Some("a"));
    assert_eq!(subs[0]["parameters"], yaml("[{name: x, typedBy: Cmd, direction: out}]"));
    assert_eq!(subs[1]["parameters"], yaml("[{name: x, typedBy: Cmd, direction: in}]"));
    let act2 = find(&els, "S::P::act2");
    let subs = act2.frontmatter.sub_actions.as_ref().expect("subActions");
    assert_eq!(subs[0]["parameters"], yaml("[{name: x, typedBy: Cmd, direction: out}]"));
}

#[test]
fn a_sub_action_binding_keeps_its_value() {
    let els = load("package P {\n action def A { in x; }\n action def R { action a : A { in x = 3; } }\n}\n");
    let subs = find(&els, "S::P::R").frontmatter.sub_actions.clone().expect("subActions");
    assert_eq!(subs[0]["parameters"], yaml("[{name: x, direction: in, value: '3'}]"));
}

#[test]
fn flows_in_an_action_def_action_and_interface_def_become_flow_connections() {
    let els = load(ACTIONS);
    let run = find(&els, "S::P::Run");
    assert_eq!(
        run.frontmatter.flow_connections,
        Some(vec![yaml("{name: f, from: a.x, to: b.x, kind: streaming}")])
    );
    let act2 = find(&els, "S::P::act2");
    assert_eq!(
        act2.frontmatter.flow_connections,
        Some(vec![yaml("{name: g, from: a.x, to: b.x, kind: succession}")])
    );
    // A succession flow also orders the two steps.
    assert_eq!(act2.frontmatter.succession_connections, Some(vec![yaml("{after: a, before: b}")]));
    let iface = find(&els, "S::P::CmdIf");
    assert_eq!(
        iface.frontmatter.flow_connections,
        Some(vec![yaml("{from: p.cmd, to: q.cmd, kind: streaming, item: Cmd}")])
    );
    assert!(codes(&els, "W543").is_empty(), "{:?}", codes(&els, "W543"));
}

#[test]
fn sub_action_parameters_export_back() {
    let (text, els) = round_trip(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/Cmd.md", "---\ntype: AttributeDef\nname: Cmd\n---\n"),
        (
            "Sys/Run.md",
            "---\ntype: ActionDef\nname: Run\nsubActions:\n  - name: a\n    kind: PerformAction\n    parameters:\n      - {name: x, typedBy: Sys::Cmd, direction: out}\n---\n",
        ),
    ]);
    assert!(text.contains("out x : Sys::Cmd;"), "{text}");
    let subs = find(&els, "Imp::Sys::Run").frontmatter.sub_actions.clone().expect("subActions");
    assert_eq!(subs[0]["parameters"], yaml("[{name: x, typedBy: Sys::Cmd, direction: out}]"));
}

#[test]
fn a_flow_that_cannot_be_read_is_counted_one_by_one() {
    let els = load("package P {\n flow def FD;\n action def R { flow f1 : FD; flow f2 : FD; }\n}\n");
    assert!(find(&els, "S::P::R").frontmatter.flow_connections.is_none());
    let w = codes(&els, "W543");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("flow x2"), "{w:?}");
}

// ---- REQ-TRS-SYSMLV2-104 (GH #558) ----

#[test]
fn perform_action_keeps_its_subsetting_typing_and_multiplicity() {
    let els = load(
        "package P {\n action def Drive;\n package PictureTaking { action takePicture : Drive; }\n\
         part def Car {\n perform action drive :> Drive;\n perform action takePicture[*] :> PictureTaking::takePicture;\n perform action go : Drive [2];\n }\n}\n",
    );
    let car = find(&els, "S::P::Car");
    assert_eq!(
        car.frontmatter.performs,
        Some(vec![
            yaml("{name: drive, subsets: [Drive]}"),
            yaml("{name: takePicture, multiplicity: '*', subsets: [PictureTaking::takePicture]}"),
            yaml("{name: go, typedBy: Drive, multiplicity: '2'}"),
        ])
    );
}

#[test]
fn perform_action_with_subsetting_exports_back() {
    let (text, els) = round_trip(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/Drive.md", "---\ntype: ActionDef\nname: Drive\n---\n"),
        (
            "Sys/Car.md",
            "---\ntype: PartDef\nname: Car\nperforms:\n  - {name: drive, multiplicity: '*', subsets: [Sys::Drive]}\n---\n",
        ),
    ]);
    assert!(text.contains("perform action drive [*] :> Sys::Drive;"), "{text}");
    assert_eq!(
        find(&els, "Imp::Sys::Car").frontmatter.performs,
        Some(vec![yaml("{name: drive, multiplicity: '*', subsets: [Sys::Drive]}")])
    );
}

#[test]
fn an_action_performed_by_subsetting_counts_as_used() {
    let els = load("package P {\n action def Drive;\n part def Car { perform action drive :> Drive; }\n part car : Car;\n}\n");
    let w007 = codes(&els, "W007");
    assert!(!w007.iter().any(|m| m.contains("P::Drive'")), "{w007:?}");
}
