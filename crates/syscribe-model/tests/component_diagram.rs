//! TC-TRS-VIS-033 / REQ-TRS-VIS-033 (GH #367): the derived `Component` diagram — provided interfaces as lollipops,
//! required ones as sockets, derived from conjugation alone (PI-SEQ-365#Q5: `direction` never decides it), through
//! the real walker.
//!
//! Written before the implementation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::plantuml::render_plantuml;
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::validate;
use syscribe_model::vis::{build_graph, render_mermaid, DiagramGraph, DiagramKind, Issue, NodeKind};
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-comp-diag-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn element(root: &Path, rel: &str, ty: &str, body: &str) {
    let stem = rel.rsplit('/').next().unwrap().trim_end_matches(".md");
    let name = if stem == "_index" { rel.rsplit('/').nth(1).unwrap() } else { stem };
    write(root, rel, &format!("---\ntype: {ty}\nname: {name}\n{body}---\n\n{name}.\n"));
}

fn diagram(root: &Path, name: &str, body: &str) {
    write(root, &format!("Diagrams/{name}.md"), &format!("---\ntype: Diagram\nname: {name}\n{body}---\n\n{name}.\n"));
}

/// One interface, `DrivePort`, provided by `Ctrl` and required by `Stage` (`isConjugated`), `Brake` (a child `Port`
/// element typed `~DrivePort`) and `Pump` (typed by the conjugate `PortDef` `DriveRx`). `Pump` also requires
/// `PowerPort` (conjugated, `direction: in`), which nothing provides. `Twice` conjugates the conjugate (provided).
/// `Sensor` provides `Status` through an unconjugated `direction: in` port: conjugation alone decides (PI-SEQ-365#Q5).
/// `Ctrl` provides `Telemetry`, an `InterfaceDef`, and has an untyped port. `Top` wires them.
fn model() -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for p in ["Ifc", "Sys", "Sys/Hw", "Sys/Sw", "Diagrams"] {
        element(&r, &format!("{p}/_index.md"), "Package", "");
    }
    element(&r, "Ifc/DrivePort.md", "PortDef", "");
    element(&r, "Ifc/DriveRx.md", "PortDef", "conjugates: Ifc::DrivePort\n");
    element(&r, "Ifc/PowerPort.md", "PortDef", "");
    element(&r, "Ifc/Telemetry.md", "InterfaceDef", "");
    element(&r, "Ifc/Status.md", "PortDef", "");
    element(
        &r,
        "Sys/Sw/Ctrl.md",
        "PartDef",
        "domain: software\nfeatures:\n  - {name: drive, type: Port, direction: out, typedBy: Ifc::DrivePort}\n  - {name: telem, type: Port, typedBy: Ifc::Telemetry}\n  - {name: cmd, type: Port, direction: in}\n",
    );
    element(&r, "Sys/Hw/Stage.md", "PartDef", "domain: hardware\nfeatures:\n  - {name: gate, type: Port, direction: in, typedBy: Ifc::DrivePort, isConjugated: true}\n");
    element(&r, "Sys/Hw/Brake/_index.md", "PartDef", "domain: hardware\n");
    element(&r, "Sys/Hw/Brake/brk.md", "Port", "typedBy: \"~Ifc::DrivePort\"\n");
    element(
        &r,
        "Sys/Hw/Pump.md",
        "PartDef",
        "domain: hardware\nfeatures:\n  - {name: drv, type: Port, typedBy: Ifc::DriveRx}\n  - {name: pin, type: Port, direction: in, typedBy: Ifc::PowerPort, isConjugated: true}\n",
    );
    element(&r, "Sys/Hw/Sensor.md", "PartDef", "domain: hardware\nfeatures:\n  - {name: st, type: Port, direction: in, typedBy: Ifc::Status}\n");
    element(&r, "Sys/Hw/Twice.md", "PartDef", "domain: hardware\nfeatures:\n  - {name: x, type: Port, typedBy: Ifc::DriveRx, isConjugated: true}\n");
    element(
        &r,
        "Sys/Top.md",
        "PartDef",
        "features:\n  - {name: ctrl, typedBy: Sys::Sw::Ctrl}\n  - {name: stage, typedBy: Sys::Hw::Stage}\n  - {name: brake, typedBy: Sys::Hw::Brake}\n  - {name: pump, typedBy: Sys::Hw::Pump}\nconnections:\n  - {from: ctrl.drive, to: stage.gate}\n  - {from: ctrl.drive, to: brake.brk}\n  - {from: ctrl.drive, to: pump.drv}\n",
    );
    diagram(&r, "TopC", "diagramKind: Component\nsubject: Sys::Top\n");
    diagram(&r, "TopIbd", "diagramKind: IBD\nsubject: Sys::Top\n");
    diagram(&r, "PkgC", "diagramKind: Component\nsubject: Sys\n");
    diagram(&r, "PkgDomain", "diagramKind: Component\nsubject: Sys\ngroupBy: domain\n");
    diagram(&r, "Filtered", "diagramKind: Component\nsubject: Sys::Top\nexclude: [pump, nobody]\n");
    diagram(&r, "BadType", "diagramKind: Component\nsubject: Ifc::DrivePort\n");
    diagram(&r, "BadPkg", "diagramKind: Component\nsubject: Ifc\n");
    walk_model(&r).unwrap()
}

fn derive(els: &[RawElement], qname: &str) -> (DiagramGraph, Vec<Issue>) {
    let d = els.iter().find(|e| e.qualified_name == qname).expect("diagram");
    let r = Resolver::new(els);
    build_graph(d, els, &r).expect("Component has an IR")
}

fn port<'a>(g: &'a DiagramGraph, id: &str) -> &'a syscribe_model::vis::Node {
    let n = g.node(id).unwrap_or_else(|| panic!("no node {id}: {:?}", g.nodes.iter().map(|n| &n.id).collect::<Vec<_>>()));
    assert_eq!(n.kind, NodeKind::Port, "{id}");
    n
}

/// `(stereotype, interface)` of a port.
fn role(g: &DiagramGraph, id: &str) -> (Option<String>, Option<String>) {
    let p = port(g, id);
    (p.stereotype.clone(), p.lines.first().cloned())
}

fn provided(i: &str) -> (Option<String>, Option<String>) {
    (Some("provided".into()), Some(i.into()))
}

fn required(i: &str) -> (Option<String>, Option<String>) {
    (Some("required".into()), Some(i.into()))
}

#[test]
fn the_kind_parses() {
    assert_eq!(DiagramKind::parse(Some("Component")), Some(DiagramKind::Component));
    assert_eq!(DiagramKind::Component.as_str(), "Component");
}

#[test]
fn provided_and_required_follow_conjugation_in_every_form_and_never_direction() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::PkgC");
    // not conjugated, out: provided
    assert_eq!(role(&g, "s-sys-sw-ctrl-drive"), provided("DrivePort"));
    // an InterfaceDef type, no direction: provided
    assert_eq!(role(&g, "s-sys-sw-ctrl-telem"), provided("Telemetry"));
    // isConjugated: required
    assert_eq!(role(&g, "s-sys-hw-stage-gate"), required("DrivePort"));
    // a `~` type, on a child Port element: required
    assert_eq!(role(&g, "s-sys-hw-brake-brk"), required("DrivePort"));
    // a conjugate PortDef (`conjugates:`): required, and its interface is the PortDef it conjugates
    assert_eq!(role(&g, "s-sys-hw-pump-drv"), required("DrivePort"));
    // conjugated, direction in: required
    assert_eq!(role(&g, "s-sys-hw-pump-pin"), required("PowerPort"));
    // PI-SEQ-365#Q5 — not conjugated, direction in: provided (a lollipop on the east side); direction never decides
    assert_eq!(role(&g, "s-sys-hw-sensor-st"), provided("Status"));
    assert_eq!(port(&g, "s-sys-hw-sensor-st").side.map(|s| format!("{s:?}")).as_deref(), Some("East"));
    // conjugating the conjugate gives back the provided side
    assert_eq!(role(&g, "s-sys-hw-twice-x"), provided("DrivePort"));
    // an untyped port is a plain port
    let cmd = port(&g, "s-sys-sw-ctrl-cmd");
    assert_eq!(cmd.stereotype.as_deref(), Some("port"));
    assert!(cmd.lines.is_empty());
    // sides: a lollipop east, a socket west
    assert_eq!(port(&g, "s-sys-sw-ctrl-drive").side.map(|s| format!("{s:?}")).as_deref(), Some("East"));
    assert_eq!(port(&g, "s-sys-hw-stage-gate").side.map(|s| format!("{s:?}")).as_deref(), Some("West"));
}

#[test]
fn a_part_subject_draws_its_parts_in_a_boundary_and_labels_connections_with_the_interface() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::TopC");
    assert_eq!(g.kind, DiagramKind::Component);
    assert!(g.derived);
    let b = g.node("s-sys-top").unwrap();
    assert_eq!(b.kind, NodeKind::Boundary);
    for (id, label) in [("s-sys-top-ctrl", "ctrl : Ctrl"), ("s-sys-top-stage", "stage : Stage"), ("s-sys-top-brake", "brake : Brake"), ("s-sys-top-pump", "pump : Pump")] {
        let n = g.node(id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!((n.kind, n.label.as_str(), n.parent.as_deref()), (NodeKind::Block, label, Some("s-sys-top")), "{id}");
    }
    assert_eq!(role(&g, "s-sys-top-ctrl-drive"), provided("DrivePort"));
    assert_eq!(role(&g, "s-sys-top-stage-gate"), required("DrivePort"));
    assert_eq!(role(&g, "s-sys-top-brake-brk"), required("DrivePort"));
    assert_eq!(role(&g, "s-sys-top-pump-drv"), required("DrivePort"));
    let edges: Vec<(&str, &str, Option<&str>)> = g.edges.iter().map(|e| (e.source.as_str(), e.target.as_str(), e.label.as_deref())).collect();
    assert_eq!(
        edges,
        vec![
            ("s-sys-top-ctrl-drive", "s-sys-top-stage-gate", Some("DrivePort")),
            ("s-sys-top-ctrl-drive", "s-sys-top-brake-brk", Some("DrivePort")),
            ("s-sys-top-ctrl-drive", "s-sys-top-pump-drv", Some("DrivePort")),
        ]
    );
    // the PowerPort socket on the pump: nothing reaches it, nothing provides PowerPort
    let w: Vec<&Issue> = issues.iter().filter(|i| i.code == "W422").collect();
    assert_eq!(w.len(), 1, "{issues:?}");
    assert!(w[0].message.contains("pump.pin") && w[0].message.contains("PowerPort"), "{w:?}");
    assert!(issues.iter().all(|i| i.code == "W422"), "{issues:?}");
}

#[test]
fn a_package_subject_draws_its_partdefs_with_interfaces_grouped_by_package() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::PkgC");
    let mut comps: Vec<&str> = g.nodes.iter().filter(|n| n.kind == NodeKind::Block).map(|n| n.element_ref.as_str()).collect();
    comps.sort();
    // Top has no interface port of its own; it is not a component here
    assert_eq!(comps, vec!["Sys::Hw::Brake", "Sys::Hw::Pump", "Sys::Hw::Sensor", "Sys::Hw::Stage", "Sys::Hw::Twice", "Sys::Sw::Ctrl"]);
    let frame = |id: &str| g.node(id).and_then(|n| n.parent.clone()).and_then(|p| g.node(&p).map(|f| (f.kind, f.label.clone())));
    assert_eq!(frame("s-sys-hw-stage"), Some((NodeKind::Swimlane, "Hw".to_string())));
    assert_eq!(frame("s-sys-sw-ctrl"), Some((NodeKind::Swimlane, "Sw".to_string())));
    // the connections of Top, lifted to the definitions
    let edges: Vec<(&str, &str, Option<&str>)> = g.edges.iter().map(|e| (e.source.as_str(), e.target.as_str(), e.label.as_deref())).collect();
    assert_eq!(
        edges,
        vec![
            ("s-sys-sw-ctrl-drive", "s-sys-hw-stage-gate", Some("DrivePort")),
            ("s-sys-sw-ctrl-drive", "s-sys-hw-brake-brk", Some("DrivePort")),
            ("s-sys-sw-ctrl-drive", "s-sys-hw-pump-drv", Some("DrivePort")),
        ]
    );
    assert_eq!(issues.iter().filter(|i| i.code == "W422").count(), 1, "{issues:?}");

    let (g, issues) = derive(&els, "Diagrams::PkgDomain");
    assert!(!issues.iter().any(|i| i.code == "W420"), "{issues:?}");
    let frame = |id: &str| g.node(id).and_then(|n| n.parent.clone()).and_then(|p| g.node(&p).map(|f| f.label.clone()));
    assert_eq!(frame("s-sys-hw-stage").as_deref(), Some("hardware"));
    assert_eq!(frame("s-sys-sw-ctrl").as_deref(), Some("software"));
}

#[test]
fn the_validator_reports_the_unmatched_socket_and_a_wrong_subject() {
    let els = model();
    let f = validate(&els).findings;
    let on = |code: &str, file: &str| f.iter().filter(|x| x.code == code && x.file.ends_with(file)).count();
    assert_eq!(on("W422", "TopC.md"), 1);
    assert_eq!(on("W422", "PkgC.md"), 1);
    assert_eq!(on("W418", "BadType.md"), 1);
    assert_eq!(on("W418", "BadPkg.md"), 1);
    assert_eq!(on("W422", "TopIbd.md"), 0, "an IBD has no sockets");

    let (g, issues) = derive(&els, "Diagrams::BadType");
    assert!(g.nodes.is_empty());
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].code == "W418" && issues[0].message.contains("Ifc::DrivePort"), "{issues:?}");
}

#[test]
fn exclude_filters_parts_and_flags_unknown_entries() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::Filtered");
    assert!(g.node("s-sys-top-pump").is_none());
    assert_eq!(g.edges.len(), 2);
    assert_eq!(issues.iter().map(|i| i.code).collect::<Vec<_>>(), vec!["W417"], "{issues:?}");
    assert!(issues[0].message.contains("nobody"));
}

#[test]
fn the_ibd_of_the_same_subject_is_unchanged() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::TopIbd");
    assert!(g.nodes.iter().filter(|n| n.kind == NodeKind::Port).all(|n| n.stereotype.as_deref() == Some("port") && n.lines.is_empty()));
    // the IBD reads ports from `features:` only, and labels an edge by its name or type, never the interface
    assert!(!g.edges.is_empty());
    assert!(g.edges.iter().all(|e| e.label.is_none()), "{:?}", g.edges);
}

#[test]
fn ids_are_deterministic() {
    let ids = |g: &DiagramGraph| g.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&derive(&model(), "Diagrams::PkgC").0), ids(&derive(&model(), "Diagrams::PkgC").0));
}

#[test]
fn plantuml_draws_lollipops_and_sockets_and_mermaid_a_flowchart() {
    let els = model();
    let d = els.iter().find(|e| e.qualified_name == "Diagrams::TopC").unwrap();
    let puml = render_plantuml(d, &els, None).expect("PlantUML maps Component");
    assert!(puml.starts_with("@startuml"), "{puml}");
    assert!(puml.contains("component \"ctrl : Ctrl\" as s_sys_top_ctrl"), "{puml}");
    assert!(puml.contains("() \"drive\" as s_sys_top_ctrl_drive"), "{puml}");
    assert!(puml.contains("s_sys_top_ctrl -- s_sys_top_ctrl_drive"), "{puml}");
    assert!(puml.contains("s_sys_top_stage --( s_sys_top_ctrl_drive : DrivePort"), "{puml}");
    assert!(puml.contains("s_sys_top_pump --( s_sys_top_ctrl_drive : DrivePort"), "{puml}");
    // the unmatched socket: a socket on an invisible end
    assert!(puml.contains("s_sys_top_pump --( s_sys_top_pump_pin : PowerPort"), "{puml}");
    assert!(puml.contains("() \"pin\" as s_sys_top_pump_pin #transparent;line:transparent"), "{puml}");
    assert!(puml.trim_end().ends_with("@enduml"));

    let (g, _) = derive(&els, "Diagrams::TopC");
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    assert!(mmd.starts_with("flowchart LR"), "{mmd}");
    assert!(mmd.contains("s_sys_top_ctrl_drive((drive))"), "{mmd}");
    assert!(mmd.contains("s_sys_top_stage_gate>\"gate\"]"), "{mmd}");
    assert!(mmd.contains("s_sys_top_ctrl_drive ---|DrivePort| s_sys_top_stage_gate"), "{mmd}");
}
