//! End-to-end editor session against `syscribe lsp` (GH #380 umbrella, `REQ-TRS-LSP-000`).
//! Realises TC-TRS-LSP-053 (L4).
//!
//! One server process, spawned over stdio exactly as an editor spawns it, is driven through the session
//! a new author has with a requirement, on a copy of the fixture model: the handshake with the
//! capabilities VS Code declares, opening a requirement, an unsaved typing mistake reported and then
//! cleared, key completion, a quick fix resolved and applied to the buffer, the type and call
//! hierarchies, a switch of the selected configuration and back, the explanation of a diagnostic on
//! hover, and shutdown. No file of the model is written at any point.

mod common;
use common::*;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(30);
const CONF: &str = "CONF-FX-001";

/// The client capabilities VS Code (1.9x, `vscode-languageclient` 9) declares for the features used here.
fn vscode_capabilities() -> Value {
    json!({
        "workspace": {
            "applyEdit": true,
            "workspaceEdit": {"documentChanges": true, "resourceOperations": ["create", "rename", "delete"], "failureHandling": "textOnlyTransactional"},
            "didChangeConfiguration": {"dynamicRegistration": true},
            "didChangeWatchedFiles": {"dynamicRegistration": true},
            "symbol": {"dynamicRegistration": true},
            "executeCommand": {"dynamicRegistration": true},
            "configuration": true,
            "workspaceFolders": true
        },
        "textDocument": {
            "synchronization": {"dynamicRegistration": true, "willSave": true, "willSaveWaitUntil": true, "didSave": true},
            "completion": {
                "dynamicRegistration": true,
                "contextSupport": true,
                "completionItem": {
                    "snippetSupport": true,
                    "commitCharactersSupport": true,
                    "documentationFormat": ["markdown", "plaintext"],
                    "deprecatedSupport": true,
                    "preselectSupport": true,
                    "insertReplaceSupport": true,
                    "resolveSupport": {"properties": ["documentation", "detail", "additionalTextEdits"]},
                    "labelDetailsSupport": true
                }
            },
            "hover": {"dynamicRegistration": true, "contentFormat": ["markdown", "plaintext"]},
            "definition": {"dynamicRegistration": true, "linkSupport": true},
            "references": {"dynamicRegistration": true},
            "documentSymbol": {"dynamicRegistration": true, "hierarchicalDocumentSymbolSupport": true},
            "codeAction": {
                "dynamicRegistration": true,
                "isPreferredSupport": true,
                "disabledSupport": true,
                "dataSupport": true,
                "resolveSupport": {"properties": ["edit"]},
                "codeActionLiteralSupport": {"codeActionKind": {"valueSet": ["", "quickfix", "refactor", "refactor.extract", "refactor.inline", "refactor.rewrite", "source", "source.organizeImports"]}},
                "honorsChangeAnnotations": false
            },
            "codeLens": {"dynamicRegistration": true},
            "documentLink": {"dynamicRegistration": true, "tooltipSupport": true},
            "rename": {"dynamicRegistration": true, "prepareSupport": true},
            "publishDiagnostics": {"relatedInformation": true, "versionSupport": false, "tagSupport": {"valueSet": [1, 2]}, "codeDescriptionSupport": true, "dataSupport": true},
            "foldingRange": {"dynamicRegistration": true},
            "semanticTokens": {"dynamicRegistration": true, "requests": {"range": true, "full": {"delta": true}}, "tokenTypes": [], "tokenModifiers": [], "formats": ["relative"]},
            "callHierarchy": {"dynamicRegistration": true},
            "typeHierarchy": {"dynamicRegistration": true}
        },
        "window": {"showMessage": {"messageActionItem": {"additionalPropertiesSupport": true}}, "showDocument": {"support": true}, "workDoneProgress": true},
        "general": {"positionEncodings": ["utf-16"], "markdown": {"parser": "marked", "version": "1.1.0"}}
    })
}

fn diags(p: &Value) -> Vec<Value> {
    p["diagnostics"].as_array().cloned().unwrap_or_default()
}

fn codes(p: &Value) -> Vec<String> {
    diags(p).iter().filter_map(|d| d["code"].as_str().map(String::from)).collect()
}

fn has(code: &'static str) -> impl Fn(&Value) -> bool {
    move |p| codes(p).iter().any(|c| c == code)
}

fn lacks(code: &'static str) -> impl Fn(&Value) -> bool {
    move |p| !codes(p).iter().any(|c| c == code)
}

fn names(items: &Value) -> Vec<String> {
    items.as_array().unwrap_or_else(|| panic!("an array: {items}")).iter().map(|i| i["name"].as_str().unwrap().to_string()).collect()
}

fn at(path: &Path, line: u32, character: u32) -> Value {
    json!({ "textDocument": { "uri": file_uri(path) }, "position": { "line": line, "character": character } })
}

/// Every file of `dir` with its bytes, for "the server wrote nothing".
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(d: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        let mut es: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
        es.sort();
        for p in es {
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    let mut v = Vec::new();
    walk(dir, &mut v);
    v
}

/// The byte offset of an LSP position in ASCII `text`.
fn offset(text: &str, line: u64, ch: u64) -> usize {
    let mut off = 0;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i as u64 == line {
            return off + (ch as usize).min(l.trim_end_matches('\n').len());
        }
        off += l.len();
    }
    text.len()
}

/// `text` with the edits of `edit` (a `WorkspaceEdit`) for `uri` applied, as the editor applies them to
/// its buffer. The edit must touch no other document.
fn apply_to_buffer(text: &str, edit: &Value, uri: &str) -> String {
    let mut edits: Vec<Value> = Vec::new();
    if let Some(changes) = edit["changes"].as_object() {
        for (u, es) in changes {
            assert_eq!(u, uri, "the fix edits only this document: {edit}");
            edits.extend(es.as_array().unwrap().iter().cloned());
        }
    }
    for op in edit["documentChanges"].as_array().into_iter().flatten() {
        assert!(op.get("kind").is_none(), "the fix creates or renames no file: {edit}");
        assert_eq!(op["textDocument"]["uri"], uri, "the fix edits only this document: {edit}");
        edits.extend(op["edits"].as_array().unwrap().iter().cloned());
    }
    assert!(!edits.is_empty(), "an edit: {edit}");
    let mut spans: Vec<(usize, usize, String)> = edits
        .iter()
        .map(|e| {
            let (s, en) = (&e["range"]["start"], &e["range"]["end"]);
            (
                offset(text, s["line"].as_u64().unwrap(), s["character"].as_u64().unwrap()),
                offset(text, en["line"].as_u64().unwrap(), en["character"].as_u64().unwrap()),
                e["newText"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    spans.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = text.to_string();
    for (a, b, t) in spans {
        out.replace_range(a..b, &t);
    }
    out
}

#[test]
fn a_new_author_s_session_with_a_requirement_end_to_end() {
    let model = fixture_copy();
    let before = snapshot(&model);
    let req = model.join("Requirements/REQ-FX-003.md");
    let uri = file_uri(&req).to_string();
    let saved = std::fs::read_to_string(&req).unwrap();

    // ── initialize, with the capabilities VS Code declares ───────────────────────────────────────
    let mut lsp = Lsp::start(&model);
    let init = lsp.initialize_with(vscode_capabilities(), json!({ "syscribe": { "validateDebounceMs": 50 } }));
    let caps = &init["capabilities"];
    assert_eq!(caps["codeActionProvider"]["resolveProvider"], true, "{caps}");
    for key in ["typeHierarchyProvider", "callHierarchyProvider", "hoverProvider"] {
        assert!(caps[key] == true || caps[key].is_object(), "{key}: {caps}");
    }
    assert!(caps["completionProvider"].is_object(), "{caps}");

    // ── open a requirement: its findings, each linked to its rule ───────────────────────────────
    lsp.did_open(&req, "markdown", &saved);
    let p = lsp.wait_for_diagnostics(&req, WAIT, has("W300")).expect("the requirement's diagnostics on open");
    let w300 = diags(&p).into_iter().find(|d| d["code"] == "W300").unwrap();
    assert_eq!(w300["severity"], 2, "a warning: {w300}");
    assert!(w300["codeDescription"]["href"].as_str().unwrap().ends_with("/validation/rules/#w300"), "{w300}");

    // ── type a broken id: reported before saving, then fixed ────────────────────────────────────
    let broken = saved.replace("id: REQ-FX-003", "id: REQ-FX-3");
    lsp.did_change(&req, 2, &broken);
    let p = lsp.wait_for_diagnostics(&req, WAIT, has("E006")).expect("E006 for the unsaved id");
    let e006 = diags(&p).into_iter().find(|d| d["code"] == "E006").unwrap();
    assert_eq!(e006["severity"], 1, "an error: {e006}");
    assert_eq!(std::fs::read_to_string(&req).unwrap(), saved, "nothing is saved");
    lsp.did_change(&req, 3, &saved);
    lsp.wait_for_diagnostics(&req, WAIT, |p| lacks("E006")(p) && has("W300")(p)).expect("the id fixed, E006 clears");

    // ── key completion on a new frontmatter line ────────────────────────────────────────────────
    let with_line = saved.replacen("reqClass: system\n", "reqClass: system\n\n", 1);
    lsp.did_change(&req, 4, &with_line);
    let line = with_line.lines().position(|l| l.is_empty()).unwrap() as u32;
    let res = lsp.completion(&req, line, 0);
    let items = res.as_array().cloned().or_else(|| res["items"].as_array().cloned()).unwrap_or_default();
    let labels: Vec<&str> = items.iter().filter_map(|i| i["label"].as_str()).collect();
    for want in ["derivedFrom", "verificationMethod", "breakdownAdr"] {
        assert!(labels.contains(&want), "{want} offered: {labels:?}");
    }
    for not in ["id", "status", "supertype", "testLevel"] {
        assert!(!labels.contains(&not), "{not} not offered: {labels:?}");
    }
    let df = items.iter().find(|i| i["label"] == "derivedFrom").unwrap();
    assert_eq!(df["insertTextFormat"], 2, "a snippet: {df}");

    // ── a quick fix, resolved lazily and applied to the buffer ──────────────────────────────────
    let typo = saved.replace("status: approved", "status: drfat");
    lsp.did_change(&req, 5, &typo);
    lsp.wait_for_diagnostics(&req, WAIT, has("E007")).expect("E007 for the status typo");
    let listed = lsp.code_action(&req, 0, 8);
    let fix = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["title"] == "Set status to `draft` (was `drfat`)")
        .unwrap_or_else(|| panic!("the status fix is listed: {listed:#}"))
        .clone();
    assert!(fix["edit"].is_null(), "a resolving client gets the candidate with no edit: {fix}");
    assert_eq!(fix["data"]["code"], "E007", "{fix}");
    let resolved = lsp.custom_request("codeAction/resolve", fix);
    assert!(resolved["disabled"].is_null(), "the fix holds: {resolved}");
    let fixed = apply_to_buffer(&typo, &resolved["edit"], &uri);
    assert_eq!(fixed, saved.replace("status: approved", "status: draft"));
    lsp.did_change(&req, 6, &fixed);
    lsp.wait_for_diagnostics(&req, WAIT, |p| lacks("E007")(p) && lacks("E006")(p)).expect("the fix clears E007, raising nothing new");
    // The author goes back to the saved text.
    lsp.did_change(&req, 7, &saved);
    lsp.wait_for_diagnostics(&req, WAIT, has("W300")).expect("back to the saved findings");

    // ── type hierarchy: derivedFrom between requirements, supertype between definitions ─────────
    let child = model.join("Requirements/REQ-FXCHILD-001.md");
    let item = lsp.custom_request("textDocument/prepareTypeHierarchy", at(&child, 0, 0));
    assert_eq!(names(&item), ["REQ-FXCHILD-001"]);
    let up = lsp.custom_request("typeHierarchy/supertypes", json!({ "item": item[0] }));
    assert_eq!(names(&up), ["REQ-FXPARENT-001"]);
    let down = lsp.custom_request("typeHierarchy/subtypes", json!({ "item": up[0] }));
    assert!(names(&down).contains(&"REQ-FXCHILD-001".to_string()), "{down}");
    let derived = lsp.custom_request("textDocument/prepareTypeHierarchy", at(&model.join("Parts/Derived.md"), 0, 0));
    let base = lsp.custom_request("typeHierarchy/supertypes", json!({ "item": derived[0] }));
    assert_eq!(names(&base), ["Base"]);

    // ── call hierarchy: who verifies a requirement, and what that test verifies ──────────────────
    let top = model.join("Requirements/REQ-FX-001.md");
    let item = lsp.custom_request("textDocument/prepareCallHierarchy", at(&top, 0, 0));
    assert_eq!(names(&item), ["REQ-FX-001"]);
    let incoming = lsp.custom_request("callHierarchy/incomingCalls", json!({ "item": item[0] }));
    let callers: Vec<&str> = incoming.as_array().unwrap().iter().map(|c| c["from"]["name"].as_str().unwrap()).collect();
    assert!(callers.contains(&"TC-FX-001"), "{incoming}");
    let tc = incoming.as_array().unwrap().iter().find(|c| c["from"]["name"] == "TC-FX-001").unwrap();
    assert!(tc["from"]["detail"].as_str().unwrap().starts_with("verifies"), "{tc}");
    let out = lsp.custom_request("callHierarchy/outgoingCalls", json!({ "item": tc["from"] }));
    let targets: Vec<&str> = out.as_array().unwrap().iter().map(|c| c["to"]["name"].as_str().unwrap()).collect();
    assert_eq!(targets, ["REQ-FX-001"], "{out}");

    // ── switch the configuration, then back to the whole model ──────────────────────────────────
    let sat = model.join("Requirements/REQ-FXSAT-001.md");
    lsp.did_open(&sat, "markdown", &std::fs::read_to_string(&sat).unwrap());
    lsp.wait_for_diagnostics(&sat, WAIT, |_| true).expect("the satellite requirement's diagnostics");
    lsp.did_change_configuration(json!({ "syscribe": { "configuration": CONF } }));
    let hint = format!("not active in {CONF}");
    let p = lsp
        .wait_for_diagnostics(&sat, WAIT, |p| diags(p).iter().any(|d| d["message"].as_str().is_some_and(|m| m.starts_with(&hint))))
        .expect("the gated requirement is greyed out in the LoRa variant");
    let d = &diags(&p)[0];
    assert_eq!(diags(&p).len(), 1, "the hint alone: {p}");
    assert!(d["tags"].as_array().unwrap().contains(&json!(1)), "Unnecessary: {d}");
    lsp.did_change_configuration(json!({ "syscribe": { "configuration": "" } }));
    lsp.wait_for_diagnostics(&sat, WAIT, |p| !diags(p).iter().any(|d| d["message"].as_str().is_some_and(|m| m.starts_with(&hint))))
        .expect("the whole model again");

    // ── hover on a diagnostic: the explanation, the rule link and the quick fixes ───────────────
    let h = lsp.hover(&req, 2, 6);
    let text = h["contents"]["value"].as_str().unwrap_or_default();
    assert!(text.contains("**W300**"), "{text}");
    assert!(text.contains("/validation/rules/#w300"), "{text}");
    assert!(text.contains("**Quick fix:**"), "the fixes offered for the code: {text}");

    // ── shutdown ─────────────────────────────────────────────────────────────────────────────────
    assert_eq!(lsp.shutdown(), Some(0), "a clean exit");
    assert_eq!(before, snapshot(&model), "the server wrote nothing");
}
