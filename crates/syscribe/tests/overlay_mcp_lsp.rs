//! Imported read-only requirements, phase 2 — MCP and LSP write paths (ADR-SYS-OVERLAY-001 point 6,
//! REQ-TRS-OVERLAY-008, TC-TRS-OVERLAY-009). The web half of TC-TRS-OVERLAY-009 is
//! `crates/syscribe-server/tests/overlay_writes.rs`.
//!
//! Each test builds a temp model with an `importedFrom: reqif` package `Imported` holding the base
//! requirement `REQ-IMP-001`, drives `syscribe mcp` or `syscribe lsp`, and checks which files changed.

mod common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const BASE: &str = "Imported/REQ-IMP-001.md";
const OVERLAY: &str = "Overlays/Imported/REQ-IMP-001.md";

fn temp_model() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("syscribe-overlay-mcp-lsp-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    let w = |rel: &str, text: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    w("Imported/_index.md", "---\ntype: Package\nname: Imported\nimportedFrom: reqif\n---\n");
    w(BASE, "---\ntype: Requirement\nid: REQ-IMP-001\nname: Boot time\nextRef: reqif:OEM-1\n---\n\nThe system shall boot within 2 s.\n");
    w("Features/_index.md", "---\ntype: Package\nname: Features\n---\n");
    w("Features/FeatA.md", "---\ntype: FeatureDef\nid: FEAT-FA\nname: FeatA\n---\n\nFeature A.\n");
    w("Native/REQ-STK-001.md", "---\ntype: Requirement\nid: REQ-STK-001\nname: Stakeholder\nstatus: draft\n---\n\nThe stakeholder shall be served.\n");
    w("Native/ADR-X-001.md", "---\ntype: ADR\nid: ADR-X-001\nname: Breakdown\nstatus: accepted\n---\n\n## Context\n\nc\n\n## Decision\n\nd\n");
    dir
}

fn files(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn changed(root: &Path, before: &std::collections::BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let after = files(root);
    let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    keys.into_iter().filter(|k| before.get(*k) != after.get(*k)).cloned().collect()
}

/// A refusal: an MCP tool error, or a result that was not written.
fn refused(res: &Value) -> bool {
    res.get("isError").and_then(Value::as_bool) == Some(true) || res.get("written").and_then(Value::as_bool) == Some(false)
}

fn text_of(res: &Value) -> String {
    res.get("content").and_then(|c| c.as_array()).and_then(|a| a.first()).and_then(|i| i.get("text")).and_then(Value::as_str).unwrap_or_default().to_string()
}

// ── MCP ───────────────────────────────────────────────────────────────────────

#[test]
fn tc009_mcp_update_element_writes_the_overlay() {
    let model = temp_model();
    let before = files(&model);
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool("update_element", json!({"ref": "REQ-IMP-001", "fields": {"appliesWhen": "FEAT-FA"}, "dry_run": false}));
    assert_eq!(res["written"], json!(true), "{res}");
    assert_eq!(res["path"], json!(OVERLAY), "names the file it wrote: {res}");
    assert_eq!(changed(&model, &before), vec![OVERLAY.to_string()]);
    let ov = std::fs::read_to_string(model.join(OVERLAY)).unwrap();
    assert!(ov.contains("type: Overlay") && ov.contains("overlays: REQ-IMP-001") && ov.contains("baseHash: blake3:"), "{ov}");
    assert!(ov.contains("appliesWhen: FEAT-FA"), "{ov}");
    // the overlay exists now: a second write keeps its baseHash and adds the field
    let hash_line = ov.lines().find(|l| l.starts_with("baseHash:")).unwrap().to_string();
    let res = mcp.call_tool("update_element", json!({"ref": "REQ-IMP-001", "fields": {"status": "review", "name": "Boot time"}, "dry_run": false}));
    assert_eq!(res["written"], json!(true), "an unchanged source-owned field is ignored: {res}");
    let ov = std::fs::read_to_string(model.join(OVERLAY)).unwrap();
    assert!(ov.contains("status: review") && ov.contains(&hash_line) && !ov.contains("name:"), "{ov}");
    assert_eq!(changed(&model, &before), vec![OVERLAY.to_string()]);
}

#[test]
fn tc009_mcp_writes_to_source_owned_content_are_refused() {
    let model = temp_model();
    let before = files(&model);
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let calls = [
        ("update_element", json!({"ref": "REQ-IMP-001", "fields": {"name": "New"}, "dry_run": false})),
        ("update_element", json!({"ref": "REQ-IMP-001", "doc": "The system shall boot at once.\n", "dry_run": false})),
        ("delete_element", json!({"ref": "REQ-IMP-001", "force": true, "dry_run": false})),
        ("move_element", json!({"ref": "REQ-IMP-001", "dest": "Native::REQ-IMP-001", "dry_run": false})),
        ("move_element", json!({"ref": "Native::REQ-STK-001", "dest": "Imported::REQ-STK-001", "dry_run": false})),
        ("create_element", json!({"type": "Requirement", "parent": "Imported", "fields": {"name": "New one", "status": "draft"}, "doc": "It shall.\n", "dry_run": false})),
        ("apply_changes", json!({"operations": [{"op": "delete", "ref": "REQ-IMP-001"}], "dry_run": false})),
        ("apply_changes", json!({"operations": [{"op": "update", "ref": "REQ-IMP-001", "fields": {"extRef": "reqif:OEM-9"}}], "dry_run": false})),
    ];
    for (tool, args) in calls {
        let res = mcp.call_tool_raw(tool, args.clone());
        let payload: Value = serde_json::from_str(&text_of(&res)).unwrap_or(Value::Null);
        assert!(refused(&res) || refused(&payload), "{tool} {args}: {res}");
        assert!(text_of(&res).contains("reqif"), "{tool} {args} names the label: {res}");
    }
    assert!(changed(&model, &before).is_empty(), "{:?}", changed(&model, &before));
}

// ── LSP ───────────────────────────────────────────────────────────────────────

/// Every file a WorkspaceEdit touches (`changes` keys and `documentChanges` URIs).
fn edited_uris(edit: &Value) -> Vec<String> {
    let mut out: Vec<String> = edit.get("changes").and_then(Value::as_object).map(|m| m.keys().cloned().collect()).unwrap_or_default();
    for op in edit.get("documentChanges").and_then(Value::as_array).into_iter().flatten() {
        if let Some(u) = op.get("textDocument").and_then(|t| t.get("uri")).or_else(|| op.get("uri")).and_then(Value::as_str) {
            if !out.iter().any(|x| x == u) {
                out.push(u.to_string());
            }
        }
    }
    out
}

#[test]
fn tc009_lsp_code_actions_never_edit_a_base_file() {
    for with_overlay in [true, false] {
        let model = temp_model();
        if with_overlay {
            // E310: derivedFrom in the overlay with no breakdownAdr
            std::fs::create_dir_all(model.join("Overlays/Imported")).unwrap();
            std::fs::write(model.join(OVERLAY), "---\ntype: Overlay\noverlays: REQ-IMP-001\nderivedFrom: [REQ-STK-001]\n---\n").unwrap();
        } else {
            // E574 + E310: derivedFrom written into the base file itself
            std::fs::write(
                model.join(BASE),
                "---\ntype: Requirement\nid: REQ-IMP-001\nname: Boot time\nderivedFrom: [REQ-STK-001]\n---\n\nThe system shall boot within 2 s.\n",
            )
            .unwrap();
        }
        let base_uri = file_uri(&model.join(BASE));
        let ov_uri = file_uri(&model.join(OVERLAY));
        let mut lsp = Lsp::start(&model);
        lsp.initialize();
        let res = lsp.code_action(&model.join(BASE), 0, 6);
        let actions = res.as_array().cloned().unwrap_or_default();
        let fix = actions
            .iter()
            .find(|a| a["title"].as_str().is_some_and(|t| t.contains("breakdownAdr")))
            .unwrap_or_else(|| panic!("with_overlay={with_overlay}: a breakdownAdr fix is offered: {actions:?}"));
        assert_eq!(edited_uris(&fix["edit"]), vec![ov_uri.clone()], "with_overlay={with_overlay}: the fix edits the overlay: {fix}");
        for a in &actions {
            assert!(!edited_uris(&a["edit"]).contains(&base_uri), "with_overlay={with_overlay}: an action edits the base: {a}");
        }
        if !with_overlay {
            // the new overlay is created, with its baseHash and the field
            let ops = fix["edit"]["documentChanges"].as_array().expect("documentChanges");
            assert_eq!(ops[0]["kind"], json!("create"), "{fix}");
            let text = ops[1]["edits"][0]["newText"].as_str().unwrap();
            assert!(text.starts_with("---\ntype: Overlay\noverlays: REQ-IMP-001\nbaseHash: blake3:") && text.contains("breakdownAdr: "), "{text}");
        }
        lsp.shutdown();
    }
}

#[test]
fn tc009_lsp_publishes_diagnostics_on_overlay_files() {
    let model = temp_model();
    let text = "---\ntype: Overlay\noverlays: REQ-IMP-001\nname: Renamed here\n---\n";
    std::fs::create_dir_all(model.join("Overlays/Imported")).unwrap();
    std::fs::write(model.join(OVERLAY), text).unwrap();
    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&model.join(OVERLAY), "markdown", text);
    let params = lsp.wait_for_notification("textDocument/publishDiagnostics");
    assert!(params["uri"].as_str().is_some_and(|u| u.ends_with(OVERLAY)), "{params}");
    let codes: Vec<&str> = params["diagnostics"].as_array().unwrap().iter().filter_map(|d| d["code"].as_str()).collect();
    assert!(codes.contains(&"E572"), "{params}");
    lsp.shutdown();
}
