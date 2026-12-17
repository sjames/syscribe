//! `REQ-TRS-VIS-021`: the Sequence generator through the real walker and
//! validator. A `Diagram` with `diagramKind: Sequence`, a `subject:` and no
//! `shapes:` derives its lifelines, messages, fragments and activation from
//! the subject `ActionDef`'s send/accept actions, places everything itself
//! (every node pinned, every message with horizontal waypoints) so each
//! renderer draws it with the `fixed` algorithm and no ELK run. The IR for
//! the fixture is pinned by the golden JSON `tests/vis_snapshots/derived/
//! mission_seq.json` — refresh with `SYSCRIBE_UPDATE_SNAPSHOTS=1 cargo test
//! -p syscribe-model --test vis_derive_sequence` and review the diff.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::plantuml::render_plantuml;
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::{validate, Finding};
use syscribe_model::vis::derive::sequence::{ACTOR_H, HEADER_H, HEADER_W, LIFELINE_PITCH, ROW_PITCH};
use syscribe_model::vis::ir::LayoutAlgorithm;
use syscribe_model::vis::metrics::ApproxMetrics;
use syscribe_model::vis::svg::{pinned_layout, render_svg_with};
use syscribe_model::vis::{build_graph, render_mermaid, size_graph, DiagramGraph, EdgeKind, NodeKind};
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-vis-derive-seq-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// The fixture: a flight controller that performs `Mission` and owns the
/// `gpsIn` port, a propulsion part, a ground-station actor, and the
/// `Mission` action — two perform steps, a send `to` a part, an accept `via`
/// a port, an if with a send in each branch (the else to an unresolvable
/// chain), a loop with a body send, successions that reorder the
/// declaration, and `actors:`.
fn fixture_model() -> PathBuf {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n");
    write(&root, "Sys/DataPort.md", "---\ntype: PortDef\nname: DataPort\n---\n\nData port.\n");
    write(
        &root,
        "Sys/FlightController.md",
        "---\ntype: PartDef\nname: FlightController\nfeatures:\n  - name: gpsIn\n    type: Port\n    typedBy: Sys::DataPort\n    direction: in\nperforms:\n  - name: runMission\n    typedBy: Sys::Mission\n---\n\nFC.\n",
    );
    write(&root, "Sys/Propulsion.md", "---\ntype: PartDef\nname: Propulsion\n---\n\nMotors.\n");
    write(&root, "Sys/GroundStation.md", "---\ntype: PartDef\nname: GroundStation\n---\n\nGCS.\n");
    write(&root, "Sys/Takeoff.md", "---\ntype: ActionDef\nname: Takeoff\n---\n\nTakeoff.\n");
    write(&root, "Sys/Landing.md", "---\ntype: ActionDef\nname: Landing\n---\n\nLanding.\n");
    write(
        &root,
        "Sys/Mission.md",
        concat!(
            "---\ntype: ActionDef\nname: Mission\nactors:\n  - Sys::GroundStation\nsubActions:\n",
            "  - name: takeoff\n    kind: PerformAction\n    typedBy: Sys::Takeoff\n",
            "  - name: land\n    kind: PerformAction\n    typedBy: Sys::Landing\n",
            "  - name: setThrottle\n    kind: SendAction\n    payload: Sys::ThrottleCmd\n    to: Sys::Propulsion\n",
            "  - name: awaitFix\n    kind: AcceptAction\n    payload: Sys::GpsFix\n    via: gpsIn\n",
            "  - name: checkWind\n    kind: IfAction\n    condition: \"wind > 12\"\n    then:\n      - name: abort\n        kind: SendAction\n        payload: Sys::AbortCmd\n        to: Sys::Propulsion\n    else:\n      - name: notifyRelay\n        kind: SendAction\n        payload: Sys::Status\n        to: relay.link\n",
            "  - name: navigate\n    kind: LoopAction\n    loopKind: for\n    variable: wp\n    sequence: waypoints\n    body:\n      - name: steer\n        kind: SendAction\n        payload: Sys::SteerCmd\n        to: Sys::Propulsion\n",
            "successionConnections:\n",
            "  - after: takeoff\n    before: awaitFix\n",
            "  - after: awaitFix\n    before: setThrottle\n",
            "  - after: setThrottle\n    before: navigate\n",
            "  - after: navigate\n    before: checkWind\n",
            "  - after: checkWind\n    before: land\n",
            "---\n\nMission.\n",
        ),
    );
    write(&root, "Diagrams/_index.md", "---\ntype: Package\nname: Diagrams\n---\n");
    root
}

fn add_diagram(root: &Path, name: &str, fm: &str) {
    write(root, &format!("Diagrams/{name}.md"), &format!("---\ntype: Diagram\nname: {name}\n{fm}---\n\n{name}.\n"));
}

fn graph_of(root: &Path, qname: &str) -> (DiagramGraph, Vec<Finding>) {
    let elements = walk_model(root).unwrap();
    let resolver = Resolver::new(&elements);
    let d = elements.iter().find(|e| e.qualified_name == qname).expect("diagram element");
    let (graph, _) = build_graph(d, &elements, &resolver).expect("an IR");
    let findings = validate(&elements)
        .findings
        .into_iter()
        .filter(|f| f.file.ends_with(&format!("{}.md", qname.replace("::", "/"))))
        .collect();
    (graph, findings)
}

fn codes(findings: &[Finding], code: &str) -> Vec<String> {
    findings.iter().filter(|f| f.code == code).map(|f| f.message.clone()).collect()
}

fn snapshot_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vis_snapshots/derived")
}

/// Compare `graph` against the committed golden JSON `name.json`.
fn assert_snapshot(name: &str, graph: &DiagramGraph) {
    let path = snapshot_dir().join(format!("{name}.json"));
    let actual = serde_json::to_string_pretty(graph).unwrap() + "\n";
    if std::env::var_os("SYSCRIBE_UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("missing snapshot {}: {e} (run with SYSCRIBE_UPDATE_SNAPSHOTS=1)", path.display()));
    assert_eq!(actual, expected, "golden IR for {name} changed; review and refresh with SYSCRIBE_UPDATE_SNAPSHOTS=1");
}

fn derived(root: &Path) -> (DiagramGraph, Vec<Finding>) {
    add_diagram(root, "MissionSeq", "diagramKind: Sequence\nsubject: Sys::Mission\nstatus: approved\n");
    graph_of(root, "Diagrams::MissionSeq")
}

fn lifelines(g: &DiagramGraph) -> Vec<(&str, NodeKind, &str, bool)> {
    g.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Lifeline | NodeKind::Actor)).map(|n| (n.id.as_str(), n.kind, n.label.as_str(), n.resolved)).collect()
}

#[test]
fn derived_sequence_of_an_actiondef_matches_its_golden_ir() {
    let root = fixture_model();
    let (g, findings) = derived(&root);
    assert!(codes(&findings, "W417").is_empty() && codes(&findings, "W418").is_empty(), "{findings:?}");
    assert!(codes(&findings, "E405").is_empty());
    assert!(g.derived);
    assert_snapshot("mission_seq", &g);
}

#[test]
fn participants_appear_subject_first_in_first_appearance_order_then_actors() {
    let root = fixture_model();
    let (g, _) = derived(&root);
    assert_eq!(
        lifelines(&g),
        vec![
            ("s-sys-mission", NodeKind::Lifeline, "Mission", true),
            // `awaitFix via gpsIn` comes first in execution order: the port's owner, which performs Mission.
            ("s-sys-mission-sys-flightcontroller", NodeKind::Lifeline, "FlightController", true),
            ("s-sys-mission-sys-propulsion", NodeKind::Lifeline, "Propulsion", true),
            // `notifyRelay to relay.link` resolves to nothing: a dashed lifeline named by the chain.
            ("s-sys-mission-relay-link", NodeKind::Lifeline, "relay.link", false),
            ("s-sys-mission-sys-groundstation", NodeKind::Actor, "GroundStation", true),
        ]
    );
    assert_eq!(g.node("s-sys-mission").unwrap().stereotype.as_deref(), Some("action def"));
    assert_eq!(g.node("s-sys-mission-sys-propulsion").unwrap().stereotype.as_deref(), Some("part def"));
    assert_eq!(g.node("s-sys-mission-relay-link").unwrap().element_ref, "relay.link");
}

#[test]
fn messages_follow_the_successions_and_descend_into_branches_and_bodies() {
    let root = fixture_model();
    let (g, _) = derived(&root);
    // Declared: takeoff, land, setThrottle, awaitFix, checkWind, navigate.
    // Successions: takeoff → awaitFix → setThrottle → navigate → checkWind → land.
    let msgs: Vec<(&str, &str, &str, &str)> =
        g.edges.iter().map(|e| (e.id.as_str(), e.source.as_str(), e.target.as_str(), e.label.as_deref().unwrap_or(""))).collect();
    assert_eq!(
        msgs,
        vec![
            ("e-sys-mission-awaitfix", "s-sys-mission-sys-flightcontroller", "s-sys-mission", "awaitFix(GpsFix)"),
            ("e-sys-mission-setthrottle", "s-sys-mission", "s-sys-mission-sys-propulsion", "setThrottle(ThrottleCmd)"),
            ("e-sys-mission-steer", "s-sys-mission", "s-sys-mission-sys-propulsion", "steer(SteerCmd)"),
            ("e-sys-mission-abort", "s-sys-mission", "s-sys-mission-sys-propulsion", "abort(AbortCmd)"),
            ("e-sys-mission-notifyrelay", "s-sys-mission", "s-sys-mission-relay-link", "notifyRelay(Status)"),
        ]
    );
    // the accept is a message; every send carries a payload, a signal, so is asynchronous (PI-SEQ-365#Q3)
    assert_eq!(g.edges[0].kind, EdgeKind::Message);
    assert!(g.edges[1..].iter().all(|e| e.kind == EdgeKind::AsyncMessage));
    assert_eq!(g.edges[0].element_ref.as_deref(), Some("Sys::Mission::awaitFix"));
    let rows: Vec<f64> = g.edges.iter().map(|e| e.waypoints.as_ref().unwrap()[0].y).collect();
    assert!(rows.windows(2).all(|w| w[1] > w[0]), "rows descend in execution order: {rows:?}");
}

#[test]
fn fragments_span_the_messages_they_contain() {
    let root = fixture_model();
    let (g, _) = derived(&root);
    let frags: Vec<(&str, &str, &str)> =
        g.nodes.iter().filter(|n| n.kind == NodeKind::Fragment).map(|n| (n.id.as_str(), n.stereotype.as_deref().unwrap_or(""), n.label.as_str())).collect();
    assert_eq!(frags, vec![("s-sys-mission-navigate", "loop", "[for wp in waypoints]"), ("s-sys-mission-checkwind", "alt", "[wind > 12]")]);
    let encloses = |frag: &str, edge: usize| {
        let p = g.node(frag).unwrap().pin.unwrap();
        let w = g.edges[edge].waypoints.as_ref().unwrap();
        let (lo, hi) = (w[0].x.min(w[1].x), w[0].x.max(w[1].x));
        p.x < lo && p.x + p.w.unwrap() > hi && p.y < w[0].y && p.y + p.h.unwrap() > w[0].y
    };
    assert!(encloses("s-sys-mission-navigate", 2), "loop around steer");
    assert!(encloses("s-sys-mission-checkwind", 3) && encloses("s-sys-mission-checkwind", 4), "alt around abort and notifyRelay");
    assert!(!encloses("s-sys-mission-navigate", 3), "the loop does not reach into the alt");
    assert!(g.nodes.iter().filter(|n| n.kind == NodeKind::Fragment).all(|n| n.parent.is_none()), "top-level fragments are roots");
}

#[test]
fn the_activation_sits_on_the_subjects_lifeline_spanning_its_messages() {
    let root = fixture_model();
    let (g, _) = derived(&root);
    let act = g.node("s-sys-mission-activation").expect("activation");
    assert_eq!(act.kind, NodeKind::Activation);
    assert_eq!(act.parent.as_deref(), Some("s-sys-mission"));
    let p = act.pin.unwrap();
    let first = g.edges.first().unwrap().waypoints.as_ref().unwrap()[0].y;
    let last = g.edges.last().unwrap().waypoints.as_ref().unwrap()[0].y;
    assert!(p.y < first && p.y + p.h.unwrap() > last);
    assert!(p.x > 0.0 && p.x + p.w.unwrap() < HEADER_W, "centred on the stem, parent-relative");
}

#[test]
fn every_node_is_pinned_and_every_message_runs_horizontally_between_stems() {
    let root = fixture_model();
    let (g, _) = derived(&root);
    assert!(g.is_fully_pinned());
    assert_eq!(g.layout_hints.algorithm, LayoutAlgorithm::Fixed);
    for (i, (id, kind, _, _)) in lifelines(&g).into_iter().enumerate() {
        let p = g.node(id).unwrap().pin.unwrap();
        assert_eq!((p.x, p.y, p.w, p.h), (i as f64 * LIFELINE_PITCH, 0.0, Some(HEADER_W), Some(if kind == NodeKind::Actor { ACTOR_H } else { HEADER_H })));
    }
    let stem = |id: &str| g.node(id).unwrap().pin.unwrap().x + HEADER_W / 2.0;
    for e in &g.edges {
        let w = e.waypoints.as_ref().expect("waypoints on every message");
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].y, w[1].y, "horizontal");
        assert_eq!((w[0].x, w[1].x), (stem(&e.source), stem(&e.target)));
    }
    let rows: Vec<f64> = g.edges.iter().map(|e| e.waypoints.as_ref().unwrap()[0].y).collect();
    assert!(rows[0] > ACTOR_H, "the first row is below the tallest header");
    assert_eq!(rows[1] - rows[0], ROW_PITCH);
    // The pinned path draws it: no ELK run, every node and edge placed.
    let sizes = size_graph(&g, &ApproxMetrics);
    let laid = pinned_layout(&g, &sizes);
    assert_eq!(laid.algorithm, "pinned");
    assert_eq!(laid.nodes.len(), g.nodes.len());
    assert_eq!(laid.edges.len(), g.edges.len());
    let route = &laid.edges["e-sys-mission-setthrottle"];
    assert!(route.routed && route.points.len() == 2 && route.points[0].y == route.points[1].y, "stem to stem, not header to header: {route:?}");
}

#[test]
fn a_partdef_that_performs_nothing_is_w418_and_draws_nothing() {
    let root = fixture_model();
    add_diagram(&root, "Bad", "diagramKind: Sequence\nsubject: Sys::Propulsion\n");
    let (g, findings) = graph_of(&root, "Diagrams::Bad");
    assert!(g.nodes.is_empty());
    let w418 = codes(&findings, "W418");
    assert_eq!(w418.len(), 1, "{findings:?}");
    assert!(w418[0].contains("PartDef"));
}

#[test]
fn filters_keep_or_drop_participants_by_qualified_or_short_name() {
    let root = fixture_model();
    add_diagram(&root, "Some", "diagramKind: Sequence\nsubject: Sys::Mission\ninclude: [Sys::Propulsion, GroundStation, Ghost]\n");
    let (g, findings) = graph_of(&root, "Diagrams::Some");
    let ids: Vec<&str> = lifelines(&g).into_iter().map(|l| l.0).collect();
    assert_eq!(ids, vec!["s-sys-mission", "s-sys-mission-sys-propulsion", "s-sys-mission-sys-groundstation"], "the subject is never filtered");
    assert_eq!(g.edges.len(), 3, "only the messages to Propulsion remain");
    let w417 = codes(&findings, "W417");
    assert_eq!(w417.len(), 1, "{findings:?}");
    assert!(w417[0].contains("'Ghost'"));
    add_diagram(&root, "Less", "diagramKind: Sequence\nsubject: Sys::Mission\nexclude: [FlightController]\n");
    let (g, findings) = graph_of(&root, "Diagrams::Less");
    assert!(codes(&findings, "W417").is_empty());
    assert!(g.node("s-sys-mission-sys-flightcontroller").is_none());
    assert!(g.edges.iter().all(|e| e.id != "e-sys-mission-awaitfix"));
}

#[test]
fn a_derived_sequence_diagram_raises_no_w080_while_a_manifest_still_does() {
    let root = fixture_model();
    let (_g, findings) = derived(&root);
    assert!(codes(&findings, "W080").is_empty(), "the generator covers every message itself: {findings:?}");
    assert!(codes(&findings, "W402").is_empty() && codes(&findings, "W403").is_empty());
    add_diagram(
        &root,
        "Hand",
        "diagramKind: Sequence\nsubject: Sys::Mission\nstatus: approved\nshapes:\n  fc: {ref: Sys::FlightController, kind: lifeline}\n  prop: {ref: Sys::Propulsion, kind: lifeline}\nedges:\n  e1: {ref: Sys::Mission::setThrottle, source: fc, target: prop, kind: message}\n",
    );
    let (_g, findings) = graph_of(&root, "Diagrams::Hand");
    let w080 = codes(&findings, "W080");
    // The validator's walk covers `then`/`else` (§22.4), not a loop `body`, so
    // `steer` is not counted; the generator itself does descend into bodies.
    assert_eq!(w080.len(), 3, "awaitFix, abort, notifyRelay are unlisted: {w080:?}");
}

#[test]
fn every_writer_accepts_the_derived_sequence() {
    let root = fixture_model();
    let (g, _) = derived(&root);
    let no_links = |_: &str| None;
    let svg = render_svg_with(&g, &size_graph(&g, &ApproxMetrics), &no_links).expect("the pinned path draws it");
    assert!(svg.contains("class=\"syscribe-diagram Sequence\""), "{svg}");
    assert_eq!(svg.matches("stroke-dasharray=\"6,4\"").count(), 5, "one dashed stem per lifeline and actor");
    // a payload SendAction is a signal, drawn asynchronously (PI-SEQ-365#Q3)
    assert!(svg.contains("<path id=\"e-sys-mission-setthrottle\" class=\"edge asyncMessage\""), "{svg}");
    assert!(svg.contains("<g id=\"s-sys-mission-activation\" class=\"activation\""));
    assert!(svg.contains("<g id=\"s-sys-mission-checkwind\" class=\"fragment\"") && svg.contains(">«alt»</text>") && svg.contains(">[wind &gt; 12]</text>"), "{svg}");
    assert!(svg.contains("<circle "), "the actor's stick figure");
    // The message runs along its row only: the path's two points share a y.
    let d = svg.split("id=\"e-sys-mission-setthrottle\"").nth(1).and_then(|s| s.split(" d=\"").nth(1)).and_then(|s| s.split('"').next()).unwrap();
    let ys: Vec<&str> = d.split(' ').filter(|t| t.contains(',')).map(|t| t.split(',').nth(1).unwrap()).collect();
    assert_eq!(ys.len(), 2);
    assert_eq!(ys[0], ys[1], "{d}");
    let mmd = render_mermaid(&g, &no_links).expect("mermaid");
    assert!(mmd.starts_with("sequenceDiagram\n"), "{mmd}");
    assert!(mmd.contains("actor ") && mmd.contains("participant ") && mmd.contains("->>"), "{mmd}");
    let elements = walk_model(&root).unwrap();
    let d = elements.iter().find(|e| e.qualified_name == "Diagrams::MissionSeq").unwrap();
    let puml = render_plantuml(d, &elements, None).expect("plantuml");
    assert!(puml.contains("@startuml") && puml.contains("participant ") && puml.contains("actor ") && puml.contains(" -> ") && puml.contains(" ->> "), "{puml}");
}

// ── hand-listed sequence diagrams (REQ-TRS-VIS-025) ─────────────────────────

mod manifest_sequence {
    use std::path::Path;

    use syscribe_model::resolver::Resolver;
    use syscribe_model::vis::derive::sequence::{ACTIVATION_W, HEADER_H, HEADER_W, LIFELINE_PITCH, ROW_PITCH};
    use syscribe_model::vis::{build_graph, render_svg, DiagramGraph, EdgeKind, NodeKind};
    use syscribe_model::walker::walk_model;

    use super::{tempdir, write};

    const HAND_LISTED: &str = "---
type: Diagram
name: Hand
diagramKind: Sequence
shapes:
  ll-a: {ref: Sys::A, kind: actor}
  ll-b: {ref: Sys::B, kind: lifeline}
  ll-c: {ref: Sys::C, kind: lifeline}
  act-b1: {ref: Sys::B, kind: activation, parent: ll-b}
  act-b2: {ref: Sys::B, kind: activation, parent: ll-b}
  frag-outer: {ref: Sys::Flow, kind: fragment}
  frag-inner: {ref: Sys::Flow::inner, kind: fragment}
  note-1: {ref: Sys::A, kind: note}
edges:
  e1: {ref: Sys::Flow::start, source: ll-a, target: ll-b, kind: message}
  e2: {ref: Sys::Flow::inner::one, source: ll-b, target: ll-c, kind: message}
  e3: {ref: Sys::Flow::inner::two, source: ll-c, target: ll-b, kind: return, label: ack}
  e4: {ref: Sys::Flow::again, source: ll-b, target: ll-b, kind: message}
  e5: {ref: Sys::Flow::done, source: ll-b, target: act-b2, kind: message}
---

A hand-listed sequence diagram with no layout.
";

    fn model_with(diagram: &str) -> std::path::PathBuf {
        let root = tempdir();
        write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
        write(&root, "Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n");
        for n in ["A", "B", "C"] {
            write(&root, &format!("Sys/{n}.md"), &format!("---\ntype: PartDef\nname: {n}\n---\n\n{n}.\n"));
        }
        write(&root, "Diagrams/Hand.md", diagram);
        root
    }

    fn graph(root: &Path) -> DiagramGraph {
        let elements = walk_model(root).unwrap();
        let resolver = Resolver::new(&elements);
        let d = elements.iter().find(|e| e.qualified_name == "Diagrams::Hand").unwrap();
        build_graph(d, &elements, &resolver).unwrap().0
    }

    fn pin(g: &DiagramGraph, id: &str) -> syscribe_model::vis::Rect {
        g.node(id).unwrap_or_else(|| panic!("node {id}")).pin.unwrap_or_else(|| panic!("{id} is pinned"))
    }

    #[test]
    fn a_hand_listed_sequence_diagram_is_fully_pinned_with_waypoints_on_every_message() {
        let g = graph(&model_with(HAND_LISTED));
        assert!(g.is_fully_pinned(), "every node is pinned: {:?}", g.nodes.iter().filter(|n| n.pin.is_none()).map(|n| &n.id).collect::<Vec<_>>());
        for e in &g.edges {
            assert!(e.waypoints.as_ref().is_some_and(|w| w.len() >= 2), "{} has waypoints", e.id);
        }
        // Columns: declaration order, fixed pitch, headers at the top.
        for (i, id) in ["ll-a", "ll-b", "ll-c"].iter().enumerate() {
            let p = pin(&g, id);
            assert_eq!((p.x, p.y, p.w), (i as f64 * LIFELINE_PITCH, 0.0, Some(HEADER_W)));
        }
        assert_eq!(pin(&g, "ll-b").h, Some(HEADER_H));
        // The stray note is pinned in a row below the diagram, not at the origin.
        let note = pin(&g, "note-1");
        assert!(note.y > pin(&g, "frag-outer").y + pin(&g, "frag-outer").h.unwrap(), "{note:?}");
    }

    #[test]
    fn messages_are_rows_in_declaration_order_stem_to_stem_and_self_messages_loop() {
        let g = graph(&model_with(HAND_LISTED));
        let stem = |c: usize| c as f64 * LIFELINE_PITCH + HEADER_W / 2.0;
        let wp = |id: &str| g.edges.iter().find(|e| e.id == id).unwrap().waypoints.clone().unwrap();
        let ys: Vec<f64> = ["e1", "e2", "e3", "e4", "e5"].iter().map(|id| wp(id)[0].y).collect();
        assert!(ys.windows(2).all(|w| w[1] - w[0] >= ROW_PITCH), "rows go down by at least a row pitch: {ys:?}");
        let e1 = wp("e1");
        assert_eq!((e1[0].x, e1[1].x, e1[0].y == e1[1].y), (stem(0), stem(1), true));
        let e3 = wp("e3");
        assert_eq!((e3[0].x, e3[1].x), (stem(2), stem(1)), "a return runs from its source stem to its target stem");
        assert_eq!(wp("e4").len(), 4, "a self message is the small loop");
        // An edge from a lifeline into its own activation resolves to the same
        // column, so it is a self message too: it leaves and returns to the stem.
        let e5 = wp("e5");
        assert_eq!((e5.len(), e5[0].x, e5[3].x), (4, stem(1), stem(1)));
    }

    #[test]
    fn unlabelled_messages_are_labelled_by_their_ref_and_labels_are_kept() {
        let g = graph(&model_with(HAND_LISTED));
        let label = |id: &str| g.edges.iter().find(|e| e.id == id).unwrap().label.clone();
        assert_eq!(label("e1").as_deref(), Some("start"));
        assert_eq!(label("e3").as_deref(), Some("ack"), "an author's label wins");
        assert!(g.edges.iter().all(|e| e.kind != EdgeKind::Message || e.label.is_some()));
    }

    #[test]
    fn fragments_box_their_messages_and_the_outer_one_is_wider() {
        let g = graph(&model_with(HAND_LISTED));
        let outer = pin(&g, "frag-outer");
        let inner = pin(&g, "frag-inner");
        let row = |id: &str| g.edges.iter().find(|e| e.id == id).unwrap().waypoints.as_ref().unwrap()[0].y;
        // `Sys::Flow` covers every message; `Sys::Flow::inner` covers e2 and e3 only.
        assert!(outer.y < row("e1") && row("e5") < outer.y + outer.h.unwrap(), "{outer:?}");
        assert!(inner.y < row("e2") && row("e3") < inner.y + inner.h.unwrap(), "{inner:?}");
        assert!(row("e1") < inner.y || row("e1") > inner.y + inner.h.unwrap(), "e1 is outside the inner fragment");
        assert!(inner.y > outer.y && inner.y + inner.h.unwrap() < outer.y + outer.h.unwrap(), "inner sits inside outer");
        assert!(outer.x < inner.x && outer.x + outer.w.unwrap() > inner.x + inner.w.unwrap(), "outer is wider than inner");
        let node = g.node("frag-outer").unwrap();
        assert_eq!(node.kind, NodeKind::Fragment);
    }

    #[test]
    fn several_activations_on_one_lifeline_share_its_rows_in_order() {
        let g = graph(&model_with(HAND_LISTED));
        let (a1, a2) = (pin(&g, "act-b1"), pin(&g, "act-b2"));
        assert_eq!((a1.x, a1.w), ((HEADER_W - ACTIVATION_W) / 2.0, Some(ACTIVATION_W)));
        assert!(a1.y + a1.h.unwrap() <= a2.y + 1.0, "the second activation starts after the first ends: {a1:?} {a2:?}");
        assert!(a2.y > a1.y);
    }

    #[test]
    fn a_diagram_with_any_pin_keeps_its_authors_geometry() {
        let with_pin = HAND_LISTED.replace("edges:", "layout:\n  ll-a: {x: 5, y: 6}\nedges:");
        let g = graph(&model_with(&with_pin));
        assert_eq!(pin(&g, "ll-a").x, 5.0);
        assert!(g.node("ll-b").unwrap().pin.is_none(), "nothing else was placed");
        assert!(g.edges.iter().all(|e| e.waypoints.is_none()));
    }

    #[test]
    fn it_renders_without_elk_and_never_fails_for_a_manifest_sequence_diagram() {
        let g = graph(&model_with(HAND_LISTED));
        let svg = render_svg(&g, &|_| None).expect("a placed sequence diagram draws");
        assert!(svg.contains("sysml:ref=\"Sys::Flow\""), "fragment drawn");
        assert!(svg.matches("class=\"edge ").count() >= 5, "messages drawn");
    }

    #[test]
    fn the_demo_models_hand_listed_sequence_diagram_exports() {
        let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../model");
        let elements = walk_model(&model).unwrap();
        let resolver = Resolver::new(&elements);
        let d = elements.iter().find(|e| e.qualified_name == "Diagrams::MissionExecutionSeq").expect("the demo diagram");
        let (g, issues) = build_graph(d, &elements, &resolver).unwrap();
        assert!(issues.is_empty(), "{issues:?}");
        assert!(g.is_fully_pinned());
        let svg = render_svg(&g, &|_| None).expect("the demo diagram exports (it failed with an ELK error before REQ-TRS-VIS-025)");
        assert!(svg.contains("FlightController"));
        // Lifeline headers carry no banners (they would overflow the fixed header).
        assert!(g.nodes.iter().filter(|n| n.kind == NodeKind::Lifeline).all(|n| n.banners.is_empty()));
    }
}

// ── REQ-TRS-VIS-021 / GH #365: a PartDef or Part subject derives from the actions it performs ────

/// The labels of the calls and signals (not the returns). Since REQ-TRS-SEQ-003 an asynchronous call is an
/// `AsyncMessage` edge rather than a `Message`, so both kinds count.
fn labels(g: &DiagramGraph) -> Vec<String> {
    g.edges.iter().filter(|e| matches!(e.kind, EdgeKind::Message | EdgeKind::AsyncMessage)).filter_map(|e| e.label.clone()).collect()
}

fn first_lifeline(g: &DiagramGraph) -> Option<&str> {
    g.nodes.iter().find(|n| n.kind == NodeKind::Lifeline).map(|n| n.label.as_str())
}

#[test]
fn a_partdef_that_performs_an_action_derives_that_actions_messages() {
    let root = fixture_model();
    add_diagram(&root, "FcSeq", "diagramKind: Sequence\nsubject: Sys::FlightController\n");
    let (g, findings) = graph_of(&root, "Diagrams::FcSeq");
    assert!(codes(&findings, "W418").is_empty(), "a part that performs an action is a valid subject: {findings:?}");
    assert_eq!(first_lifeline(&g), Some("FlightController"), "the part is the subject lifeline");
    let (mission, _) = derived(&root);
    assert!(!labels(&g).is_empty(), "{:?}", g.nodes.iter().map(|n| &n.label).collect::<Vec<_>>());
    let (mut a, mut b) = (labels(&g), labels(&mission));
    a.sort();
    b.sort();
    assert_eq!(a, b, "the part sends and accepts what the action it performs does");
    assert!(g.nodes.iter().all(|n| n.label != "Mission"), "the action is not a lifeline of the part's sequence");
}

#[test]
fn a_part_performing_two_actions_shows_them_in_the_order_it_declares() {
    let root = fixture_model();
    let send = |n: &str| format!("---\ntype: ActionDef\nname: {n}\nsubActions:\n  - name: {n}Msg\n    kind: SendAction\n    payload: Sys::{n}Item\n    to: Sys::Propulsion\n---\n\n{n}.\n");
    write(&root, "Sys/Ping.md", &send("Ping"));
    write(&root, "Sys/Pong.md", &send("Pong"));
    write(&root, "Sys/Dual.md", "---\ntype: PartDef\nname: Dual\nperforms:\n  - Sys::Pong\n  - name: second\n    typedBy: Sys::Ping\n---\n\nDual.\n");
    add_diagram(&root, "DualSeq", "diagramKind: Sequence\nsubject: Sys::Dual\n");
    let (g, findings) = graph_of(&root, "Diagrams::DualSeq");
    assert!(codes(&findings, "W418").is_empty(), "{findings:?}");
    let ys: Vec<(String, f64)> = g.edges.iter().filter(|e| matches!(e.kind, EdgeKind::Message | EdgeKind::AsyncMessage)).map(|e| (e.label.clone().unwrap_or_default(), e.waypoints.as_ref().unwrap()[0].y)).collect();
    assert_eq!(ys.len(), 2, "{ys:?}");
    assert!(ys[0].0.contains("PongMsg") && ys[1].0.contains("PingMsg") && ys[0].1 < ys[1].1, "declaration order, top to bottom: {ys:?}");
}

#[test]
fn a_part_usage_without_performs_shows_its_definitions() {
    let root = fixture_model();
    write(&root, "Sys/fc1.md", "---\ntype: Part\nname: fc1\ntypedBy: Sys::FlightController\n---\n\nUsage.\n");
    add_diagram(&root, "UsageSeq", "diagramKind: Sequence\nsubject: Sys::fc1\n");
    let (g, findings) = graph_of(&root, "Diagrams::UsageSeq");
    assert!(codes(&findings, "W418").is_empty(), "{findings:?}");
    assert!(!labels(&g).is_empty());
    assert_eq!(first_lifeline(&g), Some("fc1"));
}

#[test]
fn performs_entries_that_resolve_to_nothing_leave_the_part_with_nothing_to_draw() {
    let root = fixture_model();
    write(&root, "Sys/Ghostly.md", "---\ntype: PartDef\nname: Ghostly\nperforms:\n  - Sys::Nowhere\n  - Sys::Propulsion\n---\n\nG.\n");
    add_diagram(&root, "GhostSeq", "diagramKind: Sequence\nsubject: Sys::Ghostly\n");
    let (g, findings) = graph_of(&root, "Diagrams::GhostSeq");
    assert!(g.nodes.is_empty());
    let w = codes(&findings, "W418");
    assert_eq!(w.len(), 1, "{findings:?}");
    assert!(w[0].contains("performs"), "the message says what to add: {w:?}");
}

#[test]
fn the_derived_part_sequence_is_placed_and_renders_like_any_other() {
    let root = fixture_model();
    add_diagram(&root, "FcSeq", "diagramKind: Sequence\nsubject: Sys::FlightController\n");
    let (g, _) = graph_of(&root, "Diagrams::FcSeq");
    assert!(g.nodes.iter().all(|n| n.pin.is_some()), "every node pinned: no ELK run");
    assert!(g.edges.iter().all(|e| e.waypoints.is_some()));
    let m = render_mermaid(&g, &|_| None).expect("mermaid");
    assert!(m.starts_with("sequenceDiagram"), "{m}");
}

// ── REQ-TRS-SEQ-002 / GH #365, #398: a call of an operation is a message with its signature and a return ────

fn ops_model() -> PathBuf {
    let root = fixture_model();
    write(&root, "Sys/Fault.md", "---\ntype: ItemDef\nname: Fault\n---\n\nF.\n");
    write(
        &root,
        "Sys/Sensor.md",
        concat!(
            "---\ntype: InterfaceDef\nname: Sensor\noperations:\n",
            "  - name: read\n    returnType: ScalarValues::Real\n    errors: [Sys::Fault]\n    parameters:\n      - {name: channel, typedBy: ScalarValues::Integer, direction: in}\n",
            "  - name: notify\n    isAsync: true\n    parameters:\n      - {name: level, typedBy: ScalarValues::Integer, direction: in}\n",
            "  - name: reset\n",
            "---\n\nSensor.\n",
        ),
    );
    write(
        &root,
        "Sys/Poll.md",
        concat!(
            "---\ntype: ActionDef\nname: Poll\nsubActions:\n",
            "  - name: sample\n    kind: PerformAction\n    operation: Sys::Sensor::read\n    parameters:\n      - {name: channel, value: \"1\"}\n",
            "  - name: tell\n    kind: SendAction\n    operation: Sys::Sensor::notify\n    parameters:\n      - {name: level, value: \"2\"}\n",
            "  - name: zero\n    kind: SendAction\n    operation: Sys::Sensor::reset\n",
            "successionConnections:\n  - {after: sample, before: tell}\n  - {after: tell, before: zero}\n",
            "---\n\nPoll.\n",
        ),
    );
    add_diagram(&root, "PollSeq", "diagramKind: Sequence\nsubject: Sys::Poll\n");
    root
}

#[test]
fn a_synchronous_call_is_a_labelled_message_followed_by_a_return() {
    let (g, _) = graph_of(&ops_model(), "Diagrams::PollSeq");
    let msgs: Vec<&syscribe_model::vis::Edge> = g.edges.iter().filter(|e| e.kind == EdgeKind::Message).collect();
    assert!(msgs.iter().any(|e| e.label.as_deref() == Some("read(channel: Integer): Real")), "{:?}", labels(&g));
    let rets: Vec<&syscribe_model::vis::Edge> = g.edges.iter().filter(|e| e.kind == EdgeKind::Return).collect();
    assert_eq!(rets.len(), 1, "only read has a return type and is synchronous: {rets:?}");
    assert_eq!(rets[0].label.as_deref(), Some("Real ! Fault"));
    let call = msgs.iter().find(|e| e.label.as_deref().is_some_and(|l| l.starts_with("read("))).unwrap();
    assert_eq!((&rets[0].source, &rets[0].target), (&call.target, &call.source), "the return runs back to the subject");
    let (cy, ry) = (call.waypoints.as_ref().unwrap()[0].y, rets[0].waypoints.as_ref().unwrap()[0].y);
    assert!(ry > cy, "the return is below its call");
}

#[test]
fn an_asynchronous_call_or_one_without_a_return_type_has_no_return() {
    let (g, _) = graph_of(&ops_model(), "Diagrams::PollSeq");
    let l = labels(&g);
    assert!(l.contains(&"notify(level: Integer)".to_string()), "{l:?}");
    assert!(l.contains(&"reset()".to_string()), "{l:?}");
    assert_eq!(g.edges.iter().filter(|e| e.kind == EdgeKind::Return).count(), 1);
}

#[test]
fn the_operations_owner_is_a_lifeline_unless_to_names_one() {
    let root = ops_model();
    let (g, _) = graph_of(&root, "Diagrams::PollSeq");
    assert!(g.nodes.iter().any(|n| n.kind == NodeKind::Lifeline && n.label == "Sensor"), "{:?}", g.nodes.iter().map(|n| &n.label).collect::<Vec<_>>());
    // `to:` redirects the message to another participant
    let poll = std::fs::read_to_string(root.join("Sys/Poll.md")).unwrap().replace("operation: Sys::Sensor::read\n", "operation: Sys::Sensor::read\n    to: Sys::Propulsion\n");
    write(&root, "Sys/Poll.md", &poll);
    let (g, _) = graph_of(&root, "Diagrams::PollSeq");
    assert!(g.nodes.iter().any(|n| n.kind == NodeKind::Lifeline && n.label == "Propulsion"));
}

#[test]
fn an_unresolved_operation_is_drawn_as_before() {
    let root = ops_model();
    let poll = std::fs::read_to_string(root.join("Sys/Poll.md")).unwrap().replace("Sys::Sensor::read", "Sys::Sensor::nope");
    write(&root, "Sys/Poll.md", &poll);
    let (g, _) = graph_of(&root, "Diagrams::PollSeq");
    assert!(!labels(&g).iter().any(|l| l.starts_with("nope") || l.starts_with("read")), "{:?}", labels(&g));
    assert_eq!(g.edges.iter().filter(|e| e.kind == EdgeKind::Return).count(), 0);
}

// ── REQ-TRS-SEQ-003..005 / GH #365: async calls, returns, providers, self-calls, fragments, timeouts ────

/// A station (`Sys::Station`) that requires the radio's telemetry interface (a `~` port), provides its own
/// logging interface, and performs `Sys::Monitor`; the radio is the one part that provides telemetry.
fn calls_model() -> PathBuf {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n");
    write(&root, "Sys/Packet.md", "---\ntype: ItemDef\nname: Packet\n---\n\nP.\n");
    write(&root, "Sys/Fault.md", "---\ntype: ItemDef\nname: Fault\n---\n\nF.\n");
    write(
        &root,
        "Sys/Telemetry.md",
        concat!(
            "---\ntype: InterfaceDef\nname: Telemetry\noperations:\n",
            "  - name: fetch\n    returnType: Sys::Packet\n    errors: [Sys::Fault]\n",
            "  - name: push\n    isAsync: true\n    parameters:\n      - {name: level, typedBy: ScalarValues::Integer, direction: in}\n",
            "  - name: read\n    parameters:\n      - {name: channel, typedBy: ScalarValues::Integer, direction: in}\n      - {name: value, typedBy: ScalarValues::Real, direction: out}\n",
            "  - name: ping\n",
            "---\n\nT.\n",
        ),
    );
    write(&root, "Sys/Logging.md", "---\ntype: InterfaceDef\nname: Logging\noperations:\n  - name: log\n    returnType: ScalarValues::Boolean\n    parameters:\n      - {name: msg, typedBy: ScalarValues::String, direction: in}\n---\n\nL.\n");
    write(&root, "Sys/Radio.md", "---\ntype: PartDef\nname: Radio\nfeatures:\n  - name: tx\n    type: Port\n    typedBy: Sys::Telemetry\n---\n\nR.\n");
    write(
        &root,
        "Sys/Station.md",
        "---\ntype: PartDef\nname: Station\nfeatures:\n  - name: rx\n    type: Port\n    typedBy: \"~Sys::Telemetry\"\n  - name: logs\n    type: Port\n    typedBy: Sys::Logging\nperforms:\n  - Sys::Monitor\n---\n\nS.\n",
    );
    write(
        &root,
        "Sys/Monitor.md",
        concat!(
            "---\ntype: ActionDef\nname: Monitor\nsubActions:\n",
            "  - {name: getPacket, kind: PerformAction, operation: Sys::Telemetry::fetch}\n",
            "  - name: poke\n    kind: SendAction\n    operation: Sys::Telemetry::push\n    parameters:\n      - {name: level, value: \"2\"}\n",
            "  - name: sample\n    kind: PerformAction\n    operation: Sys::Telemetry::read\n    parameters:\n      - {name: channel, value: \"1\"}\n",
            "  - name: note\n    kind: PerformAction\n    operation: Sys::Logging::log\n    parameters:\n      - {name: msg, value: \"'hi'\"}\n",
            "  - name: awaitAck\n    kind: AcceptAction\n    payload: Sys::Packet\n    via: Sys::Radio::tx\n    after: \"2 s\"\n",
            "  - {name: tick, kind: AcceptAction, after: \"1 s\"}\n",
            "---\n\nM.\n",
        ),
    );
    write(&root, "Diagrams/_index.md", "---\ntype: Package\nname: Diagrams\n---\n");
    add_diagram(&root, "StationSeq", "diagramKind: Sequence\nsubject: Sys::Station\n");
    root
}

fn edge_by_label<'g>(g: &'g DiagramGraph, prefix: &str) -> &'g syscribe_model::vis::Edge {
    g.edges.iter().find(|e| e.label.as_deref().is_some_and(|l| l.starts_with(prefix))).unwrap_or_else(|| panic!("no edge labelled {prefix}…: {:?}", g.edges.iter().map(|e| &e.label).collect::<Vec<_>>()))
}

fn returns(g: &DiagramGraph) -> Vec<(&str, &str, &str)> {
    g.edges.iter().filter(|e| e.kind == EdgeKind::Return).map(|e| (e.source.as_str(), e.target.as_str(), e.label.as_deref().unwrap_or(""))).collect()
}

#[test]
fn seq003_a_part_subject_calls_the_part_that_provides_the_operation_and_gets_its_return() {
    let (g, findings) = graph_of(&calls_model(), "Diagrams::StationSeq");
    assert!(codes(&findings, "W418").is_empty(), "{findings:?}");
    assert_eq!(first_lifeline(&g), Some("Station"));
    let call = edge_by_label(&g, "fetch(");
    assert_eq!(call.kind, EdgeKind::Message, "a synchronous call has a filled arrowhead");
    assert_eq!((call.source.as_str(), call.target.as_str()), ("s-sys-station", "s-sys-station-sys-radio"), "the radio is the one part that provides Telemetry");
    assert!(!g.nodes.iter().any(|n| n.label == "Telemetry"), "the interface is not a lifeline when a part provides it");
    assert!(returns(&g).contains(&("s-sys-station-sys-radio", "s-sys-station", "Packet ! Fault")), "{:?}", returns(&g));
}

#[test]
fn seq003_an_async_call_is_an_open_arrow_with_no_return() {
    let (g, _) = graph_of(&calls_model(), "Diagrams::StationSeq");
    let poke = edge_by_label(&g, "push(");
    assert_eq!(poke.kind, EdgeKind::AsyncMessage);
    assert_eq!(poke.label.as_deref(), Some("push(level: Integer)"));
    assert!(!returns(&g).iter().any(|r| r.2.contains("push")));
    assert!(g.edges.iter().all(|e| e.kind != EdgeKind::AsyncMessage || e.id.contains("poke")), "only the async call");
}

#[test]
fn seq003_out_parameters_are_returned() {
    let (g, _) = graph_of(&calls_model(), "Diagrams::StationSeq");
    assert_eq!(edge_by_label(&g, "read(").label.as_deref(), Some("read(channel: Integer)"));
    assert!(returns(&g).contains(&("s-sys-station-sys-radio", "s-sys-station", "value: Real")), "{:?}", returns(&g));
    assert_eq!(returns(&g).len(), 2, "fetch and read; the self-call to log has none: {:?}", returns(&g));
}

#[test]
fn seq003_a_call_of_an_operation_the_subject_provides_is_a_self_call() {
    let (g, _) = graph_of(&calls_model(), "Diagrams::StationSeq");
    let note = edge_by_label(&g, "log(");
    assert_eq!((note.source.as_str(), note.target.as_str()), ("s-sys-station", "s-sys-station"));
    assert_eq!(note.waypoints.as_ref().unwrap().len(), 4, "drawn as the self-message loop");
    assert!(!g.nodes.iter().any(|n| n.label == "Logging"));
    // the same action seen from a part usage of the station: its definition provides Logging
    write_usage_and_check();
}

fn write_usage_and_check() {
    let root = calls_model();
    write(&root, "Sys/st1.md", "---\ntype: Part\nname: st1\ntypedBy: Sys::Station\n---\n\nUsage.\n");
    add_diagram(&root, "UsageSeq", "diagramKind: Sequence\nsubject: Sys::st1\n");
    let (g, _) = graph_of(&root, "Diagrams::UsageSeq");
    let note = edge_by_label(&g, "log(");
    assert_eq!((note.source.as_str(), note.target.as_str()), ("s-sys-st1", "s-sys-st1"), "a usage provides what its definition does");
}

#[test]
fn seq003_two_providers_or_none_keep_the_owner_as_the_lifeline() {
    let root = calls_model();
    write(&root, "Sys/Radio2.md", "---\ntype: PartDef\nname: Radio2\nfeatures:\n  - name: tx\n    type: Port\n    typedBy: Sys::Telemetry\n---\n\nR2.\n");
    let (g, _) = graph_of(&root, "Diagrams::StationSeq");
    assert_eq!(edge_by_label(&g, "fetch(").target, "s-sys-station-sys-telemetry", "ambiguous: the owner, as before");
}

#[test]
fn seq005_an_accept_with_after_carries_a_timeout_and_a_timer_is_a_self_message() {
    let (g, _) = graph_of(&calls_model(), "Diagrams::StationSeq");
    let ack = edge_by_label(&g, "awaitAck(");
    assert_eq!(ack.label.as_deref(), Some("awaitAck(Packet) {timeout 2 s}"));
    assert_eq!((ack.source.as_str(), ack.target.as_str()), ("s-sys-station-sys-radio", "s-sys-station"));
    let tick = edge_by_label(&g, "tick(");
    assert_eq!(tick.label.as_deref(), Some("tick(after 1 s)"));
    assert_eq!((tick.source.as_str(), tick.target.as_str()), ("s-sys-station", "s-sys-station"));
}

#[test]
fn seq003_the_writers_draw_async_and_return_arrows() {
    let root = calls_model();
    let (g, _) = graph_of(&root, "Diagrams::StationSeq");
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    assert!(mmd.contains("  s_sys_station-)s_sys_station_sys_radio: push(level: Integer)\n") || mmd.contains("-)"), "{mmd}");
    assert!(mmd.contains("-->>"), "{mmd}");
    let elements = walk_model(&root).unwrap();
    let d = elements.iter().find(|e| e.qualified_name == "Diagrams::StationSeq").unwrap();
    let puml = render_plantuml(d, &elements, None).unwrap();
    assert!(puml.contains("s_sys_station ->> s_sys_station_sys_radio : push(level: Integer)\n"), "{puml}");
    assert!(puml.contains("s_sys_station_sys_radio --> s_sys_station : Packet ! Fault\n"), "{puml}");
    assert!(puml.contains("s_sys_station -> s_sys_station_sys_radio : fetch(): Packet\n"), "{puml}");
    let svg = render_svg_with(&g, &size_graph(&g, &ApproxMetrics), &|_| None).unwrap();
    assert!(svg.contains("class=\"edge asyncMessage\"") && svg.contains("<marker id=\"arrow-open\""), "{svg}");
}

/// Control structure: an `if` without else (opt), one with (alt + else operand), one ending in terminate
/// (break), a loop, a fork with two branches (par) and a decision with two guarded branches (alt).
fn fragments_model() -> PathBuf {
    let root = fixture_model();
    write(&root, "Sys/A.md", "---\ntype: PartDef\nname: A\n---\n\nA.\n");
    write(&root, "Sys/B.md", "---\ntype: PartDef\nname: B\n---\n\nB.\n");
    let send = |n: &str, to: &str| format!("{{name: {n}, kind: SendAction, payload: Sys::Msg, to: Sys::{to}}}");
    write(
        &root,
        "Sys/Flow.md",
        &format!(
            concat!(
                "---\ntype: ActionDef\nname: Flow\nsubActions:\n",
                "  - name: maybe\n    kind: IfAction\n    condition: \"x > 1\"\n    then:\n      - {}\n",
                "  - name: either\n    kind: IfAction\n    condition: \"y > 2\"\n    then:\n      - {}\n    else:\n      - {}\n      - {}\n",
                "  - name: bail\n    kind: IfAction\n    condition: lost\n    then:\n      - {}\n      - {{name: stop, kind: TerminateAction}}\n",
                "  - name: again\n    kind: LoopAction\n    condition: \"n < 3\"\n    body:\n      - name: inner\n        kind: IfAction\n        condition: odd\n        then:\n          - {}\n",
                "---\n\nFlow.\n",
            ),
            send("one", "A"),
            send("two", "A"),
            send("three", "B"),
            send("four", "B"),
            send("five", "A"),
            send("six", "B"),
        ),
    );
    write(
        &root,
        "Sys/Fan.md",
        &format!(
            concat!(
                "---\ntype: ActionDef\nname: Fan\nsubActions:\n  - {}\n  - {}\n  - {}\n  - {}\n  - {}\n",
                "controlNodes:\n  - {{name: split, kind: ForkNode}}\n  - {{name: meet, kind: JoinNode}}\n",
                "successionConnections:\n",
                "  - {{after: first, before: split}}\n  - {{after: split, before: left}}\n  - {{after: split, before: right}}\n",
                "  - {{after: left, before: left2}}\n  - {{after: left2, before: meet}}\n  - {{after: right, before: meet}}\n  - {{after: meet, before: last}}\n",
                "---\n\nFan.\n",
            ),
            send("last", "A"),
            send("left", "A"),
            send("right", "B"),
            send("first", "B"),
            send("left2", "A"),
        ),
    );
    write(
        &root,
        "Sys/Pick.md",
        &format!(
            concat!(
                "---\ntype: ActionDef\nname: Pick\nsubActions:\n  - {}\n  - {}\n",
                "controlNodes:\n  - {{name: choose, kind: DecisionNode}}\n  - {{name: rejoin, kind: MergeNode}}\n",
                "successionConnections:\n",
                "  - {{after: choose, before: hot, guard: \"t > 50\"}}\n  - {{after: choose, before: cold, guard: else}}\n",
                "  - {{after: hot, before: rejoin}}\n  - {{after: cold, before: rejoin}}\n",
                "---\n\nPick.\n",
            ),
            send("hot", "A"),
            send("cold", "B"),
        ),
    );
    add_diagram(&root, "FlowSeq", "diagramKind: Sequence\nsubject: Sys::Flow\n");
    add_diagram(&root, "FanSeq", "diagramKind: Sequence\nsubject: Sys::Fan\n");
    add_diagram(&root, "PickSeq", "diagramKind: Sequence\nsubject: Sys::Pick\n");
    root
}

fn fragments(g: &DiagramGraph) -> Vec<(&str, &str, &str, Option<&str>)> {
    g.nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::Fragment | NodeKind::Operand))
        .map(|n| (n.id.as_str(), n.stereotype.as_deref().unwrap_or(""), n.label.as_str(), n.parent.as_deref()))
        .collect()
}

/// The absolute box of a node (pins of fragments and operands are parent-relative).
fn abs_box(g: &DiagramGraph, id: &str) -> (f64, f64, f64, f64) {
    let n = g.node(id).unwrap();
    let p = n.pin.unwrap();
    let (px, py) = match n.parent.as_deref() {
        Some(par) if g.node(par).is_some_and(|q| matches!(q.kind, NodeKind::Fragment | NodeKind::Operand)) => {
            let b = abs_box(g, par);
            (b.0, b.1)
        }
        _ => (0.0, 0.0),
    };
    (px + p.x, py + p.y, p.w.unwrap(), p.h.unwrap())
}

fn row_of(g: &DiagramGraph, label_prefix: &str) -> f64 {
    edge_by_label(g, label_prefix).waypoints.as_ref().unwrap()[0].y
}

#[test]
fn seq004_if_without_else_is_opt_with_else_is_alt_with_an_else_operand() {
    let (g, _) = graph_of(&fragments_model(), "Diagrams::FlowSeq");
    let f = fragments(&g);
    assert!(f.contains(&("s-sys-flow-maybe", "opt", "[x > 1]", None)), "{f:?}");
    assert!(f.contains(&("s-sys-flow-either", "alt", "[y > 2]", None)), "{f:?}");
    let else_op = f.iter().find(|x| x.3 == Some("s-sys-flow-either")).expect("an else operand inside the alt");
    assert_eq!((else_op.1, else_op.2), ("", "[else]"));
    // the divider sits between the then message and the first else message, across the whole fragment
    let (ox, oy, ow, oh) = abs_box(&g, else_op.0);
    let (fx, fy, fw, fh) = abs_box(&g, "s-sys-flow-either");
    assert!(row_of(&g, "two(") < oy && oy < row_of(&g, "three("), "divider between the branches");
    assert_eq!((ox, ow), (fx, fw), "the divider spans the fragment");
    assert!(oy + oh <= fy + fh + 0.01 && oy > fy);
    assert!(row_of(&g, "four(") < oy + oh, "the operand reaches the last else message");
    assert_eq!(g.nodes.iter().filter(|n| n.kind == NodeKind::Operand).count(), 1, "only the alt has a second operand");
}

#[test]
fn seq004_an_if_whose_then_ends_in_terminate_is_break_and_loops_keep_their_guard_and_nest() {
    let (g, _) = graph_of(&fragments_model(), "Diagrams::FlowSeq");
    let f = fragments(&g);
    assert!(f.contains(&("s-sys-flow-bail", "break", "[lost]", None)), "{f:?}");
    assert!(f.contains(&("s-sys-flow-again", "loop", "[n < 3]", None)), "{f:?}");
    assert!(f.contains(&("s-sys-flow-inner", "opt", "[odd]", Some("s-sys-flow-again"))), "nested opt inside the loop: {f:?}");
    let (lx, ly, lw, lh) = abs_box(&g, "s-sys-flow-again");
    let (ix, iy, iw, ih) = abs_box(&g, "s-sys-flow-inner");
    assert!(lx < ix && ly < iy && ix + iw < lx + lw && iy + ih < ly + lh, "nested inside");
}

#[test]
fn seq004_a_fork_with_two_branches_is_par_with_one_operand_per_branch() {
    let (g, _) = graph_of(&fragments_model(), "Diagrams::FanSeq");
    let f = fragments(&g);
    assert!(f.contains(&("s-sys-fan-split", "par", "", None)), "{f:?}");
    let ops: Vec<_> = f.iter().filter(|x| x.3 == Some("s-sys-fan-split")).collect();
    assert_eq!(ops.len(), 1, "two branches: the fragment's first operand and one divider: {f:?}");
    let order: Vec<String> = g.edges.iter().map(|e| e.label.clone().unwrap()).collect();
    assert_eq!(order, vec!["first(Msg)", "left(Msg)", "left2(Msg)", "right(Msg)", "last(Msg)"]);
    let (_, py, _, ph) = abs_box(&g, "s-sys-fan-split");
    let (_, oy, _, _) = abs_box(&g, ops[0].0);
    assert!(py < row_of(&g, "left(") && row_of(&g, "left2(") < oy && oy < row_of(&g, "right(") && row_of(&g, "right(") < py + ph);
    assert!(row_of(&g, "first(") < py && row_of(&g, "last(") > py + ph, "first and last are outside the par");
}

#[test]
fn seq004_a_decision_with_guarded_branches_is_alt() {
    let (g, _) = graph_of(&fragments_model(), "Diagrams::PickSeq");
    let f = fragments(&g);
    assert!(f.contains(&("s-sys-pick-choose", "alt", "[t > 50]", None)), "{f:?}");
    assert!(f.iter().any(|x| x.3 == Some("s-sys-pick-choose") && x.2 == "[else]"), "{f:?}");
}

#[test]
fn seq004_plantuml_and_mermaid_emit_the_fragments_in_row_order() {
    let root = fragments_model();
    let elements = walk_model(&root).unwrap();
    let d = elements.iter().find(|e| e.qualified_name == "Diagrams::FlowSeq").unwrap();
    let puml = render_plantuml(d, &elements, None).unwrap();
    // the lines after the last participant declaration
    let lines: Vec<&str> = puml.lines().collect();
    let last_decl = lines.iter().rposition(|l| l.starts_with("participant ") || l.starts_with("actor ")).unwrap();
    let body: Vec<&str> = lines[last_decl + 1..].iter().copied().filter(|l| !l.trim().is_empty() && !l.starts_with('@')).collect();
    // every message here is a payload send, a signal: `->>` in PlantUML, `-)` in Mermaid (PI-SEQ-365#Q3)
    assert_eq!(
        body,
        vec![
            "opt x > 1",
            "s_sys_flow ->> s_sys_flow_sys_a : one(Msg)",
            "end",
            "alt y > 2",
            "s_sys_flow ->> s_sys_flow_sys_a : two(Msg)",
            "else",
            "s_sys_flow ->> s_sys_flow_sys_b : three(Msg)",
            "s_sys_flow ->> s_sys_flow_sys_b : four(Msg)",
            "end",
            "break lost",
            "s_sys_flow ->> s_sys_flow_sys_a : five(Msg)",
            "end",
            "loop n < 3",
            "opt odd",
            "s_sys_flow ->> s_sys_flow_sys_b : six(Msg)",
            "end",
            "end",
        ],
        "{puml}"
    );
    let resolver = Resolver::new(&elements);
    let fan = elements.iter().find(|e| e.qualified_name == "Diagrams::FanSeq").unwrap();
    let (g, _) = build_graph(fan, &elements, &resolver).unwrap();
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    let body: Vec<&str> = mmd.lines().map(str::trim).filter(|l| !l.starts_with("participant") && !l.starts_with("actor") && !l.starts_with("%%") && !l.is_empty() && *l != "sequenceDiagram").collect();
    assert_eq!(
        body,
        vec![
            "s_sys_fan-)s_sys_fan_sys_b: first(Msg)",
            "par",
            "s_sys_fan-)s_sys_fan_sys_a: left(Msg)",
            "s_sys_fan-)s_sys_fan_sys_a: left2(Msg)",
            "and",
            "s_sys_fan-)s_sys_fan_sys_b: right(Msg)",
            "end",
            "s_sys_fan-)s_sys_fan_sys_a: last(Msg)",
        ],
        "{mmd}"
    );
    let flow = elements.iter().find(|e| e.qualified_name == "Diagrams::FlowSeq").unwrap();
    let (g, _) = build_graph(flow, &elements, &resolver).unwrap();
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    assert!(mmd.contains("  alt y > 2\n") && mmd.contains("  else\n") && mmd.contains("  opt x > 1\n") && mmd.contains("  break lost\n") && mmd.contains("  loop n < 3\n"), "{mmd}");
}

#[test]
fn seq004_the_static_svg_draws_the_else_divider() {
    let root = fragments_model();
    let (g, _) = graph_of(&root, "Diagrams::FlowSeq");
    let svg = render_svg_with(&g, &size_graph(&g, &ApproxMetrics), &|_| None).unwrap();
    assert!(svg.contains("class=\"operand\"") && svg.contains(">[else]</text>"), "{svg}");
    assert!(svg.contains(">«opt»</text>") && svg.contains(">«break»</text>"), "{svg}");
}

#[test]
fn seq004_an_existing_action_subject_without_new_constructs_is_unchanged() {
    // `plain_seq.json` was recorded before GH #365's items 2-4 landed: an accept, a loop and a synchronous call with
    // a return type use no new construct, so the IR is the same byte for byte — except the two payload sends, now
    // `asyncMessage` edges (PI-SEQ-365#Q3: a signal is asynchronous), refreshed for that reason alone.
    let root = ops_model();
    write(
        &root,
        "Sys/Plain.md",
        concat!(
            "---\ntype: ActionDef\nname: Plain\nsubActions:\n",
            "  - {name: hello, kind: SendAction, payload: Sys::Hello, to: Sys::Propulsion}\n",
            "  - name: sample\n    kind: PerformAction\n    operation: Sys::Sensor::read\n    parameters:\n      - {name: channel, value: \"1\"}\n",
            "  - name: spin\n    kind: LoopAction\n    condition: \"n < 3\"\n    body:\n      - {name: steer, kind: SendAction, payload: Sys::SteerCmd, to: Sys::Propulsion}\n",
            "  - {name: reply, kind: AcceptAction, payload: Sys::Ack, via: gpsIn}\n",
            "---\n\nPlain.\n",
        ),
    );
    add_diagram(&root, "PlainSeq", "diagramKind: Sequence\nsubject: Sys::Plain\n");
    let (g, _) = graph_of(&root, "Diagrams::PlainSeq");
    assert!(g.nodes.iter().any(|n| n.kind == NodeKind::Fragment), "the loop");
    assert_snapshot("plain_seq", &g);
}

#[test]
fn seq003_operation_and_a_receiver_on_a_call_are_fields_not_w938() {
    // `operation:` (REQ-TRS-OPCALL-001) on a SendAction/PerformAction and `to:`/`via:` naming a call's receiver
    // (REQ-TRS-SEQ-002) were reported as unknown keys by W938 in an executable action.
    let root = calls_model();
    let monitor = std::fs::read_to_string(root.join("Sys/Monitor.md"))
        .unwrap()
        .replace("subActions:\n", "variables:\n  - {name: n, value: \"0\"}\nsubActions:\n")
        .replace("{name: getPacket, kind: PerformAction, operation: Sys::Telemetry::fetch}", "{name: getPacket, kind: PerformAction, operation: Sys::Telemetry::fetch, to: Sys::Radio}");
    write(&root, "Sys/Monitor.md", &monitor);
    let elements = walk_model(&root).unwrap();
    let w938: Vec<String> = validate(&elements).findings.into_iter().filter(|f| f.code == "W938").map(|f| f.message).collect();
    assert!(w938.is_empty(), "{w938:?}");
}

// ── PI-SEQ-365 owner decisions: signals are asynchronous (Q3), a call's timeout (Q2), a parallel loop (Q4) ────

#[test]
fn seq003_a_signal_send_is_asynchronous_and_a_bare_send_or_a_sync_call_is_not() {
    let root = fragments_model();
    write(&root, "Sys/Bare.md", "---\ntype: ActionDef\nname: Bare\nsubActions:\n  - {name: poke, kind: SendAction, to: Sys::A}\n  - {name: sig, kind: SendAction, payload: Sys::Msg, to: Sys::A}\n---\n\nBare.\n");
    add_diagram(&root, "BareSeq", "diagramKind: Sequence\nsubject: Sys::Bare\n");
    let (g, _) = graph_of(&root, "Diagrams::BareSeq");
    assert_eq!(edge_by_label(&g, "sig(").kind, EdgeKind::AsyncMessage, "a payload send is a signal");
    assert_eq!(edge_by_label(&g, "poke").kind, EdgeKind::Message, "a send with no payload and no operation is unchanged");
    let (g, _) = graph_of(&calls_model(), "Diagrams::StationSeq");
    assert_eq!(edge_by_label(&g, "fetch(").kind, EdgeKind::Message, "a call follows its operation's isAsync");
    assert_eq!(edge_by_label(&g, "awaitAck(").kind, EdgeKind::Message, "an accept is unchanged");
    let elements = walk_model(&root).unwrap();
    let d = elements.iter().find(|e| e.qualified_name == "Diagrams::BareSeq").unwrap();
    let puml = render_plantuml(d, &elements, None).unwrap();
    assert!(puml.contains("s_sys_bare ->> s_sys_bare_sys_a : sig(Msg)\n") && puml.contains("s_sys_bare -> s_sys_bare_sys_a : poke\n"), "{puml}");
    let (g, _) = graph_of(&root, "Diagrams::BareSeq");
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    assert!(mmd.contains("s_sys_bare-)s_sys_bare_sys_a: sig(Msg)\n") && mmd.contains("s_sys_bare->>s_sys_bare_sys_a: poke\n"), "{mmd}");
}

/// `calls_model` with `timeout:` on the `fetch` call (and, with `extra`, more sub-actions of `Monitor`).
fn timeout_model(timeout: &str, extra: &str) -> PathBuf {
    let root = calls_model();
    let monitor = std::fs::read_to_string(root.join("Sys/Monitor.md"))
        .unwrap()
        .replace("{name: getPacket, kind: PerformAction, operation: Sys::Telemetry::fetch}", &format!("{{name: getPacket, kind: PerformAction, operation: Sys::Telemetry::fetch, timeout: \"{timeout}\"}}"))
        .replace("---\n\nM.\n", &format!("{extra}---\n\nM.\n"));
    write(&root, "Sys/Monitor.md", &monitor);
    root
}

fn findings_of(root: &Path, code: &str) -> Vec<String> {
    validate(&walk_model(root).unwrap()).findings.into_iter().filter(|f| f.code == code).map(|f| f.message).collect()
}

#[test]
fn seq005_a_call_with_a_timeout_carries_it_as_a_timing_constraint() {
    let root = timeout_model("50 ms", "");
    let (g, _) = graph_of(&root, "Diagrams::StationSeq");
    let call = edge_by_label(&g, "fetch(");
    assert_eq!(call.label.as_deref(), Some("fetch(): Packet {timeout 50 ms}"));
    assert_eq!(call.kind, EdgeKind::Message);
    assert!(returns(&g).contains(&("s-sys-station-sys-radio", "s-sys-station", "Packet ! Fault")), "the return is unchanged: {:?}", returns(&g));
    let elements = walk_model(&root).unwrap();
    let d = elements.iter().find(|e| e.qualified_name == "Diagrams::StationSeq").unwrap();
    let puml = render_plantuml(d, &elements, None).unwrap();
    assert!(puml.contains("s_sys_station -> s_sys_station_sys_radio : fetch(): Packet {timeout 50 ms}\n"), "{puml}");
    assert!(findings_of(&root, "W938").is_empty(), "{:?}", findings_of(&root, "W938"));
    assert!(findings_of(&root, "E887").is_empty(), "{:?}", findings_of(&root, "E887"));
}

#[test]
fn seq005_a_malformed_timeout_is_e887_like_an_accepts_after() {
    for bad in ["5 kg", "-1 s", "2 +"] {
        let root = timeout_model(bad, "");
        let e = findings_of(&root, "E887");
        assert_eq!(e.len(), 1, "{bad}: {e:?}");
        assert!(e[0].contains("getPacket") && e[0].contains(&format!("`timeout: {bad}`")), "{e:?}");
    }
}

#[test]
fn seq005_a_timeout_without_an_operation_is_w938() {
    let extra = "  - {name: shout, kind: SendAction, payload: Sys::Packet, to: Sys::Radio, timeout: \"1 s\"}\n  - {name: wait, kind: AcceptAction, payload: Sys::Packet, via: Sys::Radio::tx, timeout: \"1 s\"}\n";
    let root = timeout_model("50 ms", extra);
    let w = findings_of(&root, "W938");
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w.iter().any(|m| m.contains("'shout'") && m.contains("`timeout:`") && m.contains("operation:")), "{w:?}");
    assert!(w.iter().any(|m| m.contains("'wait'") && m.contains("`timeout:`")), "{w:?}");
    // drawn without the constraint: the send has no operation to time
    let (g, _) = graph_of(&root, "Diagrams::StationSeq");
    assert_eq!(edge_by_label(&g, "shout(").label.as_deref(), Some("shout(Packet)"));
}

#[test]
fn seq004_a_parallel_loop_is_a_loop_fragment_labelled_parallel() {
    let root = fragments_model();
    write(
        &root,
        "Sys/Spread.md",
        concat!(
            "---\ntype: ActionDef\nname: Spread\nsubActions:\n",
            "  - name: each\n    kind: LoopAction\n    isParallel: true\n    condition: \"n < 4\"\n    body:\n      - {name: go, kind: SendAction, payload: Sys::Msg, to: Sys::A}\n",
            "  - name: all\n    kind: LoopAction\n    isParallel: true\n    body:\n      - {name: ping, kind: SendAction, payload: Sys::Msg, to: Sys::B}\n",
            "---\n\nSpread.\n",
        ),
    );
    add_diagram(&root, "SpreadSeq", "diagramKind: Sequence\nsubject: Sys::Spread\n");
    let (g, findings) = graph_of(&root, "Diagrams::SpreadSeq");
    let f = fragments(&g);
    assert_eq!(f, vec![("s-sys-spread-each", "loop", "[parallel] [n < 4]", None), ("s-sys-spread-all", "loop", "[parallel]", None)], "no par wrapper");
    assert!(codes(&findings, "W938").is_empty());
    let elements = walk_model(&root).unwrap();
    assert!(!validate(&elements).findings.iter().any(|f| f.code == "W938" && f.file.ends_with("Spread.md")), "isParallel is a LoopAction field");
    let d = elements.iter().find(|e| e.qualified_name == "Diagrams::SpreadSeq").unwrap();
    let puml = render_plantuml(d, &elements, None).unwrap();
    assert!(puml.contains("\nloop [parallel] n < 4\n") && puml.contains("\nloop [parallel]\n") && !puml.contains("\npar\n") && !puml.contains("\npar "), "{puml}");
    let mmd = render_mermaid(&g, &|_| None).unwrap();
    assert!(mmd.contains("  loop [parallel] n < 4\n") && mmd.contains("  loop [parallel]\n") && !mmd.contains("  par\n") && !mmd.contains("  par "), "{mmd}");
}
