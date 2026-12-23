//! TC-TRS-RECUR-005/006 (GH #638, `ADR-SYS-RECUR-001` D7): the read-only MCP `due` tool returns the
//! `due --json` shape for an explicit `asOf`, and MCP `validate` takes `asOf` for the agenda codes.

mod common;
use common::*;
use serde_json::json;
use std::path::{Path, PathBuf};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let dest = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &dest);
        } else {
            std::fs::copy(&p, &dest).unwrap();
        }
    }
}

fn life_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/life/model");
    let dir = std::env::temp_dir().join(format!("syscribe_due_mcp_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);
    dir
}

#[test]
fn the_due_tool_returns_the_agenda_as_of_a_date() {
    let model = life_copy("due");
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool("due", json!({"asOf": "2026-12-23"}));
    assert_eq!(res["asOf"], "2026-12-23", "{res}");
    let items = res["items"].as_array().unwrap_or_else(|| panic!("{res}"));
    let alarm = items.iter().find(|i| i["id"] == "PI-LIFE-004").unwrap_or_else(|| panic!("{res}"));
    assert_eq!(alarm["state"], "soon", "{res}");
    assert_eq!(alarm["nextDue"], "2027-01-01", "{res}");
    assert!(items.iter().any(|i| i["id"] == "DOC-002" && i["state"] == "expiring"), "{res}");
    let res = mcp.call_tool("validate", json!({"asOf": "2026-12-23", "severity": "info"}));
    let text = res.to_string();
    assert!(text.contains("I781"), "{text}");
    let res = mcp.call_tool("validate", json!({"severity": "info"}));
    assert!(!res.to_string().contains("I781"), "{res}");
    drop(mcp);
    let _ = std::fs::remove_dir_all(&model);
}
