//! GH #580 (`REQ-TRS-SYSMLV2-111`): SysML v2 reference subsetting (`references X` / `::> X`) and
//! cross subsetting (`crosses X` / `=> X`) are the `references:` and `crosses:` fields of a usage.
//! Ingestion reads them into those fields (no `W543`), `export-sysml` writes them back with their own
//! keywords (never `:>`), and the native fields resolve like `subsets:` (`E112`), are `W047` on a
//! non-usage, and are structural graph edges.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::graph::{build_graph, EdgeKind};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-refcross-580-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn load_as(anchor: &str, sysml: &str) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, &format!("{anchor}/_index.md"), &format!("---\ntype: Package\nname: {anchor}\nsysmlSubmodel: true\n---\n"));
    write(&root, &format!("{anchor}/a.sysml"), sysml);
    walk_model(&root).unwrap()
}

fn load(sysml: &str) -> Vec<RawElement> {
    load_as("S", sysml)
}

fn derived(els: &[RawElement], code: &str) -> Vec<String> {
    els.iter().flat_map(|e| e.derive_findings.iter()).filter(|(c, _, _)| c == code).map(|(_, _, m)| m.clone()).collect()
}

fn find<'a>(els: &'a [RawElement], q: &str) -> &'a RawElement {
    els.iter().find(|e| e.qualified_name == q).unwrap_or_else(|| {
        let all: Vec<&str> = els.iter().map(|e| e.qualified_name.as_str()).collect();
        panic!("missing {q}; have {all:?}")
    })
}

fn unmapped(els: &[RawElement]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for m in derived(els, "W543") {
        let list = m.rsplit("ingested: ").next().unwrap();
        for part in list.split(", ") {
            let (k, n) = part.rsplit_once(" x").unwrap();
            *out.entry(k.to_string()).or_insert(0) += n.parse::<usize>().unwrap();
        }
    }
    out
}

fn snapshot(els: &[RawElement], prefix: &str) -> BTreeMap<String, String> {
    els.iter()
        .filter(|e| e.qualified_name.starts_with(&format!("{prefix}S::")))
        .map(|e| {
            let q = e.qualified_name.trim_start_matches(prefix).to_string();
            let fm = serde_yaml::to_string(&e.frontmatter).unwrap().replace(&format!("{prefix}S::"), "S::");
            (q, fm)
        })
        .collect()
}

/// Ingest, export, ingest the export under another anchor: the same elements and fields, no
/// `W541`/`W543`. Returns the first ingestion and the exported text.
fn round_trip(sysml: &str) -> (Vec<RawElement>, String) {
    let first = load(sysml);
    assert!(derived(&first, "W541").is_empty(), "{:?}", derived(&first, "W541"));
    assert!(unmapped(&first).is_empty(), "{:?}", unmapped(&first));
    let out = export_sysml(&first, Some("S")).unwrap();
    assert!(!out.text.contains("dropped:") && !out.text.contains("not exported"), "{}", out.text);
    let back = load_as("Imp", &out.text);
    assert!(derived(&back, "W541").is_empty(), "{:?}\n{}", derived(&back, "W541"), out.text);
    assert_eq!(snapshot(&first, ""), snapshot(&back, "Imp::"), "{}", out.text);
    assert!(unmapped(&back).is_empty(), "{:?}\n{}", unmapped(&back), out.text);
    (first, out.text)
}

fn refs(e: &RawElement) -> Vec<String> {
    e.frontmatter.references.clone().unwrap_or_default()
}

fn crosses(e: &RawElement) -> Vec<String> {
    e.frontmatter.crosses.clone().unwrap_or_default()
}

// ── Ingestion and export ───────────────────────────────────────────────────

#[test]
fn reference_subsetting_on_a_part_is_references() {
    let (els, text) = round_trip("package P { part def X; part a : X; part b : X references a; part c ::> a; }");
    assert_eq!(refs(find(&els, "S::P::b")), ["a"]);
    assert_eq!(refs(find(&els, "S::P::c")), ["a"]);
    assert!(find(&els, "S::P::b").frontmatter.subsets.is_none());
    assert!(text.contains("references a"), "{text}");
    assert!(!text.contains(":> a"), "written as subsetting: {text}");
}

#[test]
fn cross_subsetting_is_crosses() {
    let (els, text) = round_trip("package P { part def X; part a : X; part b : X crosses a; part c : X => a; }");
    assert_eq!(crosses(find(&els, "S::P::b")), ["a"]);
    assert_eq!(crosses(find(&els, "S::P::c")), ["a"]);
    assert!(text.contains("crosses a"), "{text}");
}

#[test]
fn the_clauses_map_on_every_usage_kind_that_is_an_element() {
    let (els, _) = round_trip(
        "package P { part def X; attribute def V; port def Q; item def I; occurrence def O;
           part a : X; attribute av : V; port ap : Q; item ai : I; occurrence ao : O;
           attribute v : V references av;
           port p : Q references ap;
           item i : I references ai;
           occurrence o : O references ao;
           part b : X references a crosses a;
         }",
    );
    assert_eq!(refs(find(&els, "S::P::v")), ["av"]);
    assert_eq!(refs(find(&els, "S::P::p")), ["ap"]);
    assert_eq!(refs(find(&els, "S::P::i")), ["ai"]);
    assert_eq!(refs(find(&els, "S::P::o")), ["ao"]);
    assert_eq!((refs(find(&els, "S::P::b")), crosses(find(&els, "S::P::b"))), (vec!["a".to_string()], vec!["a".to_string()]));
}

#[test]
fn a_references_clause_on_a_step_stays_counted() {
    // a `subActions:` entry has no slot for it
    let els = load("package P { action def A { action x; action q references x; } }");
    assert_eq!(unmapped(&els).get("reference subsetting").copied(), Some(1), "{:?}", unmapped(&els));
}

// ── Native format ──────────────────────────────────────────────────────────

fn native(files: &[(&str, &str)]) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for (rel, body) in files {
        write(&root, rel, body);
    }
    walk_model(&root).unwrap()
}

fn codes(els: &[RawElement], code: &str) -> Vec<String> {
    validate(els).findings.into_iter().filter(|f| f.code == code).map(|f| f.message).collect()
}

#[test]
fn native_references_and_crosses_resolve_like_subsets() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/a.md", "---\ntype: Part\nname: a\n---\n"),
        ("Sys/b.md", "---\ntype: Part\nname: b\nreferences: [Sys::a]\ncrosses: [Sys::a]\n---\n"),
        ("Sys/c.md", "---\ntype: Part\nname: c\nreferences: [Sys::nothing]\ncrosses: [Sys::nowhere]\n---\n"),
    ]);
    let e112 = codes(&els, "E112");
    assert_eq!(e112.len(), 2, "{e112:?}");
    assert!(e112.iter().any(|m| m.contains("references") && m.contains("Sys::nothing")), "{e112:?}");
    assert!(e112.iter().any(|m| m.contains("crosses") && m.contains("Sys::nowhere")), "{e112:?}");
    assert!(codes(&els, "W047").is_empty(), "{:?}", codes(&els, "W047"));
}

#[test]
fn native_references_on_a_definition_is_w047() {
    let els = native(&[
        ("D.md", "---\ntype: PartDef\nname: D\nreferences: [D]\ncrosses: [D]\n---\n"),
    ]);
    let w = codes(&els, "W047");
    assert!(w.iter().any(|m| m.contains("'references'")), "{w:?}");
    assert!(w.iter().any(|m| m.contains("'crosses'")), "{w:?}");
}

#[test]
fn native_references_and_crosses_are_graph_edges() {
    let els = native(&[
        ("a.md", "---\ntype: Part\nname: a\n---\n"),
        ("b.md", "---\ntype: Part\nname: b\nreferences: [a]\ncrosses: [a]\n---\n"),
    ]);
    let (g, idx) = build_graph(&els);
    let kinds: Vec<EdgeKind> = g.edges_connecting(idx["b"], idx["a"]).map(|e| *e.weight()).collect();
    assert!(kinds.contains(&EdgeKind::References), "{kinds:?}");
    assert!(kinds.contains(&EdgeKind::Crosses), "{kinds:?}");
}

#[test]
fn native_references_export_with_their_keywords() {
    let els = native(&[
        ("Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n"),
        ("Sys/a.md", "---\ntype: Part\nname: a\n---\n"),
        ("Sys/b.md", "---\ntype: Part\nname: b\nreferences: [Sys::a]\ncrosses: [Sys::a]\n---\n"),
    ]);
    let out = export_sysml(&els, Some("Sys")).unwrap();
    assert!(out.text.contains("part b references Sys::a crosses Sys::a;"), "{}", out.text);
    assert!(!out.text.contains("dropped:"), "{}", out.text);
}

#[test]
fn the_clauses_map_on_behavioural_and_other_usages() {
    let (els, _) = round_trip(
        "package P { action def AD; state def SD; requirement def RD; constraint def CD; calc def KD; enum def ED { enum a; }
           action x : AD; state s0 : SD; requirement r0 : RD; constraint c0 : CD; calc k0 : KD; enum e0 : ED;
           action y : AD references x;
           state s : SD references s0;
           requirement r : RD references r0;
           constraint c : CD references c0;
           calc k : KD references k0;
           enum e : ED references e0;
         }",
    );
    for (q, t) in [("y", "x"), ("s", "s0"), ("r", "r0"), ("c", "c0"), ("k", "k0"), ("e", "e0")] {
        assert_eq!(refs(find(&els, &format!("S::P::{q}"))), [t], "{q}");
    }
}

#[test]
fn the_clauses_map_on_connection_view_and_feature_usages() {
    let (els, _) = round_trip(
        "package P { part def X; connection def CD; view def VD; rendering def RnD; allocation def AlD;
           part a : X; part b : X;
           connection c0 : CD; view v0 : VD; rendering n0 : RnD; allocation l0 : AlD;
           connection c : CD references c0;
           view v : VD references v0;
           rendering n : RnD references n0;
           allocation l : AlD references l0;
           part def H { attribute m; size references m; }
         }",
    );
    for (q, t) in [("c", "c0"), ("v", "v0"), ("n", "n0"), ("l", "l0"), ("H::size", "m")] {
        assert_eq!(refs(find(&els, &format!("S::P::{q}"))), [t], "{q}");
    }
}

#[test]
fn a_feature_chain_target_is_checked_by_its_first_segment() {
    let els = load("package P { part def X { part a; } part x : X; part w references x.a; part v references y.a; }");
    let e112 = codes(&els, "E112");
    assert_eq!(e112.len(), 1, "{e112:?}");
    assert!(e112[0].contains("'y.a'"), "{e112:?}");
}
