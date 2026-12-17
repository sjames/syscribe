//! TC-TRS-ARCH-009 / REQ-TRS-ARCH-009 (GH #566): `performs` and `operations` as `via:` dependency sources.
//!
//! Written before the implementation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-arch3-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// A hardware trip part `Hw::Trip` (tag `trip`, with a child `Hw::Trip::Comparator`) and software parts `Sw::Fw`
/// and `Sw::Sup`, none of them connected. `trip` is extra front matter on `Hw::Trip`; `extra` are more files;
/// `rule` is the rule's front matter body.
fn model(trip: &str, extra: &[(&str, &str)], rule: &str) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for p in ["Hw", "Sw", "Beh", "Ifc", "Rules"] {
        write(&r, &format!("{p}/_index.md"), &format!("---\ntype: Package\nname: {p}\n---\n"));
    }
    write(&r, "Hw/Trip.md", &format!("---\ntype: PartDef\nname: Trip\ndomain: hardware\ntags: [trip]\n{trip}---\n\nTrip.\n"));
    write(&r, "Hw/Trip/Comparator.md", "---\ntype: PartDef\nname: Comparator\ndomain: hardware\n---\n\nComparator.\n");
    write(&r, "Hw/Trip/Compare.md", "---\ntype: ActionDef\nname: Compare\n---\n\nCompare.\n");
    write(&r, "Hw/Trip/Comparator/Latch.md", "---\ntype: ActionDef\nname: Latch\n---\n\nLatch.\n");
    write(&r, "Sw/Fw.md", "---\ntype: PartDef\nname: Fw\ndomain: software\n---\n\nFw.\n");
    write(&r, "Sw/Fw/Evaluate.md", "---\ntype: ActionDef\nname: Evaluate\n---\n\nEvaluate.\n");
    write(&r, "Sw/Sup.md", "---\ntype: PartDef\nname: Sup\ndomain: software\n---\n\nSup.\n");
    for (p, c) in extra {
        write(&r, p, c);
    }
    write(&r, "Rules/AR-ARC-009.md", &format!("---\ntype: ArchitectureRule\nid: AR-ARC-009\nname: the rule\n{rule}---\n\nWhy.\n"));
    walk_model(&r).unwrap()
}

fn codes(els: &[RawElement], code: &str) -> Vec<(String, String)> {
    validate(els).findings.iter().filter(|f| f.code == code).map(|f| (f.file.clone(), f.message.clone())).collect()
}

/// `code`'s findings, after checking that the rule is well formed (so an empty result is not a rule skipped as E662).
fn evaluated(els: &[RawElement], code: &str) -> Vec<(String, String)> {
    assert!(codes(els, "E662").is_empty(), "the rule is malformed: {:?}", codes(els, "E662"));
    codes(els, code)
}

const FORBID: &str = "kind: forbid-dependency\nfrom: {tag: trip}\nto: {domain: software}\n";
const DEFAULT_ALL: &str = "via: [connections, typedBy, allocations]\n";

fn with_via(via: &str) -> String {
    format!("{FORBID}via: [{via}]\n")
}

// ── performs ───────────────────────────────────────────────────────────────

#[test]
fn performing_an_action_owned_by_another_component_is_a_dependency() {
    for entry in ["  - Sw::Fw::Evaluate\n", "  - {name: ev, typedBy: Sw::Fw::Evaluate}\n", "  - {name: ev, subsets: [Sw::Fw::Evaluate]}\n"] {
        let els = model(&format!("performs:\n{entry}"), &[], &with_via("performs"));
        let e = evaluated(&els, "E660");
        assert_eq!(e.len(), 1, "{entry:?}: {:?}", validate(&els).findings);
        assert!(e[0].1.contains("Hw::Trip → Sw::Fw"), "{e:?}");
    }
}

#[test]
fn performing_an_action_typed_by_another_components_action_def_is_a_dependency() {
    let usage = ("Beh/Run.md", "---\ntype: Action\nname: Run\ntypedBy: Sw::Fw::Evaluate\n---\n\nRun.\n");
    let els = model("performs:\n  - Beh::Run\n", &[usage], &with_via("performs"));
    let e = evaluated(&els, "E660");
    assert_eq!(e.len(), 1, "{:?}", validate(&els).findings);
    assert!(e[0].1.contains("Hw::Trip → Sw::Fw"), "{e:?}");
    let subsetting = ("Beh/Run.md", "---\ntype: Action\nname: Run\nsubsets: [Sw::Fw::Evaluate]\n---\n\nRun.\n");
    let els = model("performs:\n  - Beh::Run\n", &[subsetting], &with_via("performs"));
    assert_eq!(evaluated(&els, "E660").len(), 1, "{:?}", validate(&els).findings);
}

#[test]
fn performs_is_opt_in_the_default_via_is_unchanged() {
    let els = model("performs:\n  - Sw::Fw::Evaluate\n", &[], FORBID);
    assert!(evaluated(&els, "E660").is_empty(), "the default via does not include performs: {:?}", validate(&els).findings);
    let els = model("performs:\n  - Sw::Fw::Evaluate\n", &[], &format!("{FORBID}{DEFAULT_ALL}"));
    assert!(evaluated(&els, "E660").is_empty());
}

#[test]
fn performing_an_unowned_action_is_no_dependency() {
    let free = ("Beh/Free.md", "---\ntype: ActionDef\nname: Free\n---\n\nFree.\n");
    let els = model("performs:\n  - Beh::Free\n", &[free], &with_via("performs"));
    assert!(evaluated(&els, "E660").is_empty(), "{:?}", validate(&els).findings);
}

#[test]
fn performing_ones_own_or_a_childs_action_is_no_edge() {
    // max-depth 0 forbids any edge, so any self/child edge would show up
    let rule = "kind: max-depth\nfrom: {tag: trip}\nmaxDepth: 0\nvia: [performs]\n";
    let els = model("performs:\n  - Hw::Trip::Compare\n  - Hw::Trip::Comparator::Latch\n", &[], rule);
    assert!(evaluated(&els, "E663").is_empty(), "{:?}", validate(&els).findings);
    // a Part performing an action of its own definition
    let part = ("Hw/TripUse.md", "---\ntype: Part\nname: TripUse\ndomain: hardware\ntags: [trip]\ntypedBy: Hw::Trip\nperforms:\n  - Hw::Trip::Compare\n---\n\nUse.\n");
    let els = model("", &[part], rule);
    assert!(evaluated(&els, "E663").is_empty(), "{:?}", validate(&els).findings);
}

// ── operations ─────────────────────────────────────────────────────────────

/// A port type with an operation, provided (unconjugated) by `Sw::Sup` and required (conjugated) by `Hw::Trip`, and
/// a free action `Beh::Ask` that calls it.
fn ops_files(call_kind: &str) -> Vec<(&'static str, String)> {
    vec![
        ("Ifc/TripApi.md", "---\ntype: PortDef\nname: TripApi\noperations:\n  - {name: requestTrip, isAsync: true}\n---\n\nApi.\n".to_string()),
        (
            "Sw/Sup.md",
            "---\ntype: PartDef\nname: Sup\ndomain: software\nfeatures:\n  - {name: api, type: Port, typedBy: Ifc::TripApi}\n---\n\nSup.\n".to_string(),
        ),
        (
            "Beh/Ask.md",
            format!("---\ntype: ActionDef\nname: Ask\nsubActions:\n  - {{name: ask, kind: {call_kind}, operation: Ifc::TripApi::requestTrip}}\n---\n\nAsk.\n"),
        ),
    ]
}

fn refs<'a>(v: &'a [(&'static str, String)]) -> Vec<(&'a str, &'a str)> {
    v.iter().map(|(p, c)| (*p, c.as_str())).collect()
}

const TRIP_PORT: &str = "features:\n  - {name: api, type: Port, typedBy: Ifc::TripApi, isConjugated: true}\n";

#[test]
fn calling_an_operation_another_component_provides_is_a_dependency() {
    for kind in ["SendAction", "PerformAction"] {
        let files = ops_files(kind);
        let els = model(&format!("{TRIP_PORT}performs:\n  - Beh::Ask\n"), &refs(&files), &with_via("operations"));
        let e = evaluated(&els, "E660");
        assert_eq!(e.len(), 1, "{kind}: {:?}", validate(&els).findings);
        assert!(e[0].1.contains("Hw::Trip → Sw::Sup"), "{e:?}");
        // not through performs: the called action is owned by no component
        let els = model(&format!("{TRIP_PORT}performs:\n  - Beh::Ask\n"), &refs(&files), &with_via("performs"));
        assert!(evaluated(&els, "E660").is_empty(), "{:?}", validate(&els).findings);
    }
}

#[test]
fn operations_is_opt_in() {
    let files = ops_files("SendAction");
    let els = model(&format!("{TRIP_PORT}performs:\n  - Beh::Ask\n"), &refs(&files), FORBID);
    assert!(evaluated(&els, "E660").is_empty(), "{:?}", validate(&els).findings);
}

#[test]
fn a_call_nested_in_a_branch_or_a_performed_step_counts() {
    let mut files = ops_files("SendAction");
    files.push((
        "Beh/Outer.md",
        "---\ntype: ActionDef\nname: Outer\nsubActions:\n  - name: check\n    kind: IfAction\n    condition: \"true\"\n    then:\n      - {name: inner, kind: PerformAction, typedBy: Beh::Ask}\n---\n\nOuter.\n".to_string(),
    ));
    let els = model(&format!("{TRIP_PORT}performs:\n  - Beh::Outer\n"), &refs(&files), &with_via("operations"));
    let e = evaluated(&els, "E660");
    assert_eq!(e.len(), 1, "{:?}", validate(&els).findings);
    assert!(e[0].1.contains("Hw::Trip → Sw::Sup"), "{e:?}");
}

#[test]
fn a_conjugated_port_does_not_provide_and_an_operation_of_a_part_is_provided_by_it() {
    // only the conjugated (requiring) side has the port: nobody provides it
    let mut files = ops_files("SendAction");
    files[1].1 = "---\ntype: PartDef\nname: Sup\ndomain: software\nfeatures:\n  - {name: api, type: Port, typedBy: Ifc::TripApi, isConjugated: true}\n---\n\nSup.\n".into();
    let els = model(&format!("{TRIP_PORT}performs:\n  - Beh::Ask\n"), &refs(&files), &with_via("operations"));
    assert!(evaluated(&els, "E660").is_empty(), "{:?}", validate(&els).findings);
    // an operation declared by a part itself is provided by that part
    let files = [
        ("Sw/Sup.md", "---\ntype: PartDef\nname: Sup\ndomain: software\noperations:\n  - {name: reset, isAsync: true}\n---\n\nSup.\n"),
        ("Beh/Ask.md", "---\ntype: ActionDef\nname: Ask\nsubActions:\n  - {name: r, kind: SendAction, operation: Sw::Sup::reset}\n---\n\nAsk.\n"),
    ];
    let els = model("performs:\n  - Beh::Ask\n", &files, &with_via("operations"));
    let e = evaluated(&els, "E660");
    assert_eq!(e.len(), 1, "{:?}", validate(&els).findings);
    assert!(e[0].1.contains("Hw::Trip → Sw::Sup"), "{e:?}");
}

/// PI-SEQ-365#Q5: conjugation alone decides whether a port provides — `direction:` never does, and a port typed by a
/// conjugate `PortDef` (`conjugates:`) requires, unless it is conjugated again. The Component diagram uses the same
/// rule (`component_diagram.rs`).
#[test]
fn conjugation_alone_decides_who_provides() {
    let sup = |port: &str| format!("---\ntype: PartDef\nname: Sup\ndomain: software\nfeatures:\n  - {port}\n---\n\nSup.\n");
    let rx = ("Ifc/TripRx.md".to_string(), "---\ntype: PortDef\nname: TripRx\nconjugates: Ifc::TripApi\n---\n\nRx.\n".to_string());
    for (port, provides) in [
        ("{name: api, type: Port, direction: in, typedBy: Ifc::TripApi}", true),
        ("{name: api, type: Port, direction: out, typedBy: Ifc::TripApi, isConjugated: true}", false),
        ("{name: api, type: Port, typedBy: Ifc::TripRx}", false),
        ("{name: api, type: Port, typedBy: Ifc::TripRx, isConjugated: true}", true),
        ("{name: api, type: Port, typedBy: \"~Ifc::TripRx\"}", true),
    ] {
        let mut files = ops_files("SendAction");
        files[1].1 = sup(port);
        let mut all: Vec<(&str, &str)> = refs(&files);
        all.push((rx.0.as_str(), rx.1.as_str()));
        let els = model(&format!("{TRIP_PORT}performs:\n  - Beh::Ask\n"), &all, &with_via("operations"));
        let e = evaluated(&els, "E660");
        assert_eq!(e.len(), usize::from(provides), "{port}: {:?}", validate(&els).findings);
    }
}

#[test]
fn calling_an_operation_one_provides_oneself_is_no_edge() {
    let files = [
        ("Ifc/TripApi.md", "---\ntype: PortDef\nname: TripApi\noperations:\n  - {name: requestTrip, isAsync: true}\n---\n\nApi.\n"),
        ("Beh/Ask.md", "---\ntype: ActionDef\nname: Ask\nsubActions:\n  - {name: ask, kind: SendAction, operation: Ifc::TripApi::requestTrip}\n---\n\nAsk.\n"),
        ("Hw/Trip/Comparator.md", "---\ntype: PartDef\nname: Comparator\ndomain: hardware\nfeatures:\n  - {name: api, type: Port, typedBy: Ifc::TripApi}\n---\n\nC.\n"),
    ];
    let rule = "kind: max-depth\nfrom: {tag: trip}\nmaxDepth: 0\nvia: [operations]\n";
    let els = model("features:\n  - {name: api, type: Port, typedBy: Ifc::TripApi}\nperforms:\n  - Beh::Ask\n", &files, rule);
    assert!(evaluated(&els, "E663").is_empty(), "{:?}", validate(&els).findings);
}

// ── via ────────────────────────────────────────────────────────────────────

#[test]
fn an_unknown_via_lists_all_five_sources() {
    let els = model("", &[], &with_via("performs, telepathy"));
    let e = codes(&els, "E662");
    assert_eq!(e.len(), 1, "{e:?}");
    for s in ["connections", "typedBy", "allocations", "performs", "operations"] {
        assert!(e[0].1.contains(s), "{s} missing: {e:?}");
    }
    let els = model("", &[], &with_via("connections, typedBy, allocations, performs, operations"));
    assert!(codes(&els, "E662").is_empty(), "{:?}", validate(&els).findings);
}
