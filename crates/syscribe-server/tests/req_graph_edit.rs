//! TC-TRS-REQEXPL-002 / TC-TRS-REQGRAPH-002 — GH #362: editing from the Requirements Explorer
//! through the guarded write, and the per-model-version cache of the neighbourhood.

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use syscribe_model::config::ValidateConfig;
use syscribe_model::walker::walk_model;
use syscribe_server::build_router;
use syscribe_server::state::{new_state, ReloadTx, SharedState};

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn req(id: &str, extra: &str) -> String {
    format!("---\nid: {id}\ntype: Requirement\nname: {id} name\nstatus: draft\nreqDomain: software\nreqClass: system\n{extra}---\n\nShall.\n")
}

struct Fx {
    app: axum::Router,
    state: SharedState,
    tx: ReloadTx,
    root: PathBuf,
}

fn fixture(tag: &str) -> Fx {
    let root = std::env::temp_dir().join(format!("syscribe-reqedit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "R/_index.md", "---\ntype: Package\nname: R\n---\n");
    write(&root, "R/REQ-ED-001.md", &req("REQ-ED-001", ""));
    write(&root, "R/REQ-ED-002.md", &req("REQ-ED-002", "derivedFrom: [REQ-ED-001]\nbreakdownAdr: ADR-ED-001\n"));
    write(&root, "R/Ctl.md", "---\ntype: PartDef\nname: Ctl\ndomain: software\n---\n\nC.\n");
    write(&root, "D/_index.md", "---\ntype: Package\nname: D\n---\n");
    write(&root, "D/ADR-ED-001.md", "---\ntype: ADR\nid: ADR-ED-001\nname: Breakdown\nstatus: accepted\n---\n\nWhy.\n");
    write(&root, "V/_index.md", "---\ntype: Package\nname: V\n---\n");
    write(&root, "V/TC-ED-001.md", "---\nid: TC-ED-001\ntype: TestCase\nname: t\nstatus: draft\ntestLevel: L2\nverifies: [REQ-ED-002]\n---\n\n```gherkin\nFeature: f\n  Scenario: s\n    Then ok\n```\n");
    let elements = walk_model(&root).unwrap();
    let config = ValidateConfig::with_model_root(&root);
    let (state, tx) = new_state(elements, String::new(), config, root.clone());
    Fx { app: build_router(state.clone(), tx.clone()), state, tx, root }
}

async fn send(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Option<String>, String) {
    let mut b = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            b = b.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let cache = resp.headers().get("x-syscribe-cache").map(|v| v.to_str().unwrap().to_string());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, cache, String::from_utf8_lossy(&bytes).into_owned())
}

async fn get_json(app: &axum::Router, uri: &str) -> Value {
    let (s, _, b) = send(app, "GET", uri, None).await;
    assert_eq!(s, StatusCode::OK, "{uri}: {b}");
    serde_json::from_str(&b).unwrap()
}

async fn post(app: &axum::Router, uri: &str, body: Value) -> Value {
    let (s, _, b) = send(app, "POST", uri, Some(body)).await;
    assert_eq!(s, StatusCode::OK, "{uri}: {b}");
    serde_json::from_str(&b).unwrap()
}

fn has_edge(v: &Value, from: &str, to: &str, kind: &str) -> bool {
    v["edges"].as_array().unwrap().iter().any(|e| e["from"] == from && e["to"] == to && e["kind"] == kind)
}

#[tokio::test]
async fn edit_options_offer_the_next_ids_and_the_childrens_adr() {
    let fx = fixture("opts");
    let v = get_json(&fx.app, "/api/req-graph/edit-options?for=REQ-ED-001").await;
    assert_eq!(v["child"]["id"], "REQ-ED-003", "{v}");
    assert_eq!(v["child"]["package"], "R");
    assert_eq!(v["child"]["breakdownAdrs"], json!(["ADR-ED-001"]));
    assert_eq!(v["child"]["adrs"][0]["id"], "ADR-ED-001");
    assert_eq!(v["testCase"]["id"], "TC-ED-002");
    assert_eq!(v["testCase"]["package"], "V", "a new test goes beside the existing ones of the area: {v}");
    assert_eq!(v["incoming"], json!(["satisfies", "verifies", "derivedFrom"]));
    let p = get_json(&fx.app, "/api/req-graph/edit-options?for=R::Ctl").await;
    assert_eq!(p["outgoing"], json!(["satisfies"]));
    assert!(p.get("child").is_none());
    assert_eq!(send(&fx.app, "GET", "/api/req-graph/edit-options?for=Nope", None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn creating_a_child_requirement_writes_it_reloads_and_refreshes_the_graph() {
    let fx = fixture("child");
    let mut rx = fx.tx.subscribe();
    let before = get_json(&fx.app, "/api/req-graph?root=REQ-ED-001").await;
    assert!(!before["nodes"].to_string().contains("REQ-ED-003"));
    // A dry run previews and writes nothing.
    let dry = post(&fx.app, "/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": "Child", "breakdownAdr": "ADR-ED-001", "dryRun": true})).await;
    assert_eq!(dry["written"], false, "{dry}");
    assert!(dry["diff"].as_str().unwrap().contains("derivedFrom"), "{dry}");
    assert!(!fx.root.join("R/REQ-ED-003.md").exists());
    let v = post(&fx.app, "/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": "Child", "breakdownAdr": "ADR-ED-001"})).await;
    assert_eq!(v["written"], true, "{v}");
    assert_eq!(v["id"], "REQ-ED-003");
    assert_eq!(v["qname"], "R::REQ-ED-003");
    let text = std::fs::read_to_string(fx.root.join("R/REQ-ED-003.md")).unwrap();
    for want in ["derivedFrom:", "REQ-ED-001", "breakdownAdr: ADR-ED-001", "status: draft", "reqClass: derived"] {
        assert!(text.contains(want), "{want} missing in:\n{text}");
    }
    assert_eq!(rx.try_recv().unwrap(), r#"{"event":"reload"}"#, "a write broadcasts the live-reload event");
    let after = get_json(&fx.app, "/api/req-graph?root=REQ-ED-001").await;
    assert!(has_edge(&after, "REQ-ED-003", "REQ-ED-001", "derivedFrom"), "the cached graph was invalidated: {after}");
}

#[tokio::test]
async fn creating_a_verifying_test_case_writes_a_draft_test() {
    let fx = fixture("tc");
    let v = post(&fx.app, "/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "testCase", "name": "Checks it", "testLevel": "L3"})).await;
    assert_eq!(v["written"], true, "{v}");
    assert_eq!(v["id"], "TC-ED-002");
    let text = std::fs::read_to_string(fx.root.join("V/TC-ED-002.md")).unwrap();
    for want in ["type: TestCase", "status: draft", "testLevel: L3", "verifies:", "REQ-ED-001", "```gherkin"] {
        assert!(text.contains(want), "{want} missing in:\n{text}");
    }
    let g = get_json(&fx.app, "/api/req-graph?root=REQ-ED-001").await;
    assert!(has_edge(&g, "TC-ED-002", "REQ-ED-001", "verifies"), "{g}");
    let node = g["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "REQ-ED-001").unwrap();
    assert_eq!(node["verification"], "planned", "a draft test plans the verification");
}

#[tokio::test]
async fn linking_satisfies_verifies_and_derived_from_puts_the_reference_on_the_source() {
    let fx = fixture("link");
    let v = post(&fx.app, "/api/req-graph/link", json!({"source": "R::Ctl", "kind": "satisfies", "target": "REQ-ED-002"})).await;
    assert_eq!(v["written"], true, "{v}");
    let ctl = std::fs::read_to_string(fx.root.join("R/Ctl.md")).unwrap();
    assert!(ctl.contains("satisfies:") && ctl.contains("REQ-ED-002"), "{ctl}");
    let v = post(&fx.app, "/api/req-graph/link", json!({"source": "TC-ED-001", "kind": "verifies", "target": "REQ-ED-001"})).await;
    assert_eq!(v["written"], true, "{v}");
    let tc = std::fs::read_to_string(fx.root.join("V/TC-ED-001.md")).unwrap();
    assert!(tc.contains("REQ-ED-002") && tc.contains("REQ-ED-001"), "the existing link is kept: {tc}");
    write(&fx.root, "R/REQ-ED-009.md", &req("REQ-ED-009", ""));
    fx.state.write().await.reload().unwrap();
    let v = post(&fx.app, "/api/req-graph/link", json!({"source": "REQ-ED-009", "kind": "derivedFrom", "target": "REQ-ED-001", "breakdownAdr": "ADR-ED-001"})).await;
    assert_eq!(v["written"], true, "{v}");
    assert!(v["newErrors"].as_array().unwrap().is_empty(), "{v}");
    let g = get_json(&fx.app, "/api/req-graph?root=REQ-ED-001&depth=2").await;
    assert!(has_edge(&g, "R::Ctl", "REQ-ED-002", "satisfies"), "{g}");
    assert!(has_edge(&g, "TC-ED-001", "REQ-ED-001", "verifies"), "{g}");
    assert!(has_edge(&g, "REQ-ED-009", "REQ-ED-001", "derivedFrom"), "{g}");
}

#[tokio::test]
async fn refused_writes_say_why_and_change_nothing() {
    let fx = fixture("refuse");
    let snapshot = || {
        let mut v: Vec<(String, String)> = walkdir(&fx.root);
        v.sort();
        v
    };
    let before = snapshot();
    let cases = [
        ("/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": "x", "id": "REQ-bad"}), "not a valid stable id"),
        ("/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": "x", "id": "REQ-ED-002"}), "already in use"),
        ("/api/req-graph/create", json!({"parent": "R::Ctl", "kind": "testCase", "name": "x"}), "not a Requirement"),
        ("/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": " "}), "name is required"),
        ("/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": "x", "breakdownAdr": "ADR-NOPE-001"}), "unresolved reference: breakdownAdr"),
        ("/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": "x", "breakdownAdr": "REQ-ED-002"}), "names an ADR"),
        // The create planner of `syscribe_model::mutate` refuses a malformed package.
        ("/api/req-graph/create", json!({"parent": "REQ-ED-001", "kind": "requirement", "name": "x", "package": "Bad Package"}), "not a valid parent package"),
        ("/api/req-graph/link", json!({"source": "TC-ED-001", "kind": "satisfies", "target": "REQ-ED-001"}), "held by an architecture element"),
        ("/api/req-graph/link", json!({"source": "R::Ctl", "kind": "verifies", "target": "REQ-ED-001"}), "held by a TestCase"),
        ("/api/req-graph/link", json!({"source": "TC-ED-001", "kind": "verifies", "target": "REQ-ED-002"}), "already verifies"),
        ("/api/req-graph/link", json!({"source": "R::Ctl", "kind": "satisfies", "target": "REQ-NOPE-001"}), "unresolved reference"),
        ("/api/req-graph/link", json!({"source": "R::Ctl", "kind": "refines", "target": "REQ-ED-001"}), "unknown relation"),
    ];
    for (uri, body, why) in cases {
        let v = post(&fx.app, uri, body.clone()).await;
        assert_eq!(v["written"], false, "{body}: {v}");
        assert!(v["reason"].as_str().unwrap_or("").contains(why), "{body}: expected '{why}' in {v}");
    }
    // A derivedFrom link without a breakdownAdr is written as the other write routes would (E310 is not
    // gating), with the finding in the validation delta: previewed here as a dry run.
    write(&fx.root, "R/REQ-ED-009.md", &req("REQ-ED-009", ""));
    fx.state.write().await.reload().unwrap();
    let before = snapshot();
    let v = post(&fx.app, "/api/req-graph/link", json!({"source": "REQ-ED-009", "kind": "derivedFrom", "target": "REQ-ED-001", "dryRun": true})).await;
    assert_eq!(v["written"], false, "{v}");
    assert!(v["newErrors"].as_array().unwrap().iter().any(|e| e["code"] == "E310"), "the validation delta is returned: {v}");
    assert_eq!(before, snapshot(), "no refused write touched the model");
}

fn walkdir(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap_or_default()));
            }
        }
    }
    out
}

#[tokio::test]
async fn the_neighbourhood_is_cached_per_model_version() {
    let fx = fixture("cache");
    let uri = "/api/req-graph?root=REQ-ED-001&depth=2";
    let (_, c1, b1) = send(&fx.app, "GET", uri, None).await;
    assert_eq!(c1.as_deref(), Some("miss"), "the first answer builds the index");
    let (_, c2, b2) = send(&fx.app, "GET", uri, None).await;
    assert_eq!(c2.as_deref(), Some("hit"));
    assert_eq!(b1, b2, "a cache hit returns identical JSON");
    // Same query, other parameter order: one entry.
    let (_, c3, b3) = send(&fx.app, "GET", "/api/req-graph?depth=2&root=REQ-ED-001", None).await;
    assert_eq!((c3.as_deref(), &b3), (Some("hit"), &b1));
    // Another query walks the cached index; the overview shares it.
    assert_eq!(send(&fx.app, "GET", "/api/req-graph?root=REQ-ED-002", None).await.1.as_deref(), Some("index"));
    assert_eq!(send(&fx.app, "GET", "/api/req-graph/overview", None).await.1.as_deref(), Some("index"));
    // A change on disk and a reload (the file watcher's path) invalidate it.
    write(&fx.root, "R/Other.md", "---\ntype: PartDef\nname: Other\nsatisfies: [REQ-ED-001]\n---\n\nO.\n");
    let v0 = fx.state.read().await.version;
    fx.state.write().await.reload().unwrap();
    assert_eq!(fx.state.read().await.version, v0 + 1);
    let (_, c4, b4) = send(&fx.app, "GET", uri, None).await;
    assert_eq!(c4.as_deref(), Some("miss"), "a reload empties the cache");
    let v4: Value = serde_json::from_str(&b4).unwrap();
    assert!(has_edge(&v4, "R::Other", "REQ-ED-001", "satisfies"), "{v4}");
    // A configuration has an index of its own; errors are not cached.
    assert_eq!(send(&fx.app, "GET", "/api/req-graph?root=REQ-NOPE-001", None).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_truncated_neighbourhood_says_how_many_neighbours_were_left_out() {
    let fx = fixture("more");
    let v = get_json(&fx.app, "/api/req-graph?root=REQ-ED-002&limit=2").await;
    assert_eq!(v["truncated"], true, "{v}");
    let root = v["nodes"].as_array().unwrap().iter().find(|n| n["root"] == true).unwrap();
    // REQ-ED-002 has three neighbours (REQ-ED-001, ADR-ED-001, TC-ED-001); one fits beside it.
    assert_eq!(root["more"], 2, "{v}");
    let full = get_json(&fx.app, "/api/req-graph?root=REQ-ED-002").await;
    assert!(full["nodes"].as_array().unwrap().iter().all(|n| n.get("more").is_none()), "no stub when nothing was cut: {full}");
}

#[test]
fn the_client_builds_link_requests_with_the_source_holding_the_reference() {
    use std::process::Command;
    if Command::new("node").arg("--version").output().map(|o| !o.status.success()).unwrap_or(true) {
        eprintln!("node not available — skipping the client test");
        return;
    }
    let js = Path::new(env!("CARGO_MANIFEST_DIR")).join("static/js/requirements-explorer.js");
    let script = format!(
        r#"const m = require({js:?});
console.log(JSON.stringify({{
  out: m.linkRequest('TC-1', 'out:verifies', ' REQ-1 ', 'ADR-1'),
  inc: m.linkRequest('REQ-1', 'in:satisfies', 'Arch::Ctl', ''),
  child: m.linkRequest('REQ-1', 'in:derivedFrom', 'REQ-2', 'ADR-1', true),
  none: m.linkRequest('REQ-1', 'in:verifies', '  '),
  bad: m.linkRequest('REQ-1', 'sideways:verifies', 'X'),
  refused: m.writeSummary({{written: false, reason: 'unresolved reference: X', newErrors: [{{code: 'E1', file: 'a.md', message: 'm'}}]}}),
  ok: m.writeSummary({{written: true, id: 'REQ-9', newWarnings: [{{code: 'W001', file: 'b.md', message: 'no shall'}}]}}),
  dry: m.writeSummary({{written: false}}, true)
}}));"#
    );
    let o = Command::new("node").arg("-e").arg(&script).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["out"], json!({"source": "TC-1", "kind": "verifies", "target": "REQ-1"}), "the ADR only goes with derivedFrom");
    assert_eq!(v["inc"], json!({"source": "Arch::Ctl", "kind": "satisfies", "target": "REQ-1"}));
    assert_eq!(v["child"], json!({"source": "REQ-2", "kind": "derivedFrom", "target": "REQ-1", "breakdownAdr": "ADR-1", "dryRun": true}));
    assert!(v["none"].is_null() && v["bad"].is_null());
    assert_eq!(v["refused"], json!(["Refused: unresolved reference: X", "new error E1 a.md: m"]));
    assert_eq!(v["ok"], json!(["Written: REQ-9.", "new warning W001 b.md: no shall"]));
    assert_eq!(v["dry"], json!(["Preview only — nothing was written."]));
}
