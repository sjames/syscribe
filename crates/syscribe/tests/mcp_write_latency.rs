//! GH #583 / `TC-TRS-MCP-051`: an agent's guarded write through `syscribe mcp`, end to end, on the
//! 10,000-element synthetic models of the incremental-validation benchmark. Ignored: run in release with
//! `cargo test --release -p syscribe --test mcp_write_latency -- --ignored --nocapture`.

mod common;
#[path = "../../syscribe-model/tests/synth/mod.rs"]
mod synth;

use std::time::Instant;

use common::Mcp;
use serde_json::json;

fn timed(mcp: &mut Mcp, what: &str, tool: &str, args: serde_json::Value) -> (f64, serde_json::Value) {
    let t = Instant::now();
    let res = mcp.call_tool(tool, args);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("   {what:<34} {ms:8.1} ms");
    (ms, res)
}

#[test]
#[ignore = "builds 10,000-element models; run in release with --ignored --nocapture"]
fn mcp_guarded_write_latency_on_10k_elements() {
    for (tag, gen) in [("product-line", synth::product_line as fn(&std::path::Path, usize)), ("flat", synth::flat)] {
        let dir = synth::temp_root(&format!("mcp-lat-{tag}"));
        gen(&dir.join("model"), 10_000);
        let root = dir.join("model").canonicalize().unwrap();
        let t = Instant::now();
        let mut mcp = Mcp::start(&root);
        mcp.initialize();
        eprintln!("== {tag}: start + load {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        let req = match tag {
            "product-line" => synth::req_id(0, 10),
            _ => "REQ-SYN-00000".to_string(),
        };
        timed(&mut mcp, "validate (read)", "validate", json!({}));
        timed(&mut mcp, "validate again (read)", "validate", json!({}));
        let (_, r) = timed(&mut mcp, "update_element dry run (1st)", "update_element", json!({"ref": req, "fields": {"status": "review"}}));
        assert!(r["reason"].is_null(), "{r}");
        let (_, r) = timed(&mut mcp, "update_element dry run", "update_element", json!({"ref": req, "fields": {"status": "review"}}));
        assert!(r["reason"].is_null(), "{r}");
        let (_, r) = timed(&mut mcp, "update_element commit", "update_element", json!({"ref": req, "fields": {"status": "review"}, "dry_run": false}));
        assert_eq!(r["written"], json!(true), "{r}");
        let (_, r) = timed(&mut mcp, "update_element dangling (refused)", "update_element", json!({"ref": req, "fields": {"supertype": "No::Such"}, "dry_run": false}));
        assert_eq!(r["written"], json!(false), "{r}");
        let (_, r) = timed(&mut mcp, "create_element commit", "create_element", json!({"qname": "Pkg000::AddedPart", "type": "PartDef", "dry_run": false}));
        assert_eq!(r["written"], json!(true), "{r}");
        let (_, r) = timed(&mut mcp, "get_element after the writes", "get_element", json!({"ref": "Pkg000::AddedPart"}));
        assert_eq!(r["qname"], json!("Pkg000::AddedPart"), "{r}");
        timed(&mut mcp, "reload", "reload", json!({}));
        drop(mcp);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
