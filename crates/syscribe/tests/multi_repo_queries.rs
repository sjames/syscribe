//! REQ-TRS-REPO-003 / REQ-TRS-REPO-004 (ADR-SYS-REPO-001 §6): the read queries
//! and interface analyses see the peer elements of a `[repos]` composition,
//! tagged with their repo. Runs the binary against the qualification fixture
//! `qual/fixtures/TC-TRS-REPO/clean/model`, whose `sensing` peer is mounted as
//! `Sensing` (`SensingModule` in the peer).

use std::path::PathBuf;
use std::process::Command;

fn model() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../qual/fixtures/TC-TRS-REPO/clean/model")
}

/// (exit code, stdout).
fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model()).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
}

fn json(args: &[&str]) -> serde_json::Value {
    let (code, out) = run(args);
    assert_eq!(code, 0, "{args:?}: {out}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {out}"))
}

#[test]
fn check_ref_resolves_a_peer_id_and_a_mount_path() {
    for r in ["REQ-SEN-001", "Sensing::SensorUnit"] {
        let (code, out) = run(&["check-ref", r]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("[repo sensing]") && !out.contains("unresolved"), "{out}");
    }
    let (_, out) = run(&["check-ref", "Sensing::SensorUnit"]);
    assert!(out.contains("type      PartDef") && out.contains("peerName  SensingModule::SensorUnit"), "{out}");
}

#[test]
fn show_prints_a_peer_element_read_only() {
    let (code, out) = run(&["show", "Sensing::SensorUnit"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("# Sensing::SensorUnit [repo sensing]"), "{out}");
    assert!(out.contains("read-only") && out.contains("The sensor unit."), "{out}");
    // The local element typed by it is listed (no reverse index needed).
    assert!(out.contains("Products::HomeHub"), "{out}");
}

#[test]
fn links_types_a_peer_target() {
    let (_, out) = run(&["links", "Products::HomeHub"]);
    assert!(out.contains("| feature.typedBy | Sensing::SensorUnit | PartDef [repo sensing] |"), "{out}");
}

#[test]
fn list_json_adds_peer_elements_only_with_repos() {
    let local = json(&["list", "PartDef", "--json"]);
    assert!(local.as_array().unwrap().iter().all(|e| e.get("repo").is_none()), "{local}");
    let all = json(&["list", "PartDef", "--repos", "--json"]);
    let board = all
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Board")
        .unwrap_or_else(|| panic!("no peer Board: {all}"));
    assert_eq!(board["repo"], "sensing");
    assert_eq!(board["qualifiedName"], "Sensing::Board");
    assert_eq!(board["peerQualifiedName"], "SensingModule::Board");
}

#[test]
fn impact_json_accepts_a_peer_root() {
    let v = json(&["impact", "REQ-SEN-001", "--format", "json"]);
    assert_eq!(v["root"]["repo"], "sensing", "{v}");
    assert_eq!(v["root"]["id"], "REQ-SEN-001", "{v}");
    let nodes = v["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["id"] == "TC-HUB-001" && n["via"] == "verifiedBy"), "{v}");
    assert!(nodes.iter().any(|n| n["qname"] == "Products::HwAdapter" && n["via"] == "satisfiedBy"), "{v}");
    // Upstream of a peer element is inside its repo: not followed.
    let up = json(&["impact", "REQ-SEN-001", "--direction", "upstream", "--format", "json"]);
    assert!(up["nodes"].as_array().unwrap().is_empty(), "{up}");
}

#[test]
fn who_verifies_and_trace_accept_a_peer_root() {
    for c in ["who-verifies", "trace"] {
        let (code, out) = run(&[c, "REQ-SEN-001"]);
        assert_eq!(code, 0, "{c}: {out}");
        assert!(out.contains("TC-HUB-001") && out.contains("[repo sensing]"), "{c}: {out}");
    }
}

#[test]
fn n2_json_carries_the_peer_axis_entry() {
    let v = json(&["n2", "Products::HomeHub", "--format", "json"]);
    assert_eq!(v["elements"], serde_json::json!(["SensorUnit"]), "{v}");
    let peers = v["peers"].as_array().unwrap_or_else(|| panic!("no peers: {v}"));
    assert_eq!(peers.len(), 1, "{v}");
    assert_eq!(peers[0]["repo"], "sensing");
    assert_eq!(peers[0]["qualifiedName"], "Sensing::SensorUnit");
}

#[test]
fn connectivity_json_has_a_peer_leaf() {
    let v = json(&["connectivity", "Products::HomeHub", "--format", "json"]);
    let edges = v["edges"].as_array().unwrap();
    assert!(
        edges.iter().any(|e| e["from"] == "Products::HomeHub" && e["to"] == "Sensing::SensorUnit" && e["kind"] == "featureTyped"),
        "{v}"
    );
    let node = v["nodes"].as_array().unwrap().iter().find(|n| n["qualifiedName"] == "Sensing::SensorUnit").cloned();
    let node = node.unwrap_or_else(|| panic!("no peer node: {v}"));
    assert_eq!(node["repo"], "sensing");
    assert_eq!(node["type"], "PartDef");
    // A peer node is a leaf: SensorUnit's own supertype (inside the peer) is not followed.
    let all = json(&["connectivity", "Products::HomeHub", "--kinds", "featureTyped,supertype", "--format", "json"]);
    assert!(!all.to_string().contains("SensorBase"), "{all}");
}
