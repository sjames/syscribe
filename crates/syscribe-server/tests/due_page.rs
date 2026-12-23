//! TC-TRS-RECUR-008 (GH #638, `ADR-SYS-RECUR-001` D7): the web Agenda page `/due` lists the recurring and
//! expiring elements as of the date its picker gives, and the detail panel of a recurring element names
//! its next due date.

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
async fn the_agenda_page_lists_the_items_as_of_the_picked_date() {
    let (s, html) = get(&life(), "/due?asOf=2026-12-23").await;
    assert_eq!(s, StatusCode::OK);
    assert!(html.contains("type=\"date\""), "an as-of picker: {html}");
    assert!(html.contains("2026-12-23"), "{html}");
    assert!(html.contains("PI-LIFE-004") && html.contains("soon") && html.contains("2027-01-01"), "{html}");
    assert!(html.contains("DOC-002") && html.contains("expiring"), "{html}");
    let (s, html) = get(&life(), "/due?asOf=2027-06-01").await;
    assert_eq!(s, StatusCode::OK);
    assert!(html.contains("overdue"), "{html}");
}

#[tokio::test]
async fn the_detail_panel_of_a_recurring_element_names_its_next_due_date() {
    let (s, html) = get(&life(), "/ui/detail/Goals::PI-LIFE-004").await;
    assert_eq!(s, StatusCode::OK);
    assert!(html.contains("Next due"), "{html}");
    assert!(html.contains("Last done") && html.contains("2026-12-01"), "{html}");
}
