//! REQ-TRS-REPO-011 (GH #548, ADR-SYS-REPO-001 §6) — the remaining `syscribe mcp` read
//! tools include the peer elements of a `[repos]` composition read-only: `list_by_type`
//! and the coverage tools take an opt-in `repos` flag, `search_text` includes peer
//! matches, and `follow`, `tree`, `children`, `context` and `graph_query` accept a peer
//! element as their start (a leaf: only the local elements linking to it are reached).
//!
//! Runs against a temp copy of `qual/fixtures/TC-TRS-REPO` (the composing `clean` model
//! mounts its `sensing` peer as `Sensing`; `TC-HUB-001` verifies the peer `REQ-SEN-001`,
//! `HwAdapter` satisfies it, `HomeHub` types a feature by `Sensing::SensorUnit`).

mod common;
use common::*;
use serde_json::{json, Value};

fn repo_mcp() -> Mcp {
    let model = repo_fixture_copy();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    mcp
}

fn by_qname<'a>(list: &'a Value, qname: &str) -> Option<&'a Value> {
    list.as_array()?.iter().find(|e| e["qname"] == qname)
}

fn ids(list: &Value, key: &str) -> Vec<String> {
    list.as_array().map(|a| a.iter().filter_map(|e| e[key].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

#[test]
fn mcp_list_by_type_repos_flag_adds_peer_board_with_repo() {
    let mut mcp = repo_mcp();
    let v = mcp.call_tool("list_by_type", json!({"type": "PartDef", "repos": true}));
    let board = by_qname(&v["items"], "Sensing::Board").unwrap_or_else(|| panic!("peer Board listed: {v}"));
    assert_eq!(board["repo"], "sensing", "{board}");
    assert_eq!(board["readOnly"], true, "{board}");
    assert!(by_qname(&v["items"], "Products::HomeHub").is_some_and(|h| h.get("repo").is_none()), "{v}");
    assert_eq!(v["total"].as_u64().unwrap() as usize, v["items"].as_array().unwrap().len(), "{v}");

    // Without the flag: local elements only.
    let local = mcp.call_tool("list_by_type", json!({"type": "PartDef"}));
    assert!(local["items"].as_array().unwrap().iter().all(|i| i.get("repo").is_none()), "{local}");
    assert_eq!(local["total"], 3, "{local}");
}

#[test]
fn mcp_search_text_includes_peer_matches_with_repo() {
    let mut mcp = repo_mcp();
    let v = mcp.call_tool("search_text", json!({"query": "temperature"}));
    let results = &v["results"];
    let sen = results.as_array().unwrap().iter().find(|r| r["id"] == "REQ-SEN-001").unwrap_or_else(|| panic!("peer REQ-SEN-001 in {v}"));
    assert_eq!(sen["repo"], "sensing", "{sen}");
    assert_eq!(sen["readOnly"], true, "{sen}");
    let hub = results.as_array().unwrap().iter().find(|r| r["id"] == "REQ-HUB-001").unwrap_or_else(|| panic!("{v}"));
    assert!(hub.get("repo").is_none(), "{hub}");
}

#[test]
fn mcp_follow_on_peer_requirement_names_local_verifier() {
    let mut mcp = repo_mcp();
    let v = mcp.call_tool("follow", json!({"element": "REQ-SEN-001", "link": "verifiedBy"}));
    assert_eq!(v["repo"], "sensing", "{v}");
    assert_eq!(v["start"], "REQ-SEN-001", "{v}");
    assert_eq!(ids(&v["results"], "id"), ["TC-HUB-001"], "{v}");

    let rev = mcp.call_tool("follow", json!({"element": "REQ-SEN-001", "link": "verifies", "reverse": true}));
    assert_eq!(ids(&rev["results"], "id"), ["TC-HUB-001"], "{rev}");

    // A peer element is a leaf: links inside the peer are not followed.
    let fwd = mcp.call_tool("follow", json!({"element": "REQ-SEN-001", "link": "derivedFrom", "transitive": true}));
    assert_eq!(fwd["results"], json!([]), "{fwd}");
}

#[test]
fn mcp_context_on_peer_requirement_names_local_verifier() {
    let mut mcp = repo_mcp();
    let v = mcp.call_tool("context", json!({"element": "REQ-SEN-001"}));
    assert_eq!(v["element"]["repo"], "sensing", "{v}");
    assert_eq!(v["element"]["readOnly"], true, "{v}");
    assert_eq!(v["element"]["id"], "REQ-SEN-001", "{v}");
    assert!(v["element"]["file"].as_str().unwrap().ends_with("sensing/model/Reqs/REQ-SEN-001.md"), "{v}");
    assert!(ids(&v["downstream"], "id").contains(&"TC-HUB-001".to_string()), "{v}");
    assert_eq!(ids(&v["verification"], "id"), ["TC-HUB-001"], "{v}");
    assert_eq!(v["upstream"], json!([]), "links inside the peer are not followed: {v}");
    assert!(!v.to_string().contains("repo:sensing::"), "no stand-in name leaks: {v}");
}

#[test]
fn mcp_tree_children_graph_query_on_peer_element_report_local_referrers() {
    let mut mcp = repo_mcp();
    let t = mcp.call_tool("tree", json!({"ref": "Sensing::SensorUnit"}));
    assert_eq!(t["repo"], "sensing", "{t}");
    assert_eq!(t["children"], json!([]), "a leaf: {t}");
    assert!(by_qname(&t["linkedFrom"], "Products::HomeHub").is_some(), "{t}");

    let c = mcp.call_tool("children", json!({"of": "REQ-SEN-001"}));
    assert_eq!(c["element"]["repo"], "sensing", "{c}");
    assert_eq!(c["total"], 0, "{c}");
    let linked = ids(&c["linkedFrom"], "id");
    assert!(linked.contains(&"TC-HUB-001".to_string()), "{c}");

    let g = mcp.call_tool("graph_query", json!({"from": "REQ-SEN-001", "depth": 1}));
    let first = &g["nodes"][0];
    assert_eq!(first["repo"], "sensing", "{g}");
    assert!(by_qname(&g["nodes"], "Tests::TC-HUB-001").is_some(), "{g}");
    assert!(
        g["edges"].as_array().unwrap().iter().any(|e| e["from"] == "Tests::TC-HUB-001" && e["edge"] == "verifies"),
        "{g}"
    );
    let out = mcp.call_tool("graph_query", json!({"from": "REQ-SEN-001", "direction": "out"}));
    assert_eq!(out["nodes"].as_array().unwrap().len(), 1, "the peer element is a leaf: {out}");
}

#[test]
fn mcp_coverage_tools_repos_flag_adds_peer_requirements() {
    let mut mcp = repo_mcp();
    let cov = mcp.call_tool("coverage", json!({"repos": true}));
    let peers = &cov["peerRequirements"];
    let sen = peers.as_array().unwrap().iter().find(|p| p["id"] == "REQ-SEN-001").unwrap_or_else(|| panic!("{cov}"));
    assert_eq!(sen["repo"], "sensing", "{cov}");
    assert_eq!(sen["state"], "verified", "{cov}");
    assert_eq!(cov["verifiedCount"], 1, "{cov}");
    let plain = mcp.call_tool("coverage", json!({}));
    assert!(plain.get("peerRequirements").is_none() && !plain.to_string().contains("REQ-SEN"), "{plain}");

    let m = mcp.call_tool("coverage_matrix", json!({"repos": true}));
    let row = m["rows"].as_array().unwrap().iter().find(|r| r["id"] == "REQ-SEN-001").unwrap_or_else(|| panic!("{m}"));
    assert_eq!(row["repo"], "sensing", "{m}");
    let plain = mcp.call_tool("coverage_matrix", json!({}));
    assert!(!plain["rows"].to_string().contains("REQ-SEN"), "{plain}");

    let r = mcp.call_tool("requirement_coverage", json!({"repos": true}));
    let req = r["requirements"].as_array().unwrap().iter().find(|x| x["id"] == "REQ-SEN-001").unwrap_or_else(|| panic!("{r}"));
    assert_eq!(req["repo"], "sensing", "{r}");
    assert_eq!(req["verdict"], "descriptive-only", "{r}");
    let plain = mcp.call_tool("requirement_coverage", json!({}));
    assert!(!plain["requirements"].to_string().contains("REQ-SEN"), "{plain}");

    let s = mcp.call_tool("stats", json!({"repos": true}));
    assert_eq!(s["coverage"]["peerRequirements"]["total"], 2, "{s}");
    assert_eq!(s["coverage"]["verified"], 1, "{s}");
    assert_eq!(s["total"], 1, "facets stay local: {s}");
    let plain = mcp.call_tool("stats", json!({}));
    assert!(plain["coverage"].get("peerRequirements").is_none(), "{plain}");
}

#[test]
fn mcp_tool_schemas_advertise_the_repos_flag() {
    let mut mcp = repo_mcp();
    let tools = mcp.tools_list();
    for name in ["list_by_type", "coverage", "coverage_matrix", "requirement_coverage", "stats"] {
        let t = tools["tools"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name}"));
        assert!(t["inputSchema"]["properties"].get("repos").is_some(), "{name} schema has `repos`: {t}");
    }
}

#[test]
fn mcp_peer_start_without_repos_stays_unresolved() {
    let model = fixture_copy();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    for (tool, args) in [
        ("follow", json!({"element": "REQ-SEN-001", "link": "verifiedBy"})),
        ("tree", json!({"ref": "REQ-SEN-001"})),
        ("graph_query", json!({"from": "REQ-SEN-001"})),
        ("context", json!({"element": "REQ-SEN-001"})),
    ] {
        let res = mcp.call_tool_raw(tool, args);
        assert_eq!(res.get("isError").and_then(|v| v.as_bool()), Some(true), "{tool}: {res}");
        assert!(!res.to_string().contains("\"repo\""), "{tool}: {res}");
    }
    let l = mcp.call_tool("list_by_type", json!({"type": "PartDef", "repos": true}));
    assert!(l["items"].as_array().unwrap().iter().all(|i| i.get("repo").is_none()), "{l}");
}
