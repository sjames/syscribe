//! REQ-TRS-REPO-008 (GH #545, ADR-SYS-REPO-001 §6) — the web browser renders and
//! returns the peer elements of a `[repos]` composition read-only, tagged with their
//! repo and with no edit controls; the write routes refuse them.
//!
//! Driven in-process against the real router (`build_router` + `new_state`, as
//! `main` builds it) over a temp copy of `qual/fixtures/TC-TRS-REPO` (the composing
//! `clean` model mounts its `sensing` peer as `Sensing`).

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

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for entry in std::fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let to = dst.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), &to).unwrap();
        }
    }
}

/// A temp copy of the composition fixture; returns the composing model root.
fn repo_fixture_copy() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let base = std::env::temp_dir().join(format!(
        "syscribe-server-peer-view-{}-{}-{}",
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qual/fixtures/TC-TRS-REPO");
    for part in ["clean", "sensing"] {
        copy_dir(&src.join(part), &base.join(part));
    }
    base.join("clean/model")
}

fn app_for(model_root: &Path) -> axum::Router {
    let elements = walk_model(model_root).expect("walk fixture model");
    let config = ValidateConfig::with_model_root(model_root);
    let (shared, reload_tx) = new_state(elements, String::new(), config, model_root.to_path_buf());
    build_router(shared, reload_tx)
}

async fn call(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, String) {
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
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn api_element_returns_peer_requirement_by_stable_id() {
    let app = app_for(&repo_fixture_copy());
    let (status, body) = call(&app, "GET", "/api/elements/REQ-SEN-001", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["repo"], "sensing", "{v}");
    assert_eq!(v["readOnly"], true, "{v}");
    assert_eq!(v["id"], "REQ-SEN-001", "{v}");
    assert_eq!(v["type"], "Requirement", "{v}");
    assert_eq!(v["name"], "Sense temperature", "{v}");
    assert_eq!(v["peerQualifiedName"], "Reqs::REQ-SEN-001", "{v}");
    assert!(v["filePath"].as_str().unwrap().ends_with("sensing/model/Reqs/REQ-SEN-001.md"), "{v}");
}

#[tokio::test]
async fn api_element_returns_peer_part_by_mount_path_and_peer_qname() {
    let app = app_for(&repo_fixture_copy());
    for path in ["/api/elements/Sensing::SensorUnit", "/api/elements/Sensing/SensorUnit", "/api/elements/SensingModule::SensorUnit"] {
        let (status, body) = call(&app, "GET", path, None).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["repo"], "sensing", "{path}: {v}");
        assert_eq!(v["qualifiedName"], "Sensing::SensorUnit", "shown under its mount path: {v}");
        assert_eq!(v["type"], "PartDef", "{v}");
    }
}

#[tokio::test]
async fn api_element_local_element_json_has_no_peer_keys() {
    let app = app_for(&repo_fixture_copy());
    let (status, body) = call(&app, "GET", "/api/elements/Products::HomeHub", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 5, "only the five local keys: {v}");
    for k in ["repo", "readOnly", "peerQualifiedName", "id"] {
        assert!(v.get(k).is_none(), "{k} absent on a local element: {v}");
    }
}

#[tokio::test]
async fn ui_detail_renders_peer_element_read_only_without_edit_controls() {
    let app = app_for(&repo_fixture_copy());
    let (status, html) = call(&app, "GET", "/ui/detail/Sensing::SensorUnit", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("SensorUnit"), "{html}");
    assert!(html.contains("repo sensing"), "tagged with its repo: {html}");
    assert!(html.contains("detail-readonly") && html.contains("Read-only"), "read-only notice: {html}");
    assert!(html.contains("Sensing::SensorUnit"), "shown under its mount path: {html}");
    assert!(!html.contains("btn-edit") && !html.contains("detail-edit-mode") && !html.contains("saveElement"), "no edit controls: {html}");

    let (_, req) = call(&app, "GET", "/ui/detail/REQ-SEN-001", None).await;
    assert!(req.contains("Sense temperature") && req.contains("repo sensing"), "{req}");
}

#[tokio::test]
async fn ui_detail_local_element_keeps_edit_controls_and_no_repo_tag() {
    let app = app_for(&repo_fixture_copy());
    let (_, html) = call(&app, "GET", "/ui/detail/Products::HomeHub", None).await;
    assert!(html.contains("btn-edit") && html.contains("detail-edit-mode"), "{html}");
    assert!(!html.contains("badge-repo") && !html.contains("detail-readonly"), "{html}");
}

#[tokio::test]
async fn write_routes_refuse_peer_element() {
    let model = repo_fixture_copy();
    let peer_file = model.join("../../sensing/model/SensingModule/SensorUnit.md");
    let before = std::fs::read(&peer_file).unwrap();
    let app = app_for(&model);

    let (status, body) = call(
        &app,
        "PUT",
        "/api/elements/Sensing::SensorUnit",
        Some(json!({"fields": {"isAbstract": true}, "dryRun": false})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["written"], false, "{v}");
    assert!(v["reason"].as_str().unwrap_or("").contains("read-only element of repo `sensing`"), "{v}");

    let (_, body) = call(&app, "DELETE", "/api/elements/Sensing::SensorUnit?dryRun=false", None).await;
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["written"], false, "{v}");
    assert!(v["reason"].as_str().unwrap_or("").contains("read-only"), "{v}");

    assert_eq!(std::fs::read(&peer_file).unwrap(), before, "peer file untouched");
}

#[tokio::test]
async fn without_repos_a_peer_reference_is_not_found() {
    // The single-repo fixture used by the other server tests: no `[repos]`.
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qual/fixtures/TC-TRS-LINK-005/none");
    let app = app_for(&model);
    let (status, _) = call(&app, "GET", "/api/elements/REQ-SEN-001", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, html) = call(&app, "GET", "/ui/detail/Sensing::SensorUnit", None).await;
    assert!(html.contains("Element not found."), "{html}");
}

// ── REQ-TRS-REPO-011 (GH #548): "linked from" on the peer detail panel ──────────

#[tokio::test]
async fn ui_detail_peer_requirement_lists_local_referrers_under_linked_from() {
    let app = app_for(&repo_fixture_copy());
    let (status, html) = call(&app, "GET", "/ui/detail/REQ-SEN-001", None).await;
    assert_eq!(status, StatusCode::OK);
    let section = html.split("detail-linked-from").nth(1).unwrap_or_else(|| panic!("a linked-from section: {html}"));
    assert!(section.contains("Linked from"), "{html}");
    assert!(section.contains("TC-HUB-001") && section.contains("verifies"), "the local verifier: {html}");
    assert!(section.contains("hx-get=\"/ui/detail/Tests::TC-HUB-001\""), "linked to its panel: {html}");
    assert!(section.contains("Products::HwAdapter") && section.contains("satisfies"), "{html}");
}

#[tokio::test]
async fn ui_detail_local_element_has_no_linked_from_section() {
    let app = app_for(&repo_fixture_copy());
    let (_, html) = call(&app, "GET", "/ui/detail/Products::HomeHub", None).await;
    assert!(!html.contains("detail-linked-from") && !html.contains("Linked from"), "{html}");
}
