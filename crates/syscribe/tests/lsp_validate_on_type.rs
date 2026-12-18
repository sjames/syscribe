//! Integration tests for `syscribe lsp` validating unsaved buffers (GH #382).
//! Realises TC-TRS-LSP-022 (the overlay, debounced validation and the dependent pass),
//! TC-TRS-LSP-023 (the document-local fast path and its latency) and TC-TRS-LSP-024 (disk wins on
//! save and close; `validateOnType: false`).

mod common;
use common::*;

use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(20);

fn codes(params: &Value) -> Vec<String> {
    params["diagnostics"]
        .as_array()
        .map(|a| a.iter().filter_map(|d| d["code"].as_str().map(String::from)).collect())
        .unwrap_or_default()
}

fn has(code: &'static str) -> impl Fn(&Value) -> bool {
    move |p| codes(p).iter().any(|c| c == code)
}

fn lacks(code: &'static str) -> impl Fn(&Value) -> bool {
    move |p| !codes(p).iter().any(|c| c == code)
}

/// A server on a fresh copy of the fixture with a short debounce, `path`s opened with their disk text.
fn start(open: &[&str]) -> (Lsp, std::path::PathBuf) {
    let model = fixture_copy();
    let mut lsp = Lsp::start(&model);
    lsp.initialize_with_options(json!({"validateDebounceMs": 30}));
    for rel in open {
        let p = model.join(rel);
        lsp.did_open(&p, "markdown", &std::fs::read_to_string(&p).unwrap());
        lsp.wait_for_diagnostics(&p, WAIT, |_| true).expect("diagnostics on open");
    }
    (lsp, model)
}

const PARENT: &str = "Requirements/REQ-FXPARENT-001.md";
const CHILD: &str = "Requirements/REQ-FXCHILD-001.md";

#[test]
fn a_broken_id_typed_into_a_buffer_is_flagged_without_saving_and_cleared_when_corrected() {
    let (mut lsp, model) = start(&["Requirements/REQ-FX-001.md"]);
    let path = model.join("Requirements/REQ-FX-001.md");
    let disk = std::fs::read_to_string(&path).unwrap();
    let before = dir_hash(&model);

    lsp.did_change(&path, 2, &disk.replace("id: REQ-FX-001", "id: REQ-FX-1"));
    let flagged = lsp.wait_for_diagnostics(&path, WAIT, has("E006"));
    assert!(flagged.is_some(), "E006 for the unsaved bad id");

    lsp.did_change(&path, 3, &disk);
    assert!(lsp.wait_for_diagnostics(&path, WAIT, lacks("E006")).is_some(), "E006 gone once the id is corrected");
    assert_eq!(dir_hash(&model), before, "the server never writes the model");
    lsp.shutdown();
}

#[test]
fn the_first_publish_after_an_edit_is_the_document_local_pass_and_keeps_the_model_findings() {
    // REQ-FX-001 carries W005 (possible orphan), a whole-model finding. The fast pass publishes the
    // document-local E025 together with the last whole-model findings, so W005 does not flicker.
    let (mut lsp, model) = start(&["Requirements/REQ-FX-001.md"]);
    let path = model.join("Requirements/REQ-FX-001.md");
    let disk = std::fs::read_to_string(&path).unwrap();
    lsp.did_change(&path, 2, &disk.replace("id: REQ-FX-001", "id: REQ-FX-001\ntitle: \"old label\""));
    let first = lsp.wait_for_diagnostics(&path, WAIT, |_| true).expect("a publish after the edit");
    assert!(has("E025")(&first), "the first publish has the document-local E025: {first}");
    assert!(has("W005")(&first), "and keeps the whole-model W005: {first}");
    assert_eq!(first["version"], 2, "diagnostics carry the buffer version");
    lsp.shutdown();
}

#[test]
fn a_new_unsaved_file_is_validated_on_open() {
    let (mut lsp, model) = start(&[]);
    let path = model.join("Requirements/REQ-FXNEW-001.md");
    let text = "---\ntype: Requirement\nid: REQ-FXNEW-1\nname: \"New\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FXNOPE-001]\n---\n\nThe system shall be new.\n";
    lsp.did_open(&path, "markdown", text);
    let d = lsp.wait_for_diagnostics(&path, WAIT, has("E006")).expect("E006 on the unsaved new file");
    assert!(has("E103")(&d), "and the whole-model E103 for its dangling derivedFrom: {d}");
    assert!(!path.exists(), "nothing is written");
    lsp.shutdown();
}

#[test]
fn a_change_in_a_parent_requirement_updates_its_childs_findings() {
    let (mut lsp, model) = start(&[CHILD, PARENT]);
    let parent = model.join(PARENT);
    let child = model.join(CHILD);
    let disk = std::fs::read_to_string(&parent).unwrap();

    lsp.did_change(&parent, 2, &disk.replace("id: REQ-FXPARENT-001", "id: REQ-FXPARENT-009"));
    assert!(lsp.wait_for_diagnostics(&child, WAIT, has("E103")).is_some(), "the child's derivedFrom no longer resolves");

    lsp.did_change(&parent, 3, &disk);
    assert!(lsp.wait_for_diagnostics(&child, WAIT, lacks("E103")).is_some(), "reverting the parent clears the child's E103");
    lsp.shutdown();
}

#[test]
fn closing_an_unsaved_buffer_restores_the_disk_diagnostics() {
    let (mut lsp, model) = start(&[CHILD, PARENT]);
    let parent = model.join(PARENT);
    let child = model.join(CHILD);
    let disk = std::fs::read_to_string(&parent).unwrap();
    let before = dir_hash(&model);

    lsp.did_change(&parent, 2, &disk.replace("id: REQ-FXPARENT-001", "id: REQ-FXPARENT-009"));
    assert!(lsp.wait_for_diagnostics(&child, WAIT, has("E103")).is_some());

    lsp.did_close(&parent);
    // Earlier publishes for the parent are still queued; the last one clears it.
    let closed = lsp.wait_for_diagnostics(&parent, WAIT, |p| codes(p).is_empty());
    assert!(closed.is_some(), "a closed document's diagnostics are cleared");
    assert!(lsp.wait_for_diagnostics(&child, WAIT, lacks("E103")).is_some(), "the child is back to the disk state");
    assert_eq!(dir_hash(&model), before, "the file on disk is never modified");
    assert_eq!(std::fs::read_to_string(&parent).unwrap(), disk);
    lsp.shutdown();
}

#[test]
fn on_save_the_disk_wins() {
    let (mut lsp, model) = start(&["Requirements/REQ-FX-001.md"]);
    let path = model.join("Requirements/REQ-FX-001.md");
    let disk = std::fs::read_to_string(&path).unwrap();
    lsp.did_change(&path, 2, &disk.replace("id: REQ-FX-001", "id: REQ-FX-1"));
    assert!(lsp.wait_for_diagnostics(&path, WAIT, has("E006")).is_some());

    // Saved content differs from the buffer (another tool formatted it): the file is the truth.
    std::fs::write(&path, &disk).unwrap();
    lsp.did_save(&path, None);
    assert!(lsp.wait_for_diagnostics(&path, WAIT, lacks("E006")).is_some(), "after save, diagnostics follow the file");
    lsp.shutdown();
}

#[test]
fn validate_on_type_false_validates_saved_content_only() {
    let model = fixture_copy();
    let path = model.join("Requirements/REQ-FX-001.md");
    let disk = std::fs::read_to_string(&path).unwrap();
    let mut lsp = Lsp::start(&model);
    // The namespaced form, as an editor's settings section would send it.
    lsp.initialize_with_options(json!({"syscribe": {"validateOnType": false, "validateDebounceMs": 30}}));
    lsp.did_open(&path, "markdown", &disk);
    lsp.wait_for_diagnostics(&path, WAIT, |_| true).expect("diagnostics on open");

    lsp.did_change(&path, 2, &disk.replace("id: REQ-FX-001", "id: REQ-FX-1"));
    assert!(lsp.wait_for_diagnostics(&path, Duration::from_millis(600), |_| true).is_none(), "no publish from didChange");
    lsp.shutdown();
}

// ---- Latency (the document-local pass under 100 ms on 10,000 elements) ---------------------------

fn synthetic_model(n: usize) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-lsp-vot-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..n {
        let pkg = root.join(format!("Pkg{:03}", i % 100));
        std::fs::create_dir_all(&pkg).unwrap();
        let (file, text) = match i % 3 {
            0 => (
                format!("REQ-SYN-{i:05}.md"),
                format!("---\ntype: Requirement\nid: REQ-SYN-{i:05}\nname: \"Requirement {i}\"\nstatus: draft\nreqDomain: software\n---\n\nThe system shall {i}.\n"),
            ),
            1 => (
                format!("TC-SYN-{i:05}.md"),
                format!("---\ntype: TestCase\nid: TC-SYN-{i:05}\nname: \"Test {i}\"\nstatus: draft\ntestLevel: L1\nverifies: [REQ-SYN-{:05}]\n---\n", i - 1),
            ),
            _ => (format!("Part{i:05}.md"), format!("---\ntype: PartDef\nname: Part{i:05}\n---\n\nPart {i}.\n")),
        };
        std::fs::write(pkg.join(file), text).unwrap();
    }
    root
}

fn is_publish_for(n: &Value, path: &Path) -> bool {
    n["method"] == "textDocument/publishDiagnostics" && n["params"]["uri"] == file_uri(path).as_str()
}

#[test]
#[ignore = "builds a 10,000-element model; run with --ignored, in release for the GH #429 whole-model target"]
fn the_document_local_pass_answers_in_under_100_ms_on_10k_elements() {
    let model = synthetic_model(10_000);
    let req = model.join("Pkg000/REQ-SYN-00000.md");
    let disk = std::fs::read_to_string(&req).unwrap();
    let mut lsp = Lsp::start(&model);
    lsp.initialize_with_options(json!({"validateDebounceMs": 0}));
    lsp.did_open(&req, "markdown", &disk);
    while !is_publish_for(&lsp.next_notification(), &req) {}
    let mut fast = Vec::new();
    let mut full = Vec::new();
    for v in 0..8 {
        // Every edit is a new overlay state (a new name), so no pass is answered from the memo of an
        // earlier one (GH #429); every other edit also breaks the id.
        let named = disk.replace("name: \"Requirement 0\"", &format!("name: \"Requirement 0 v{v}\""));
        let text = if v % 2 == 0 { named.replace("id: REQ-SYN-00000", "id: REQ-SYN-0") } else { named };
        let t = std::time::Instant::now();
        lsp.did_change(&req, v + 2, &text);
        // First publish: the document-local pass; second: the whole-model pass.
        while !is_publish_for(&lsp.next_notification(), &req) {}
        let f = t.elapsed().as_secs_f64() * 1000.0;
        while !is_publish_for(&lsp.next_notification(), &req) {}
        let w = t.elapsed().as_secs_f64() * 1000.0;
        if v > 0 {
            fast.push(f);
            full.push(w);
        }
    }
    lsp.shutdown();
    let _ = std::fs::remove_dir_all(&model);
    fast.sort_by(|a, b| a.partial_cmp(b).unwrap());
    full.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (f, w) = (fast[fast.len() / 2], full[full.len() / 2]);
    eprintln!("10k elements, median of 7: document-local pass {f:.1} ms, whole-model pass {w:.1} ms (debounce 0)");
    assert!(f < 100.0, "document-local pass: {f:.1} ms on 10,000 elements");
    // GH #429 (REQ-TRS-LSP-053): the whole-model findings after a one-file edit within 300 ms in a
    // release build (the incremental revalidation; a debug build is several times slower).
    if !cfg!(debug_assertions) {
        assert!(w <= 300.0, "whole-model pass: {w:.1} ms on 10,000 elements (target 300 ms)");
    }
}
