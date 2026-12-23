//! ADR-SYS-USERTYPE-001 (REQ-TRS-USERTYPE-007, TC-TRS-USERTYPE-007): the web detail panel of an
//! element of a declared project type shows its type and its declared fields, typed, in the
//! declared unit, defaults marked; the tree lists it under its declared type.

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use syscribe_model::config::ValidateConfig;
use syscribe_model::walker::walk_model;
use syscribe_server::build_router;
use syscribe_server::state::new_state;

fn life() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/life/model")
}

async fn get(root: &Path, uri: &str) -> (StatusCode, String) {
    let config = ValidateConfig::with_model_root(root);
    let elements = walk_model(root).unwrap();
    let (shared, reload_tx) = new_state(elements, String::new(), config, root.to_path_buf());
    let app = build_router(shared, reload_tx);
    let resp = app.oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn the_detail_panel_shows_the_declared_fields() {
    let (s, html) = get(&life(), "/ui/detail/Habits::HAB-002").await;
    assert_eq!(s, StatusCode::OK);
    assert!(html.contains("Habit fields"), "{html}");
    assert!(html.contains("<th>target</th><td>30 min</td>"), "{html}");
    assert!(html.contains("<th>streak</th><td>0 (default)</td>"), "{html}");
    assert!(html.contains("Habit"), "{html}");
}

#[tokio::test]
async fn the_tree_and_the_api_name_the_declared_type() {
    let (s, html) = get(&life(), "/ui/tree?parent=Habits").await;
    assert_eq!(s, StatusCode::OK);
    assert!(html.contains("HAB-001"), "{html}");
    let (s, json) = get(&life(), "/api/elements?type=Habit").await;
    assert_eq!(s, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let n = v.as_array().map(|a| a.len()).or_else(|| v["elements"].as_array().map(|a| a.len())).unwrap_or(0);
    assert_eq!(n, 3, "{json}");
}
