//! Imported read-only requirements, phase 3 — the web detail panel (ADR-SYS-OVERLAY-001 point 8,
//! REQ-TRS-OVERLAY-009, TC-TRS-OVERLAY-017). `show`, `export-html` and MCP `get_element` are TC-TRS-OVERLAY-010,
//! in `crates/syscribe/tests/overlay.rs`.
//!
//! `GET /ui/detail/Imported/REQ-IMP-001` shows the import label, the origin, the overlay path and state, the
//! per-field origin and the overlay body as a "Local notes" section after the source text; a native
//! element's panel carries none of it.

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use syscribe_model::config::ValidateConfig;
use syscribe_model::walker::walk_model;
use syscribe_server::build_router;
use syscribe_server::state::new_state;

const BASE: &str = "Imported/REQ-IMP-001.md";
const OVERLAY: &str = "Overlays/Imported/REQ-IMP-001.md";
const BASE_TEXT: &str = "---\ntype: Requirement\nid: REQ-IMP-001\nname: Boot time\nextRef: reqif:OEM-1\norigin: {document: spec.reqif}\n---\n\nThe system shall boot within 2 s.\n";

fn temp_model() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("syscribe-server-overlay-display-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    let w = |rel: &str, text: &str| {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    w("Imported/_index.md", "---\ntype: Package\nname: Imported\nimportedFrom: reqif\n---\n");
    w(BASE, BASE_TEXT);
    w("Native/REQ-NAT-001.md", "---\ntype: Requirement\nid: REQ-NAT-001\nname: Native\nstatus: draft\n---\n\nThe system shall be native.\n");
    let elems = walk_model(&dir).unwrap();
    let hash = elems.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-IMP-001")).unwrap().imported.as_ref().unwrap().base_hash.clone();
    w(OVERLAY, &format!("---\ntype: Overlay\noverlays: REQ-IMP-001\nbaseHash: {hash}\nstatus: approved\n---\n\nWe read *boot* as a cold boot.\n"));
    dir
}

async fn detail(model_root: &Path, qname_path: &str) -> String {
    let elements = walk_model(model_root).expect("walk model");
    let config = ValidateConfig::with_model_root(model_root);
    let (shared, reload_tx) = new_state(elements, String::new(), config, model_root.to_path_buf());
    let app = build_router(shared, reload_tx);
    let resp = app.oneshot(Request::builder().uri(format!("/ui/detail/{qname_path}")).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    String::from_utf8(resp.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

#[tokio::test]
async fn tc017_web_detail_panel_shows_the_label_overlay_path_and_local_notes() {
    let root = temp_model();
    let html = detail(&root, "Imported/REQ-IMP-001").await;
    assert!(html.contains("Imported from reqif"), "{html}");
    assert!(html.contains("origin document") && html.contains("spec.reqif"), "{html}");
    assert!(html.contains(&format!("<code>{OVERLAY}</code>")), "{html}");
    assert!(html.contains("overlay-current"), "{html}");
    assert!(html.contains("<th>status</th><td class=\"field-origin\">overlay</td>"), "{html}");
    assert!(html.contains("<th>name</th><td class=\"field-origin\">base</td>"), "{html}");
    let doc = html.find("boot within 2 s").expect("source text");
    let notes = html.find("Local notes").expect("local notes section");
    assert!(doc < notes, "local notes after the source text: {html}");
    assert!(html[notes..].contains("<em>boot</em> as a cold boot"), "{html}");

    // a stale overlay is marked stale
    std::fs::write(root.join(BASE), BASE_TEXT.replace("2 s", "3 s")).unwrap();
    let html = detail(&root, "Imported/REQ-IMP-001").await;
    assert!(html.contains("overlay-stale") && html.contains("stale &mdash;"), "{html}");

    // a native element's panel carries none of it
    let native = detail(&root, "Native/REQ-NAT-001").await;
    for marker in ["detail-imported", "Local notes", "field-origin", "Imported from"] {
        assert!(!native.contains(marker), "{marker}: {native}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
