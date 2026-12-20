//! GH #577 (`REQ-TRS-SYSMLV2-110`): constructs `sysml-v2-parser` 0.62 parses that the reader
//! counted in `W543`, or dropped without a count. Each mapped construct is read into its Syscribe
//! target and `export-sysml` writes it back so that it reads back the same; each construct with no
//! target is counted under its own `W543` kind.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-sysmlv2-577-test-{}-{}",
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
fn usages_in_a_state_body_are_the_states_children() {
    let els = assert_round_trips(
        "package P { part def X; port def Q; requirement def R;
           state def SD {
             part p : X; attribute a : X; item i : X; port pt : Q; action act;
             in attribute ia : X; constraint c { true } requirement rq : R; occurrence o : X;
             entry; then s1;
             state s1;
           }
           state su : SD { part q : X; }
         }",
    );
    for (q, t) in [
        ("p", ElementType::Part),
        ("a", ElementType::Attribute),
        ("i", ElementType::Item),
        ("pt", ElementType::Port),
        ("act", ElementType::Action),
        ("ia", ElementType::Attribute),
        ("c", ElementType::Constraint),
        ("rq", ElementType::Requirement),
        ("o", ElementType::Occurrence),
    ] {
        assert_eq!(ty(&els, &format!("S::P::SD::{q}")), t, "{q}");
    }
    assert_eq!(find(&els, "S::P::SD::ia").frontmatter.direction.as_deref(), Some("in"));
    assert_eq!(ty(&els, "S::P::su::q"), ElementType::Part);
    assert!(unmapped(&els).is_empty(), "{:?}", unmapped(&els));
}

#[test]
fn a_package_in_an_element_body_is_its_child_package() {
    let els = assert_round_trips(
        "package P { requirement def R;
           action def A { package QA { part def Z1; } }
           part def PD { package QP { part def Z2; } }
           part pu { package QU { part def Z3; } }
           state def SD { package QS { part def Z4; } }
           occurrence def OD { package QO { part def Z5; } }
           requirement def RD { package QR { part def Z6; } }
         }",
    );
    for (pkg, owner) in [("QA", "A"), ("QP", "PD"), ("QU", "pu"), ("QS", "SD"), ("QO", "OD"), ("QR", "RD")] {
        assert_eq!(ty(&els, &format!("S::P::{owner}::{pkg}")), ElementType::Package, "{pkg}");
    }
    assert_eq!(ty(&els, "S::P::A::QA::Z1"), ElementType::PartDef);
    assert!(unmapped(&els).is_empty(), "{:?}", unmapped(&els));
}

#[test]
fn a_satisfy_in_a_nested_package_is_lifted() {
    let els = load("package P { requirement def R; part def PD { package Q { part def W; satisfy R by W; } } }");
    let sat = find(&els, "S::P::PD::Q::W").frontmatter.satisfies.clone().unwrap_or_default();
    assert_eq!(sat, vec!["R".to_string()]);
    assert!(unmapped(&els).is_empty(), "{:?}", unmapped(&els));
}

#[test]
fn behavioural_and_case_variants_are_variant_usages() {
    let els = assert_round_trips(
        "package P { action def A; requirement def R; state def SD; use case def U;
           variation part def Choice {
             variant action va : A; variant requirement vr : R; variant state vs : SD;
             variant constraint vc { true } variant use case vu : U;
           }
         }",
    );
    for (q, t) in [
        ("va", ElementType::Action),
        ("vr", ElementType::Requirement),
        ("vs", ElementType::State),
        ("vc", ElementType::Constraint),
        ("vu", ElementType::UseCase),
    ] {
        let e = find(&els, &format!("S::P::Choice::{q}"));
        assert_eq!(e.frontmatter.element_type, Some(t), "{q}");
        assert_eq!(e.frontmatter.is_variant, Some(true), "{q}");
        assert_eq!(e.frontmatter.variant_of.as_deref(), Some("S::P::Choice"), "{q}");
    }
}

#[test]
fn a_named_loop_node_keeps_its_name() {
    let els = assert_round_trips(
        "package P { action def L {
           action n while true { action s; }
           action m loop { action t; } until false;
           action k for i in (1, 2) { action u; }
         } }",
    );
    let subs = serde_yaml::to_string(&find(&els, "S::P::L").frontmatter.sub_actions).unwrap();
    for n in ["n", "m", "k"] {
        assert!(subs.contains(&format!("name: {n}\n")), "{subs}");
    }
    assert!(!subs.contains("while_1") && !subs.contains("loop_1") && !subs.contains("for_1"), "{subs}");
}

#[test]
fn usages_in_a_case_body_are_the_cases_children() {
    let els = assert_round_trips(
        "package P { part def X; requirement def R;
           analysis def AC {
             in attribute speed : X; calc c { 1 } action step1; attribute m : X; part pp : X;
             attribute def AD; requirement rq : R;
           }
           use case def UC { action talk; }
           verification def VC { action collect; }
         }",
    );
    for (q, t) in [
        ("AC::speed", ElementType::Attribute),
        ("AC::c", ElementType::Calculation),
        ("AC::step1", ElementType::Action),
        ("AC::m", ElementType::Attribute),
        ("AC::pp", ElementType::Part),
        ("AC::AD", ElementType::AttributeDef),
        ("AC::rq", ElementType::Requirement),
        ("UC::talk", ElementType::Action),
        ("VC::collect", ElementType::Action),
    ] {
        assert_eq!(ty(&els, &format!("S::P::{q}")), t, "{q}");
    }
}

#[test]
fn ports_features_and_performs_in_an_occurrence_body_are_read() {
    let els = assert_round_trips(
        "package P { part def X; port def Q; action def A;
           occurrence def OD { port p : Q; perform action run : A; attribute a : X; part q : X; }
           occurrence o : OD { port p2 : Q; perform action run2 : A; }
         }",
    );
    assert_eq!(ty(&els, "S::P::OD::p"), ElementType::Port);
    assert_eq!(ty(&els, "S::P::OD::a"), ElementType::Attribute);
    assert_eq!(ty(&els, "S::P::OD::q"), ElementType::Part);
    assert_eq!(ty(&els, "S::P::o::p2"), ElementType::Port);
    let performs = serde_yaml::to_string(&find(&els, "S::P::OD").frontmatter.performs).unwrap();
    assert!(performs.contains("name: run") && performs.contains("typedBy: A"), "{performs}");
    let performs = serde_yaml::to_string(&find(&els, "S::P::o").frontmatter.performs).unwrap();
    assert!(performs.contains("name: run2"), "{performs}");
}

#[test]
fn a_keyword_less_feature_in_an_occurrence_body_is_read() {
    // `in cap : Real;` is a keyword-less (default reference) usage, which 0.62 reads in an
    // occurrence body; it is a directed attribute, as in a part body.
    let els = assert_round_trips("package P { occurrence def OD { in cap : Real; } }");
    let cap = find(&els, "S::P::OD::cap");
    assert_eq!(cap.frontmatter.element_type, Some(ElementType::Attribute));
    assert_eq!(cap.frontmatter.direction.as_deref(), Some("in"));
}

#[test]
fn an_anonymous_ref_in_an_occurrence_body_is_counted() {
    // GH #581 (`REQ-TRS-SYSMLV2-113`): a named kindless `ref` is an `isReference` attribute
    // (`sysmlv2_refs_cases_581.rs`); one with no name and no redefinition declares no element.
    assert_counted("package P { part def X; occurrence def OD { ref : X; } }", "reference usage", 1);
}

#[test]
fn connection_def_ends_and_connection_usage_members_are_read() {
    let els = assert_round_trips(
        "package P { part def X;
           connection def CD { end a : X; end b : X; part inner : X; }
           part def Host { part a1 : X; part b1 : X; connection c : CD connect a1 to b1 { part cp : X; } }
         }",
    );
    let ends = serde_yaml::to_string(&find(&els, "S::P::CD").frontmatter.ends).unwrap();
    assert!(ends.contains("name: a") && ends.contains("name: b"), "{ends}");
    assert_eq!(ty(&els, "S::P::CD::inner"), ElementType::Part);
    assert_eq!(ty(&els, "S::P::Host::c::cp"), ElementType::Part);
}

#[test]
fn a_view_or_rendering_in_a_view_body_is_its_child() {
    let els = assert_round_trips(
        "package P { view def VD; rendering def RD;
           view v : VD { view inner : VD; rendering r : RD; }
         }",
    );
    assert_eq!(ty(&els, "S::P::v::inner"), ElementType::View);
    assert_eq!(ty(&els, "S::P::v::r"), ElementType::Rendering);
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
fn a_usage_in_a_sub_state_is_counted() {
    assert_counted("package P { part def X; state def SD { state s1 { part q : X; attribute a : X; } } }", "sub-state member", 2);
}

#[test]
fn a_succession_in_a_state_body_is_counted() {
    assert_counted(
        "package P { state def SD { state a; state b; succession s first a then b; } }",
        "succession",
        1,
    );
}

#[test]
fn an_anonymous_ref_in_a_state_body_is_counted() {
    assert_counted("package P { part def X; state def SD { ref : X; } }", "reference usage", 1);
}

#[test]
fn a_variant_perform_is_counted() {
    assert_counted("package P { action x; variation part def V { variant perform x; } }", "variant perform", 1);
}

/// GH #613: a bare `variant a;` naming a sibling usage of the variation marks that usage
/// `isVariant: true` with `variantOf:` the variation, wherever the sibling is declared; nothing is
/// counted, and `export-sysml` writes it back as a typed variant that reads back the same.
#[test]
fn a_bare_variant_reference_marks_its_sibling() {
    for sysml in [
        "package P { part def X; variation part def V { part a : X; variant a; } }",
        "package P { part def X; variation part def V { variant a; part a : X; } }",
    ] {
        let els = assert_round_trips(sysml);
        let a = find(&els, "S::P::V::a");
        assert_eq!(a.frontmatter.element_type, Some(ElementType::Part), "{sysml}");
        assert_eq!(a.frontmatter.is_variant, Some(true), "{sysml}");
        assert_eq!(a.frontmatter.variant_of.as_deref(), Some("S::P::V"), "{sysml}");
        assert_eq!(els.iter().filter(|e| e.qualified_name == "S::P::V::a").count(), 1, "{sysml}");
    }
}

/// GH #613: a bare `variant` naming nothing declared in the variation is still counted.
#[test]
fn a_dangling_bare_variant_reference_is_counted() {
    assert_counted("package P { part def X; variation part def V { part a : X; variant b; } }", "variant reference", 1);
}

/// GH #613: the body of a bare `variant a { ... }` is counted; the sibling is still marked.
#[test]
fn the_body_of_a_bare_variant_reference_is_counted() {
    let sysml = "package P { part def X; variation part def V { part a : X; variant a { attribute b : X; } } }";
    assert_counted(sysml, "variant reference body", 1);
    let els = load(sysml);
    assert_eq!(find(&els, "S::P::V::a").frontmatter.is_variant, Some(true));
}

#[test]
fn a_references_clause_on_a_step_declaration_is_counted() {
    assert_counted("package P { action def A { action x; action q references x; } }", "reference subsetting", 1);
}

#[test]
fn a_references_clause_on_a_loop_node_declaration_is_counted() {
    assert_counted("package P { action def A { action x; action n references x while true { } } }", "reference subsetting", 1);
}

#[test]
fn an_allocation_end_name_is_counted() {
    let els = load("package P { part a; part b; allocation al allocate logical ::> a to physical ::> b; }");
    assert_eq!(unmapped(&els).get("allocation end name").copied(), Some(2), "{:?}", unmapped(&els));
    let al = find(&els, "S::P::al");
    assert_eq!(al.frontmatter.allocated_from.as_deref(), Some(&["S::P::a".to_string()][..]));
}

#[test]
fn the_ends_of_an_n_ary_allocate_are_counted() {
    assert_counted("package P { part a; part b; part c; allocation al allocate (a, b, c); }", "n-ary allocation end", 3);
}

#[test]
fn a_then_with_no_source_in_a_case_body_is_counted() {
    // GH #581 (`REQ-TRS-SYSMLV2-113`): a case's action flow is its `successionConnections:`
    // (`sysmlv2_refs_cases_581.rs`); a `then` with nothing before it has no source to connect from.
    assert_counted("package P { analysis def AC { then s2; action s2; } }", "case action member", 1);
}

#[test]
fn a_result_expression_of_a_case_is_counted() {
    assert_counted("package P { analysis def AC { attribute m : Real; m * 2 } }", "case result expression", 1);
}

#[test]
fn an_anonymous_constraint_in_a_constraint_body_is_counted() {
    // GH #581: a feature of a constraint body is its child (`sysmlv2_read_gaps_581.rs`); an anonymous
    // nested constraint declares no element and stays counted.
    assert_counted("package P { constraint def C { attribute a : Real; constraint { a > 1 } a > 0 } }", "constraint body member", 1);
}

#[test]
fn a_member_of_a_flow_definition_body_is_counted() {
    assert_counted("package P { flow def F { attribute a : Real; } }", "occurrence body member", 1);
}

#[test]
fn an_end_of_an_allocation_definition_is_counted() {
    assert_counted("package P { part def L; part def Ph; allocation def AD { end l : L; end p : Ph; } }", "end feature", 2);
}

#[test]
fn an_anonymous_ref_in_a_connection_def_body_is_counted() {
    assert_counted("package P { part def X; connection def CD { end a : X; end b : X; ref : X; } }", "reference usage", 1);
}

#[test]
fn an_anonymous_ref_in_a_view_body_is_counted() {
    assert_counted("package P { part def X; view def VD { ref : X; } }", "reference usage", 1);
}
