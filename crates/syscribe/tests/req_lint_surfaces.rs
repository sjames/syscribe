//! The requirement quality lint in the MCP server and the language server (GH #586,
//! `ADR-SYS-REQLINT-001` D7). Realises TC-TRS-REQLINT-008 (MCP) and TC-TRS-REQLINT-009 (LSP).

mod common;
use common::*;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

static N: AtomicU64 = AtomicU64::new(0);

const TERM: &str = "---\ntype: Term\nid: TERM-NORMAL-BAND\nname: normal band\nacronym: NB\navoid: [nominal range]\n---\n\nThe range inside which the unit stays connected.\n";

fn req(id: &str, status: &str, body: &str) -> String {
    format!("---\ntype: Requirement\nid: {id}\nname: {id}\nstatus: {status}\nreqDomain: system\nverificationMethod: test\n---\n\n{body}\n")
}

/// A scratch model with a `[reqLint]` table, a Term and two requirements.
fn model() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("syscribe-reqlint-surf-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    for (p, c) in [
        ("_index.md", "---\ntype: Package\nname: Root\n---\n\nRoot.\n".to_string()),
        (".syscribe.toml", "[reqLint]\nvalidate = true\n".to_string()),
        ("G/TERM-NORMAL-BAND.md", TERM.to_string()),
        ("R/REQ-SF-001.md", req("REQ-SF-001", "draft", "The unit must show a clear state in the normal band.")),
        ("R/REQ-SF-002.md", req("REQ-SF-002", "review", "The unit shall respond quickly.")),
    ] {
        let f = dir.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, c).unwrap();
    }
    dir
}

// ── TC-TRS-REQLINT-008: MCP ──────────────────────────────────────────────────────────────────

#[test]
fn mcp_req_lint_and_glossary_are_read_only_and_match_the_cli() {
    let m = model();
    let before = dir_hash(&m);
    let mut mcp = Mcp::start(&m);
    mcp.initialize();
    let tools = mcp.tools_list();
    for name in ["req_lint", "glossary"] {
        let t = tools["tools"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name} listed"));
        assert_eq!(t["annotations"]["readOnlyHint"], true, "{name}: {t}");
    }
    let v = mcp.call_tool("req_lint", json!({}));
    let rows = v["findings"].as_array().unwrap();
    let codes: Vec<(&str, &str)> = rows.iter().map(|r| (r["code"].as_str().unwrap(), r["matched"].as_str().unwrap())).collect();
    assert!(codes.contains(&("W113", "must")) && codes.contains(&("W110", "clear")) && codes.contains(&("W110", "quickly")), "{v}");
    // The same rows as the CLI.
    let cli = std::process::Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&m).args(["req-lint", "--json"]).output().unwrap();
    let cli: Value = serde_json::from_slice(&cli.stdout).unwrap();
    assert_eq!(&cli, &v["findings"]);
    let v = mcp.call_tool("req_lint", json!({"targets": ["REQ-SF-002"], "ears": true}));
    assert!(v["findings"].as_array().unwrap().iter().all(|r| r["id"] == "REQ-SF-002"));
    assert_eq!(v["earsCounts"]["ubiquitous"], 1, "{v}");
    let bad = mcp.call_tool_raw("req_lint", json!({"only": ["W999"]}));
    assert_eq!(bad["isError"], true, "{bad}");
    let g = mcp.call_tool("glossary", json!({"word": "NB", "uses": true}));
    assert_eq!(g["matches"][0]["term"]["id"], "TERM-NORMAL-BAND", "{g}");
    assert_eq!(g["matches"][0]["role"], "acronym");
    assert_eq!(g["matches"][0]["uses"][0]["id"], "REQ-SF-001", "{g}");
    let g = mcp.call_tool("glossary", json!({}));
    assert_eq!(g["terms"].as_array().unwrap().len(), 1);
    let g = mcp.call_tool("glossary", json!({"candidates": true}));
    assert!(g["vagueWords"].as_array().unwrap().iter().any(|w| w["word"] == "quickly"), "{g}");
    drop(mcp);
    assert_eq!(before, dir_hash(&m), "read-only");
}

// ── TC-TRS-REQLINT-009: LSP ──────────────────────────────────────────────────────────────────

fn caps() -> Value {
    json!({
        "workspace": {"workspaceEdit": {"documentChanges": true, "resourceOperations": ["create", "rename"]}},
        "textDocument": {"codeAction": {"disabledSupport": true}}
    })
}

fn lint_diags(params: &Value) -> Vec<Value> {
    params["diagnostics"].as_array().cloned().unwrap_or_default().into_iter().filter(|d| d["code"].as_str().is_some_and(|c| c.starts_with("W11"))).collect()
}

/// `(line, character)` of `needle` in `text`.
fn at(text: &str, needle: &str) -> (u32, u32) {
    for (i, l) in text.lines().enumerate() {
        if let Some(c) = l.find(needle) {
            return (i as u32, c as u32);
        }
    }
    panic!("{needle} not found");
}

#[test]
fn diagnostics_sit_on_the_word_with_draft_as_information() {
    let m = model();
    let mut lsp = Lsp::start(&m);
    lsp.initialize_with(caps(), json!({}));
    let draft = m.join("R/REQ-SF-001.md");
    let text = std::fs::read_to_string(&draft).unwrap();
    lsp.did_open(&draft, "markdown", &text);
    let p = lsp.wait_for_diagnostics(&draft, Duration::from_secs(20), |p| !lint_diags(p).is_empty()).expect("lint diagnostics");
    let d = lint_diags(&p);
    let clear = d.iter().find(|d| d["code"] == "W110").expect("W110");
    let (l, c) = at(&text, "clear");
    assert_eq!(clear["range"]["start"], json!({"line": l, "character": c}), "{clear}");
    assert_eq!(clear["range"]["end"], json!({"line": l, "character": c + 5}));
    assert_eq!(clear["severity"], 3, "Information on a draft");
    assert_eq!(d.iter().filter(|d| d["code"] == "W110").count(), 1, "not duplicated by the whole-model finding: {d:#?}");
    // Past draft: a warning; an unsaved edit is linted.
    let review = m.join("R/REQ-SF-002.md");
    let rtext = std::fs::read_to_string(&review).unwrap();
    lsp.did_open(&review, "markdown", &rtext);
    let p = lsp.wait_for_diagnostics(&review, Duration::from_secs(20), |p| !lint_diags(p).is_empty()).expect("lint diagnostics");
    let d = lint_diags(&p);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(d[0]["severity"], 2, "Warning past draft");
    let edited = rtext.replace("quickly", "within 1 s and use a robust store");
    lsp.did_change(&review, 2, &edited);
    let p = lsp.wait_for_diagnostics(&review, Duration::from_secs(20), |p| lint_diags(p).iter().any(|d| d["message"].as_str().unwrap_or("").contains("robust"))).expect("re-linted");
    let d = lint_diags(&p);
    let (l2, c2) = at(&edited, "robust");
    assert!(d.iter().any(|d| d["range"]["start"] == json!({"line": l2, "character": c2})), "{d:#?}");
    lsp.shutdown();
}

#[test]
fn quick_fixes_and_term_hover() {
    let m = model();
    let mut lsp = Lsp::start(&m);
    lsp.initialize_with(caps(), json!({}));
    let draft = m.join("R/REQ-SF-001.md");
    let text = std::fs::read_to_string(&draft).unwrap();
    lsp.did_open(&draft, "markdown", &text);
    let (l, _) = at(&text, "must");
    let all = lsp.code_action(&draft, l, l + 1).as_array().cloned().unwrap_or_default();
    let titles: Vec<&str> = all.iter().map(|a| a["title"].as_str().unwrap()).collect();
    let shall = all.iter().find(|a| a["title"] == "Replace 'must' with 'shall'").unwrap_or_else(|| panic!("{titles:?}"));
    let edits = shall["edit"]["changes"][file_uri(&draft)].as_array().unwrap();
    assert_eq!(edits[0]["newText"], "shall");
    let (_, mc) = at(&text, "must");
    assert_eq!(edits[0]["range"]["start"]["character"], mc);
    let define = all.iter().find(|a| a["title"].as_str().unwrap().starts_with("Define 'clear' as a Term")).unwrap_or_else(|| panic!("{titles:?}"));
    let ops = define["edit"]["documentChanges"].as_array().unwrap();
    assert_eq!(ops[0]["kind"], "create");
    assert!(ops[0]["uri"].as_str().unwrap().ends_with("G/TERM-CLEAR.md"), "beside the existing Term: {}", ops[0]["uri"]);
    assert!(ops[1]["edits"][0]["newText"].as_str().unwrap().contains("type: Term\nid: TERM-CLEAR"));
    let waive = all.iter().find(|a| a["title"].as_str().unwrap().starts_with("Waive W110")).unwrap_or_else(|| panic!("{titles:?}"));
    assert!(waive["disabled"]["reason"].as_str().unwrap().contains("lintWaiver.add"));
    assert!(waive.get("edit").is_none() || waive["edit"].is_null(), "the server writes nothing");
    // Hover on the defined term.
    let (hl, hc) = at(&text, "normal band");
    let h = lsp.hover(&draft, hl, hc + 3);
    let v = h["contents"]["value"].as_str().unwrap_or_default();
    assert!(v.contains("TERM-NORMAL-BAND") && v.contains("stays connected"), "{h}");
    lsp.shutdown();
}

#[test]
fn without_a_reqlint_table_the_editor_shows_nothing_new() {
    let m = model();
    std::fs::remove_file(m.join(".syscribe.toml")).unwrap();
    let mut lsp = Lsp::start(&m);
    lsp.initialize_with(caps(), json!({}));
    let draft = m.join("R/REQ-SF-001.md");
    let text = std::fs::read_to_string(&draft).unwrap();
    lsp.did_open(&draft, "markdown", &text);
    let p = lsp.wait_for_diagnostics(&draft, Duration::from_secs(20), |_| true).expect("diagnostics");
    assert!(lint_diags(&p).is_empty(), "{p}");
    let (l, _) = at(&text, "must");
    let all = lsp.code_action(&draft, l, l + 1).as_array().cloned().unwrap_or_default();
    assert!(!all.iter().any(|a| a["title"].as_str().unwrap().contains("'shall'")));
    lsp.shutdown();
}
