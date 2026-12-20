//! TC-TRS-VARVAL-006 (REQ-TRS-VARVAL-005 #show, GH #601, `ADR-SYS-VARVAL-001` rule 5 and owner decision 5): the
//! web detail panel lists every alternative of an attribute with its value and condition, and a value bound to a
//! feature parameter with the parameter it reads. An element with neither shows no such section.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use syscribe_model::config::ValidateConfig;
use syscribe_model::walker::walk_model;
use syscribe_server::build_router;
use syscribe_server::state::new_state;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn model() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-varval-panel-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(
        &root,
        "Features/_index.md",
        "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - {name: Grid, mandatory: true, groupKind: alternative, isAbstract: true}\n  - {name: Grid.EU, groupKind: optional}\n  - {name: Grid.US, groupKind: optional}\n  - name: Inv\n    mandatory: true\n    parameters:\n      - {name: limitV, type: ScalarValues::Real, unit: V, default: 200}\n---\n\nThe feature model.\n",
    );
    write(
        &root,
        "Arch/Inverter.md",
        "---\ntype: PartDef\nname: Inverter\nfeatures:\n  - {name: maxV, value: 253, unit: V, appliesWhen: Features::Grid::EU}\n  - {name: maxV, value: 132, unit: V, appliesWhen: Features::Grid::US}\n  - {name: limit, value: \"{{Features::Inv.limitV}}\", unit: V}\n  - {name: plain, value: 7}\n---\n\nTrips at {{Inverter.maxV}}.\n",
    );
    write(&root, "Arch/Plain.md", "---\ntype: PartDef\nname: Plain\nfeatures:\n  - {name: x, value: 1}\n---\n\nNothing varies.\n");
    root
}

async fn get(root: &Path, uri: &str) -> (StatusCode, String) {
    let elements = walk_model(root).unwrap();
    let config = ValidateConfig::with_model_root(root);
    let (shared, reload_tx) = new_state(elements, String::new(), config, root.to_path_buf());
    let app = build_router(shared, reload_tx);
    let resp = app.oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[tokio::test]
async fn the_detail_panel_lists_every_alternative_with_its_condition() {
    let root = model();
    let (status, html) = get(&root, "/ui/detail/Arch/Inverter").await;
    assert_eq!(status, StatusCode::OK);
    let sec = html.split("Variant values").nth(1).unwrap_or_else(|| panic!("no Variant values section: {html}"));
    let sec = sec.split("</table>").next().unwrap();
    assert!(sec.contains("maxV") && sec.contains("253 V") && sec.contains("Features::Grid::EU"), "{sec}");
    assert!(sec.contains("132 V") && sec.contains("Features::Grid::US"), "{sec}");
    assert!(sec.contains("bound to Features::Inv.limitV"), "{sec}");
    assert!(!sec.contains("plain"), "a value that does not vary is not listed: {sec}");
    // the body keeps the variant-dependent reference as written
    assert!(html.contains("{{Inverter.maxV}}"), "{html}");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_element_whose_values_do_not_vary_has_no_such_section() {
    let root = model();
    let (status, html) = get(&root, "/ui/detail/Arch/Plain").await;
    assert_eq!(status, StatusCode::OK);
    assert!(!html.contains("Variant values"), "{html}");
    let _ = std::fs::remove_dir_all(&root);
}
