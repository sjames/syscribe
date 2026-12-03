//! REQ-TRS-REPO-010 (GH #543): `requirement-coverage`, `coverage` and `matrix`
//! take an opt-in `--repos` that adds the peer requirements local elements
//! reference, graded by local evidence only and tagged with their repo.
//!
//! Runs the binary against the qualification fixture
//! `qual/fixtures/TC-TRS-REPO/clean/model` (peer `sensing` mounted as `Sensing`;
//! local `TC-HUB-001` verifies `REQ-SEN-001`, `HwAdapter` satisfies it,
//! `REQ-HUB-001` derives from `REQ-SEN-PARENT-001`; nothing local references
//! `REQ-SEN-SIL-001`), and against temp copies of it for the link-type and
//! mount-path cases.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn model() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../qual/fixtures/TC-TRS-REPO/clean/model")
}

/// (exit code, stdout).
fn run_in(root: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
}

fn json_in(root: &Path, args: &[&str]) -> Value {
    let (code, out) = run_in(root, args);
    assert_eq!(code, 0, "{args:?}: {out}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {out}"))
}

fn json(args: &[&str]) -> Value {
    json_in(&model(), args)
}

/// The entry of `list` whose `id` is `id`.
fn by_id<'a>(list: &'a Value, id: &str) -> Option<&'a Value> {
    list.as_array()?.iter().find(|e| e["id"] == id)
}

fn mentions_peer(v: &Value) -> bool {
    v.to_string().contains("REQ-SEN")
}

#[test]
fn requirement_coverage_json_adds_referenced_peer_requirements_with_repo() {
    let doc = json(&["requirement-coverage", "--repos", "--json"]);
    let reqs = &doc["requirements"];
    let sen = by_id(reqs, "REQ-SEN-001").unwrap_or_else(|| panic!("REQ-SEN-001 listed: {doc}"));
    assert_eq!(sen["repo"], "sensing", "{sen}");
    // Graded by the local TestCase (descriptive: no executable subject), not unverified.
    assert_eq!(sen["verdict"], "descriptive-only", "{sen}");
    assert_eq!(sen["descriptive"][0]["testCase"], "TC-HUB-001", "{sen}");
    // Its local satisfier counts; it is shown under its composing-model name.
    assert_eq!(sen["satisfiers"], serde_json::json!(["Products::HwAdapter"]), "{sen}");
    assert_eq!(sen["qualifiedName"], "Reqs::REQ-SEN-001", "{sen}");

    let parent = by_id(reqs, "REQ-SEN-PARENT-001").unwrap_or_else(|| panic!("REQ-SEN-PARENT-001 listed: {doc}"));
    assert_eq!(parent["repo"], "sensing", "{parent}");
    // Its only local evidence is its local derived child REQ-HUB-001, which is unverified.
    assert!(parent["reasons"].to_string().contains("REQ-HUB-001"), "{parent}");

    assert!(by_id(reqs, "REQ-SEN-SIL-001").is_none(), "unreferenced peer requirement listed: {doc}");
    // A local requirement carries no repo.
    assert!(by_id(reqs, "REQ-HUB-001").is_some_and(|r| r.get("repo").is_none()), "{doc}");
    assert_eq!(doc["summary"]["requirements"], 3, "{doc}");
}

#[test]
fn requirement_coverage_json_without_repos_is_local_only() {
    let doc = json(&["requirement-coverage", "--json"]);
    assert!(!mentions_peer(&doc["requirements"]), "{doc}");
    assert_eq!(doc["summary"]["requirements"], 1, "{doc}");
}

#[test]
fn requirement_coverage_names_a_peer_requirement_under_repos() {
    let doc = json(&["requirement-coverage", "REQ-SEN-001", "--repos", "--json"]);
    assert_eq!(doc["requirements"].as_array().map(|a| a.len()), Some(1), "{doc}");
    assert_eq!(doc["requirements"][0]["repo"], "sensing", "{doc}");
    // Without --repos it is not a requirement of this model.
    let (code, _) = run_in(&model(), &["requirement-coverage", "REQ-SEN-001", "--json"]);
    assert_eq!(code, 1);
}

#[test]
fn coverage_json_grades_peer_requirements_by_local_evidence() {
    let doc = json(&["coverage", "--repos", "--json"]);
    let peers = &doc["peerRequirements"];
    let sen = by_id(peers, "REQ-SEN-001").unwrap_or_else(|| panic!("REQ-SEN-001 listed: {doc}"));
    assert_eq!(sen["repo"], "sensing", "{sen}");
    assert_eq!(sen["state"], "verified", "{sen}");
    assert!(by_id(&doc["unverifiedLeaves"], "REQ-SEN-001").is_none(), "{doc}");
    // A parent in its own peer model, with no local integration-level TestCase.
    let parent = by_id(peers, "REQ-SEN-PARENT-001").unwrap_or_else(|| panic!("{doc}"));
    assert_eq!(parent["state"], "missing-integration-test", "{parent}");
    let gap = by_id(&doc["parentsMissingIntegrationTest"], "REQ-SEN-PARENT-001").unwrap_or_else(|| panic!("{doc}"));
    assert_eq!(gap["repo"], "sensing", "{gap}");
    assert!(by_id(peers, "REQ-SEN-SIL-001").is_none(), "{doc}");
    assert_eq!(doc["verifiedCount"], 1, "{doc}");
}

#[test]
fn coverage_json_without_repos_is_unchanged() {
    let doc = json(&["coverage", "--json"]);
    assert!(doc.get("peerRequirements").is_none(), "{doc}");
    assert!(!mentions_peer(&doc), "{doc}");
    assert_eq!(doc["verifiedCount"], 0, "{doc}");
}

#[test]
fn coverage_repos_with_tree_is_a_usage_error() {
    let (code, _) = run_in(&model(), &["coverage", "tree", "REQ-HUB-001", "--repos"]);
    assert_eq!(code, 1);
}

#[test]
fn matrix_json_adds_peer_rows_with_repo() {
    let doc = json(&["matrix", "--repos", "--json"]);
    let rows = &doc["rows"];
    let sen = by_id(rows, "REQ-SEN-001").unwrap_or_else(|| panic!("REQ-SEN-001 row: {doc}"));
    assert_eq!(sen["repo"], "sensing", "{sen}");
    assert_eq!(sen["verified"], true, "{sen}");
    let parent = by_id(rows, "REQ-SEN-PARENT-001").unwrap_or_else(|| panic!("{doc}"));
    assert_eq!(parent["verified"], false, "{parent}");
    let gap = doc["gaps"].as_array().unwrap().iter().find(|g| g["requirement"] == "REQ-SEN-PARENT-001").unwrap_or_else(|| panic!("{doc}"));
    assert_eq!(gap["repo"], "sensing", "{gap}");
    assert!(by_id(rows, "REQ-SEN-SIL-001").is_none(), "{doc}");
    assert!(by_id(rows, "REQ-HUB-001").is_some_and(|r| r.get("repo").is_none()), "{doc}");

    let local = json(&["matrix", "--json"]);
    assert!(!mentions_peer(&local), "{local}");
}

#[test]
fn matrix_repos_with_another_mode_is_a_usage_error() {
    let (code, _) = run_in(&model(), &["matrix", "--repos", "--rollup"]);
    assert_eq!(code, 1);
}

#[test]
fn repos_view_counts_an_extending_link_reference() {
    let root = common::repo_fixture_copy();
    let toml = root.join(".syscribe.toml");
    let mut cfg = std::fs::read_to_string(&toml).unwrap();
    cfg.push_str("\n[linkTypes.alsoVerifies]\ndescription = \"verifies, by another name\"\nextends = \"verifies\"\n");
    std::fs::write(&toml, cfg).unwrap();
    // A TestCase reaching REQ-SEN-SIL-001 through an extending link type, by its id.
    std::fs::write(
        root.join("Tests/TC-HUB-002.md"),
        "---\ntype: TestCase\nid: TC-HUB-002\nname: Hub fails safe\nstatus: active\ntestLevel: L2\nlinks:\n  alsoVerifies: REQ-SEN-SIL-001\n---\nFails safe.\n",
    )
    .unwrap();

    let doc = json_in(&root, &["coverage", "--repos", "--json"]);
    let sil = by_id(&doc["peerRequirements"], "REQ-SEN-SIL-001").unwrap_or_else(|| panic!("REQ-SEN-SIL-001 listed: {doc}"));
    assert_eq!(sil["repo"], "sensing", "{sil}");
    assert_eq!(sil["state"], "verified", "{sil}");
    let m = json_in(&root, &["matrix", "--repos", "--json"]);
    let row = by_id(&m["rows"], "REQ-SEN-SIL-001").unwrap_or_else(|| panic!("{m}"));
    assert_eq!(row["verified"], true, "{row}");
}

#[test]
fn repos_view_resolves_a_peer_native_qualified_name_reference() {
    let root = common::repo_fixture_copy();
    // `Reqs::REQ-SEN-SIL-001` is the peer-native qualified name (no mount covers `Reqs`).
    std::fs::write(
        root.join("Tests/TC-HUB-003.md"),
        "---\ntype: TestCase\nid: TC-HUB-003\nname: Hub fails safe\nstatus: active\ntestLevel: L2\nverifies: [Reqs::REQ-SEN-SIL-001]\n---\nFails safe.\n",
    )
    .unwrap();
    let doc = json_in(&root, &["requirement-coverage", "--repos", "--json"]);
    let sil = by_id(&doc["requirements"], "REQ-SEN-SIL-001").unwrap_or_else(|| panic!("REQ-SEN-SIL-001 listed: {doc}"));
    assert_eq!(sil["repo"], "sensing", "{sil}");
    assert_eq!(sil["verdict"], "descriptive-only", "{sil}");
    let m = json_in(&root, &["matrix", "--repos", "--json"]);
    assert_eq!(by_id(&m["rows"], "REQ-SEN-SIL-001").map(|r| r["verified"].clone()), Some(Value::Bool(true)), "{m}");
}
