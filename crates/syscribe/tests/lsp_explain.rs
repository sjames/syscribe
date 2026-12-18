//! Integration tests for self-explaining diagnostics and the rich requirement hover (GH #386).
//! Realises TC-TRS-LSP-048 (`codeDescription.href`, `docsBaseUrl`), TC-TRS-LSP-049
//! (`relatedInformation`), TC-TRS-LSP-050 (the explanation on hover), TC-TRS-LSP-051 (the requirement
//! hover) and TC-TRS-LSP-052 (severity and the `Deprecated` tag).

mod common;
use common::*;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(20);
const SITE: &str = "https://sjames.github.io/syscribe/";
/// The stable anchor of `W005`'s row in the rule reference (`docs/validation/rules.md`, GH #386).
const W005_ANCHOR: &str = "w005";

fn start(model: &Path, options: Value) -> Lsp {
    let mut lsp = Lsp::start(model);
    lsp.initialize_with_options(options);
    lsp
}

fn open(lsp: &mut Lsp, path: &Path, pred: impl Fn(&Value) -> bool) -> Value {
    lsp.did_open(path, "markdown", &std::fs::read_to_string(path).unwrap());
    lsp.wait_for_diagnostics(path, WAIT, pred).expect("diagnostics on open")
}

fn diags(p: &Value) -> Vec<Value> {
    p["diagnostics"].as_array().cloned().unwrap_or_default()
}

fn with_code(p: &Value, code: &str) -> Option<Value> {
    diags(p).into_iter().find(|d| d["code"] == code)
}

fn has(code: &'static str) -> impl Fn(&Value) -> bool {
    move |p| with_code(p, code).is_some()
}

fn hover_text(h: &Value) -> String {
    h["contents"]["value"].as_str().unwrap_or_default().to_string()
}

/// The explanation `syscribe explain <code>` prints (its body, without the heading and the commands).
fn explain(code: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["explain", code]).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let body = text.split_once("\n\n").map(|(_, b)| b).unwrap_or(&text);
    body.split("\nRelated commands:").next().unwrap().trim().to_string()
}

fn write(model: &Path, rel: &str, text: &str) -> PathBuf {
    let p = model.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, text).unwrap();
    p
}

// ---- TC-TRS-LSP-048: codeDescription.href --------------------------------------------------------

#[test]
fn a_diagnostic_links_its_code_to_its_rule_reference_anchor() {
    let model = fixture_copy();
    let mut lsp = start(&model, json!({}));
    let p = open(&mut lsp, &model.join("Requirements/REQ-FX-001.md"), has("W005"));
    let d = with_code(&p, "W005").unwrap();
    assert_eq!(d["codeDescription"]["href"], format!("{SITE}validation/rules/#{W005_ANCHOR}"), "{d}");
    for d in diags(&p) {
        assert!(d["code"].is_null() || d["codeDescription"]["href"].as_str().is_some_and(|h| h.starts_with(SITE)), "{d}");
    }
    lsp.shutdown();
}

#[test]
fn docs_base_url_replaces_the_site_and_an_empty_one_gives_no_link() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-001.md");
    let mut lsp = start(&model, json!({"syscribe": {"docsBaseUrl": "file:///opt/syscribe-docs/"}}));
    let p = open(&mut lsp, &path, has("W005"));
    assert_eq!(with_code(&p, "W005").unwrap()["codeDescription"]["href"], format!("file:///opt/syscribe-docs/validation/rules/index.html#{W005_ANCHOR}"));
    lsp.shutdown();
    let mut lsp = start(&model, json!({"docsBaseUrl": "https://docs.example.org/syscribe"}));
    let p = open(&mut lsp, &path, has("W005"));
    assert_eq!(with_code(&p, "W005").unwrap()["codeDescription"]["href"], format!("https://docs.example.org/syscribe/validation/rules/#{W005_ANCHOR}"));
    lsp.shutdown();
    let mut lsp = start(&model, json!({"docsBaseUrl": ""}));
    let p = open(&mut lsp, &path, has("W005"));
    assert!(diags(&p).iter().all(|d| d.get("codeDescription").is_none()), "{p}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-049: relatedInformation ----------------------------------------------------------

fn related_uris(d: &Value) -> Vec<String> {
    d["relatedInformation"].as_array().map(|a| a.iter().map(|r| r["location"]["uri"].as_str().unwrap_or_default().to_string()).collect()).unwrap_or_default()
}

/// The 0-based line of `path`'s top-level `key:` line and the column of its value.
fn key_line(path: &Path, key: &str) -> (u64, u64) {
    let text = std::fs::read_to_string(path).unwrap();
    let (i, l) = text.lines().enumerate().find(|(_, l)| l.starts_with(&format!("{key}:"))).unwrap_or_else(|| panic!("no {key}: in {}", path.display()));
    let value = l[key.len() + 1..].trim_start();
    (i as u64, (l.len() - value.len()) as u64)
}

/// The start of the `k`th related location of `d`: (line, character).
fn related_start(d: &Value, k: usize) -> (u64, u64) {
    let s = &d["relatedInformation"][k]["location"]["range"]["start"];
    (s["line"].as_u64().unwrap(), s["character"].as_u64().unwrap())
}

#[test]
fn a_duplicate_id_points_at_the_other_element() {
    let model = fixture_copy();
    let dup = write(
        &model,
        "Requirements/REQ-FXDUP-001.md",
        "---\ntype: Requirement\nid: REQ-FX-003\nname: \"Duplicate\"\nstatus: draft\nreqDomain: software\nreqClass: system\n---\n\nThe fixture system shall collide.\n",
    );
    let orig = model.join("Requirements/REQ-FX-003.md");
    let mut lsp = start(&model, json!({}));
    let a = open(&mut lsp, &dup, |_| true);
    let b = open(&mut lsp, &orig, |_| true);
    let (d, other) = match (with_code(&a, "E101"), with_code(&b, "E101")) {
        (Some(d), _) => (d, "Requirements/REQ-FX-003.md"),
        (_, Some(d)) => (d, "Requirements/REQ-FXDUP-001.md"),
        _ => panic!("an E101 on one of them: {a} {b}"),
    };
    let uris = related_uris(&d);
    assert_eq!(uris.len(), 1, "{d}");
    assert!(uris[0].ends_with(other), "{d}");
    assert!(d["relatedInformation"][0]["message"].as_str().unwrap().contains("REQ-FX-003"), "{d}");
    // The location is the other element's id line (its value), not the top of the file.
    let (line, col) = key_line(&model.join(other), "id");
    assert!(line > 0, "the fixture's id is not on line 0");
    assert_eq!(related_start(&d, 0), (line, col), "{d}");
    lsp.shutdown();
}

#[test]
fn a_missing_breakdown_adr_points_at_the_parent_and_a_parent_in_satisfies_at_the_satisfier() {
    let model = fixture_copy();
    // Parts::Base satisfies the decomposed parent: E312 on the parent.
    let base = model.join("Parts/Base.md");
    let text = std::fs::read_to_string(&base).unwrap().replacen("customKey: keepme\n", "customKey: keepme\nsatisfies: [REQ-FXPARENT-001]\n", 1);
    std::fs::write(&base, text).unwrap();
    let mut lsp = start(&model, json!({"validateDebounceMs": 30}));
    let parent = model.join("Requirements/REQ-FXPARENT-001.md");
    let p = open(&mut lsp, &parent, has("E312"));
    let d = with_code(&p, "E312").unwrap();
    let uris = related_uris(&d);
    assert!(uris.len() == 1 && uris[0].ends_with("Parts/Base.md"), "{d}");
    // A name-identified element: its name line.
    assert_eq!(related_start(&d, 0), key_line(&base, "name"), "{d}");

    // The child loses its breakdownAdr in the unsaved buffer: E310 points at its parent.
    let child = model.join("Requirements/REQ-FXCHILD-001.md");
    let text = std::fs::read_to_string(&child).unwrap();
    open(&mut lsp, &child, |_| true);
    lsp.did_change(&child, 2, &text.replace("breakdownAdr: Decisions::ADR-FX-001\n", ""));
    let p = lsp.wait_for_diagnostics(&child, WAIT, |p| with_code(p, "E310").is_some_and(|d| d.get("relatedInformation").is_some())).expect("E310 with related");
    let d = with_code(&p, "E310").unwrap();
    let uris = related_uris(&d);
    assert!(uris.len() == 1 && uris[0].ends_with("Requirements/REQ-FXPARENT-001.md"), "{d}");
    assert_eq!(related_start(&d, 0), key_line(&parent, "id"), "{d}");

    // The parent's id line moves in its unsaved buffer: the location follows the buffer.
    let ptext = std::fs::read_to_string(&parent).unwrap();
    let moved = ptext.replacen("---\n", "---\n# a comment line\n# and another\n", 1);
    lsp.did_change(&parent, 2, &moved);
    let (line, col) = key_line(&parent, "id");
    let p = lsp
        .wait_for_diagnostics(&child, WAIT, |p| with_code(p, "E310").is_some_and(|d| d.get("relatedInformation").is_some() && related_start(&d, 0) == (line + 2, col)))
        .expect("E310 related at the unsaved id line");
    assert_eq!(related_start(&with_code(&p, "E310").unwrap(), 0), (line + 2, col));
    lsp.shutdown();
}

// ---- TC-TRS-LSP-050: the explanation on hover ----------------------------------------------------

#[test]
fn the_hover_on_a_diagnostic_explains_its_code_with_the_rule_link_and_the_quick_fixes() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-003.md");
    let mut lsp = start(&model, json!({}));
    // Before the document is open, no diagnostics are published for it: the hover is the element's.
    let closed = hover_text(&lsp.hover(&path, 2, 6));
    assert!(closed.contains("REQ-FX-003") && !closed.contains("W300"), "{closed}");

    let p = open(&mut lsp, &path, has("W300"));
    let href = with_code(&p, "W300").unwrap()["codeDescription"]["href"].as_str().unwrap().to_string();
    let h = hover_text(&lsp.hover(&path, 2, 6));
    assert!(h.starts_with("**Unverified fixture requirement**"), "the element summary comes first: {h}");
    for code in ["W002", "W005", "W300"] {
        assert!(h.contains(&format!("**{code}**")), "{code}: {h}");
        assert!(h.contains(&explain(code)), "{code}'s catalogue text: {h}");
    }
    assert!(h.contains(&href), "{h}");
    // The quick fixes offered for W300 are named under it, exactly as codeAction lists them.
    let actions = lsp.code_action(&path, 0, 8);
    let titles: Vec<String> = actions.as_array().unwrap().iter().filter(|a| a["data"]["code"] == "W300").map(|a| a["title"].as_str().unwrap().to_string()).collect();
    assert!(!titles.is_empty(), "a W300 fix is offered: {actions}");
    let w300 = &h[h.find("**W300**").unwrap()..];
    let w300 = w300.split("\n---\n").next().unwrap();
    for t in &titles {
        assert!(w300.contains(t.as_str()), "{t}: {w300}");
    }
    // A position outside every diagnostic (the body) hovers as before.
    let body = hover_text(&lsp.hover(&path, 9, 4));
    assert!(!body.contains("W300"), "{body}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-051: the requirement hover -------------------------------------------------------

fn ingest_pass(model: &Path) {
    let report = model.parent().unwrap().join("report.json");
    std::fs::write(&report, "{\"type\":\"test\",\"event\":\"ok\",\"name\":\"fx::tests::req_fx_001\"}\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(["ingest-results", "--format", "cargo-json"]).arg(&report).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn the_hover_of_a_requirement_shows_its_text_trace_and_verification_state() {
    let model = fixture_copy();
    ingest_pass(&model);
    let mut lsp = start(&model, json!({}));
    // REQ-FX-001 in TC-FX-001's `verifies:` list.
    let tc = model.join("Verification/TC-FX-001.md");
    let h = hover_text(&lsp.hover(&tc, 7, 6));
    assert!(h.contains("> The fixture system shall expose a stable element"), "{h}");
    assert!(h.contains("reqDomain: `software`"), "{h}");
    assert!(h.contains("verification: **verified**"), "{h}");
    assert!(h.contains("`TC-FX-001`") && h.contains("pass"), "{h}");

    let h = hover_text(&lsp.hover(&model.join("Requirements/REQ-FX-003.md"), 2, 6));
    assert!(h.contains("verification: **uncovered**"), "{h}");
    assert!(h.contains("no verifying test"), "{h}");

    let h = hover_text(&lsp.hover(&model.join("Requirements/REQ-FXPARENT-001.md"), 2, 6));
    assert!(h.contains("1 derived child"), "{h}");
    assert!(h.contains("verification: **none**") && h.contains("0 of 1 leaves verified"), "{h}");
    lsp.shutdown();
}

#[test]
fn with_a_configuration_selected_the_requirement_hover_counts_the_projection() {
    let model = fixture_copy();
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&model).args(["coverage", "tree", "REQ-FX-001", "--config", "CONF-FX-001"]).output().unwrap();
    let tree = String::from_utf8(out.stdout).unwrap();
    let word = ["verified", "planned", "uncovered", "na"].into_iter().find(|w| tree.contains(&format!("  {w} |"))).expect(&tree);
    let mut lsp = start(&model, json!({"configuration": "CONF-FX-001"}));
    let h = hover_text(&lsp.hover(&model.join("Requirements/REQ-FX-001.md"), 2, 6));
    assert!(h.contains(&format!("verification: **{word}**")) && h.contains("in `CONF-FX-001`"), "{h}");
    lsp.shutdown();
}

// ---- TC-TRS-LSP-052: severity and tags -----------------------------------------------------------

#[test]
fn an_informational_finding_is_information_and_a_deprecated_key_is_tagged() {
    let model = fixture_copy();
    let tc = write(
        &model,
        "Verification/TC-FXI-001.md",
        "---\ntype: TestCase\nid: TC-FXI-001\nname: \"Planned\"\nstatus: draft\ntestLevel: L2\nsourceFile: crates/nope/src/lib.rs\nverifies:\n  - REQ-FX-001\n---\n\n```gherkin\nFeature: P\n  Scenario: p\n    Given nothing\n```\n",
    );
    let sm = write(
        &model,
        "Parts/Machine.md",
        "---\ntype: StateDef\nname: Machine\nsubStates:\n  - name: idle\n    isInitial: true\n    transitions:\n      - to: busy\n  - name: busy\n---\n\nA machine.\n",
    );
    let mut lsp = start(&model, json!({}));
    let p = open(&mut lsp, &tc, has("I010"));
    assert_eq!(with_code(&p, "I010").unwrap()["severity"], 3, "{p}");
    let p = open(&mut lsp, &model.join("Requirements/REQ-FX-001.md"), has("W005"));
    assert_eq!(with_code(&p, "W005").unwrap()["severity"], 2, "{p}");
    let p = open(&mut lsp, &sm, has("W075"));
    let d = with_code(&p, "W075").unwrap();
    assert_eq!(d["tags"], json!([2]), "{d}");
    assert_eq!(d["range"], json!({"start": {"line": 7, "character": 8}, "end": {"line": 7, "character": 10}}), "{d}");
    for other in diags(&p).iter().filter(|d| d["code"] != "W075") {
        assert!(other.get("tags").is_none(), "{other}");
    }
    lsp.shutdown();
}

/// Prints the JSON of a few diagnostics and hovers, for the record (`--ignored --nocapture`).
#[test]
#[ignore = "prints samples"]
fn print_samples() {
    let model = fixture_copy();
    ingest_pass(&model);
    let dup = write(&model, "Requirements/REQ-FXDUP-001.md", "---\ntype: Requirement\nid: REQ-FX-003\nname: \"Duplicate\"\nstatus: draft\nreqDomain: software\nreqClass: system\n---\n\nThe fixture system shall collide.\n");
    let mut lsp = start(&model, json!({}));
    let a = open(&mut lsp, &dup, |_| true);
    let b = open(&mut lsp, &model.join("Requirements/REQ-FX-003.md"), |_| true);
    println!("{}\n{}", serde_json::to_string_pretty(&a).unwrap(), serde_json::to_string_pretty(&b).unwrap());
    println!("---- hover REQ-FX-003 id line\n{}", hover_text(&lsp.hover(&model.join("Requirements/REQ-FX-003.md"), 2, 6)));
    println!("---- hover REQ-FX-001 in TC-FX-001\n{}", hover_text(&lsp.hover(&model.join("Verification/TC-FX-001.md"), 7, 6)));
    lsp.shutdown();
}
