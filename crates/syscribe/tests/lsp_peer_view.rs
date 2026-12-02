//! REQ-TRS-REPO-008 (GH #545, ADR-SYS-REPO-001 §6) — `syscribe lsp` navigates to and
//! describes the peer elements of a `[repos]` composition, and no LSP-specific check
//! reports a cross-repo reference as unresolved.
//!
//! Runs against a temp copy of `qual/fixtures/TC-TRS-REPO` (the composing `clean`
//! model mounts its `sensing` peer as `Sensing`).

mod common;
use common::*;

/// `Products/HomeHub.md`, line 9: `    typedBy: Sensing::SensorUnit`.
const TYPED_BY_LINE: u32 = 9;
const TYPED_BY_CHAR: u32 = 20;

#[test]
fn lsp_definition_on_cross_repo_reference_targets_peer_file() {
    let model = repo_fixture_copy();
    let hub = model.join("Products/HomeHub.md");
    let text = std::fs::read_to_string(&hub).unwrap();
    assert!(text.lines().nth(TYPED_BY_LINE as usize).unwrap().contains("typedBy: Sensing::SensorUnit"));
    let peer = model.join("../../sensing/model/SensingModule/SensorUnit.md").canonicalize().unwrap();

    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let res = lsp.definition(&hub, TYPED_BY_LINE, TYPED_BY_CHAR);
    let uri = res.get("uri").and_then(|u| u.as_str()).unwrap_or_else(|| panic!("a location: {res}"));
    assert_eq!(uri, file_uri(&peer), "goes to the peer element's own file");
    assert_eq!(res["range"]["start"]["line"], 0, "{res}");
    lsp.shutdown();
}

#[test]
fn lsp_hover_on_cross_repo_reference_shows_peer_element_with_repo_tag() {
    let model = repo_fixture_copy();
    let hub = model.join("Products/HomeHub.md");

    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let res = lsp.hover(&hub, TYPED_BY_LINE, TYPED_BY_CHAR);
    let value = res["contents"]["value"].as_str().unwrap_or_else(|| panic!("hover markup: {res}"));
    assert!(value.contains("[repo sensing]"), "{value}");
    assert!(value.contains("PartDef"), "{value}");
    assert!(value.contains("Sensing::SensorUnit"), "{value}");
    assert!(value.contains("SensingModule::SensorUnit"), "peer-native name shown: {value}");
    assert!(value.contains("Read-only"), "{value}");
    lsp.shutdown();
}

#[test]
fn lsp_peer_reference_not_reported_unresolved_in_diagnostics() {
    let model = repo_fixture_copy();
    let hub = model.join("Products/HomeHub.md");
    let text = std::fs::read_to_string(&hub).unwrap();

    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    lsp.did_open(&hub, "markdown", &text);
    let params = lsp.wait_for_notification("textDocument/publishDiagnostics");
    let diags = params["diagnostics"].as_array().expect("diagnostics array");
    assert!(
        diags.iter().all(|d| !d["message"].as_str().unwrap_or("").contains("Sensing::SensorUnit")),
        "no diagnostic names the peer reference: {diags:?}"
    );
    lsp.shutdown();
}

#[test]
fn lsp_semantic_tokens_do_not_mark_peer_feature_unresolved() {
    // A copy of the fixture with a feature in the peer and a local element gated on it
    // by its mount path: the editor colours it as a feature, not as unresolved.
    let model = repo_fixture_copy();
    std::fs::write(
        model.join("../../sensing/model/SensingModule/FastSampling.md"),
        "---\ntype: FeatureDef\nid: FEAT-SEN-FAST\nname: FastSampling\n---\nFast sampling.\n",
    )
    .unwrap();
    let gated = model.join("Products/Gated.md");
    std::fs::write(&gated, "---\ntype: PartDef\nname: Gated\nappliesWhen: Sensing::FastSampling\n---\nGated part.\n").unwrap();

    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let res = lsp.semantic_tokens(&gated);
    let data: Vec<u64> = res["data"].as_array().expect("token data").iter().map(|v| v.as_u64().unwrap()).collect();
    assert!(!data.is_empty(), "the appliesWhen reference is coloured: {res}");
    for tok in data.chunks(5) {
        assert_eq!(tok[4] & 1, 0, "no token carries the `unresolved` modifier: {data:?}");
    }
    lsp.shutdown();
}
