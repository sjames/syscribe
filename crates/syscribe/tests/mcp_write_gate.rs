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

/// A refused commit whose gating finding is the validator code `code` (a wrong-kind target or a dangling
/// evidence `ref`, GH #603): nothing written, the reason names the code.
fn assert_refused_code(r: &Value, code: &str) {
    assert_eq!(r["written"], false, "{r}");
    assert!(r["reason"].as_str().unwrap_or_default().contains(code), "the reason names {code}: {r}");
    let errs = r["validationDelta"]["newErrors"].as_array().unwrap();
    assert!(errs.iter().any(|e| e["code"] == code && e["gating"] == true), "a gating {code}: {r}");
}

/// TC-TRS-MCP-053 (GH #603): a reference to the wrong kind of element refuses the commit like one that resolves
/// to nothing — `parent:` on a non-PlanningItem (E711), `achieves:` on a non-achievable (E715), `verifies:` and
/// `derivedFrom:` on a non-Requirement (E104/E105), `breakdownAdr:` on a non-ADR (E311).
#[test]
fn a_reference_to_the_wrong_kind_of_element_is_refused() {
    let model = setup();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let r = mcp.call_tool(
        "create_element",
        json!({"type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-030", json!({"parent": "REQ-FX-001"})), "dry_run": false}),
    );
    assert_refused_code(&r, "E711");
    assert!(!exists(&model, "Planning/PI-WG-030.md"));
    let r = mcp.call_tool(
        "apply_changes",
        json!({"operations": [{"op": "create", "type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-031", json!({"achieves": ["Parts::Base"]}))}], "dry_run": false}),
    );
    assert_refused_code(&r, "E715");
    assert!(!exists(&model, "Planning/PI-WG-031.md"));

    let tc = std::fs::read_to_string(model.join("Verification/TC-FX-001.md")).unwrap();
    let r = mcp.call_tool("update_element", json!({"ref": "TC-FX-001", "fields": {"verifies": ["Parts::Base"]}, "dry_run": false}));
    assert_refused_code(&r, "E104");
    assert_eq!(std::fs::read_to_string(model.join("Verification/TC-FX-001.md")).unwrap(), tc);

    let r = mcp.call_tool("update_element", json!({"ref": "REQ-FX-003", "fields": {"derivedFrom": ["Parts::Base"], "breakdownAdr": "ADR-FX-001"}, "dry_run": false}));
    assert_refused_code(&r, "E105");
    let r = mcp.call_tool("update_element", json!({"ref": "REQ-FX-003", "fields": {"breakdownAdr": "REQ-FX-001"}, "dry_run": false}));
    assert_refused_code(&r, "E311");

    // The dry run marks them gating too.
    let dry = mcp.call_tool("update_element", json!({"ref": "TC-FX-001", "fields": {"verifies": ["Parts::Base"]}}));
    assert!(dry["validationDelta"]["newErrors"].as_array().unwrap().iter().any(|e| e["code"] == "E104" && e["gating"] == true), "{dry}");
}

/// TC-TRS-MCP-053 (GH #603): a non-waived `evidence[].ref` that resolves to nothing refuses the commit (E716); a
/// waived one (with a `rationale:`) does not; an incomplete draft stays creatable.
#[test]
fn a_dangling_unwaived_evidence_ref_is_refused_and_drafts_stay_creatable() {
    let model = setup();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let r = mcp.call_tool("update_element", json!({"ref": "PI-WG-001", "fields": {"evidence": [{"ref": "REQ-NOPE-009"}]}, "dry_run": false}));
    assert_refused_code(&r, "E716");
    let r = mcp.call_tool(
        "update_element",
        json!({"ref": "PI-WG-001", "fields": {"evidence": [{"ref": "REQ-NOPE-009", "rationale": "the requirement is written next sprint"}]}, "dry_run": false}),
    );
    assert_eq!(r["written"], true, "a waived entry keeps its E716 rules: {r}");
    // An incomplete draft requirement (no reqDomain, no body): not a reference error, so it commits.
    let r = mcp.call_tool("create_element", json!({"type": "Requirement", "parent": "Requirements", "fields": {"id": "REQ-FX-090", "name": "Draft", "status": "draft"}, "dry_run": false}));
    assert_eq!(r["written"], true, "{r}");
    // A wrong-kind reference already in the model does not block an unrelated write.
    std::fs::write(
        model.join("Planning/PI-WG-032.md"),
        "---\nid: PI-WG-032\ntype: PlanningItem\nname: Wrong parent\nstatus: todo\nparent: REQ-FX-001\nachieves: [REQ-FX-001]\n---\n\nx\n",
    )
    .unwrap();
    mcp.call_tool("reload", json!({}));
    let r = mcp.call_tool("update_element", json!({"ref": "PI-WG-032", "fields": {"name": "Renamed"}, "dry_run": false}));
    assert_eq!(r["written"], true, "{r}");
}

/// TC-TRS-PIBQ-001 (GH #595): a `blockedBy:` entry may cite a question (`PI-X#Q1`): it resolves when the item
/// has that question, so the gate commits it; a question the item does not have is refused.
#[test]
fn blocked_by_may_cite_a_question() {
    let model = setup();
    std::fs::write(
        model.join("Planning/PI-WG-001.md"),
        "---\nid: PI-WG-001\ntype: PlanningItem\nname: Goal\nstatus: todo\nachieves:\n  - REQ-FX-001\nquestions:\n  - id: Q1\n    text: Approve the plan?\n    status: open\n---\n\nTop.\n",
    )
    .unwrap();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let r = mcp.call_tool(
        "create_element",
        json!({"type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-040", json!({"achieves": ["REQ-FX-001"], "blockedBy": ["PI-WG-001#Q1"]})), "dry_run": false}),
    );
    assert_eq!(r["written"], true, "{r}");
    let r = mcp.call_tool(
        "create_element",
        json!({"type": "PlanningItem", "parent": "Planning", "fields": item("PI-WG-041", json!({"parent": "PI-WG-001", "blockedBy": ["PI-WG-001#Q9"]})), "dry_run": false}),
    );
    assert_refused(&r, "blockedBy");
    // The question's item is a referrer: deleting it is blocked.
    let del = mcp.call_tool_raw("delete_element", json!({"ref": "PI-WG-001", "dry_run": false}));
    assert!(serde_json::to_string(&del).unwrap().contains("inbound references"), "{del}");
}
