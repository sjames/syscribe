//! Imported read-only requirements, phase 2 — the web write routes (ADR-SYS-OVERLAY-001 point 6,
//! REQ-TRS-OVERLAY-008, TC-TRS-OVERLAY-009). The MCP and LSP halves of TC-TRS-OVERLAY-009 drive the
//! `syscribe` binary and live in `crates/syscribe/tests/overlay_mcp_lsp.rs`.
//!
//! The model holds an `importedFrom: reqif` package `Imported` with the base requirement `REQ-IMP-001`.
//! A `PUT` of a local field writes its overlay (created with `baseHash`); a `PUT` of a source-owned field,
//! a `DELETE` of the base and a `POST` into the imported package are refused and change nothing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use syscribe_model::config::ValidateConfig;
use syscribe_model::walker::walk_model;
use syscribe_server::build_router;
use syscribe_server::state::new_state;

const BASE: &str = "Imported/REQ-IMP-001.md";
const OVERLAY: &str = "Overlays/Imported/REQ-IMP-001.md";

fn temp_model() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("syscribe-server-overlay-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    let w = |rel: &str, text: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    w("Imported/_index.md", "---\ntype: Package\nname: Imported\nimportedFrom: reqif\n---\n");
    w(BASE, "---\ntype: Requirement\nid: REQ-IMP-001\nname: Boot time\nextRef: reqif:OEM-1\n---\n\nThe system shall boot within 2 s.\n");
    dir
}

fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.insert(p.strip_prefix(root).unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn changed(root: &Path, before: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let after = files(root);
    let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    keys.into_iter().filter(|k| before.get(*k) != after.get(*k)).cloned().collect()
}

async fn build_app(model_root: &Path) -> axum::Router {
    let elements = walk_model(model_root).expect("walk model");
    let config = ValidateConfig::with_model_root(model_root);
    let (shared, reload_tx) = new_state(elements, String::new(), config, model_root.to_path_buf());
    build_router(shared, reload_tx)
}

async fn call(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let req_body = match body {
        Some(b) => {
            builder = builder.header("content-type", "application/json");
            Body::from(serde_json::to_vec(&b).unwrap())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(builder.body(req_body).unwrap()).await.expect("router response");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn tc009_web_put_of_a_local_field_writes_the_overlay() {
    let root = temp_model();
    let before = files(&root);
    let app = build_app(&root).await;
    let (status, resp) = call(&app, "PUT", "/api/elements/Imported/REQ-IMP-001", Some(json!({"fields": {"status": "review"}, "dryRun": false}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(resp["written"], json!(true), "{resp:#?}");
    assert!(resp["diff"].as_str().unwrap_or_default().contains(OVERLAY), "the diff names the overlay: {resp:#?}");
    assert_eq!(changed(&root, &before), vec![OVERLAY.to_string()]);
    let ov = std::fs::read_to_string(root.join(OVERLAY)).unwrap();
    assert!(ov.contains("type: Overlay") && ov.contains("overlays: REQ-IMP-001") && ov.contains("baseHash: blake3:") && ov.contains("status: review"), "{ov}");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn tc009_web_put_of_a_source_owned_field_and_delete_of_a_base_are_refused() {
    let root = temp_model();
    let before = files(&root);
    let app = build_app(&root).await;
    let requests = [
        ("PUT", "/api/elements/Imported/REQ-IMP-001", Some(json!({"fields": {"name": "New"}, "dryRun": false}))),
        ("PUT", "/api/elements/Imported/REQ-IMP-001", Some(json!({"doc": "The system shall boot at once.\n", "dryRun": false}))),
        ("DELETE", "/api/elements/Imported/REQ-IMP-001?dryRun=false&force=true", None),
        ("POST", "/api/elements", Some(json!({"type": "Requirement", "parent": "Imported", "fields": {"name": "New one", "status": "draft"}, "doc": "It shall.\n", "dryRun": false}))),
    ];
    for (method, uri, body) in requests {
        let (status, resp) = call(&app, method, uri, body).await;
        assert_eq!(status, StatusCode::OK, "{method} {uri}");
        assert_eq!(resp["written"], json!(false), "{method} {uri} must refuse: {resp:#?}");
        assert!(resp["reason"].as_str().unwrap_or_default().contains("reqif"), "{method} {uri} names the label: {resp:#?}");
    }
    assert!(changed(&root, &before).is_empty(), "{:?}", changed(&root, &before));
    let _ = std::fs::remove_dir_all(&root);
}
