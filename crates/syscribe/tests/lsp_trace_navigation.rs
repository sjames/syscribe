//! Integration tests for `syscribe lsp` trace navigation (GH #385).
//! Realises TC-TRS-LSP-042 (type hierarchy over `derivedFrom:`), TC-TRS-LSP-043 (call hierarchy over
//! `satisfies:`/`verifies:`), TC-TRS-LSP-044 (`documentLink`), TC-TRS-LSP-045 (`documentSymbol`),
//! TC-TRS-LSP-046 (`foldingRange`) and TC-TRS-LSP-047 (`workspace/symbol` kind and container).

mod common;
use common::*;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

// SymbolKind values (LSP 3.17).
const MODULE: u64 = 2;
const NAMESPACE: u64 = 3;
const CLASS: u64 = 5;
const METHOD: u64 = 6;
const FIELD: u64 = 8;
const ENUM: u64 = 10;
const INTERFACE: u64 = 11;
const STRING: u64 = 15;
const BOOLEAN: u64 = 17;
const ENUM_MEMBER: u64 = 22;
const EVENT: u64 = 24;

const CONF: &str = "CONF-FX-001";

/// The trace fixture, added to a copy of the shared fixture model (whose `CONF-FX-001` selects the
/// LoRa link, so `appliesWhen: Features::Link::Sat` is inactive in it).
fn model() -> PathBuf {
    let m = fixture_copy();
    let write = |rel: &str, text: &str| {
        let p = m.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    let mut toml = std::fs::read_to_string(m.join(".syscribe.toml")).unwrap();
    toml.push_str(
        "\n[linkTypes.partSat]\nextends = \"satisfies\"\n\n[linkTypes.refinesFrom]\nextends = \"derivedFrom\"\n\n[linkTypes.mentions]\ndescription = \"not a trace link\"\n",
    );
    std::fs::write(m.join(".syscribe.toml"), toml).unwrap();
    write(
        "Requirements/REQ-TR-001.md",
        "---\ntype: Requirement\nid: REQ-TR-001\nname: \"Top requirement\"\nstatus: draft\nreqDomain: software\nreqClass: stakeholder\n---\n\nThe system shall be traced.\n",
    );
    write(
        "Requirements/REQ-TR-002.md",
        "---\ntype: Requirement\nid: REQ-TR-002\nname: \"Middle requirement\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-TR-001]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe system shall:\n\n1. {#latency} respond within 10 ms;\n2. {#log} log each response.\n",
    );
    write(
        "Requirements/REQ-TR-003.md",
        "---\ntype: Requirement\nid: REQ-TR-003\nname: \"Leaf derived from REQ-TR-002\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-TR-002]\nbreakdownAdr: Decisions::ADR-FX-001\n---\n\nThe leaf shall refine REQ-TR-001 as `REQ-TR-002` says, through Parts::TraceUnit.\nIt cites REQ-TR-002#latency and REQ-TR-002 item 2, not REQ-NOPE-999 nor REQ-TR-002#nope.\n\n```text\nREQ-TR-001 in a code block is not a link\n```\n\n```gherkin\nScenario: REQ-TR-002 in a scenario is a link\n```\n",
    );
    write(
        "Requirements/REQ-TR-004.md",
        "---\ntype: Requirement\nid: REQ-TR-004\nname: \"Refines the top through a custom link\"\nstatus: draft\nreqDomain: software\nreqClass: system\nbreakdownAdr: Decisions::ADR-FX-001\nlinks:\n  refinesFrom: REQ-TR-001\n  mentions: REQ-TR-003\n---\n\nThe system shall be refined.\n",
    );
    write(
        "Requirements/REQ-TR-005.md",
        "---\ntype: Requirement\nid: REQ-TR-005\nname: \"Satellite child\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-TR-001]\nbreakdownAdr: Decisions::ADR-FX-001\nappliesWhen: Features::Link::Sat\n---\n\nThe satellite system shall be traced.\n",
    );
    write("Parts/TraceUnit.md", "---\ntype: PartDef\nname: TraceUnit\ndomain: software\nsatisfies:\n  - REQ-TR-003\n---\n\nThe unit.\n");
    write("Parts/TraceHelper.md", "---\ntype: PartDef\nname: TraceHelper\ndomain: software\nlinks:\n  partSat: REQ-TR-003\n---\n\nThe helper.\n");
    write(
        "Verification/TC-TR-001.md",
        "---\ntype: TestCase\nid: TC-TR-001\nname: \"Scenarios of the leaf\"\nstatus: active\ntestLevel: L2\nverifies:\n  - REQ-TR-003\n---\n\n## Scenarios\n\n```gherkin\nFeature: The leaf\n  Background:\n    Given the model\n\n  Scenario: first scenario\n    Then one\n\n  Rule: a rule\n    Scenario: second scenario\n      Then two\n\n  Scenario Outline: outline scenario\n    Then <n>\n    Examples:\n      | n |\n      | 3 |\n```\n\n## Notes\n\nNothing else.\n",
    );
    write(
        "Verification/TC-TR-002.md",
        "---\ntype: TestCase\nid: TC-TR-002\nname: \"Satellite test\"\nstatus: active\ntestLevel: L2\nappliesWhen: Features::Link::Sat\nverifies:\n  - REQ-TR-003\n  - REQ-TR-002\n---\n\n```gherkin\nFeature: Satellite\n  Scenario: only\n    Then ok\n```\n",
    );
    // A `supertype:` chain between definitions (GH #385 owner decision): Vehicle <- Car <- SportsCar,
    // a second subtype Truck, a relative supertype (Engine, resolved from its own package), a list
    // supertype, a PortDef, and a subtype gated off by CONF-FX-001.
    write("Types/Vehicle.md", "---\ntype: PartDef\nname: Vehicle\n---\n\nA vehicle.\n");
    write("Types/Car.md", "---\ntype: PartDef\nname: Car\nsupertype: Types::Vehicle\n---\n\nA car.\n");
    write("Types/Truck.md", "---\ntype: PartDef\nname: Truck\nsupertype: Types::Vehicle\n---\n\nA truck.\n");
    write("Types/SportsCar.md", "---\ntype: PartDef\nname: SportsCar\nsupertype: [Car, Types::Racer]\n---\n\nA sports car.\n");
    write("Types/Racer.md", "---\ntype: PartDef\nname: Racer\n---\n\nSomething that races.\n");
    write(
        "Types/SatCar.md",
        "---\ntype: PartDef\nname: SatCar\nsupertype: Types::Car\nappliesWhen: Features::Link::Sat\n---\n\nA car with a satellite link.\n",
    );
    write("Types/DataPort.md", "---\ntype: PortDef\nname: DataPort\n---\n\nA port.\n");
    write("Types/FastDataPort.md", "---\ntype: PortDef\nname: FastDataPort\nsupertype: Types::DataPort\n---\n\nA faster port.\n");
    write(
        "Behavior/Machine.md",
        "---\ntype: StateDef\nname: Machine\nsubStates:\n  - name: Idle\n    isInitial: true\n    transitions:\n      - target: Active\n  - name: Active\n    subStates:\n      - name: Running\n        isInitial: true\n    transitions:\n      - target: Idle\n---\n\nA machine.\n",
    );
    m
}

fn start(m: &Path) -> Lsp {
    let mut lsp = Lsp::start(m);
    lsp.initialize();
    lsp
}

fn start_with_configuration(m: &Path) -> Lsp {
    let mut lsp = Lsp::start(m);
    lsp.initialize_with_options(json!({ "configuration": CONF }));
    lsp
}

fn doc(path: &Path) -> Value {
    json!({ "uri": file_uri(path) })
}

fn at(path: &Path, line: u32, character: u32) -> Value {
    json!({ "textDocument": doc(path), "position": { "line": line, "character": character } })
}

/// The (line, character) of the first occurrence of `needle` in `path`, after `after` when given.
fn pos(path: &Path, needle: &str) -> (u32, u32) {
    let text = std::fs::read_to_string(path).unwrap();
    for (i, l) in text.lines().enumerate() {
        if let Some(c) = l.find(needle) {
            return (i as u32, c as u32);
        }
    }
    panic!("{needle} not in {}", path.display());
}

fn names(items: &Value) -> Vec<String> {
    items.as_array().unwrap_or_else(|| panic!("an array: {items}")).iter().map(|i| i["name"].as_str().unwrap().to_string()).collect()
}

fn prepare_type(lsp: &mut Lsp, path: &Path, line: u32, character: u32) -> Value {
    let r = lsp.custom_request("textDocument/prepareTypeHierarchy", at(path, line, character));
    let a = r.as_array().unwrap_or_else(|| panic!("one item: {r}"));
    assert_eq!(a.len(), 1, "{r}");
    a[0].clone()
}

fn prepare_call(lsp: &mut Lsp, path: &Path, line: u32, character: u32) -> Value {
    let r = lsp.custom_request("textDocument/prepareCallHierarchy", at(path, line, character));
    let a = r.as_array().unwrap_or_else(|| panic!("one item: {r}"));
    assert_eq!(a.len(), 1, "{r}");
    a[0].clone()
}

fn supertypes(lsp: &mut Lsp, item: &Value) -> Value {
    lsp.custom_request("typeHierarchy/supertypes", json!({ "item": item }))
}

fn subtypes(lsp: &mut Lsp, item: &Value) -> Value {
    lsp.custom_request("typeHierarchy/subtypes", json!({ "item": item }))
}

fn incoming(lsp: &mut Lsp, item: &Value) -> Value {
    lsp.custom_request("callHierarchy/incomingCalls", json!({ "item": item }))
}

fn outgoing(lsp: &mut Lsp, item: &Value) -> Value {
    lsp.custom_request("callHierarchy/outgoingCalls", json!({ "item": item }))
}

#[test]
fn initialize_advertises_the_navigation_capabilities() {
    let m = model();
    let mut lsp = Lsp::start(&m);
    let res = lsp.initialize();
    let caps = &res["capabilities"];
    for key in ["typeHierarchyProvider", "callHierarchyProvider", "documentSymbolProvider", "foldingRangeProvider"] {
        assert_eq!(caps[key], true, "{key}: {caps}");
    }
    assert!(caps["documentLinkProvider"].is_object(), "{caps}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-042: the type hierarchy walks derivedFrom ----------------------------------------

#[test]
fn the_type_hierarchy_of_a_leaf_requirement_returns_its_parent_chain() {
    let m = model();
    let leaf = m.join("Requirements/REQ-TR-003.md");
    let mut lsp = start(&m);
    let item = prepare_type(&mut lsp, &leaf, 0, 0);
    assert_eq!(item["name"], "REQ-TR-003", "{item}");
    assert_eq!(item["kind"], INTERFACE, "{item}");
    assert_eq!(item["uri"], file_uri(&leaf), "{item}");
    assert!(item["detail"].as_str().unwrap().contains("Leaf derived from"), "{item}");
    assert_eq!(item["data"]["qname"], "Requirements::REQ-TR-003", "{item}");

    let parents = supertypes(&mut lsp, &item);
    assert_eq!(names(&parents), ["REQ-TR-002"], "{parents}");
    let grand = supertypes(&mut lsp, &parents[0]);
    assert_eq!(names(&grand), ["REQ-TR-001"], "{grand}");
    let top = supertypes(&mut lsp, &grand[0]);
    assert_eq!(names(&top), Vec::<String>::new(), "the chain ends at the top: {top}");
    lsp.shutdown();
}

#[test]
fn subtypes_are_the_derived_children_including_a_custom_link_extending_derived_from() {
    let m = model();
    let top = m.join("Requirements/REQ-TR-001.md");
    let mut lsp = start(&m);
    let item = prepare_type(&mut lsp, &top, 1, 0);
    let children = subtypes(&mut lsp, &item);
    assert_eq!(names(&children), ["REQ-TR-002", "REQ-TR-004", "REQ-TR-005"], "{children}");
    let custom = &children[1];
    assert!(custom["detail"].as_str().unwrap().contains("via refinesFrom"), "{custom}");
    // A link type that extends nothing is not part of the trace.
    let leaf = prepare_type(&mut lsp, &m.join("Requirements/REQ-TR-003.md"), 0, 0);
    assert_eq!(names(&subtypes(&mut lsp, &leaf)), Vec::<String>::new());
    lsp.shutdown();
}

#[test]
fn prepare_on_a_reference_names_the_referenced_element() {
    let m = model();
    let leaf = m.join("Requirements/REQ-TR-003.md");
    let (line, ch) = pos(&leaf, "derivedFrom: [REQ-TR-002]");
    let mut lsp = start(&m);
    let item = prepare_type(&mut lsp, &leaf, line, ch + 16);
    assert_eq!(item["name"], "REQ-TR-002", "{item}");
    let outside = m.join("../not-in-the-model.md");
    std::fs::write(&outside, "plain text\n").unwrap();
    let r = lsp.custom_request("textDocument/prepareTypeHierarchy", at(&outside, 0, 0));
    assert!(r.is_null(), "no element, no item: {r}");
    lsp.shutdown();
}

#[test]
fn a_selected_configuration_hides_inactive_elements_from_the_type_hierarchy() {
    let m = model();
    let top = m.join("Requirements/REQ-TR-001.md");
    let mut lsp = start_with_configuration(&m);
    let item = prepare_type(&mut lsp, &top, 0, 0);
    assert_eq!(names(&subtypes(&mut lsp, &item)), ["REQ-TR-002", "REQ-TR-004"], "REQ-TR-005 is gated off in {CONF}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-042: the type hierarchy follows supertype between definitions (GH #385) ------------

#[test]
fn the_type_hierarchy_of_a_definition_follows_its_supertype_chain() {
    let m = model();
    let sports = m.join("Types/SportsCar.md");
    let mut lsp = start(&m);
    let item = prepare_type(&mut lsp, &sports, 0, 0);
    assert_eq!(item["name"], "SportsCar", "{item}");
    assert_eq!(item["kind"], CLASS, "{item}");
    // A list supertype, as written; `Car` is relative, resolved from the element's own package.
    let up = supertypes(&mut lsp, &item);
    assert_eq!(names(&up), ["Car", "Racer"], "{up}");
    let grand = supertypes(&mut lsp, &up[0]);
    assert_eq!(names(&grand), ["Vehicle"], "{grand}");
    assert_eq!(names(&supertypes(&mut lsp, &grand[0])), Vec::<String>::new(), "the chain ends at the root");
    // Subtypes are the definitions whose supertype names it, by name.
    let vehicle = prepare_type(&mut lsp, &m.join("Types/Vehicle.md"), 0, 0);
    assert_eq!(names(&subtypes(&mut lsp, &vehicle)), ["Car", "Truck"]);
    let car = prepare_type(&mut lsp, &m.join("Types/Car.md"), 0, 0);
    assert_eq!(names(&subtypes(&mut lsp, &car)), ["SatCar", "SportsCar"]);
    // Every definition kind whose supertype the resolver handles: a PortDef too, and the shared
    // fixture's Derived -> Base.
    let port = prepare_type(&mut lsp, &m.join("Types/FastDataPort.md"), 0, 0);
    assert_eq!(names(&supertypes(&mut lsp, &port)), ["DataPort"]);
    let base = prepare_type(&mut lsp, &m.join("Parts/Base.md"), 0, 0);
    assert_eq!(names(&subtypes(&mut lsp, &base)), ["Derived"]);
    // Prepared on a supertype reference, the item is the referenced definition.
    let car_file = m.join("Types/Car.md");
    let (line, ch) = pos(&car_file, "Types::Vehicle");
    assert_eq!(prepare_type(&mut lsp, &car_file, line, ch + 8)["name"], "Vehicle");
    // Requirements keep derivedFrom.
    let leaf = prepare_type(&mut lsp, &m.join("Requirements/REQ-TR-003.md"), 0, 0);
    assert_eq!(names(&supertypes(&mut lsp, &leaf)), ["REQ-TR-002"]);
    lsp.shutdown();
}

#[test]
fn a_selected_configuration_hides_inactive_subtypes_of_a_definition() {
    let m = model();
    let mut lsp = start_with_configuration(&m);
    let car = prepare_type(&mut lsp, &m.join("Types/Car.md"), 0, 0);
    assert_eq!(names(&subtypes(&mut lsp, &car)), ["SportsCar"], "SatCar is gated off in {CONF}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-043: the call hierarchy walks satisfies and verifies ---------------------------------

#[test]
fn incoming_calls_of_a_requirement_are_its_satisfiers_then_its_verifying_tests() {
    let m = model();
    let leaf = m.join("Requirements/REQ-TR-003.md");
    let mut lsp = start(&m);
    let item = prepare_call(&mut lsp, &leaf, 0, 0);
    assert_eq!(item["name"], "REQ-TR-003");
    let calls = incoming(&mut lsp, &item);
    let from: Vec<String> = calls.as_array().unwrap().iter().map(|c| c["from"]["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(from, ["TraceHelper", "TraceUnit", "TC-TR-001", "TC-TR-002"], "{calls}");
    let helper = &calls[0];
    assert!(helper["from"]["detail"].as_str().unwrap().contains("satisfies (via partSat)"), "{helper}");
    assert_eq!(helper["from"]["kind"], CLASS);
    let tc = &calls[2];
    assert!(tc["from"]["detail"].as_str().unwrap().starts_with("verifies"), "{tc}");
    assert_eq!(tc["from"]["kind"], METHOD);
    // fromRanges are the caller's lines naming the requirement.
    let tc_path = m.join("Verification/TC-TR-001.md");
    let (line, _) = pos(&tc_path, "  - REQ-TR-003");
    assert_eq!(tc["fromRanges"][0]["start"]["line"], line, "{tc}");
    assert_eq!(tc["from"]["uri"], file_uri(&tc_path));
    lsp.shutdown();
}

#[test]
fn outgoing_calls_of_a_test_are_the_requirements_it_verifies() {
    let m = model();
    let tc = m.join("Verification/TC-TR-002.md");
    let mut lsp = start(&m);
    let item = prepare_call(&mut lsp, &tc, 0, 0);
    let calls = outgoing(&mut lsp, &item);
    let to: Vec<String> = calls.as_array().unwrap().iter().map(|c| c["to"]["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(to, ["REQ-TR-003", "REQ-TR-002"], "in the order written: {calls}");
    let (line, _) = pos(&tc, "  - REQ-TR-002");
    assert_eq!(calls[1]["fromRanges"][0]["start"]["line"], line, "{calls}");
    // A design element's outgoing calls are what it satisfies, through a custom link too.
    let helper = prepare_call(&mut lsp, &m.join("Parts/TraceHelper.md"), 0, 0);
    let out = outgoing(&mut lsp, &helper);
    assert_eq!(out[0]["to"]["name"], "REQ-TR-003", "{out}");
    lsp.shutdown();
}

#[test]
fn a_selected_configuration_hides_inactive_callers() {
    let m = model();
    let leaf = m.join("Requirements/REQ-TR-003.md");
    let mut lsp = start_with_configuration(&m);
    let item = prepare_call(&mut lsp, &leaf, 0, 0);
    let calls = incoming(&mut lsp, &item);
    let from: Vec<&str> = calls.as_array().unwrap().iter().map(|c| c["from"]["name"].as_str().unwrap()).collect();
    assert_eq!(from, ["TraceHelper", "TraceUnit", "TC-TR-001"], "TC-TR-002 is gated off: {calls}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-044: documentLink ------------------------------------------------------------------

fn links(lsp: &mut Lsp, path: &Path) -> Vec<Value> {
    let r = lsp.custom_request("textDocument/documentLink", json!({ "textDocument": doc(path) }));
    r.as_array().cloned().unwrap_or_else(|| panic!("an array: {r}"))
}

/// The text each link covers.
fn covered(path: &Path, text: Option<&str>, ls: &[Value]) -> Vec<String> {
    let t = text.map(str::to_string).unwrap_or_else(|| std::fs::read_to_string(path).unwrap());
    let lines: Vec<&str> = t.lines().collect();
    ls.iter()
        .map(|l| {
            let r = &l["range"];
            let line = lines[r["start"]["line"].as_u64().unwrap() as usize];
            line[r["start"]["character"].as_u64().unwrap() as usize..r["end"]["character"].as_u64().unwrap() as usize].to_string()
        })
        .collect()
}

#[test]
fn document_links_cover_resolvable_ids_in_prose_and_free_text_fields_and_none_for_unknown_tokens() {
    let m = model();
    let leaf = m.join("Requirements/REQ-TR-003.md");
    let mut lsp = start(&m);
    let ls = links(&mut lsp, &leaf);
    let texts = covered(&leaf, None, &ls);
    let (name_line, _) = pos(&leaf, "name:");
    let (fence_line, _) = pos(&leaf, "REQ-TR-001 in a code block");
    let (scen_line, _) = pos(&leaf, "Scenario: REQ-TR-002");
    for want in ["REQ-TR-001", "REQ-TR-002", "Parts::TraceUnit", "REQ-TR-002#latency", "REQ-TR-002 item 2"] {
        assert!(texts.iter().any(|t| t == want), "{want} is linked: {texts:?}");
    }
    assert!(!texts.iter().any(|t| t.contains("REQ-NOPE-999")), "an unknown id is not linked: {texts:?}");
    assert!(!texts.iter().any(|t| t.contains("#nope")), "a missing item is not linked: {texts:?}");
    let on = |line: u32| ls.iter().filter(|l| l["range"]["start"]["line"] == line).count();
    assert_eq!(on(name_line), 1, "the free-text name names REQ-TR-002: {ls:?}");
    assert_eq!(on(fence_line), 0, "a code fence is not scanned");
    assert_eq!(on(scen_line), 1, "a gherkin fence is scanned");
    let (df_line, _) = pos(&leaf, "derivedFrom:");
    assert_eq!(on(df_line), 0, "a reference field is left to go-to-definition");

    // Targets: the element's file; an anchored item's line as a #L fragment (1-based).
    let mid = m.join("Requirements/REQ-TR-002.md");
    let plain = ls.iter().find(|l| covered(&leaf, None, std::slice::from_ref(l))[0] == "REQ-TR-001").unwrap();
    assert_eq!(plain["target"], file_uri(&m.join("Requirements/REQ-TR-001.md")), "{plain}");
    assert!(plain["tooltip"].as_str().unwrap().contains("Top requirement"), "{plain}");
    let anchored = ls.iter().find(|l| covered(&leaf, None, std::slice::from_ref(l))[0] == "REQ-TR-002#latency").unwrap();
    let (item_line, _) = pos(&mid, "{#latency}");
    assert_eq!(anchored["target"], format!("{}#L{}", file_uri(&mid), item_line + 1), "{anchored}");
    let numbered = ls.iter().find(|l| covered(&leaf, None, std::slice::from_ref(l))[0] == "REQ-TR-002 item 2").unwrap();
    let (item2_line, _) = pos(&mid, "{#log}");
    assert_eq!(numbered["target"], format!("{}#L{}", file_uri(&mid), item2_line + 1), "{numbered}");
    lsp.shutdown();
}

#[test]
fn document_link_ranges_follow_the_unsaved_buffer() {
    let m = model();
    let leaf = m.join("Requirements/REQ-TR-003.md");
    let mut lsp = start(&m);
    let disk = std::fs::read_to_string(&leaf).unwrap();
    let edited = disk.replacen("\n---\n\n", "\n---\n\nInserted line naming REQ-TR-001.\n", 1);
    lsp.did_open(&leaf, "markdown", &edited);
    let ls = links(&mut lsp, &leaf);
    let texts = covered(&leaf, Some(&edited), &ls);
    assert!(texts.iter().all(|t| !t.is_empty() && !t.contains(' ') || t.ends_with("item 2")), "{texts:?}");
    let inserted = edited.lines().position(|l| l.starts_with("Inserted line")).unwrap() as u64;
    assert!(ls.iter().any(|l| l["range"]["start"]["line"] == inserted), "the unsaved line is linked: {ls:?}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-045: documentSymbol -------------------------------------------------------------------

fn symbols(lsp: &mut Lsp, path: &Path) -> Vec<Value> {
    let r = lsp.custom_request("textDocument/documentSymbol", json!({ "textDocument": doc(path) }));
    r.as_array().cloned().unwrap_or_else(|| panic!("an array: {r}"))
}

/// Every symbol, depth first, as (name, kind).
fn flatten(syms: &[Value], out: &mut Vec<(String, u64)>) {
    for s in syms {
        out.push((s["name"].as_str().unwrap().to_string(), s["kind"].as_u64().unwrap()));
        if let Some(c) = s["children"].as_array() {
            flatten(c, out);
        }
    }
}

#[test]
fn the_outline_of_a_test_case_lists_its_scenarios_in_order() {
    let m = model();
    let tc = m.join("Verification/TC-TR-001.md");
    let mut lsp = start(&m);
    let syms = symbols(&mut lsp, &tc);
    assert_eq!(syms.len(), 1, "one root symbol: {syms:?}");
    assert_eq!(syms[0]["name"], "TC-TR-001");
    assert_eq!(syms[0]["kind"], METHOD);
    let mut all = Vec::new();
    flatten(&syms, &mut all);
    let scenarios: Vec<&str> = all.iter().filter(|(n, k)| *k == METHOD && n != "TC-TR-001" && n != "Background").map(|(n, _)| n.as_str()).collect();
    assert_eq!(scenarios, ["first scenario", "second scenario", "outline scenario"], "{all:?}");
    assert!(all.contains(&("The leaf".to_string(), MODULE)), "{all:?}");
    assert!(all.contains(&("a rule".to_string(), NAMESPACE)), "{all:?}");
    assert!(all.contains(&("verifies".to_string(), FIELD)), "the main fields: {all:?}");
    assert!(all.contains(&("Notes".to_string(), STRING)), "headings: {all:?}");
    // A scenario sits under the heading it is written in.
    let root_children = syms[0]["children"].as_array().unwrap();
    let heading = root_children.iter().find(|c| c["name"] == "Scenarios").expect("the Scenarios heading");
    let mut under = Vec::new();
    flatten(heading["children"].as_array().unwrap(), &mut under);
    assert!(under.iter().any(|(n, _)| n == "first scenario"), "{heading}");
    lsp.shutdown();
}

#[test]
fn the_outline_of_a_state_def_lists_its_states_nested() {
    let m = model();
    let sm = m.join("Behavior/Machine.md");
    let mut lsp = start(&m);
    let syms = symbols(&mut lsp, &sm);
    assert_eq!(syms[0]["name"], "Machine");
    assert_eq!(syms[0]["kind"], ENUM);
    let mut all = Vec::new();
    flatten(&syms, &mut all);
    let states: Vec<&str> = all.iter().filter(|(_, k)| *k == ENUM_MEMBER).map(|(n, _)| n.as_str()).collect();
    assert_eq!(states, ["Idle", "Active", "Running"], "{all:?}");
    assert!(all.contains(&("→ Active".to_string(), EVENT)), "{all:?}");
    // Running is a child of Active.
    fn find<'a>(syms: &'a [Value], name: &str) -> Option<&'a Value> {
        syms.iter().find_map(|s| if s["name"] == name { Some(s) } else { s["children"].as_array().and_then(|c| find(c, name)) })
    }
    let active = find(&syms, "Active").expect("Active");
    let kids: Vec<&str> = active["children"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(kids, ["Running", "→ Idle"], "{active}");
    lsp.shutdown();
}

#[test]
fn the_outline_follows_the_unsaved_buffer() {
    let m = model();
    let tc = m.join("Verification/TC-TR-001.md");
    let mut lsp = start(&m);
    let edited = std::fs::read_to_string(&tc).unwrap().replace("Scenario: first scenario", "Scenario: renamed scenario");
    lsp.did_open(&tc, "markdown", &edited);
    let mut all = Vec::new();
    flatten(&symbols(&mut lsp, &tc), &mut all);
    assert!(all.iter().any(|(n, _)| n == "renamed scenario"), "{all:?}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-046: foldingRange ------------------------------------------------------------------

#[test]
fn folding_ranges_cover_the_frontmatter_and_each_fenced_block() {
    let m = model();
    let leaf = m.join("Requirements/REQ-TR-003.md");
    let mut lsp = start(&m);
    let r = lsp.custom_request("textDocument/foldingRange", json!({ "textDocument": doc(&leaf) }));
    let ranges: Vec<(u64, u64)> = r.as_array().unwrap().iter().map(|f| (f["startLine"].as_u64().unwrap(), f["endLine"].as_u64().unwrap())).collect();
    let text = std::fs::read_to_string(&leaf).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let close = lines.iter().skip(1).position(|l| *l == "---").unwrap() as u64 + 1;
    let fences: Vec<u64> = lines.iter().enumerate().filter(|(_, l)| l.starts_with("```")).map(|(i, _)| i as u64).collect();
    assert_eq!(ranges, vec![(0, close), (fences[0], fences[1]), (fences[2], fences[3])], "{r}");
    assert!(r.as_array().unwrap().iter().all(|f| f["kind"] == "region"), "{r}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-047: workspace symbols -----------------------------------------------------------

#[test]
fn workspace_symbols_carry_the_package_and_a_kind_per_type() {
    let m = model();
    let mut lsp = start(&m);
    let find = |lsp: &mut Lsp, q: &str, uri_end: &str| -> Value {
        let r = lsp.workspace_symbol(q);
        r.as_array().unwrap().iter().find(|s| s["location"]["uri"].as_str().unwrap().ends_with(uri_end)).cloned().unwrap_or_else(|| panic!("{q}: {r}"))
    };
    let req = find(&mut lsp, "REQ-TR-003", "REQ-TR-003.md");
    assert_eq!(req["name"], "REQ-TR-003 Leaf derived from REQ-TR-002", "{req}");
    assert_eq!(req["kind"], INTERFACE);
    assert_eq!(req["containerName"], "Requirements");
    let part = find(&mut lsp, "TraceUnit", "TraceUnit.md");
    assert_eq!(part["name"], "TraceUnit", "a name-identified element keeps its name: {part}");
    assert_eq!(part["kind"], CLASS);
    assert_eq!(part["containerName"], "Parts");
    let tc = find(&mut lsp, "TC-TR-001", "TC-TR-001.md");
    assert_eq!(tc["kind"], METHOD);
    let feat = find(&mut lsp, "Sat", "Sat.md");
    assert_eq!(feat["kind"], BOOLEAN);
    assert_eq!(feat["containerName"], "Features::Link");
    let sm = find(&mut lsp, "Machine", "Machine.md");
    assert_eq!(sm["kind"], ENUM);
    lsp.shutdown();
}
