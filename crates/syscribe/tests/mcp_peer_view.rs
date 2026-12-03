//! REQ-TRS-REPO-008 (GH #545, ADR-SYS-REPO-001 §6) — the `syscribe mcp` read tools
//! resolve and show the peer elements of a `[repos]` composition read-only, tagged
//! with their repo, as the CLI read queries do; the write tools refuse them.
//!
//! Runs against a temp copy of `qual/fixtures/TC-TRS-REPO` (the composing `clean`
//! model mounts its `sensing` peer as `Sensing`).

mod common;
use common::*;
use serde_json::json;

fn repo_mcp() -> (Mcp, std::path::PathBuf) {
    let model = repo_fixture_copy();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    (mcp, model)
}

fn is_error(res: &serde_json::Value) -> bool {
    res.get("isError").and_then(|v| v.as_bool()) == Some(true) || res.get("error").is_some()
}

#[test]
fn mcp_get_element_returns_peer_requirement_by_stable_id() {
    let (mut mcp, _) = repo_mcp();
    let v = mcp.call_tool("get_element", json!({"ref": "REQ-SEN-001"}));
    assert_eq!(v["repo"], "sensing", "{v}");
    assert_eq!(v["readOnly"], true, "{v}");
    assert_eq!(v["id"], "REQ-SEN-001", "{v}");
    assert_eq!(v["type"], "Requirement", "{v}");
    assert!(v["file"].as_str().unwrap().ends_with("sensing/model/Reqs/REQ-SEN-001.md"), "{v}");

    let d = mcp.call_tool("get_element", json!({"ref": "REQ-SEN-001", "detail": true}));
    assert_eq!(d["repo"], "sensing", "{d}");
    assert!(d["doc"].as_str().unwrap().contains("report the temperature"), "{d}");
    assert_eq!(d["frontmatter"]["status"], "approved", "{d}");
}

#[test]
fn mcp_get_element_returns_peer_part_by_mount_path() {
    let (mut mcp, _) = repo_mcp();
    let v = mcp.call_tool("get_element", json!({"ref": "Sensing::SensorUnit"}));
    assert_eq!(v["repo"], "sensing", "{v}");
    assert_eq!(v["qname"], "Sensing::SensorUnit", "shown under its mount path: {v}");
    assert_eq!(v["peerQualifiedName"], "SensingModule::SensorUnit", "{v}");
    assert_eq!(v["type"], "PartDef", "{v}");
    assert!(v["file"].as_str().unwrap().ends_with("SensingModule/SensorUnit.md"), "{v}");
}

#[test]
fn mcp_get_element_local_element_has_no_repo_tag() {
    let (mut mcp, _) = repo_mcp();
    let v = mcp.call_tool("get_element", json!({"ref": "REQ-HUB-001"}));
    assert_eq!(v["id"], "REQ-HUB-001", "{v}");
    assert!(v.get("repo").is_none() && v.get("readOnly").is_none(), "{v}");
}

#[test]
fn mcp_check_ref_resolves_peer_element() {
    let (mut mcp, _) = repo_mcp();
    let v = mcp.call_tool("check_ref", json!({"ref": "Sensing::SensorUnit"}));
    assert_eq!(v["resolved"], true, "{v}");
    assert_eq!(v["repo"], "sensing", "{v}");
    assert_eq!(v["type"], "PartDef", "{v}");
    let none = mcp.call_tool("check_ref", json!({"ref": "Sensing::NoSuchPart"}));
    assert_eq!(none["resolved"], false, "{none}");
}

#[test]
fn mcp_search_includes_peer_elements_with_repo() {
    let (mut mcp, _) = repo_mcp();
    let v = mcp.call_tool("search", json!({"query": "SensorUnit"}));
    let results = v["results"].as_array().expect("results");
    let hit = results
        .iter()
        .find(|r| r["qname"] == "Sensing::SensorUnit")
        .unwrap_or_else(|| panic!("peer SensorUnit in {v}"));
    assert_eq!(hit["repo"], "sensing", "{v}");
    assert!(results.iter().filter(|r| r.get("repo").is_none()).all(|r| !r["qname"].as_str().unwrap().starts_with("SensingModule")), "{v}");
}

#[test]
fn mcp_trace_and_evidence_on_peer_requirement_list_local_verifiers() {
    let (mut mcp, _) = repo_mcp();
    let t = mcp.call_tool("trace", json!({"ref": "REQ-SEN-001"}));
    assert_eq!(t["ref"]["repo"], "sensing", "{t}");
    let ver: Vec<&str> = t["verifiedBy"].as_array().unwrap().iter().filter_map(|e| e["id"].as_str()).collect();
    assert_eq!(ver, ["TC-HUB-001"], "{t}");

    let e = mcp.call_tool("evidence", json!({"ref": "REQ-SEN-001"}));
    assert_eq!(e["repo"], "sensing", "{e}");
    let chain: Vec<&str> = e["chain"].as_array().unwrap().iter().filter_map(|c| c["testCase"].as_str()).collect();
    assert_eq!(chain, ["TC-HUB-001"], "{e}");
}

#[test]
fn mcp_impact_and_neighbors_on_peer_element_reach_local_referrers() {
    let (mut mcp, _) = repo_mcp();
    let i = mcp.call_tool("impact", json!({"ref": "Sensing::SensorUnit"}));
    assert_eq!(i["root"]["repo"], "sensing", "{i}");
    let affected: Vec<&str> = i["affected"].as_array().unwrap().iter().filter_map(|a| a["qname"].as_str()).collect();
    assert!(affected.contains(&"Products::HomeHub"), "{i}");
    let up = mcp.call_tool("impact", json!({"ref": "Sensing::SensorUnit", "direction": "upstream"}));
    assert_eq!(up["total"], 0, "links inside the peer are not followed: {up}");

    let n = mcp.call_tool("neighbors", json!({"ref": "Sensing::SensorUnit"}));
    assert!(n["in"].as_array().unwrap().iter().any(|e| e["qname"] == "Products::HomeHub"), "{n}");
    let out = n["out"].as_array().unwrap();
    assert!(out.iter().any(|e| e["edge"] == "supertype" && e["qname"] == "Sensing::SensorBase" && e["repo"] == "sensing"), "{n}");
}

#[test]
fn mcp_write_tool_refuses_peer_element() {
    let (mut mcp, model) = repo_mcp();
    let peer_file = model.join("../../sensing/model/Reqs/REQ-SEN-001.md");
    let before = std::fs::read_to_string(&peer_file).unwrap();
    let res = mcp.call_tool_raw(
        "update_element",
        json!({"ref": "REQ-SEN-001", "fields": {"status": "verified"}, "dry_run": false}),
    );
    assert!(is_error(&res), "a write naming a peer element is refused: {res}");
    assert!(res.to_string().contains("read-only element of repo `sensing`"), "refusal says why: {res}");
    let del = mcp.call_tool_raw("delete_element", json!({"ref": "Sensing::SensorUnit", "dry_run": false}));
    assert!(is_error(&del) && del.to_string().contains("read-only"), "{del}");
    assert_eq!(std::fs::read_to_string(&peer_file).unwrap(), before, "peer file untouched");
}

#[test]
fn mcp_without_repos_a_peer_id_stays_unresolved() {
    let model = fixture_copy();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool_raw("get_element", json!({"ref": "REQ-SEN-001"}));
    assert!(is_error(&res), "{res}");
    let s = mcp.call_tool("search", json!({"query": "SensorUnit"}));
    assert!(s["results"].as_array().unwrap().iter().all(|r| r.get("repo").is_none()), "{s}");
}
