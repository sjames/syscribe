//! TC-TRS-DEPL-005 / REQ-TRS-DEPL-005 (GH #567): the derived `Deployment` diagram — deployment nodes nested in
//! one another, the components allocated to each node drawn inside it, through the real walker.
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
    let p = std::env::temp_dir().join(format!("syscribe-depl-diag-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn part(root: &Path, rel: &str, body: &str) {
    let name = rel.rsplit('/').next().unwrap().trim_end_matches(".md");
    write(root, rel, &format!("---\ntype: PartDef\nname: {name}\n{body}---\n\n{name}.\n"));
}

/// A SoC with one core, two partitions and three processes. `Control` is allocated by its own `allocatedTo:`,
/// `Hmi` by an `Allocation` element, `Logger` (replicated) by a legacy `allocatedFrom:` on one process and an
/// `allocatedTo:` to another; `Orphan` is allocated to nothing.
fn model() -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for p in ["Hw", "Sw", "Alloc", "Diagrams"] {
        write(&r, &format!("{p}/_index.md"), &format!("---\ntype: Package\nname: {p}\n---\n"));
    }
    part(&r, "Hw/Soc.md", "domain: hardware\ndeploymentKind: soc\nfeatures:\n  - {name: core0, typedBy: Hw::Core}\n");
    part(&r, "Hw/Core.md", "domain: hardware\ndeploymentKind: core\nfeatures:\n  - {name: safe, typedBy: Hw::SafePart}\n  - {name: qm, typedBy: Hw::QmPart}\n");
    part(&r, "Hw/SafePart.md", "domain: hardware\ndeploymentKind: partition\nasilLevel: D\nfeatures:\n  - {name: ctl, typedBy: Hw::CtlProc}\n");
    part(&r, "Hw/QmPart.md", "domain: hardware\ndeploymentKind: partition\nasilLevel: QM\nfeatures:\n  - {name: hmi, typedBy: Hw::HmiProc}\n  - {name: log, typedBy: Hw::LogProc}\n");
    part(&r, "Hw/CtlProc.md", "domain: hardware\ndeploymentKind: process\n");
    part(&r, "Hw/HmiProc.md", "domain: hardware\ndeploymentKind: process\n");
    part(&r, "Hw/LogProc.md", "domain: hardware\ndeploymentKind: process\nallocatedFrom: [Sw::Logger]\n");
    part(&r, "Sw/Control.md", "domain: software\nasilLevel: D\nallocatedTo: [Hw::CtlProc]\nfeatures:\n  - {name: loop, typedBy: Sw::Loop}\n");
    part(&r, "Sw/Loop.md", "domain: software\n");
    part(&r, "Sw/Hmi.md", "domain: software\n");
    part(&r, "Sw/Logger.md", "domain: software\nreplicated: true\nallocatedTo: [Hw::CtlProc]\n");
    part(&r, "Sw/Orphan.md", "domain: software\n");
    write(&r, "Alloc/HmiToProc.md", "---\ntype: Allocation\nname: HmiToProc\nallocatedFrom: [Sw::Hmi]\nallocatedTo: [Hw::HmiProc]\n---\n\nHMI.\n");
    write(&r, "Diagrams/Deploy.md", "---\ntype: Diagram\nname: Deploy\ndiagramKind: Deployment\nsubject: Hw\n---\n\nDeployment.\n");
    write(&r, "Diagrams/DeployQm.md", "---\ntype: Diagram\nname: DeployQm\ndiagramKind: Deployment\nsubject: Hw::QmPart\n---\n\nThe QM partition.\n");
    write(&r, "Diagrams/Bad.md", "---\ntype: Diagram\nname: Bad\ndiagramKind: Deployment\nsubject: Sw::Control\n---\n\nWrong subject.\n");
    write(&r, "Diagrams/Filtered.md", "---\ntype: Diagram\nname: Filtered\ndiagramKind: Deployment\nsubject: Hw\nexclude: [Sw::Logger, Nobody]\n---\n\nNo logger.\n");
    walk_model(&r).unwrap()
}

fn derive(els: &[RawElement], qname: &str) -> (DiagramGraph, Vec<Issue>) {
    let d = els.iter().find(|e| e.qualified_name == qname).expect("diagram");
    let r = Resolver::new(els);
    build_graph(d, els, &r).expect("Deployment has an IR")
}

fn parent<'a>(g: &'a DiagramGraph, id: &str) -> Option<&'a str> {
    g.node(id).unwrap_or_else(|| panic!("no node {id}: {:?}", g.nodes.iter().map(|n| &n.id).collect::<Vec<_>>())).parent.as_deref()
}

#[test]
fn the_kind_parses() {
    assert_eq!(DiagramKind::parse(Some("Deployment")), Some(DiagramKind::Deployment));
    assert_eq!(DiagramKind::Deployment.as_str(), "Deployment");
}

#[test]
fn nodes_nest_by_composition_with_their_kind_as_stereotype() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::Deploy");
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(g.kind, DiagramKind::Deployment);
    assert!(g.derived);
    // one root: the SoC; nothing else in Hw is uncontained
    let roots: Vec<&str> = g.roots().map(|n| n.id.as_str()).collect();
    assert_eq!(roots, vec!["s-hw-soc"]);
    let soc = g.node("s-hw-soc").unwrap();
    assert_eq!((soc.label.as_str(), soc.stereotype.as_deref(), soc.element_ref.as_str(), soc.kind), ("Soc", Some("soc"), "Hw::Soc", NodeKind::Block));
    for (id, par, label, kind, eref) in [
        ("s-hw-soc-core0", "s-hw-soc", "core0 : Core", "core", "Hw::Core"),
        ("s-hw-soc-core0-safe", "s-hw-soc-core0", "safe : SafePart", "partition", "Hw::SafePart"),
        ("s-hw-soc-core0-qm", "s-hw-soc-core0", "qm : QmPart", "partition", "Hw::QmPart"),
        ("s-hw-soc-core0-safe-ctl", "s-hw-soc-core0-safe", "ctl : CtlProc", "process", "Hw::CtlProc"),
        ("s-hw-soc-core0-qm-hmi", "s-hw-soc-core0-qm", "hmi : HmiProc", "process", "Hw::HmiProc"),
        ("s-hw-soc-core0-qm-log", "s-hw-soc-core0-qm", "log : LogProc", "process", "Hw::LogProc"),
    ] {
        let n = g.node(id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(n.parent.as_deref(), Some(par), "{id}");
        assert_eq!(n.label, label, "{id}");
        assert_eq!(n.stereotype.as_deref(), Some(kind), "{id}");
        assert_eq!(n.element_ref, eref, "{id}");
    }
    // a node's integrity level is its mark value
    assert_eq!(g.node("s-hw-soc-core0-safe").unwrap().mark.as_ref().and_then(|m| m.value.as_deref()), Some("ASIL D"));
    assert_eq!(g.node("s-hw-soc-core0-qm").unwrap().mark.as_ref().and_then(|m| m.value.as_deref()), Some("ASIL QM"));
    assert!(g.edges.is_empty());
}

#[test]
fn components_sit_in_the_node_they_are_allocated_to_in_every_form() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::Deploy");
    // allocatedTo:
    assert_eq!(parent(&g, "s-hw-soc-core0-safe-ctl-sw-control"), Some("s-hw-soc-core0-safe-ctl"));
    // an Allocation element
    assert_eq!(parent(&g, "s-hw-soc-core0-qm-hmi-sw-hmi"), Some("s-hw-soc-core0-qm-hmi"));
    // legacy allocatedFrom: on the node
    assert_eq!(parent(&g, "s-hw-soc-core0-qm-log-sw-logger"), Some("s-hw-soc-core0-qm-log"));
    let control = g.node("s-hw-soc-core0-safe-ctl-sw-control").unwrap();
    assert_eq!((control.label.as_str(), control.element_ref.as_str(), control.stereotype.as_deref()), ("Control", "Sw::Control", Some("part def")));
    let m = control.mark.as_ref().expect("integrity mark");
    assert_eq!(m.value.as_deref(), Some("ASIL D"));
    assert!(m.badges.is_empty());
    // the parts it contains, in a compartment
    let comp = g.node("s-hw-soc-core0-safe-ctl-sw-control-compartment").expect("compartment");
    assert_eq!(comp.kind, NodeKind::Compartment);
    assert_eq!(comp.parent.as_deref(), Some("s-hw-soc-core0-safe-ctl-sw-control"));
    assert_eq!(comp.lines, vec!["loop : Loop".to_string()]);
    // Loop is deployed with Control, but is not itself allocated: it is not drawn as a component
    assert!(!g.nodes.iter().any(|n| n.element_ref == "Sw::Loop"));
}

#[test]
fn a_replicated_component_appears_in_each_host_and_an_unallocated_one_nowhere() {
    let els = model();
    let (g, _) = derive(&els, "Diagrams::Deploy");
    let hosts: Vec<&str> = g.nodes.iter().filter(|n| n.element_ref == "Sw::Logger").filter_map(|n| n.parent.as_deref()).collect();
    assert_eq!(hosts.len(), 2, "{hosts:?}");
    assert!(hosts.contains(&"s-hw-soc-core0-safe-ctl") && hosts.contains(&"s-hw-soc-core0-qm-log"), "{hosts:?}");
    for n in g.nodes.iter().filter(|n| n.element_ref == "Sw::Logger") {
        assert_eq!(n.mark.as_ref().map(|m| m.badges.clone()), Some(vec!["replicated".to_string()]));
    }
    assert!(!g.nodes.iter().any(|n| n.element_ref == "Sw::Orphan"), "unallocated components are not drawn");
    // the validator reports the unallocated one instead, and nothing else about deployment
    let f = validate(&els).findings;
    let depl: Vec<(&str, &str)> = f.iter().filter(|x| x.code.starts_with("E73") || x.code == "W734").map(|x| (&*x.code, x.file.as_str())).collect();
    assert_eq!(depl.len(), 1, "{depl:?}");
    assert!(depl[0].0 == "W734" && depl[0].1.ends_with("Orphan.md"), "{depl:?}");
}

#[test]
fn ids_are_deterministic() {
    let a = derive(&model(), "Diagrams::Deploy").0;
    let b = derive(&model(), "Diagrams::Deploy").0;
    let ids = |g: &DiagramGraph| g.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&a), ids(&b));
}

#[test]
fn a_node_subject_draws_that_node_and_a_wrong_subject_is_w418() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::DeployQm");
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(g.roots().map(|n| n.id.as_str()).collect::<Vec<_>>(), vec!["s-hw-qmpart"]);
    assert_eq!(parent(&g, "s-hw-qmpart-hmi"), Some("s-hw-qmpart"));
    assert_eq!(parent(&g, "s-hw-qmpart-hmi-sw-hmi"), Some("s-hw-qmpart-hmi"));
    assert_eq!(parent(&g, "s-hw-qmpart-log-sw-logger"), Some("s-hw-qmpart-log"));
    assert!(g.node("s-hw-soc").is_none());

    let (g, issues) = derive(&els, "Diagrams::Bad");
    assert!(g.nodes.is_empty());
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].code, "W418");
    assert!(issues[0].message.contains("Sw::Control"), "{issues:?}");
    // the validator reports it on the diagram
    assert!(validate(&els).findings.iter().any(|f| f.code == "W418" && f.file.ends_with("Bad.md")));
}

#[test]
fn exclude_filters_components_and_flags_unknown_entries() {
    let els = model();
    let (g, issues) = derive(&els, "Diagrams::Filtered");
    assert!(!g.nodes.iter().any(|n| n.element_ref == "Sw::Logger"));
    assert!(g.node("s-hw-soc-core0-safe-ctl-sw-control").is_some());
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].code, "W417");
    assert!(issues[0].message.contains("Nobody"));
}

#[test]
fn plantuml_nests_components_in_nodes_and_mermaid_draws_subgraphs() {
    let els = model();
    let d = els.iter().find(|e| e.qualified_name == "Diagrams::Deploy").unwrap();
    let puml = render_plantuml(d, &els, None).expect("PlantUML maps Deployment");
    assert!(puml.starts_with("@startuml"), "{puml}");
    assert!(puml.contains("node \"Soc\" <<soc>> as s_hw_soc {"), "{puml}");
    assert!(puml.contains("node \"ctl : CtlProc\" <<process>> as s_hw_soc_core0_safe_ctl {"), "{puml}");
    assert!(puml.contains("component \"Control\\nASIL D\\nloop : Loop\" as s_hw_soc_core0_safe_ctl_sw_control"), "{puml}");
    assert!(puml.contains("component \"Logger\\n[replicated]\" as s_hw_soc_core0_qm_log_sw_logger"), "{puml}");
    // nesting: the component is declared after its node opens and before it closes
    let open = puml.find("as s_hw_soc_core0_safe_ctl {").unwrap();
    let comp = puml.find("as s_hw_soc_core0_safe_ctl_sw_control").unwrap();
    assert!(open < comp);

    let (g, _) = derive(&els, "Diagrams::Deploy");
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    assert!(mmd.starts_with("flowchart"), "{mmd}");
    assert!(mmd.contains("subgraph s_hw_soc["), "{mmd}");
    assert!(mmd.contains("subgraph s_hw_soc_core0_safe_ctl["), "{mmd}");
    assert!(mmd.contains("«process»"), "{mmd}");
    assert!(mmd.contains("%% ref: Sw::Control"), "{mmd}");
}
