//! Integration tests for `REQ-TRS-SYSMLV2-105`..`-108` (GH #568, the gaps left after #555..#558):
//! `succession flow` and interface flows round-trip through `export-sysml`, flows inside an
//! interface usage are read, directed `item`/`part` usages in an action are its parameters, a
//! sub-action keeps `perform action n :> T`'s subsetting, and the derived sequence diagram follows
//! an action performed only by `subsets:`.
//!
//! GH #569 (the remainders after #568): a directed `item`/`part` parameter keeps its kind
//! (`type: Item`/`type: Part`) and round-trips through export, a flow in an anonymous interface
//! usage is read onto the `connections:` entry that stands for the usage (and exported back into an
//! anonymous `interface` body), and a sub-action keeps its multiplicity.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_yaml::Value;
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::resolver::Resolver;
use syscribe_model::sysmlv2::export::{export_sysml, SysmlExport};
use syscribe_model::validator::validate;
use syscribe_model::vis::{build_graph, EdgeKind};
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-sysmlv2-read-gaps-568-test-{}-{}",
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

/// Read SysML v2 text through a `sysmlSubmodel:` package `pkg`.
fn read_back(pkg: &str, sysml: &str) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, &format!("{pkg}/_index.md"), &format!("---\ntype: Package\nname: {pkg}\nsysmlSubmodel: true\n---\n"));
    write(&root, &format!("{pkg}/A.sysml"), sysml);
    walk_model(&root).unwrap()
}

fn load(sysml: &str) -> Vec<RawElement> {
    read_back("S", sysml)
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

fn yaml(text: &str) -> Value {
    serde_yaml::from_str(text).unwrap()
}

/// Export elements to SysML v2 and read the text back through a `sysmlSubmodel:` package `Imp`.
fn export_and_read(els: &[RawElement]) -> (SysmlExport, Vec<RawElement>) {
    let exp = export_sysml(els, None).unwrap();
    let back = read_back("Imp", &exp.text);
    assert!(codes(&back, "W541").is_empty(), "parse-back failed: {:?}\n{}", codes(&back, "W541"), exp.text);
    (exp, back)
}

fn native(files: &[(&str, &str)]) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for (rel, content) in files {
        write(&root, rel, content);
    }
    walk_model(&root).unwrap()
}

fn no_drops(exp: &SysmlExport) {
    assert!(exp.report.dropped_fields.is_empty(), "{:?}\n{}", exp.report.dropped_fields, exp.text);
    assert_eq!(exp.report.degraded_behaviour, 0, "{}", exp.text);
}

// ---- REQ-TRS-SYSMLV2-105: flows round-trip; interface usage flows are read ----

const SUCCESSION_FLOW: &str = "package P {\n\
    attribute def Cmd;\n\
    action def Run {\n\
        action a { out x : Cmd; }\n\
        action b { in x : Cmd; }\n\
        succession flow g from a.x to b.x;\n\
        message m from a.x to b.x;\n\
    }\n\
}\n";

#[test]
fn a_succession_flow_round_trips_through_export() {
    let els = load(SUCCESSION_FLOW);
    let run = find(&els, "S::P::Run");
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("succession flow g from a.x to b.x;"), "{}", exp.text);
    let again = find(&back, "Imp::S::P::Run");
    assert_eq!(again.frontmatter.flow_connections, run.frontmatter.flow_connections, "{}", exp.text);
    // The succession the flow implies is read back once, not twice.
    assert_eq!(again.frontmatter.succession_connections, Some(vec![yaml("{after: a, before: b}")]), "{}", exp.text);
    assert_eq!(again.frontmatter.succession_connections, run.frontmatter.succession_connections);
}

#[test]
fn an_explicit_succession_beside_a_succession_flow_is_kept() {
    let els = load(
        "package P {\n action def Run {\n action a { out x; }\n action b { in x; }\n succession flow g from a.x to b.x;\n first a then b;\n }\n}\n",
    );
    let run = find(&els, "S::P::Run");
    assert_eq!(run.frontmatter.succession_connections.as_ref().map(Vec::len), Some(2));
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert_eq!(find(&back, "Imp::S::P::Run").frontmatter.succession_connections, run.frontmatter.succession_connections, "{}", exp.text);
}

#[test]
fn interface_def_flow_connections_round_trip_through_export() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/Cmd.md", "---\ntype: AttributeDef\nname: Cmd\n---\n"),
        ("Sys/CmdPort.md", "---\ntype: PortDef\nname: CmdPort\nfeatures:\n  - {name: cmd, type: Attribute, typedBy: Sys::Cmd, direction: out}\n---\n"),
        (
            "Sys/CmdIf.md",
            "---\ntype: InterfaceDef\nname: CmdIf\nends:\n  - {name: p, typedBy: Sys::CmdPort}\n  - {name: q, typedBy: Sys::CmdPort, isConjugated: true}\n\
             flowConnections:\n  - {from: p.cmd, to: q.cmd, kind: streaming, item: Sys::Cmd}\n  - {name: s, from: p.cmd, to: q.cmd, kind: succession}\n---\n",
        ),
    ]);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("flow of Sys::Cmd from p.cmd to q.cmd;"), "{}", exp.text);
    assert!(exp.text.contains("succession flow s from p.cmd to q.cmd;"), "{}", exp.text);
    assert_eq!(
        find(&back, "Imp::Sys::CmdIf").frontmatter.flow_connections,
        Some(vec![
            yaml("{from: p.cmd, to: q.cmd, kind: streaming, item: Sys::Cmd}"),
            yaml("{name: s, from: p.cmd, to: q.cmd, kind: succession}"),
        ])
    );
}

const INTERFACE_USAGE: &str = "package P {\n\
    attribute def Cmd;\n\
    port def CmdPort { out attribute cmd : Cmd; }\n\
    interface def CmdIf { end p : CmdPort; end q : ~CmdPort; }\n\
    part def A { port p : CmdPort; }\n\
    part def B { port q : ~CmdPort; }\n\
    part def Sys {\n\
        part a : A;\n\
        part b : B;\n\
        interface link : CmdIf connect a.p to b.q {\n\
            flow of Cmd from p.cmd to q.cmd;\n\
            message ping from p.cmd to q.cmd;\n\
        }\n\
    }\n\
}\n";

#[test]
fn flows_inside_an_interface_usage_become_its_flow_connections() {
    let els = load(INTERFACE_USAGE);
    let link = find(&els, "S::P::Sys::link");
    assert_eq!(link.frontmatter.element_type, Some(ElementType::Interface));
    assert_eq!(
        link.frontmatter.flow_connections,
        Some(vec![
            yaml("{from: p.cmd, to: q.cmd, kind: streaming, item: Cmd}"),
            yaml("{name: ping, from: p.cmd, to: q.cmd, kind: message}"),
        ])
    );
    assert!(codes(&els, "W543").is_empty(), "{:?}", codes(&els, "W543"));
}

#[test]
fn an_interface_usage_flow_without_endpoints_is_still_counted() {
    let els = load(
        "package P {\n flow def FD;\n port def PP;\n interface def I { end p : PP; end q : PP; }\n part def A { port p : PP; }\n\
         part def Sys { part a : A; part b : A; interface link : I connect a.p to b.p { flow f : FD; } }\n}\n",
    );
    assert!(find(&els, "S::P::Sys::link").frontmatter.flow_connections.is_none());
    let w = codes(&els, "W543");
    assert!(w.iter().any(|m| m.contains("flow x1")), "{w:?}");
}

#[test]
fn interface_usage_flows_round_trip_through_export() {
    let els = load(INTERFACE_USAGE);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("flow of P::Cmd from p.cmd to q.cmd;") || exp.text.contains("flow of Cmd from p.cmd to q.cmd;"), "{}", exp.text);
    assert_eq!(find(&back, "Imp::S::P::Sys::link").frontmatter.flow_connections.as_ref().map(Vec::len), Some(2), "{}", exp.text);
    assert_eq!(
        find(&back, "Imp::S::P::Sys::link").frontmatter.flow_connections,
        find(&els, "S::P::Sys::link").frontmatter.flow_connections,
        "{}",
        exp.text
    );
}

// ---- REQ-TRS-SYSMLV2-106: directed item/part usages in an action are parameters ----

const DIRECTED_ITEMS: &str = "package P {\n\
    item def Fuel;\n\
    part def Tank;\n\
    action def Fill {\n\
        in item fuel : Fuel;\n\
        out part tanks : Tank[2];\n\
        inout item spare : Fuel;\n\
        item note : Fuel;\n\
        action pump { in item x : Fuel; out part t : Tank; }\n\
    }\n\
    action refill {\n\
        in item fuel : Fuel;\n\
    }\n\
}\n";

#[test]
fn directed_item_and_part_usages_in_an_action_def_are_its_parameters() {
    let els = load(DIRECTED_ITEMS);
    let fill = find(&els, "S::P::Fill");
    assert_eq!(
        fill.frontmatter.parameters,
        Some(vec![
            yaml("{name: fuel, type: Item, typedBy: Fuel, direction: in}"),
            yaml("{name: tanks, type: Part, typedBy: Tank, direction: out, multiplicity: '2'}"),
            yaml("{name: spare, type: Item, typedBy: Fuel, direction: inout}"),
        ])
    );
    for gone in ["fuel", "tanks", "spare"] {
        assert!(!els.iter().any(|e| e.qualified_name == format!("S::P::Fill::{gone}")), "{gone} is a parameter, not a child");
    }
    // An undirected item stays a child element.
    assert_eq!(find(&els, "S::P::Fill::note").frontmatter.element_type, Some(ElementType::Item));
    assert_eq!(
        find(&els, "S::P::refill").frontmatter.parameters,
        Some(vec![yaml("{name: fuel, type: Item, typedBy: Fuel, direction: in}")])
    );
    assert!(!els.iter().any(|e| e.qualified_name == "S::P::refill::fuel"));
}

#[test]
fn directed_item_and_part_usages_in_a_sub_action_are_its_parameters() {
    let els = load(DIRECTED_ITEMS);
    let subs = find(&els, "S::P::Fill").frontmatter.sub_actions.clone().expect("subActions");
    assert_eq!(subs[0]["name"].as_str(), Some("pump"));
    assert_eq!(
        subs[0]["parameters"],
        yaml("[{name: x, type: Item, typedBy: Fuel, direction: in}, {name: t, type: Part, typedBy: Tank, direction: out}]")
    );
}

// ---- REQ-TRS-SYSMLV2-107: a sub-action keeps `perform action n :> T` ----

const PERFORM_SUBSETS: &str = "package P {\n\
    action def Drive;\n\
    action def TakePicture;\n\
    package PictureTaking { action takePicture : TakePicture; }\n\
    action def Mission {\n\
        perform action drive :> Drive;\n\
        action pic :> PictureTaking::takePicture;\n\
        then perform action go : Drive;\n\
    }\n\
}\n";

#[test]
fn a_perform_in_an_action_body_keeps_its_subsetting() {
    let els = load(PERFORM_SUBSETS);
    let subs = find(&els, "S::P::Mission").frontmatter.sub_actions.clone().expect("subActions");
    assert_eq!(subs[0], yaml("{name: drive, kind: PerformAction, subsets: [Drive]}"));
    assert_eq!(subs[1], yaml("{name: pic, kind: PerformAction, subsets: [PictureTaking::takePicture]}"));
    assert_eq!(subs[2], yaml("{name: go, kind: PerformAction, typedBy: Drive}"));
    assert!(codes(&els, "W938").is_empty(), "{:?}", codes(&els, "W938"));
    assert!(codes(&els, "E115").is_empty(), "{:?}", codes(&els, "E115"));
    let w007 = codes(&els, "W007");
    assert!(!w007.iter().any(|m| m.contains("P::Drive'")), "{w007:?}");
}

#[test]
fn an_unresolved_sub_action_subsetting_is_e115() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/Run.md", "---\ntype: ActionDef\nname: Run\nsubActions:\n  - {name: a, kind: PerformAction, subsets: [Sys::Nope]}\n---\n"),
    ]);
    let e = codes(&els, "E115");
    assert!(e.iter().any(|m| m.contains("sub-action 'a' subsets") && m.contains("Sys::Nope")), "{e:?}");
    assert!(codes(&els, "W938").is_empty(), "{:?}", codes(&els, "W938"));
}

#[test]
fn a_sub_action_subsetting_exports_back() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/Drive.md", "---\ntype: ActionDef\nname: Drive\n---\n"),
        ("Sys/Run.md", "---\ntype: ActionDef\nname: Run\nsubActions:\n  - {name: drive, kind: PerformAction, subsets: [Sys::Drive]}\n---\n"),
    ]);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("action drive :> Sys::Drive;"), "{}", exp.text);
    let subs = find(&back, "Imp::Sys::Run").frontmatter.sub_actions.clone().expect("subActions");
    assert_eq!(subs, vec![yaml("{name: drive, kind: PerformAction, subsets: [Sys::Drive]}")]);
}

// ---- REQ-TRS-SYSMLV2-108: the derived sequence diagram follows `subsets:` ----

fn sequence_labels(files: &[(&str, &str)], diagram: &str) -> (Vec<String>, Vec<String>) {
    let mut all: Vec<(&str, &str)> = files.to_vec();
    all.push(("Diagrams/_index.md", "---\ntype: Package\nname: Diagrams\n---\n"));
    all.push(("Diagrams/Seq.md", diagram));
    let els = native(&all);
    let resolver = Resolver::new(&els);
    let d = find(&els, "Diagrams::Seq");
    let (graph, _) = build_graph(d, &els, &resolver).expect("an IR");
    // a payload send is a signal, so an asyncMessage (PI-SEQ-365#Q3)
    let labels = graph.edges.iter().filter(|e| matches!(e.kind, EdgeKind::Message | EdgeKind::AsyncMessage)).filter_map(|e| e.label.clone()).collect();
    (labels, codes(&els, "W418"))
}

const SENDER: &str = "---\ntype: ActionDef\nname: Drive\nsubActions:\n  - {name: go, kind: SendAction, payload: Sys::Go, to: Sys::Motor}\n---\n";

#[test]
fn a_part_performing_an_action_only_by_subsets_derives_its_messages() {
    let (labels, w418) = sequence_labels(
        &[
            ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
            ("Sys/Motor.md", "---\ntype: PartDef\nname: Motor\n---\n"),
            ("Sys/Drive.md", SENDER),
            // Written relative to the part's namespace, as SysML v2 ingestion leaves it.
            ("Sys/Car.md", "---\ntype: PartDef\nname: Car\nperforms:\n  - {name: drive, subsets: [Drive]}\n---\n"),
        ],
        "---\ntype: Diagram\nname: Seq\ndiagramKind: Sequence\nsubject: Sys::Car\n---\n",
    );
    assert!(w418.is_empty(), "{w418:?}");
    assert!(labels.iter().any(|l| l.contains("go")), "{labels:?}");
}

#[test]
fn a_performed_action_usage_shows_its_definitions_messages() {
    let (labels, w418) = sequence_labels(
        &[
            ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
            ("Sys/Motor.md", "---\ntype: PartDef\nname: Motor\n---\n"),
            ("Sys/Drive.md", SENDER),
            ("Sys/driving.md", "---\ntype: Action\nname: driving\ntypedBy: Sys::Drive\n---\n"),
            ("Sys/Car.md", "---\ntype: PartDef\nname: Car\nperforms:\n  - {name: drive, subsets: [Sys::driving]}\n---\n"),
        ],
        "---\ntype: Diagram\nname: Seq\ndiagramKind: Sequence\nsubject: Sys::Car\n---\n",
    );
    assert!(w418.is_empty(), "{w418:?}");
    assert!(labels.iter().any(|l| l.contains("go")), "{labels:?}");
}

#[test]
fn a_succession_flow_of_a_part_def_round_trips_through_export() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/P.md", "---\ntype: PartDef\nname: P\nflowConnections:\n  - {name: s, from: a.x, to: b.y, kind: succession}\n---\n"),
    ]);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("succession flow s from a.x to b.y;"), "{}", exp.text);
    let fl = find(&back, "Imp::Sys::P").frontmatter.flow_connections.clone().expect("flowConnections");
    assert_eq!(fl[0]["kind"].as_str(), Some("succession"), "{fl:?}");
    assert_eq!(fl[0]["name"].as_str(), Some("s"), "{fl:?}");
}

// ---- GH #569 ----

/// REQ-TRS-SYSMLV2-106: the kind of a directed item/part parameter is kept and exported.
#[test]
fn directed_item_and_part_parameters_round_trip_through_export() {
    let els = load(DIRECTED_ITEMS);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    for line in ["in item fuel", "out part tanks", "inout item spare", "in item x", "out part t"] {
        assert!(exp.text.contains(line), "missing `{line}`:\n{}", exp.text);
    }
    for q in ["P::Fill", "P::refill"] {
        assert_eq!(
            find(&back, &format!("Imp::S::{q}")).frontmatter.parameters,
            find(&els, &format!("S::{q}")).frontmatter.parameters,
            "{q}:\n{}",
            exp.text
        );
    }
    assert_eq!(
        find(&back, "Imp::S::P::Fill").frontmatter.sub_actions,
        find(&els, "S::P::Fill").frontmatter.sub_actions,
        "{}",
        exp.text
    );
}

/// REQ-TRS-SYSMLV2-106: an attribute or keyword-less parameter carries no kind.
#[test]
fn attribute_parameters_carry_no_kind() {
    let els = load(
        "package P {\n attribute def Cmd;\n action def Go {\n in attribute a : Cmd;\n out b : Cmd;\n action s { in attribute c : Cmd; }\n }\n}\n",
    );
    let go = find(&els, "S::P::Go");
    assert_eq!(
        go.frontmatter.parameters,
        Some(vec![yaml("{name: a, typedBy: Cmd, direction: in}"), yaml("{name: b, typedBy: Cmd, direction: out}")])
    );
    let subs = go.frontmatter.sub_actions.clone().expect("subActions");
    assert_eq!(subs[0]["parameters"], yaml("[{name: c, typedBy: Cmd, direction: in}]"));
}

/// REQ-TRS-SYSMLV2-106: a native `type: Item`/`type: Part` parameter exports with its keyword.
#[test]
fn a_native_item_parameter_exports_with_its_kind() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/Fuel.md", "---\ntype: ItemDef\nname: Fuel\n---\n"),
        ("Sys/Tank.md", "---\ntype: PartDef\nname: Tank\n---\n"),
        (
            "Sys/Fill.md",
            "---\ntype: ActionDef\nname: Fill\nparameters:\n  - {name: fuel, type: Item, typedBy: Sys::Fuel, direction: in}\n\
             \x20 - {name: tanks, type: Part, typedBy: Sys::Tank, direction: out, multiplicity: '2'}\n\
             subActions:\n  - {name: pump, kind: PerformAction, parameters: [{name: x, type: Item, typedBy: Sys::Fuel, direction: in}]}\n---\n",
        ),
    ]);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("in item fuel : Sys::Fuel;"), "{}", exp.text);
    assert!(exp.text.contains("out part tanks : Sys::Tank [2];"), "{}", exp.text);
    assert!(exp.text.contains("in item x : Sys::Fuel;"), "{}", exp.text);
    let fill = find(&back, "Imp::Sys::Fill");
    assert_eq!(fill.frontmatter.parameters, find(&els, "Sys::Fill").frontmatter.parameters, "{}", exp.text);
    assert_eq!(fill.frontmatter.sub_actions, find(&els, "Sys::Fill").frontmatter.sub_actions, "{}", exp.text);
}

/// REQ-TRS-SYSMLV2-105 point 4: an anonymous interface usage is its owner's `connections:` entry,
/// and that entry holds the usage's flows (`flowConnections:`, endpoints as written, relative to the
/// interface's ends) the way a named usage's `Interface` element does.
const ANONYMOUS_INTERFACE: &str = "package P {\n\
    attribute def Cmd;\n\
    port def CmdPort { out attribute cmd : Cmd; }\n\
    interface def CmdIf { end p : CmdPort; end q : ~CmdPort; }\n\
    part def A { port p : CmdPort; }\n\
    part def B { port q : ~CmdPort; }\n\
    part def Sys {\n\
        part a : A;\n\
        part b : B;\n\
        interface : CmdIf connect a.p to b.q {\n\
            flow of Cmd from p.cmd to q.cmd;\n\
            message ping from p.cmd to q.cmd;\n\
        }\n\
        interface connect b.q to a.p { flow of Cmd from q.cmd to p.cmd; }\n\
    }\n\
    part sys2 : Sys {\n\
        part c : A;\n\
        part d : B;\n\
        interface : CmdIf connect c.p to d.q { succession flow from p.cmd to q.cmd; }\n\
    }\n\
}\n";

#[test]
fn flows_in_an_anonymous_interface_usage_are_read_onto_its_connections_entry() {
    let els = load(ANONYMOUS_INTERFACE);
    let sys = find(&els, "S::P::Sys");
    assert!(sys.frontmatter.flow_connections.is_none(), "not lifted onto the owner");
    let conns = sys.frontmatter.connections.clone().expect("connections");
    assert_eq!(conns.len(), 2, "{conns:?}");
    assert_eq!(
        conns[0]["flowConnections"],
        yaml("[{from: p.cmd, to: q.cmd, kind: streaming, item: Cmd}, {name: ping, from: p.cmd, to: q.cmd, kind: message}]"),
        "{conns:?}"
    );
    assert_eq!(conns[1]["flowConnections"], yaml("[{from: q.cmd, to: p.cmd, kind: streaming, item: Cmd}]"), "{conns:?}");
    let sys2 = find(&els, "S::P::sys2").frontmatter.connections.clone().expect("connections");
    assert_eq!(sys2[0]["flowConnections"], yaml("[{from: p.cmd, to: q.cmd, kind: succession}]"), "{sys2:?}");
    let w = codes(&els, "W543");
    assert!(w.iter().all(|m| !m.contains("flow")), "{w:?}");
}

#[test]
fn anonymous_interface_usage_flows_round_trip_through_export() {
    let els = load(ANONYMOUS_INTERFACE);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("interface : CmdIf connect a.p to b.q {") || exp.text.contains("interface : P::CmdIf connect a.p to b.q {"), "{}", exp.text);
    // Connection ends are qualified, so they carry the read-back package prefix.
    let conns = |e: &RawElement| serde_yaml::to_string(&e.frontmatter.connections).unwrap().replace("Imp::S::", "S::");
    for q in ["P::Sys", "P::sys2"] {
        assert_eq!(conns(find(&back, &format!("Imp::S::{q}"))), conns(find(&els, &format!("S::{q}"))), "{q}:\n{}", exp.text);
    }
    let w = codes(&back, "W543");
    assert!(w.iter().all(|m| !m.contains("flow")), "{w:?}\n{}", exp.text);
}

/// A native `connections:` entry carrying `flowConnections:` exports as an anonymous `interface`.
#[test]
fn a_native_connection_entry_with_flows_exports_as_an_anonymous_interface() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/Cmd.md", "---\ntype: AttributeDef\nname: Cmd\n---\n"),
        ("Sys/CmdPort.md", "---\ntype: PortDef\nname: CmdPort\nfeatures:\n  - {name: cmd, type: Attribute, typedBy: Sys::Cmd, direction: out}\n---\n"),
        ("Sys/CmdIf.md", "---\ntype: InterfaceDef\nname: CmdIf\nends:\n  - {name: p, typedBy: Sys::CmdPort}\n  - {name: q, typedBy: Sys::CmdPort}\n---\n"),
        ("Sys/A.md", "---\ntype: PartDef\nname: A\nfeatures:\n  - {name: p, type: Port, typedBy: Sys::CmdPort}\n---\n"),
        (
            "Sys/Top.md",
            "---\ntype: PartDef\nname: Top\nfeatures:\n  - {name: a, type: Part, typedBy: Sys::A}\n  - {name: b, type: Part, typedBy: Sys::A}\n\
             connections:\n  - {typedBy: Sys::CmdIf, from: a.p, to: b.p, flowConnections: [{from: p.cmd, to: q.cmd, kind: streaming, item: Sys::Cmd}]}\n---\n",
        ),
    ]);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("interface : Sys::CmdIf connect a.p to b.p {"), "{}", exp.text);
    assert!(exp.text.contains("flow of Sys::Cmd from p.cmd to q.cmd;"), "{}", exp.text);
    let top = find(&back, "Imp::Sys::Top").frontmatter.connections.clone().expect("connections");
    assert_eq!(top[0]["flowConnections"], yaml("[{from: p.cmd, to: q.cmd, kind: streaming, item: Sys::Cmd}]"), "{}", exp.text);
}

/// A flow with no endpoints in an anonymous usage is counted as `flow`, as in a named one; one in an
/// anonymous usage with no owning part (package level) has nothing to hold it and is still counted.
#[test]
fn anonymous_interface_flows_that_cannot_be_held_are_still_counted() {
    let els = load(
        "package P {\n flow def FD;\n attribute def Cmd;\n port def PP { out attribute cmd : Cmd; }\n\
         interface def I { end p : PP; end q : PP; }\n part def A { port p : PP; }\n\
         part def Sys { part a : A; part b : A; interface : I connect a.p to b.p { flow f : FD; } }\n\
         part x : A; part y : A;\n\
         interface : I connect x.p to y.p { flow of Cmd from p.cmd to q.cmd; }\n}\n",
    );
    let conns = find(&els, "S::P::Sys").frontmatter.connections.clone().expect("connections");
    assert!(conns[0].get("flowConnections").is_none(), "{conns:?}");
    let w = codes(&els, "W543");
    assert!(w.iter().any(|m| m.contains("flow x1")), "{w:?}");
    assert!(w.iter().any(|m| m.contains("flow (anonymous interface) x1")), "{w:?}");
}

/// REQ-TRS-SYSMLV2-107 point 4: a sub-action keeps its multiplicity.
const PERFORM_MULTIPLICITY: &str = "package P {\n\
    action def Drive;\n\
    action def Mission {\n\
        perform action drive[2] :> Drive;\n\
        perform action go[0..1] : Drive;\n\
        action spin[*] : Drive;\n\
        then perform action stop : Drive;\n\
    }\n\
}\n";

#[test]
fn a_perform_in_an_action_body_keeps_its_multiplicity() {
    let els = load(PERFORM_MULTIPLICITY);
    let subs = find(&els, "S::P::Mission").frontmatter.sub_actions.clone().expect("subActions");
    assert_eq!(subs[0], yaml("{name: drive, kind: PerformAction, multiplicity: '2', subsets: [Drive]}"));
    assert_eq!(subs[1], yaml("{name: go, kind: PerformAction, typedBy: Drive, multiplicity: '0..1'}"));
    assert_eq!(subs[2], yaml("{name: spin, kind: PerformAction, typedBy: Drive, multiplicity: '*'}"));
    assert_eq!(subs[3], yaml("{name: stop, kind: PerformAction, typedBy: Drive}"));
    assert!(codes(&els, "W938").is_empty(), "{:?}", codes(&els, "W938"));
}

#[test]
fn a_sub_action_multiplicity_round_trips_through_export() {
    let els = load(PERFORM_MULTIPLICITY);
    let (exp, back) = export_and_read(&els);
    no_drops(&exp);
    assert!(exp.text.contains("[2]") && exp.text.contains("[0..1]") && exp.text.contains("[*]"), "{}", exp.text);
    assert_eq!(
        find(&back, "Imp::S::P::Mission").frontmatter.sub_actions,
        find(&els, "S::P::Mission").frontmatter.sub_actions,
        "{}",
        exp.text
    );
}
