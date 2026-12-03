//! REQ-TRS-REPO-011 (GH #548, ADR-SYS-REPO-001 §6) — `syscribe lsp` references and
//! workspace symbols include the peer elements of a `[repos]` composition; rename on a
//! peer element stays refused.
//!
//! Runs against a temp copy of `qual/fixtures/TC-TRS-REPO` (the composing `clean`
//! model mounts its `sensing` peer as `Sensing`).

mod common;
use common::*;

/// `Products/HomeHub.md`, line 9: `    typedBy: Sensing::SensorUnit`.
const TYPED_BY_LINE: u32 = 9;
const TYPED_BY_CHAR: u32 = 20;

#[test]
fn lsp_references_on_cross_repo_reference_returns_local_locations() {
    let model = repo_fixture_copy();
    let hub = model.join("Products/HomeHub.md");
    let peer = model.join("../../sensing/model/SensingModule/SensorUnit.md").canonicalize().unwrap();

    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let res = lsp.references(&hub, TYPED_BY_LINE, TYPED_BY_CHAR);
    let uris: Vec<&str> = res.as_array().unwrap_or_else(|| panic!("a location list: {res}")).iter().filter_map(|l| l["uri"].as_str()).collect();
    let hub_uri = file_uri(&hub.canonicalize().unwrap());
    assert!(uris.iter().any(|u| *u == hub_uri || *u == file_uri(&hub)), "HomeHub.md references the peer SensorUnit: {res}");
    assert!(uris.contains(&file_uri(&peer).as_str()), "the declaration is the peer file: {res}");
    lsp.shutdown();
}

#[test]
fn lsp_workspace_symbol_includes_peer_element_with_repo_label() {
    let model = repo_fixture_copy();
    let peer = model.join("../../sensing/model/SensingModule/SensorUnit.md").canonicalize().unwrap();

    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let res = lsp.workspace_symbol("SensorUnit");
    let syms = res.as_array().unwrap_or_else(|| panic!("symbols: {res}"));
    let s = syms
        .iter()
        .find(|s| s["location"]["uri"] == file_uri(&peer))
        .unwrap_or_else(|| panic!("peer SensorUnit among the symbols: {res}"));
    assert!(s["name"].as_str().unwrap().contains("[repo sensing]"), "{s}");
    assert_eq!(s["containerName"], "Sensing::SensorUnit", "{s}");
    lsp.shutdown();
}

#[test]
fn lsp_rename_on_peer_element_is_refused_as_read_only() {
    let model = repo_fixture_copy();
    let hub = model.join("Products/HomeHub.md");

    let mut lsp = Lsp::start(&model);
    lsp.initialize();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lsp.prepare_rename(&hub, TYPED_BY_LINE, TYPED_BY_CHAR)));
    let msg = match result {
        Ok(v) => panic!("rename on a peer element is refused, got {v}"),
        Err(p) => p.downcast_ref::<String>().cloned().unwrap_or_default(),
    };
    assert!(msg.contains("read-only element of repo `sensing`"), "says why: {msg}");
}
