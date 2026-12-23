//! GH #621, ADR-SYS-MCP-003: tool profiles and `tool_help` over a real stdio session.
//! Realises TC-TRS-MCP-056 (REQ-TRS-MCP-053, `tool_help`) and TC-TRS-MCP-057 (REQ-TRS-MCP-054,
//! profiles).

mod common;
use common::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::process::Command;

fn names(list: &Value) -> BTreeSet<String> {
    list["tools"].as_array().expect("tools array").iter().filter_map(|t| t["name"].as_str().map(String::from)).collect()
}

fn text(res: &Value) -> String {
    res["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

fn instructions(res: &Value) -> String {
    res["instructions"].as_str().unwrap_or_default().to_string()
}

// ---- TC-TRS-MCP-057: profiles (REQ-TRS-MCP-054) ----------------------------

#[test]
fn the_default_advertises_every_tool_and_tool_help() {
    let model = fixture_copy();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let all = names(&mcp.tools_list());
    assert!(all.len() >= 86, "{}", all.len());
    for t in ["tool_help", "reload", "knockout", "scaffold", "next_item", "features"] {
        assert!(all.contains(t), "{t} in the default list");
    }
}

#[test]
fn tools_core_advertises_the_core_group_plus_tool_help_and_reload() {
    let model = fixture_copy();
    let mut mcp = Mcp::start_with_args(&model, &["--tools", "core"]);
    let init = mcp.initialize();
    let got = names(&mcp.tools_list());
    assert_eq!(got.len(), 29, "{got:?}");
    for t in ["search", "get_element", "validate", "create_element", "apply_changes", "owners", "tool_help", "reload"] {
        assert!(got.contains(t), "{t} in core: {got:?}");
    }
    for t in ["knockout", "next_item", "features", "stats"] {
        assert!(!got.contains(t), "{t} not in core");
    }
    // The instructions name only advertised tools and point at tool_help.
    let ins = instructions(&init);
    assert!(ins.contains("tool_help"), "{ins}");
    assert!(ins.contains("--tools"), "{ins}");
    for absent in ["`next_item`", "`done_check`", "`link_types`", "`question`", "`questions`", "`link_review_list`", "`log`"] {
        assert!(!ins.contains(absent), "instructions name {absent}, which core does not advertise:\n{ins}");
    }
    assert!(ins.contains("`next_id`") && ins.contains("`validate`"), "{ins}");
}

#[test]
fn standard_adds_planning_and_a_mixed_spec_adds_groups_and_single_tools() {
    let model = fixture_copy();
    let mut std = Mcp::start_with_args(&model, &["--tools", "standard"]);
    std.initialize();
    let got = names(&std.tools_list());
    assert_eq!(got.len(), 37, "{got:?}");
    assert!(got.contains("next_item") && got.contains("done_check") && !got.contains("features"));

    let mut mix = Mcp::start_with_args(&model, &["--tools=core,variability,trace_export"]);
    mix.initialize();
    let got = names(&mix.tools_list());
    assert!(got.contains("features") && got.contains("scaffold") && got.contains("trace_export"));
    assert!(!got.contains("knockout") && !got.contains("next_item"));
}

#[test]
fn read_only_still_removes_the_write_tools_from_a_profile() {
    let model = fixture_copy();
    let mut mcp = Mcp::start_with_args(&model, &["--tools", "core", "--read-only"]);
    mcp.initialize();
    let got = names(&mcp.tools_list());
    assert!(!got.contains("create_element") && !got.contains("apply_changes"), "{got:?}");
    assert!(got.contains("tool_help") && got.contains("reload") && got.contains("validate"));
}

#[test]
fn a_call_outside_the_profile_is_refused_with_how_to_enable_it() {
    let model = fixture_copy();
    let mut mcp = Mcp::start_with_args(&model, &["--tools", "core"]);
    mcp.initialize();
    let res = mcp.call_tool_raw("next_item", json!({}));
    assert_eq!(res["isError"], true, "{res}");
    let msg = text(&res);
    assert!(msg.contains("next_item") && msg.contains("planning"), "{msg}");
    assert!(msg.contains("--tools") && msg.contains("[mcp] tools"), "{msg}");
    // An advertised tool still runs.
    let ok = mcp.call_tool_raw("validate", json!({"limit": 1}));
    assert_ne!(ok["isError"], true, "{ok}");
}

#[test]
fn mcp_tools_in_the_config_applies_and_the_flag_wins() {
    let model = fixture_copy();
    let cfg = model.join(".syscribe.toml");
    let mut text = std::fs::read_to_string(&cfg).unwrap_or_default();
    text.push_str("\n[mcp]\ntools = \"standard\"\n");
    std::fs::write(&cfg, text).unwrap();
    let mut from_cfg = Mcp::start(&model);
    from_cfg.initialize();
    assert_eq!(names(&from_cfg.tools_list()).len(), 37);
    let mut flag = Mcp::start_with_args(&model, &["--tools", "all"]);
    flag.initialize();
    assert!(names(&flag.tools_list()).len() >= 86);
}

#[test]
fn an_unknown_name_in_the_flag_fails_start_up_and_in_the_config_warns() {
    let model = fixture_copy();
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .arg("-m")
        .arg(&model)
        .args(["mcp", "--no-watch", "--tools", "core,evidnce"])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("evidnce") && err.contains("evidence") && err.contains("standard"), "{err}");

    let cfg = model.join(".syscribe.toml");
    let mut text = std::fs::read_to_string(&cfg).unwrap_or_default();
    text.push_str("\n[mcp]\ntools = \"core,bogus\"\n");
    std::fs::write(&cfg, text).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .arg("-m")
        .arg(&model)
        .args(["mcp", "--print-instructions"])
        .output()
        .unwrap();
    assert!(o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("[mcp] tools") && err.contains("bogus"), "{err}");
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    assert!(names(&mcp.tools_list()).len() >= 86, "falls back to every tool");
}

#[test]
fn print_instructions_follows_the_profile() {
    let model = fixture_copy();
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .arg("-m")
        .arg(&model)
        .args(["mcp", "--print-instructions", "--tools", "core"])
        .output()
        .unwrap();
    assert!(o.status.success());
    let printed = String::from_utf8_lossy(&o.stdout).to_string();
    let mut mcp = Mcp::start_with_args(&model, &["--tools", "core"]);
    let served = instructions(&mcp.initialize());
    assert_eq!(printed.trim_end(), served.trim_end());
    assert!(!printed.contains("`next_item`"));
}

// ---- TC-TRS-MCP-056: tool_help (REQ-TRS-MCP-053) ---------------------------

#[test]
fn tool_help_lists_every_tool_with_its_group_and_whether_it_is_advertised() {
    let model = fixture_copy();
    let mut mcp = Mcp::start_with_args(&model, &["--tools", "core", "--read-only"]);
    mcp.initialize();
    let idx = mcp.call_tool("tool_help", json!({}));
    let tools = idx["tools"].as_array().expect("tools");
    assert!(tools.len() >= 86, "every tool of the server, not only the profile's");
    let find = |n: &str| tools.iter().find(|t| t["name"] == n).unwrap_or_else(|| panic!("{n}: {idx}")).clone();
    let ko = find("knockout");
    assert_eq!(ko["group"], "evidence");
    assert_eq!(ko["advertised"], false);
    assert!(ko["summary"].as_str().is_some_and(|s| !s.is_empty() && s.len() <= 300));
    assert_eq!(find("validate")["advertised"], true);
    assert_eq!(find("create_element")["advertised"], false, "read-only hides it");
    assert_eq!(idx["profile"], "core");
}

#[test]
fn tool_help_for_one_tool_returns_its_entry_and_schema() {
    let model = fixture_copy();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let h = mcp.call_tool("tool_help", json!({"tool": "scaffold"}));
    assert_eq!(h["name"], "scaffold");
    assert_eq!(h["group"], "variability");
    assert!(h["help"].as_str().is_some_and(|s| s.contains("configuration") && s.contains("parameter")), "{h}");
    assert!(h["inputSchema"]["properties"]["kind"].is_object(), "{h}");
    assert!(h["inputSchema"].get("$schema").is_none());

    let bad = mcp.call_tool_raw("tool_help", json!({"tool": "scafold"}));
    assert_eq!(bad["isError"], true, "{bad}");
    assert!(text(&bad).contains("scaffold"), "closest names: {bad}");
}

#[test]
fn tool_help_is_read_only_and_listed_under_every_profile() {
    let model = fixture_copy();
    let mut mcp = Mcp::start_with_args(&model, &["--tools", "planning", "--read-only"]);
    mcp.initialize();
    let list = mcp.tools_list();
    let th = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == "tool_help").expect("tool_help listed");
    assert_eq!(th["annotations"]["readOnlyHint"], true);
}
