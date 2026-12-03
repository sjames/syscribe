//! REQ-TRS-REPO-011 (GH #548): `export-html` and `stats` take the opt-in `--repos`
//! coverage view of `REQ-TRS-REPO-010` — the peer requirements local elements
//! reference, graded on local evidence only and tagged with their repo. Without
//! `--repos` the output is unchanged.
//!
//! Runs the binary against the qualification fixture `qual/fixtures/TC-TRS-REPO/clean/model`
//! (peer `sensing` mounted as `Sensing`; local `TC-HUB-001` verifies `REQ-SEN-001`;
//! `REQ-HUB-001` derives from `REQ-SEN-PARENT-001`).

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn model() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../qual/fixtures/TC-TRS-REPO/clean/model")
}

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model()).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
}

fn json(args: &[&str]) -> Value {
    let (code, out) = run(args);
    assert_eq!(code, 0, "{args:?}: {out}");
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {out}"))
}

fn out_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("syscribe-repo-export-{tag}-{}-{nanos}", std::process::id()))
}

fn coverage_page(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("reports/coverage.html")).unwrap()
}

#[test]
fn stats_json_repos_adds_peer_requirements_to_the_coverage_rollup() {
    let doc = json(&["stats", "--repos", "--json"]);
    let peers = &doc["coverage"]["peerRequirements"];
    assert_eq!(peers["total"], 2, "{doc}");
    assert_eq!(peers["verified"], 1, "{doc}");
    assert_eq!(peers["missing-integration-test"], 1, "{doc}");
    assert_eq!(doc["coverage"]["verified"], 1, "REQ-SEN-001 verified by the local TC-HUB-001: {doc}");
    // Facets and orphans stay local.
    assert_eq!(doc["total"], 1, "{doc}");
    assert!(!doc["orphans"].to_string().contains("REQ-SEN"), "{doc}");

    let (code, text) = run(&["stats", "--repos"]);
    assert_eq!(code, 0);
    assert!(text.contains("peer requirements referenced by local elements: 2"), "{text}");
}

#[test]
fn stats_without_repos_is_unchanged() {
    let doc = json(&["stats", "--json"]);
    assert!(doc["coverage"].get("peerRequirements").is_none(), "{doc}");
    assert_eq!(doc["coverage"]["verified"], 0, "{doc}");
    let (_, text) = run(&["stats"]);
    assert!(!text.contains("peer requirements"), "{text}");
}

#[test]
fn export_html_repos_lists_peer_requirements_on_the_coverage_page() {
    let dir = out_dir("repos");
    let (code, out) = run(&["export-html", "--repos", "--out", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    let page = coverage_page(&dir);
    assert!(page.contains("Peer requirements referenced by local elements"), "{page}");
    assert!(page.contains("REQ-SEN-001") && page.contains("verified"), "{page}");
    assert!(page.contains("REQ-SEN-PARENT-001") && page.contains("repo sensing"), "{page}");
    assert!(page.contains("<strong>1</strong> verified requirement(s)"), "{page}");
    // A peer requirement gets no element page of its own.
    assert!(!dir.join("elements/Reqs__REQ-SEN-001.html").exists());
}

#[test]
fn export_html_without_repos_is_unchanged() {
    let dir = out_dir("plain");
    let (code, out) = run(&["export-html", "--out", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}");
    let page = coverage_page(&dir);
    assert!(!page.contains("REQ-SEN") && !page.contains("Peer requirements"), "{page}");
}
