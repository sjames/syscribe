//! TC-TRS-VIS-034 / REQ-TRS-VIS-034 (GH #366 item 1): the derived `Class` diagram — classes with attribute,
//! literal and operation compartments; specialisation, composition, aggregation and association with the
//! multiplicity at each end — through the real walker.
//!
//! Written before the implementation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::plantuml::render_plantuml;
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::validate;
use syscribe_model::vis::{build_graph, render_mermaid, render_svg, DiagramGraph, DiagramKind, EdgeKind, Issue, NodeKind};
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-class-diag-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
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

/// `Data`: `Speed` (a ranged typedef of `ScalarValues::Real`), `Narrow` (a subtype of `Speed`), `Mode` (an enum
/// with plain and valued literals) and `Code` (a pattern). `Veh`: `Vehicle` (abstract base), `Car` specialising it,
/// composing `wheels: Wheel [4]` and `engine: Engine`, referencing `driver: Driver` (`isReference`), with ranged,
/// valued and unit-bearing attributes, a directed flow feature, a port and an undrawn part, and operations. `Link`
/// is a `ConnectionDef` between `Car` and `Driver` with end multiplicities. `Ext::Battery` is composed by `Engine`,
/// outside the subject.
fn model() -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for p in ["Data", "Veh", "Ext", "Diagrams"] {
        element(&r, &format!("{p}/_index.md"), "Package", "");
    }
    element(&r, "Data/Speed.md", "AttributeDef", "supertype: ScalarValues::Real\nunit: SI::m_per_s\nrange: \"0..70\"\ndefault: 0\n");
    element(&r, "Data/Narrow.md", "AttributeDef", "supertype: Data::Speed\nrange: \"[0, 30)\"\n");
    element(&r, "Data/Mode.md", "EnumerationDef", "values:\n  - name: off\n  - name: eco\n    value: \"1\"\n  - name: boost\n    value: \"48\"\n    unit: SI::V\n");
    element(&r, "Data/Code.md", "AttributeDef", "supertype: ScalarValues::String\npattern: \"[A-Z]{3}\"\n");
    element(&r, "Ext/Battery.md", "PartDef", "");
    element(&r, "Veh/Vehicle.md", "PartDef", "isAbstract: true\n");
    element(&r, "Veh/Wheel.md", "PartDef", "");
    element(&r, "Veh/Engine.md", "PartDef", "features:\n  - {name: battery, typedBy: Ext::Battery}\n");
    element(&r, "Veh/Driver.md", "PartDef", "");
    element(&r, "Veh/Bus.md", "PortDef", "features:\n  - {name: frame, typedBy: Veh::Wheel}\n");
    element(
        &r,
        "Veh/Car/_index.md",
        "PartDef",
        "supertype: Veh::Vehicle\n\
         features:\n\
         \x20 - {name: wheels, typedBy: Veh::Wheel, multiplicity: \"4\"}\n\
         \x20 - {name: engine, typedBy: Veh::Engine}\n\
         \x20 - {name: driver, typedBy: Veh::Driver, isReference: true, multiplicity: \"0..1\"}\n\
         \x20 - {name: speed, typedBy: Data::Speed}\n\
         \x20 - {name: limit, typedBy: Data::Narrow, value: 25}\n\
         \x20 - {name: mass, typedBy: ScalarValues::Real, unit: SI::kg}\n\
         \x20 - {name: samples, typedBy: ScalarValues::Real, multiplicity: \"0..*\"}\n\
         \x20 - {name: mode, typedBy: Data::Mode}\n\
         \x20 - {name: plate, typedBy: Data::Code}\n\
         \x20 - {name: torque, typedBy: ScalarValues::Real, direction: out}\n\
         \x20 - {name: can, type: Port, typedBy: Veh::Bus}\n\
         \x20 - {name: seat, typedBy: Ext::Battery}\n\
         operations:\n\
         \x20 - name: currentSpeed\n\
         \x20   isQuery: true\n\
         \x20   returnType: Data::Speed\n\
         \x20 - name: setMode\n\
         \x20   parameters:\n\
         \x20     - {name: m, typedBy: Data::Mode}\n\
         \x20     - {name: ok, typedBy: ScalarValues::Boolean, direction: out}\n\
         \x20 - name: notify\n\
         \x20   isAsync: true\n",
    );
    element(&r, "Veh/Car/spare.md", "Part", "typedBy: Veh::Wheel\nmultiplicity: \"0..1\"\n");
    element(&r, "Veh/Car/vin.md", "Attribute", "typedBy: Data::Code\n");
    element(
        &r,
        "Veh/Link.md",
        "ConnectionDef",
        "ends:\n  - {name: car, typedBy: Veh::Car, multiplicity: \"0..*\"}\n  - {name: driver, typedBy: Veh::Driver, multiplicity: \"1\"}\n",
    );
    diagram(&r, "VehClass", "diagramKind: Class\nsubject: Veh\n");
    diagram(&r, "DataClass", "diagramKind: Class\nsubject: Data\n");
    diagram(&r, "CarClass", "diagramKind: Class\nsubject: Veh::Car\n");
    diagram(&r, "Shallow", "diagramKind: Class\nsubject: Veh\ndepth: 0\n");
    diagram(&r, "Filtered", "diagramKind: Class\nsubject: Veh\nexclude: [Link, Nobody]\ninclude: [Car, Driver, Wheel, Link, Data::Mode, Nobody]\n");
    diagram(&r, "VehBdd", "diagramKind: BDD\nsubject: Veh\n");
    diagram(&r, "BadType", "diagramKind: Class\nsubject: Veh::Link\n");
    walk_model(&r).unwrap()
}

fn derive(els: &[RawElement], qname: &str) -> (DiagramGraph, Vec<Issue>) {
    let d = els.iter().find(|e| e.qualified_name == qname).expect("diagram");
    let r = Resolver::new(els);
    build_graph(d, els, &r).expect("Class has an IR")
}

fn classes(g: &DiagramGraph) -> Vec<&str> {
    g.nodes.iter().filter(|n| n.kind == NodeKind::Block).map(|n| n.element_ref.as_str()).collect()
}

fn lines<'a>(g: &'a DiagramGraph, id: &str) -> Vec<&'a str> {
    g.node(id).map(|n| n.lines.iter().map(String::as_str).collect()).unwrap_or_default()
}

/// `(kind, source, target, label, source end, target end)` of every edge.
fn edges(g: &DiagramGraph) -> Vec<(EdgeKind, &str, &str, Option<&str>, Option<&str>, Option<&str>)> {
    g.edges
        .iter()
        .map(|e| {
            let ends = g.edge_ends.get(&e.id);
            (
                e.kind,
                e.source.as_str(),
                e.target.as_str(),
                e.label.as_deref(),
                ends.and_then(|x| x.source.as_deref()),
                ends.and_then(|x| x.target.as_deref()),
            )
        })
        .collect()
}

#[test]
fn the_kind_parses() {
    assert_eq!(DiagramKind::parse(Some("Class")), Some(DiagramKind::Class));
    assert_eq!(DiagramKind::Class.as_str(), "Class");
}

#[test]
fn a_package_subject_draws_its_definitions_and_the_classes_they_compose() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::VehClass");
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(g.kind, DiagramKind::Class);
    assert!(g.derived);
    // the members (a ConnectionDef is an association, not a class), then Engine's Battery, one level out
    assert_eq!(classes(&g), vec!["Veh::Bus", "Veh::Car", "Veh::Driver", "Veh::Engine", "Veh::Vehicle", "Veh::Wheel", "Ext::Battery"]);
    let bat = g.node("s-ext-battery").unwrap();
    assert_eq!(bat.mark.as_ref().and_then(|m| m.status.as_deref()), Some("external"));
    assert_eq!(g.node("s-veh-car").unwrap().stereotype.as_deref(), Some("part def"));
    assert!(g.node("s-veh-vehicle").unwrap().is_abstract);
    // depth 0: members only
    let (g, _) = derive(&els, "Diagrams::Shallow");
    assert!(!classes(&g).contains(&"Ext::Battery"));
}

#[test]
fn specialisation_composition_aggregation_and_association_with_end_multiplicities() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::VehClass");
    let e = edges(&g);
    assert!(e.contains(&(EdgeKind::Inheritance, "s-veh-car", "s-veh-vehicle", None, None, None)), "{e:?}");
    assert!(e.contains(&(EdgeKind::Composition, "s-veh-car", "s-veh-wheel", Some("wheels"), Some("1"), Some("4"))), "{e:?}");
    assert!(e.contains(&(EdgeKind::Composition, "s-veh-car", "s-veh-engine", Some("engine"), Some("1"), Some("1"))), "{e:?}");
    // a child Part element composes too
    assert!(e.contains(&(EdgeKind::Composition, "s-veh-car", "s-veh-wheel", Some("spare"), Some("1"), Some("0..1"))), "{e:?}");
    // isReference: an aggregation, nothing at the owner end
    assert!(e.contains(&(EdgeKind::Aggregation, "s-veh-car", "s-veh-driver", Some("driver"), None, Some("0..1"))), "{e:?}");
    // a PortDef's features are referential
    assert!(e.contains(&(EdgeKind::Aggregation, "s-veh-bus", "s-veh-wheel", Some("frame"), None, Some("1"))), "{e:?}");
    // the ConnectionDef: an association with each end's multiplicity
    assert!(e.contains(&(EdgeKind::Association, "s-veh-car", "s-veh-driver", Some("Link"), Some("0..*"), Some("1"))), "{e:?}");
    // composition followed out of the package
    assert!(e.contains(&(EdgeKind::Composition, "s-veh-engine", "s-ext-battery", Some("battery"), Some("1"), Some("1"))), "{e:?}");
    // a Battery usage of Car is a composition now that Battery is drawn
    assert!(e.contains(&(EdgeKind::Composition, "s-veh-car", "s-ext-battery", Some("seat"), Some("1"), Some("1"))), "{e:?}");
    assert_eq!(e.len(), 9, "{e:?}");
    // deterministic ids
    assert!(g.edges.iter().any(|x| x.id == "e-composition-s-veh-car-s-veh-wheel-wheels"));
    assert!(g.edges.iter().any(|x| x.id == "e-association-s-veh-car-s-veh-driver-link"));
}

#[test]
fn the_attribute_compartment_reads_name_type_unit_value_and_range() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::VehClass");
    assert_eq!(
        lines(&g, "s-veh-car-compartment"),
        vec![
            "speed: Speed [m_per_s] {0..70}",
            // the range of the nearest type that declares one; the unit inherited from Speed
            "limit: Narrow [m_per_s] = 25 {[0, 30)}",
            "mass: Real [kg]",
            "samples: Real[0..*]",
            "mode: Mode",
            "plate: Code {pattern: [A-Z]{3}}",
            "out torque: Real",
            "port can: Bus",
            "vin: Code {pattern: [A-Z]{3}}",
        ]
    );
    // with depth 0 Battery is not drawn: the usage is a line
    let (g, _) = derive(&els, "Diagrams::Shallow");
    assert!(lines(&g, "s-veh-car-compartment").contains(&"part seat: Battery"), "{:?}", lines(&g, "s-veh-car-compartment"));
    assert!(lines(&g, "s-veh-engine-compartment").contains(&"part battery: Battery"));
}

#[test]
fn the_operation_compartment_lists_operations() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::VehClass");
    let ops = g.node("s-veh-car-operations").expect("operations compartment");
    assert_eq!(ops.kind, NodeKind::Compartment);
    assert_eq!(ops.parent.as_deref(), Some("s-veh-car"));
    assert_eq!(ops.lines, vec!["currentSpeed(): Speed {query}", "setMode(m: Mode, out ok: Boolean)", "notify() {async}"]);
    // a class with no operations has no operation compartment
    assert!(g.node("s-veh-wheel-operations").is_none());
}

#[test]
fn data_types_show_their_constraints_and_literals() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::DataClass");
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(classes(&g), vec!["Data::Code", "Data::Mode", "Data::Narrow", "Data::Speed"]);
    assert_eq!(g.node("s-data-mode").unwrap().stereotype.as_deref(), Some("enumeration def"));
    assert_eq!(lines(&g, "s-data-mode-compartment"), vec!["off", "eco = 1", "boost = 48 [V]"]);
    // a supertype not drawn is a `:>` line; the own constraints as key: value
    assert_eq!(lines(&g, "s-data-speed-compartment"), vec![":> Real", "unit: m_per_s", "range: 0..70", "default: 0"]);
    assert_eq!(lines(&g, "s-data-code-compartment"), vec![":> String", "pattern: [A-Z]{3}"]);
    // a drawn supertype is an edge instead
    assert_eq!(lines(&g, "s-data-narrow-compartment"), vec!["range: [0, 30)"]);
    assert!(edges(&g).contains(&(EdgeKind::Inheritance, "s-data-narrow", "s-data-speed", None, None, None)));
}

#[test]
fn a_definition_subject_draws_itself_and_what_it_composes() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::CarClass");
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(classes(&g), vec!["Veh::Car", "Veh::Wheel", "Veh::Engine", "Veh::Driver", "Ext::Battery"]);
    assert!(g.nodes.iter().filter(|n| n.kind == NodeKind::Block && n.element_ref != "Veh::Car").all(|n| n.mark.is_some()));
}

#[test]
fn filters_and_a_wrong_subject() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::Filtered");
    // Battery is not a member, so it is composed in from outside (Car's `seat`)
    assert_eq!(classes(&g), vec!["Veh::Car", "Veh::Driver", "Veh::Wheel", "Data::Mode", "Ext::Battery"]);
    assert!(!g.edges.iter().any(|e| e.kind == EdgeKind::Association), "Link is excluded");
    let w417: Vec<&Issue> = issues.iter().filter(|i| i.code == "W417").collect();
    assert_eq!(w417.len(), 2, "{issues:?}");
    assert!(w417.iter().all(|i| i.message.contains("Nobody")));

    let (g, issues) = derive(&els, "Diagrams::BadType");
    assert!(g.nodes.is_empty());
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert!(issues[0].code == "W418" && issues[0].message.contains("Veh::Link"), "{issues:?}");

    let f = validate(&els).findings;
    let on = |code: &str, file: &str| f.iter().filter(|x| x.code == code && x.file.ends_with(file)).count();
    assert_eq!(on("W418", "BadType.md"), 1);
    assert_eq!(on("W418", "VehClass.md") + on("W417", "VehClass.md"), 0);
}

#[test]
fn the_bdd_of_the_same_subject_is_unchanged() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::VehBdd");
    assert!(g.edge_ends.is_empty(), "a BDD has no end multiplicities");
    assert!(g.node("s-veh-link").is_some(), "the BDD still draws the ConnectionDef as a block");
    assert!(g.nodes.iter().all(|n| !n.id.ends_with("-operations")));
}

#[test]
fn ids_are_deterministic() {
    let ids = |g: &DiagramGraph| (g.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>(), g.edges.iter().map(|e| e.id.clone()).collect::<Vec<_>>());
    assert_eq!(ids(&derive(&model(), "Diagrams::VehClass").0), ids(&derive(&model(), "Diagrams::VehClass").0));
}

#[test]
fn plantuml_and_mermaid_write_classes_with_cardinalities() {
    let els = model();
    let d = els.iter().find(|e| e.qualified_name == "Diagrams::VehClass").unwrap();
    let puml = render_plantuml(d, &els, None).expect("PlantUML maps Class");
    assert!(puml.starts_with("@startuml VehClass"), "{puml}");
    assert!(puml.contains("abstract class \"Vehicle\" as s_veh_vehicle <<part def>>"), "{puml}");
    assert!(puml.contains("class \"Car\" as s_veh_car <<part def>> {"), "{puml}");
    assert!(puml.contains("  {field} speed: Speed [m_per_s] {0..70}\n"), "{puml}");
    assert!(puml.contains("  {method} currentSpeed(): Speed {query}\n"), "{puml}");
    assert!(puml.contains("s_veh_car \"1\" *-- \"4\" s_veh_wheel : wheels"), "{puml}");
    assert!(puml.contains("s_veh_car o-- \"0..1\" s_veh_driver : driver"), "{puml}");
    assert!(puml.contains("s_veh_car \"0..*\" -- \"1\" s_veh_driver : Link"), "{puml}");
    assert!(puml.contains("s_veh_vehicle <|-- s_veh_car"), "{puml}");
    assert!(puml.trim_end().ends_with("@enduml"));
    let d = els.iter().find(|e| e.qualified_name == "Diagrams::DataClass").unwrap();
    let puml = render_plantuml(d, &els, None).unwrap();
    assert!(puml.contains("enum \"Mode\" as s_data_mode <<enumeration def>> {\n  off\n  eco = 1\n  boost = 48 [V]\n}"), "{puml}");

    let (g, _) = derive(&els, "Diagrams::VehClass");
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    assert!(mmd.starts_with("classDiagram"), "{mmd}");
    assert!(mmd.contains("s_veh_car \"1\" *-- \"4\" s_veh_wheel : wheels"), "{mmd}");
    assert!(mmd.contains("s_veh_car o-- \"0..1\" s_veh_driver : driver"), "{mmd}");
    assert!(mmd.contains("s_veh_car \"0..*\" -- \"1\" s_veh_driver : Link"), "{mmd}");
    assert!(mmd.contains("+currentSpeed(): Speed query"), "{mmd}");
}

#[test]
fn the_static_svg_writes_the_end_multiplicities() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::VehClass");
    let svg = render_svg(&g, &|_| None).expect("svg");
    assert!(svg.contains("class=\"end-label\""), "{svg}");
    assert!(svg.contains(">0..*</text>"), "{svg}");
    assert!(svg.contains("currentSpeed(): Speed {query}"), "{svg}");
}
