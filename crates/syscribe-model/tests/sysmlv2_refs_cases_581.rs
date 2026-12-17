//! GH #581 part 2 (`REQ-TRS-SYSMLV2-113`), the owner's decisions: a kindless `ref` usage is an
//! `Attribute` with `isReference: true` (Q1); a case body's action flow is the case's `subActions:`/
//! `controlNodes:`/`successionConnections:` (Q2); `require`/`assume constraint { … }` in a requirement
//! body is a `requires:`/`assume:` entry, anonymous when the member is (Q3). Each mapped shape is
//! ingested, exported with `export-sysml` and ingested again: the same elements with the same
//! frontmatter and no `W541`/`W543`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-sysmlv2-581b-test-{}-{}",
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

fn fm<'a>(els: &'a [RawElement], q: &str) -> serde_yaml::Value {
    serde_yaml::to_value(&find(els, q).frontmatter).unwrap()
}

fn get<'a>(v: &'a serde_yaml::Value, k: &str) -> Option<&'a serde_yaml::Value> {
    v.as_mapping().and_then(|m| m.get(serde_yaml::Value::String(k.into())))
}

fn yaml(text: &str) -> serde_yaml::Value {
    serde_yaml::from_str(text).unwrap()
}

/// `sysml` loads without `W541` and its `W543` counts `kind` exactly `n` times.
fn assert_counted(sysml: &str, kind: &str, n: usize) {
    let els = load(sysml);
    assert!(findings(&els, "W541").is_empty(), "{:?}", findings(&els, "W541"));
    let counts = unmapped(&els);
    assert_eq!(counts.get(kind).copied(), Some(n), "{counts:?}");
}

fn export_text(sysml: &str) -> String {
    export_sysml(&load(sysml), Some("S")).unwrap().text
}

// ── Q1: kindless `ref` usages ──────────────────────────────────────────────

#[test]
fn a_named_ref_in_a_part_def_is_a_reference_attribute() {
    let els = assert_round_trips(
        "package P { part def B; part def A { ref z : ScalarValues::Integer; ref b : B [0..2]; ref n = 3; } }",
    );
    assert_eq!(ty(&els, "S::P::A::z"), ElementType::Attribute);
    let z = fm(&els, "S::P::A::z");
    assert_eq!(get(&z, "isReference"), Some(&serde_yaml::Value::Bool(true)));
    assert_eq!(get(&z, "typedBy").and_then(|v| v.as_str()), Some("ScalarValues::Integer"));
    assert_eq!(get(&fm(&els, "S::P::A::b"), "multiplicity").and_then(|v| v.as_str()), Some("0..2"));
    assert_eq!(get(&fm(&els, "S::P::A::n"), "value"), Some(&yaml("3")));
}

#[test]
fn a_ref_redefinition_with_subsetting_is_a_reference_attribute() {
    let els = assert_round_trips(
        "package P { part def B; part def A { ref b : B [*]; ref z : B; } part def C :> A { ref redefines z subsets b; } }",
    );
    let z = fm(&els, "S::P::C::z");
    assert_eq!(get(&z, "redefines").and_then(|v| v.as_str()), Some("z"));
    assert_eq!(get(&z, "subsets"), Some(&yaml("[b]")));
}

#[test]
fn directed_refs_in_a_port_def_and_port_usage_keep_their_direction() {
    let els = assert_round_trips(
        "package P { part def M; port def PD { in ref publish : M; out ref deliver : M; } part s { port p : PD { in ref :>> publish; } } }",
    );
    assert_eq!(get(&fm(&els, "S::P::PD::publish"), "direction").and_then(|v| v.as_str()), Some("in"));
    assert_eq!(get(&fm(&els, "S::P::PD::deliver"), "direction").and_then(|v| v.as_str()), Some("out"));
    let p = fm(&els, "S::P::s::p::publish");
    assert_eq!(get(&p, "direction").and_then(|v| v.as_str()), Some("in"));
    assert_eq!(get(&p, "redefines").and_then(|v| v.as_str()), Some("publish"));
}

#[test]
fn a_ref_bound_to_a_feature_chain_keeps_the_chain_as_its_value() {
    let els = assert_round_trips(
        "package P { part def W { part lb [*]; } part def Ch { part w : W; } part v { part chs : Ch; ref lugBolts [24] = chs.w.lb; } }",
    );
    assert_eq!(get(&fm(&els, "S::P::v::lugBolts"), "value").and_then(|v| v.as_str()), Some("chs.w.lb"));
}

#[test]
fn a_refs_body_members_are_its_children() {
    let els = assert_round_trips("package P { part s { ref patient { doc /* the patient */ event occurrence therapyDelayed; } } }");
    assert_eq!(ty(&els, "S::P::s::patient::therapyDelayed"), ElementType::EventOccurrence);
    assert_eq!(find(&els, "S::P::s::patient").doc.trim(), "the patient");
}

#[test]
fn refs_in_flow_interface_connection_occurrence_view_state_and_requirement_bodies_are_reference_attributes() {
    let els = assert_round_trips(
        "package P {
           part def F { part p; }
           flow def FF { ref :>> payload : F; }
           interface def I { end a : F; end b : F; ref shaft : F; }
           part def H { part x : F; part y : F; interface i : I connect x to y { ref :>> shaft = x.p; } }
           connection def CD { end a : F; end b : F; ref r : F; }
           occurrence def OD { ref cap : F; }
           view def VD { ref r : F; }
           state def SD { ref r : F; }
           requirement def R { ref sys : F; }
         }",
    );
    for q in ["S::P::FF::payload", "S::P::I::shaft", "S::P::H::i::shaft", "S::P::CD::r", "S::P::OD::cap", "S::P::VD::r", "S::P::SD::r", "S::P::R::sys"] {
        assert_eq!(ty(&els, q), ElementType::Attribute, "{q}");
        assert_eq!(get(&fm(&els, q), "isReference"), Some(&serde_yaml::Value::Bool(true)), "{q}");
    }
    assert_eq!(get(&fm(&els, "S::P::H::i::shaft"), "value").and_then(|v| v.as_str()), Some("x.p"));
}

#[test]
fn a_ref_redefinition_in_a_case_body_is_a_reference_attribute() {
    let els = assert_round_trips("package P { use case def U { ref :>> start { doc /* precondition */ } } }");
    let s = fm(&els, "S::P::U::start");
    assert_eq!(get(&s, "redefines").and_then(|v| v.as_str()), Some("start"));
    assert_eq!(find(&els, "S::P::U::start").doc.trim(), "precondition");
}

#[test]
fn a_reference_attribute_exports_as_a_kindless_ref() {
    let text = export_text("package P { part def B; port def PD { in ref publish : B; } part def A { ref z : B; } }");
    assert!(text.contains("in ref publish : B;"), "{text}");
    assert!(text.contains("ref z : B;"), "{text}");
    assert!(!text.contains("ref attribute") && !text.contains("attribute z"), "{text}");
}

#[test]
fn a_reference_attribute_raises_no_schema_finding() {
    let els = load("package P { part def B; part def A { ref z : B; } }");
    let findings = validate(&els).findings;
    let bad: Vec<_> = findings.iter().filter(|f| f.code == "W047" || f.code.starts_with('E')).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn an_anonymous_ref_is_counted() {
    assert_counted("package P { part def X; part def A { ref : X; } }", "reference usage", 1);
}

#[test]
fn a_ref_with_a_kind_keyword_or_prefix_is_counted() {
    assert_counted("package P { part def X; occurrence def OD { derived ref d : X; } }", "reference usage", 1);
}

#[test]
fn a_ref_bound_to_a_bare_name_is_counted() {
    assert_counted("package P { part def X; part a { part q : X; ref r : X = q; } }", "reference value", 1);
}

// ── Q2: action flow in cases ───────────────────────────────────────────────

#[test]
fn first_start_then_actions_in_a_use_case_are_successions_to_its_child_actions() {
    let els = assert_round_trips(
        "package P { use case def T {
           action unlock [0..1];
           then action open;
           then action enter { action inner; }
           then done;
         } }",
    );
    for a in ["unlock", "open", "enter"] {
        assert_eq!(ty(&els, &format!("S::P::T::{a}")), ElementType::Action);
    }
    assert_eq!(
        get(&fm(&els, "S::P::T"), "successionConnections"),
        Some(&yaml("[{after: unlock, before: open}, {after: open, before: enter}, {after: enter, before: done}]"))
    );
}

#[test]
fn fork_and_join_in_a_use_case_are_its_control_nodes() {
    let els = assert_round_trips(
        "package P { use case def T {
           action d1; action d2; join j;
           first start;
           then fork f;
             then d1;
             then d2;
           first d1 then j;
           first d2 then j;
           first j then done;
         } }",
    );
    let t = fm(&els, "S::P::T");
    assert_eq!(get(&t, "controlNodes"), Some(&yaml("[{name: j, kind: JoinNode}, {name: f, kind: ForkNode}]")));
    // `then d1; then d2;` both leave from the fork: `then x;` declares no node of its own.
    assert_eq!(
        get(&t, "successionConnections"),
        Some(&yaml(
            "[{after: start, before: f}, {after: f, before: d1}, {after: f, before: d2}, {after: d1, before: j}, {after: d2, before: j}, {after: j, before: done}]"
        ))
    );
    let v = validate(&els);
    let e116: Vec<_> = v.findings.iter().filter(|f| f.code == "E116").collect();
    assert!(e116.is_empty(), "{e116:?}");
}

#[test]
fn then_use_case_is_a_child_use_case_and_a_succession() {
    let els = assert_round_trips("package P { use case uc { first start; then use case u1 { subject; } then done; } }");
    assert_eq!(ty(&els, "S::P::uc::u1"), ElementType::UseCase);
    assert_eq!(
        get(&fm(&els, "S::P::uc"), "successionConnections"),
        Some(&yaml("[{after: start, before: u1}, {after: u1, before: done}]"))
    );
}

#[test]
fn a_for_loop_and_assignment_in_an_analysis_are_its_sub_actions() {
    let els = assert_round_trips(
        "package P { analysis def A {
           attribute x : ScalarValues::Real;
           action a1;
           for i in 1..3 { assign x := x + i; }
           then action a2;
         } }",
    );
    let a = fm(&els, "S::P::A");
    let subs = get(&a, "subActions").unwrap();
    assert_eq!(get(&subs[0], "kind").and_then(|v| v.as_str()), Some("LoopAction"));
    assert_eq!(get(&a, "successionConnections"), Some(&yaml("[{after: for_1, before: a2}]")));
}

#[test]
fn a_verification_case_flow_round_trips() {
    let els = assert_round_trips(
        "package P { verification def V {
           subject v : ScalarValues::Real;
           action weigh;
           then action evaluate;
         } }",
    );
    assert_eq!(get(&fm(&els, "S::P::V"), "successionConnections"), Some(&yaml("[{after: weigh, before: evaluate}]")));
}

#[test]
fn a_cases_action_flow_is_exported_before_its_children() {
    let text = export_text("package P { use case def T { action a; then action b; } }");
    let flow = text.find("first a then b;").unwrap_or_else(|| panic!("{text}"));
    let child = text.find("action a;").unwrap_or_else(|| panic!("{text}"));
    assert!(flow < child, "{text}");
}

#[test]
fn first_start_then_an_action_in_an_action_def_is_a_step_and_a_succession() {
    // `first start;` names the node the next `then` leaves from: the step and its edge were lost.
    let els = assert_round_trips("package P { action def A { first start; then action a; then done; } }");
    let a = fm(&els, "S::P::A");
    assert_eq!(get(&a, "subActions"), Some(&yaml("[{name: a, kind: PerformAction}]")));
    assert_eq!(get(&a, "successionConnections"), Some(&yaml("[{after: start, before: a}, {after: a, before: done}]")));
}

#[test]
fn a_then_include_after_a_step_is_counted() {
    assert_counted("package P { use case def X; use case def U { first start; then include X; then done; } }", "case action member", 2);
}

// ── Q3: require/assume constraints ─────────────────────────────────────────

#[test]
fn require_and_assume_constraints_are_requires_and_assume_entries() {
    let els = assert_round_trips(
        "package P {
           constraint def Limit { in x : ScalarValues::Real; x < 5 }
           requirement def R {
             attribute mass : ScalarValues::Real;
             require constraint { mass <= 2000 }
             assume constraint fuel { mass > 0 }
             require constraint : Limit;
             require constraint lim : Limit;
           }
           requirement r : R { assume constraint { mass == 1 } }
         }",
    );
    let r = fm(&els, "S::P::R");
    assert_eq!(
        get(&r, "requires"),
        Some(&yaml("[{expression: mass <= 2000}, {typedBy: Limit}, {name: lim, typedBy: Limit}]"))
    );
    assert_eq!(get(&r, "assume"), Some(&yaml("[{name: fuel, expression: mass > 0}]")));
    assert_eq!(get(&fm(&els, "S::P::r"), "assume"), Some(&yaml("[{expression: mass == 1}]")));
}

#[test]
fn an_anonymous_entry_exports_anonymously() {
    let text = export_text("package P { requirement def R { attribute m : ScalarValues::Real; require constraint { m > 0 } assume constraint { m < 9 } } }");
    assert!(text.contains("require constraint { m > 0 }"), "{text}");
    assert!(text.contains("assume constraint { m < 9 }"), "{text}");
    assert!(!text.contains("require1") && !text.contains("assume1"), "{text}");
}

#[test]
fn a_require_constraint_in_a_concern_stays_counted() {
    // `REQ-TRS-SYSMLV2-023` keeps `requires:`/`assume:` off an ingested concern.
    assert_counted("package P { concern def C { require constraint { true } } }", "require constraint", 1);
}
