//! GH #581 (`REQ-TRS-SYSMLV2-112`): the members the reader counted in `W543`, or dropped without a
//! count, that have a Syscribe target `export-sysml` writes back: each is read into it and reads back
//! the same after export. The members of requirement, calc and action bodies with no target are
//! counted under their own kinds.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-sysmlv2-581-test-{}-{}",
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

/// `sysml` ingested as the body of the `sysmlSubmodel` package `anchor`.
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

fn findings(els: &[RawElement], code: &str) -> Vec<String> {
    els.iter()
        .flat_map(|e| e.derive_findings.iter())
        .filter(|(c, _, _)| c == code)
        .map(|(_, _, m)| m.clone())
        .collect()
}

fn find<'a>(els: &'a [RawElement], q: &str) -> &'a RawElement {
    els.iter().find(|e| e.qualified_name == q).unwrap_or_else(|| {
        let all: Vec<&str> = els.iter().map(|e| e.qualified_name.as_str()).collect();
        panic!("missing {q}; have {all:?}")
    })
}

fn ty(els: &[RawElement], q: &str) -> ElementType {
    find(els, q).frontmatter.element_type.clone().unwrap()
}

/// The `W543` kinds and counts of one file.
fn unmapped(els: &[RawElement]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for m in findings(els, "W543") {
        let list = m.rsplit("ingested: ").next().unwrap();
        for part in list.split(", ") {
            let (k, n) = part.rsplit_once(" x").unwrap();
            *out.entry(k.to_string()).or_insert(0) += n.parse::<usize>().unwrap();
        }
    }
    out
}

/// Every element under `S` as YAML frontmatter, keyed by qualified name.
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

/// Ingest `sysml`, export the ingested `S` subtree with `export-sysml`, ingest the export again under
/// another anchor, and require the same elements with the same frontmatter and no `W541`/`W543`.
fn assert_round_trips(sysml: &str) -> Vec<RawElement> {
    let first = load(sysml);
    assert!(findings(&first, "W541").is_empty(), "{:?}", findings(&first, "W541"));
    let out = export_sysml(&first, Some("S")).unwrap();
    assert!(!out.text.contains("dropped:") && !out.text.contains("not exported"), "{}", out.text);
    let back = load_as("Imp", &out.text);
    assert!(findings(&back, "W541").is_empty(), "{:?}\n{}", findings(&back, "W541"), out.text);
    assert_eq!(snapshot(&first, ""), snapshot(&back, "Imp::"), "{}", out.text);
    assert!(unmapped(&back).is_empty(), "{:?}\n{}", unmapped(&back), out.text);
    first
}

// ── Mapped ─────────────────────────────────────────────────────────────────

#[test]
fn features_and_nested_constraints_of_a_constraint_body_are_its_children() {
    let els = assert_round_trips(
        "package P { part def X;
           constraint def D { attribute w : ScalarValues::Real; w > 0 }
           constraint def C {
             attribute a : ScalarValues::Real;
             part p : X;
             b : ScalarValues::Real;
             constraint inner : D { attribute redefines w = 1; }
             a > b
           }
           constraint k : D { attribute extra : ScalarValues::Real; extra > 2 }
         }",
    );
    assert_eq!(ty(&els, "S::P::C::a"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::C::p"), ElementType::Part);
    assert_eq!(ty(&els, "S::P::C::b"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::C::inner"), ElementType::Constraint);
    assert_eq!(ty(&els, "S::P::C::inner::w"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::k::extra"), ElementType::Attribute);
    assert_eq!(find(&els, "S::P::C").frontmatter.expression.as_deref(), Some("a > b"));
}

#[test]
fn export_writes_a_constraints_children_before_its_expression() {
    let els = load("package P { constraint def C { attribute a : ScalarValues::Real; a > 0 } }");
    let text = export_sysml(&els, Some("S")).unwrap().text;
    let (attr, expr) = (text.find("attribute a").unwrap(), text.find("a > 0").unwrap());
    assert!(attr < expr, "{text}");
}

#[test]
fn a_named_assert_constraint_is_an_asserted_child_constraint() {
    let els = assert_round_trips(
        "package P {
           constraint def C { attribute m : ScalarValues::Real; m > 0 }
           part def H {
             attribute mass : ScalarValues::Real;
             assert constraint c1 : C;
             assert not constraint c2 { mass > 10 }
           }
           part h : H { assert constraint c3 { true } }
           state def SD { assert constraint c4 { true } }
           action def A { assert constraint c5 { true } }
           analysis def AN { assert constraint c6 { true } }
         }",
    );
    for q in ["H::c1", "H::c2", "h::c3", "SD::c4", "A::c5", "AN::c6"] {
        let e = find(&els, &format!("S::P::{q}"));
        assert_eq!(e.frontmatter.element_type, Some(ElementType::Constraint), "{q}");
        assert_eq!(e.frontmatter.is_asserted, Some(true), "{q}");
    }
    assert_eq!(find(&els, "S::P::H::c2").frontmatter.is_negated, Some(true));
    assert_eq!(find(&els, "S::P::H::c1").frontmatter.typed_by.as_ref().and_then(|v| v.as_str()).map(str::to_string), Some("C".to_string()));
}

#[test]
fn features_of_a_calc_body_are_its_children() {
    let els = assert_round_trips(
        "package P {
           calc def F { in x : ScalarValues::Real; attribute k : ScalarValues::Real; return r : ScalarValues::Real; x * k }
           calc g : F { attribute j : ScalarValues::Real; }
         }",
    );
    assert_eq!(ty(&els, "S::P::F::k"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::g::j"), ElementType::Attribute);
    assert_eq!(find(&els, "S::P::F").frontmatter.body.as_deref(), Some("x * k"));
}

#[test]
fn usages_in_a_requirement_body_are_its_children() {
    let els = assert_round_trips(
        "package P { part def X;
           requirement def R {
             attribute massReqd : ScalarValues::Real;
             requirement sub;
             part p : X;
             requirement def Inner;
           }
           requirement r : R { attribute :>> massReqd = 2000; requirement nested { attribute lim : ScalarValues::Real; } }
         }",
    );
    assert_eq!(ty(&els, "S::P::R::massReqd"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::R::sub"), ElementType::Requirement);
    assert_eq!(ty(&els, "S::P::R::p"), ElementType::Part);
    assert_eq!(ty(&els, "S::P::R::Inner"), ElementType::RequirementDef);
    assert_eq!(ty(&els, "S::P::r::massReqd"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::r::nested::lim"), ElementType::Attribute);
}

#[test]
fn non_step_members_of_an_action_body_are_its_children() {
    let els = assert_round_trips(
        "package P { calc def F; state def SD;
           action def A {
             attribute f : ScalarValues::Boolean;
             calc c : F;
             state s : SD;
             occurrence o;
             action def Nested;
           }
           action a : A { attribute g : ScalarValues::Boolean; calc d : F; }
         }",
    );
    assert_eq!(ty(&els, "S::P::A::f"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::A::c"), ElementType::Calculation);
    assert_eq!(ty(&els, "S::P::A::s"), ElementType::State);
    assert_eq!(ty(&els, "S::P::A::o"), ElementType::Occurrence);
    assert_eq!(ty(&els, "S::P::A::Nested"), ElementType::ActionDef);
    assert_eq!(ty(&els, "S::P::a::g"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::a::d"), ElementType::Calculation);
}

#[test]
fn a_definition_in_a_use_case_body_is_its_child() {
    let els = assert_round_trips("package P { use case def U { item def Signal; } use case u : U { item def Local; } }");
    assert_eq!(ty(&els, "S::P::U::Signal"), ElementType::ItemDef);
    assert_eq!(ty(&els, "S::P::u::Local"), ElementType::ItemDef);
}

#[test]
fn a_named_event_occurrence_in_a_port_body_is_its_child() {
    let els = assert_round_trips(
        "package P { port def PD;
           part def H { port p : PD { event occurrence sent; } }
         }",
    );
    assert_eq!(ty(&els, "S::P::H::p::sent"), ElementType::EventOccurrence);
}

#[test]
fn first_start_then_a_sub_state_marks_it_initial() {
    let els = assert_round_trips(
        "package P {
           state def SD { first start then off; state off; state on; transition first off then on; }
         }",
    );
    let subs = serde_yaml::to_string(&find(&els, "S::P::SD").frontmatter.sub_states).unwrap();
    assert!(subs.contains("name: off\n  isInitial: true") || subs.contains("isInitial: true\n  name: off"), "{subs}");
    assert!(unmapped(&els).is_empty(), "{:?}", unmapped(&els));
}

#[test]
fn a_keyword_less_package_member_is_an_attribute_of_the_package() {
    let els = assert_round_trips(
        "package P { attribute def T;
           t : T;
           u :> t;
         }",
    );
    assert_eq!(ty(&els, "S::P::t"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::u"), ElementType::Attribute);
    assert!(unmapped(&els).is_empty(), "{:?}", unmapped(&els));
}

#[test]
fn an_untyped_redefinition_exports_without_an_invented_type() {
    let els = assert_round_trips(
        "package P {
           part def A { attribute x : ScalarValues::Real; }
           part def B :> A { :>> x = 5; }
         }",
    );
    let text = export_sysml(&els, Some("S")).unwrap().text;
    assert!(!text.contains("ScalarValues::Integer"), "{text}");
    assert!(find(&els, "S::P::B::x").frontmatter.typed_by.is_none());
}

// ── Counted ────────────────────────────────────────────────────────────────

/// `sysml` loads without `W541` and its `W543` counts `kind` exactly `n` times.
fn assert_counted(sysml: &str, kind: &str, n: usize) {
    let els = load(sysml);
    assert!(findings(&els, "W541").is_empty(), "{:?}", findings(&els, "W541"));
    let counts = unmapped(&els);
    assert_eq!(counts.get(kind).copied(), Some(n), "{counts:?}");
}

#[test]
fn a_require_constraint_with_no_entry_form_is_counted() {
    // GH #581 (`REQ-TRS-SYSMLV2-113`): `require constraint { … }` is a `requires:` entry
    // (`sysmlv2_refs_cases_581.rs`); one with a doc, and the reference form `require c;`, have no
    // entry form and stay counted.
    assert_counted(
        "package P { requirement def C2; requirement def R { attribute m : ScalarValues::Real; require constraint { doc /* d */ m > 0 } require C2; } }",
        "require constraint",
        2,
    );
}

#[test]
fn a_frame_in_a_requirement_body_is_counted() {
    assert_counted("package P { concern def C; requirement def R { frame concern c : C; } }", "frame", 1);
}

#[test]
fn a_concern_in_a_requirement_body_is_counted() {
    assert_counted("package P { concern def C; requirement def R { concern c : C; } }", "concern", 1);
}

#[test]
fn a_variant_in_a_requirement_body_is_counted() {
    assert_counted("package P { requirement def R; variation requirement v : R { variant requirement r1; } }", "variant", 1);
}

#[test]
fn a_statement_in_a_calc_body_is_counted() {
    assert_counted("package P { action def A; calc def F { in x : ScalarValues::Real; perform action a : A; x } }", "calc action member", 1);
}

#[test]
fn a_bind_in_an_action_body_is_counted() {
    assert_counted("package P { action def A { in x : ScalarValues::Real; action b { in y : ScalarValues::Real; } bind b.y = x; } }", "bind", 1);
}

#[test]
fn a_variant_in_an_action_body_is_counted() {
    assert_counted("package P { variation action def A { variant action a1; variant action a2; } }", "variant", 2);
}

#[test]
fn an_anonymous_calc_in_an_action_body_is_counted() {
    assert_counted("package P { calc def F; action def A { calc : F; } }", "calc", 1);
}

#[test]
fn a_metadata_usage_in_an_action_body_is_counted() {
    assert_counted("package P { metadata def M; action def A { metadata M; } }", "action body metadata", 1);
}

#[test]
fn an_anonymous_assert_constraint_is_counted() {
    assert_counted("package P { part def H { attribute m : ScalarValues::Real; assert constraint { m > 0 } } }", "constraint member", 1);
}
