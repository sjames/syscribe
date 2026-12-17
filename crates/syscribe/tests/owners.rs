//! GH #485 (`ADR-SYS-HARNESS-001` decision 5, `REQ-TRS-HARNESS-004`, `TC-TRS-HARNESS-004`): `syscribe owners`
//! and the MCP tool `owners` — from a source path, a directory or `path#symbol` to the design elements that name
//! it, the requirements they satisfy and the tests that verify them.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

/// A repository with one crate (`crates/foo`) and a model at `repo/model`.
fn repo() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let r = std::env::temp_dir().join(format!("syscribe-owners-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("repo");
    let _ = std::fs::remove_dir_all(&r);
    let w = |rel: &str, c: &str| {
        let p = r.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    std::fs::create_dir_all(r.join(".git")).unwrap();
    w("crates/foo/Cargo.toml", "[package]\nname = \"foo\"\n");
    w("crates/foo/src/lib.rs", "pub mod parse;\n");
    w("crates/foo/src/parse.rs", "pub fn parse_header() {}\npub fn other() {}\n");
    w("crates/foo/tests/t.rs", "#[test]\nfn t() {}\n");
    w("model/_index.md", "---\ntype: Package\nname: Root\n---\n");
    let req = |id: &str| format!("---\ntype: Requirement\nid: {id}\nname: Requirement {id}\nstatus: approved\nreqDomain: software\nreqClass: system\n---\nThe tool shall do it.\n");
    for id in ["REQ-OW-001", "REQ-OW-002", "REQ-OW-003", "REQ-OW-004"] {
        w(&format!("model/Req/{id}.md"), &req(id));
    }
    let part = |name: &str, imp: &str, sat: &str| format!("---\ntype: PartDef\nname: {name}\ndomain: software\nimplementedBy:\n  - {imp}\nsatisfies: [{sat}]\n---\n");
    w("model/Design/FooCrate.md", &part("FooCrate", "repo:crates/foo", "REQ-OW-001"));
    w("model/Design/HeaderParser.md", &part("HeaderParser", "repo:crates/foo/src/parse.rs#parse_header", "REQ-OW-002"));
    w("model/Design/OtherParser.md", &part("OtherParser", "repo:crates/foo/src/parse.rs#other", "REQ-OW-003"));
    let tc = |id: &str, extra: &str| format!("---\ntype: TestCase\nid: {id}\nname: T {id}\nstatus: active\ntestLevel: L2\n{extra}---\n\n```gherkin\nFeature: F\n  Scenario: S\n    Given a\n    When b\n    Then c\n```\n");
    w("model/Test/TC-OW-001.md", &tc("TC-OW-001", "verifies: [REQ-OW-001]\n"));
    w("model/Test/TC-OW-002.md", &tc("TC-OW-002", "verifies: [REQ-OW-002]\n"));
    w("model/Test/TC-OW-003.md", &tc("TC-OW-003", "verifies: [REQ-OW-003]\n"));
    w("model/Test/TC-OW-004.md", &tc("TC-OW-004", "verifies: [REQ-OW-004]\nsourceFile: repo:crates/foo/tests/t.rs\n"));
    r
}

fn run(repo: &Path, args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(repo).arg("-m").arg(repo.join("model")).args(args).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn json_of(repo: &Path, q: &str) -> Value {
    let (out, err, code) = run(repo, &["owners", q, "--json"]);
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    v["results"][0].clone()
}

fn ids(v: &Value, key: &str) -> Vec<String> {
    v[key].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_file_is_owned_by_its_own_entries_and_the_crate_above_it() {
    let r = repo();
    let v = json_of(&r, "crates/foo/src/parse.rs");
    assert_eq!(v["path"], "crates/foo/src/parse.rs");
    assert_eq!(ids(&v, "designElements"), ["Design::FooCrate", "Design::HeaderParser", "Design::OtherParser"]);
    let rel: Vec<&str> = v["designElements"].as_array().unwrap().iter().map(|d| d["names"][0]["relation"].as_str().unwrap()).collect();
    assert_eq!(rel, ["above", "exact", "exact"]);
    assert_eq!(ids(&v, "requirements"), ["REQ-OW-001", "REQ-OW-002", "REQ-OW-003"]);
    assert_eq!(v["requirements"][0]["status"], "approved");
    assert_eq!(v["requirements"][1]["satisfiedBy"], json!(["Design::HeaderParser"]));
    assert_eq!(ids(&v, "tests"), ["TC-OW-001", "TC-OW-002", "TC-OW-003"]);
    assert_eq!(v["tests"][1]["verifies"], json!(["REQ-OW-002"]));
}

#[test]
fn a_symbol_narrows_to_entries_without_one_or_with_the_same_one() {
    let r = repo();
    let v = json_of(&r, "crates/foo/src/parse.rs#parse_header");
    assert_eq!(v["symbol"], "parse_header");
    assert_eq!(ids(&v, "designElements"), ["Design::FooCrate", "Design::HeaderParser"]);
    assert_eq!(ids(&v, "requirements"), ["REQ-OW-001", "REQ-OW-002"]);
    assert_eq!(ids(&v, "tests"), ["TC-OW-001", "TC-OW-002"]);
}

#[test]
fn a_crate_directory_collects_what_names_paths_inside_it_and_its_tests() {
    let r = repo();
    let v = json_of(&r, "crates/foo");
    assert_eq!(ids(&v, "designElements"), ["Design::FooCrate", "Design::HeaderParser", "Design::OtherParser"]);
    assert_eq!(v["designElements"][0]["names"][0]["relation"], "exact");
    assert_eq!(v["designElements"][1]["names"][0]["relation"], "inside");
    let t4 = v["tests"].as_array().unwrap().iter().find(|t| t["id"] == "TC-OW-004").expect("the sourceFile test");
    assert_eq!(t4["sourceFile"]["relation"], "inside");
    assert_eq!(t4["verifies"], json!(["REQ-OW-004"]), "a sourceFile test lists what it verifies");
    // The same answer for a repo:-prefixed path and an absolute one.
    assert_eq!(json_of(&r, "repo:crates/foo")["designElements"], v["designElements"]);
    assert_eq!(json_of(&r, &r.join("crates/foo").to_string_lossy())["designElements"], v["designElements"]);
}

#[test]
fn text_output_and_errors() {
    let r = repo();
    let (out, _, code) = run(&r, &["owners", "crates/foo/src/parse.rs"]);
    assert_eq!(code, 0);
    assert!(out.contains("# Owners of crates/foo/src/parse.rs"), "{out}");
    assert!(out.contains("- REQ-OW-002 [approved] — Requirement REQ-OW-002 (satisfied by Design::HeaderParser)"), "{out}");
    assert!(out.contains("- TC-OW-002 L2 [active] — verifies REQ-OW-002"), "{out}");
    let (out, _, code) = run(&r, &["owners", "model/_index.md"]);
    assert_eq!(code, 0);
    assert!(out.contains("Nothing in the model names this path"), "{out}");
    assert_eq!(run(&r, &["owners"]).2, 1, "no path is a usage error");
    assert_eq!(run(&r, &["owners", "/etc/hosts"]).2, 1, "outside the repository");
}

#[test]
fn the_mcp_tool_returns_the_same_data_and_is_read_only() {
    let r = repo();
    let cli = json_of(&r, "crates/foo/src/parse.rs#parse_header");
    let mut mcp = common::Mcp::start(&r.join("model"));
    mcp.initialize();
    let tools = mcp.tools_list();
    let tool = tools["tools"].as_array().unwrap().iter().find(|t| t["name"] == "owners").expect("owners tool");
    assert_eq!(tool["annotations"]["readOnlyHint"], true);
    let v = mcp.call_tool("owners", json!({"path": "crates/foo/src/parse.rs#parse_header"}));
    assert_eq!(v["results"][0], cli);
    assert_eq!(mcp.call_tool_raw("owners", json!({"path": "/etc/hosts"}))["isError"], true);
}
