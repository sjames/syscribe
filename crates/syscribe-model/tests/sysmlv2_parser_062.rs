//! Constructs `sysml-v2-parser` 0.62 reads that 0.57 rejected or represented differently. Each is
//! either read into the same Syscribe construct the older form produced, or counted into `W543`;
//! none is dropped silently.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_yaml::Value;
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-sysmlv2-parser-062-test-{}-{}",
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

fn yaml(v: &impl serde::Serialize) -> String {
    serde_yaml::to_string(v).unwrap()
}

#[test]
fn a_named_terminate_node_keeps_its_name() {
    let els = load("package P { action def M { first start; then stop; action stop terminate; } }");
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    let m = find(&els, "S::P::M");
    let subs = yaml(&m.frontmatter);
    assert!(subs.contains("name: stop") && subs.contains("kind: TerminateAction"), "{subs}");
    assert!(!subs.contains("terminate_1"), "{subs}");
}

#[test]
fn metadata_def_ref_and_keyword_less_members_are_features() {
    let els = load("package P { metadata def Classified { status : Status; ref level : Level; attribute a : A; } }");
    let m = find(&els, "S::P::Classified");
    assert_eq!(m.frontmatter.element_type, Some(ElementType::MetadataDef));
    let f = yaml(&m.frontmatter.features);
    for (n, t) in [("status", "Status"), ("level", "Level"), ("a", "A")] {
        assert!(f.contains(&format!("name: {n}")) && f.contains(&format!("typedBy: {t}")), "{f}");
    }
}

/// Counted in `W543` until GH #580 (`REQ-TRS-SYSMLV2-111`); since then the usage's own
/// `references:`/`crosses:` fields, so nothing is dropped and nothing is counted.
#[test]
fn references_and_crosses_clauses_are_read_not_dropped() {
    let els = load("package P { part def A { part q; part p references q; part r crosses q; } }");
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    assert_eq!(find(&els, "S::P::A::p").frontmatter.references.as_deref(), Some(&["q".to_string()][..]));
    assert_eq!(find(&els, "S::P::A::r").frontmatter.crosses.as_deref(), Some(&["q".to_string()][..]));
    let w = codes(&els, "W543").join("\n");
    assert!(!w.contains("subsetting"), "{w}");
}

#[test]
fn an_n_ary_connect_statement_keeps_every_end() {
    let els = load("package P { part def A { part a; part b; part c; connect (a, b, c); } }");
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    let conns = yaml(&find(&els, "S::P::A").frontmatter);
    for end in ["a", "b", "c"] {
        assert!(conns.contains(&format!("binds: S::P::A::{end}\n")), "{conns}");
    }
}

/// GH #577 (`REQ-TRS-SYSMLV2-110`): read since then as the action's child package (it was counted
/// in `W543` before).
#[test]
fn a_package_nested_in_an_action_def_is_its_child_package() {
    let els = load("package P { action def M { package Inner { part def Z; } } }");
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    assert_eq!(find(&els, "S::P::M::Inner").frontmatter.element_type, Some(ElementType::Package));
    assert_eq!(find(&els, "S::P::M::Inner::Z").frontmatter.element_type, Some(ElementType::PartDef));
    assert!(codes(&els, "W543").is_empty(), "{:?}", codes(&els, "W543"));
}

#[test]
fn an_explicit_return_expression_is_the_calc_body() {
    let els = load("package P { calc def C { in x : Real; return x * 2; } }");
    let c = find(&els, "S::P::C");
    let fm = yaml(&c.frontmatter);
    assert!(fm.contains("x * 2"), "{fm}");
}

#[test]
fn a_perform_in_an_action_usage_body_is_a_sub_action() {
    let els = load("package P { action a; action m { perform a; } }");
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    let subs = yaml(&find(&els, "S::P::m").frontmatter);
    assert!(subs.contains("PerformAction"), "{subs}");
}

#[test]
fn a_part_in_an_interface_usage_body_is_read() {
    let els = load(
        "package P { port def Q; interface def I { end p1 : Q; end p2 : Q; } part def A { port x : Q; port y : Q; interface i : I connect x to y { part inner; } } }",
    );
    assert!(codes(&els, "W541").is_empty(), "{:?}", codes(&els, "W541"));
    assert_eq!(find(&els, "S::P::A::i::inner").frontmatter.element_type, Some(ElementType::Part));
}
