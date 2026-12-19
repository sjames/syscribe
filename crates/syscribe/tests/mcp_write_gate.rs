//! TC-TRS-MCP-052 (GH #594): the commit gate of every MCP write refuses a change that leaves a
//! PlanningItem `parent:`, `blockedBy:` or `achieves:` entry, or a `breakdownAdr:`, resolving to
//! nothing — the referential-integrity codes are not only the SysML cross-references.
//! TC-TRS-MCP-050 (GH #596): an `apply_changes` update keeps the formatting of the fields it does
//! not touch, and an added list follows the file's own list indentation.

mod common;
use common::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn setup() -> PathBuf {
    let model = fixture_copy();
    std::fs::create_dir_all(model.join("Planning")).unwrap();
    std::fs::write(
        model.join("Planning/PI-WG-001.md"),
        "---\nid: PI-WG-001\ntype: PlanningItem\nname: \"Gate: the top item\"\nstatus: todo\nachieves:\n  - REQ-FX-001\ntags:\n  - gate\n---\n\nTop.\n",
    )
    .unwrap();
    model
}

fn item(id: &str, extra: Value) -> Value {
    let mut f = json!({"id": id, "name": "n", "status": "todo"});
    for (k, v) in extra.as_object().unwrap() {
        f[k] = v.clone();
    }
    f
}

/// A refused commit: nothing written, the reason names an unresolved reference, and a gating
/// `EREF` in `newErrors` names the field.
fn assert_refused(r: &Value, field: &str) {
    assert_eq!(r["written"], false, "{r}");
    assert!(r["reason"].as_str().unwrap_or_default().contains("unresolved reference"), "{r}");
    let errs = r["validationDelta"]["newErrors"].as_array().unwrap();
    assert!(
        errs.iter().any(|e| e["code"] == "EREF" && e["gating"] == true && e["message"].as_str().unwrap().contains(&format!("`{field}`"))),
        "a gating EREF for `{field}`: {r}"
    );
}

fn exists(model: &Path, rel: &str) -> bool {
    model.join(rel).exists()
}

#[test]
fn apply_changes_refuses_a_planning_item_whose_parent_or_blocker_does_not_resolve() {
    let model = setup();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    // The dry run reports the error as gating, so a client sees before committing what the commit refuses.
    let dry = mcp.call_tool(
        "apply_changes",
        json!({"operations": [{"op": "create", "type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-002", json!({"parent": "PI-NOPE-001"}))}]}),
    );
    assert!(dry["validationDelta"]["newErrors"].as_array().unwrap().iter().any(|e| e["code"] == "EREF" && e["gating"] == true), "{dry}");
    for (id, field, extra) in [
        ("PI-WG-002", "parent", json!({"parent": "PI-NOPE-001"})),
        ("PI-WG-003", "blockedBy", json!({"achieves": ["REQ-FX-001"], "blockedBy": ["PI-NOPE-002"]})),
        ("PI-WG-004", "achieves", json!({"achieves": ["REQ-NOPE-001"]})),
    ] {
        let r = mcp.call_tool(
            "apply_changes",
            json!({"operations": [{"op": "create", "type": "PlanningItem", "parent": "Planning", "fields": item(id, extra)}], "dry_run": false}),
        );
        assert_refused(&r, field);
        assert!(!exists(&model, &format!("Planning/{id}.md")), "{id} was not written");
    }
}

#[test]
fn the_single_element_tools_share_the_gate() {
    let model = setup();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let r = mcp.call_tool(
        "create_element",
        json!({"type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-005", json!({"parent": "PI-NOPE-001"})), "dry_run": false}),
    );
    assert_refused(&r, "parent");
    assert!(!exists(&model, "Planning/PI-WG-005.md"));

    let before = std::fs::read_to_string(model.join("Planning/PI-WG-001.md")).unwrap();
    let r = mcp.call_tool("update_element", json!({"ref": "PI-WG-001", "fields": {"blockedBy": ["PI-NOPE-003"]}, "dry_run": false}));
    assert_refused(&r, "blockedBy");
    assert_eq!(std::fs::read_to_string(model.join("Planning/PI-WG-001.md")).unwrap(), before);

    let r = mcp.call_tool("update_element", json!({"ref": "REQ-FX-001", "fields": {"breakdownAdr": "Decisions::NoSuchAdr"}, "dry_run": false}));
    assert_refused(&r, "breakdownAdr");
}

#[test]
fn a_reference_made_good_in_the_same_batch_commits() {
    let model = setup();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let r = mcp.call_tool(
        "apply_changes",
        json!({"operations": [
            {"op": "create", "type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-010", json!({"parent": "PI-WG-001"}))},
            {"op": "create", "type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-011", json!({"parent": "PI-WG-001", "blockedBy": ["PI-WG-010"]}))}
        ], "dry_run": false}),
    );
    assert_eq!(r["written"], true, "{r}");
    assert!(exists(&model, "Planning/PI-WG-010.md") && exists(&model, "Planning/PI-WG-011.md"));
    // A parent named by a child is a referrer: deleting it is blocked like any referenced element.
    let del = mcp.call_tool_raw("delete_element", json!({"ref": "PI-WG-010", "dry_run": false}));
    assert!(serde_json::to_string(&del).unwrap().contains("inbound references"), "{del}");
    assert!(exists(&model, "Planning/PI-WG-010.md"));
}

#[test]
fn a_dangling_reference_already_in_the_model_does_not_block_an_unrelated_write() {
    let model = setup();
    std::fs::write(
        model.join("Planning/PI-WG-020.md"),
        "---\nid: PI-WG-020\ntype: PlanningItem\nname: Stale\nstatus: todo\nparent: PI-WG-001\nblockedBy: [PI-GONE-001]\n---\n\nx\n",
    )
    .unwrap();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let r = mcp.call_tool("update_element", json!({"ref": "PI-WG-020", "fields": {"name": "Renamed"}, "dry_run": false}));
    assert_eq!(r["written"], true, "{r}");
}

/// GH #596: an update that adds one key leaves every other line of the frontmatter as it was, and
/// the added list is indented the way the file indents its lists.
#[test]
fn apply_changes_keeps_the_formatting_of_untouched_fields() {
    let model = setup();
    let file = model.join("Planning/PI-WG-001.md");
    let before = std::fs::read_to_string(&file).unwrap();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let r = mcp.call_tool(
        "apply_changes",
        json!({"operations": [{"op": "update", "ref": "PI-WG-001", "fields": {"questions": [{"id": "Q1", "text": "Which UART: 1 or 2?", "status": "open"}]}}], "dry_run": false}),
    );
    assert_eq!(r["written"], true, "{r}");
    let after = std::fs::read_to_string(&file).unwrap();
    let (old_fm, new_fm) = (before.split("---").nth(1).unwrap(), after.split("---").nth(1).unwrap());
    assert!(new_fm.starts_with(old_fm.trim_end_matches('\n')), "untouched lines are byte-identical:\n{after}");
    assert!(after.contains("name: \"Gate: the top item\"\n") && after.contains("achieves:\n  - REQ-FX-001\n"), "{after}");
    assert!(after.contains("questions:\n  - id: Q1\n    "), "the added list uses the file's two-space list indentation:\n{after}");
    assert!(after.ends_with("---\n\nTop.\n"), "{after}");
}
