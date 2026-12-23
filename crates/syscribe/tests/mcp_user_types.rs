//! MCP surfaces of user-defined element types (ADR-SYS-USERTYPE-001; REQ-TRS-USERTYPE-006/007,
//! TC-TRS-USERTYPE-006/007): `element_types`, `describe_type`, `get_element` `declaredFields`,
//! and `create_element`/`update_element` of a declared type through the guarded write.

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

/// A scratch copy of `examples/life/model`.
fn life_copy(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/life/model");
    let dir = std::env::temp_dir().join(format!("syscribe_ut_mcp_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&src, &dir);
    dir
}

#[test]
fn element_types_and_describe_type_list_the_declared_vocabulary() {
    let model = life_copy("read");
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool("element_types", json!({}));
    let names: Vec<&str> = res["types"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Habit", "JournalEntry", "Paperwork", "Person", "Possession"], "{res}");
    assert_eq!(res["types"][0]["idPrefix"], "HAB");
    assert_eq!(res["types"][0]["elements"], 4);
    let d = mcp.call_tool("describe_type", json!({}));
    assert!(d["declaredTypes"].as_array().unwrap().iter().any(|t| t == "Habit"), "{d}");
    let d = mcp.call_tool("describe_type", json!({"type": "habit"}));
    assert_eq!(d["declared"]["name"], "Habit", "{d}");
    let g = mcp.call_tool("get_element", json!({"ref": "HAB-002", "detail": true}));
    let fields = g["declaredFields"].as_array().unwrap_or_else(|| panic!("{g}"));
    let target = fields.iter().find(|f| f["name"] == "target").unwrap();
    assert_eq!(target["value"], "30 min", "{g}");
    drop(mcp);
    let _ = std::fs::remove_dir_all(&model);
}

#[test]
fn create_and_update_an_element_of_a_declared_type() {
    let model = life_copy("write");
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool(
        "create_element",
        json!({
            "parent": "Habits", "type": "Habit",
            "fields": {"id": "HAB-005", "name": "Read before bed", "status": "active",
                       "custom_fields": {"cadence": "daily", "target": 20}, "links": {"keptBy": "People::Mila"}},
            "dry_run": false
        }),
    );
    assert_eq!(res["written"], true, "{res}");
    assert!(model.join("Habits/HAB-005.md").exists());
    // An ill-typed value is reported by the guarded write's re-validation as a new E770 (a preview).
    let res = mcp.call_tool(
        "update_element",
        json!({"ref": "HAB-005", "fields": {"custom_fields": {"cadence": "hourly", "target": 20}}}),
    );
    assert_ne!(res["written"], true, "{res}");
    let new_errors = res["validationDelta"]["newErrors"].as_array().unwrap_or_else(|| panic!("{res}"));
    assert!(new_errors.iter().any(|f| f["code"] == "E770"), "{res}");
    // An id allocated for the type's prefix when none is given; no location → the type's `home`.
    let res = mcp.call_tool(
        "create_element",
        json!({"type": "JournalEntry",
               "fields": {"name": "Note", "custom_fields": {"date": "2026-06-01"}}, "dry_run": false}),
    );
    assert_eq!(res["written"], true, "{res}");
    assert!(res["id"].as_str().is_some_and(|i| i.starts_with("JRN-")), "{res}");
    assert!(res["qname"].as_str().is_some_and(|q| q.starts_with("Journal::JRN-")), "{res}");
    drop(mcp);
    let _ = std::fs::remove_dir_all(&model);
}

// ── The commit gate on declared types (ADR-SYS-USERTYPE-001 addendum 2026-12-23) ────────────────
// A guarded write that introduces a new E004, E770 or E771 on an element of a declared type is
// refused, like `set custom.<f>=`; a built-in element's E004 and a pre-existing finding do not block.

#[test]
fn create_of_a_declared_type_without_a_required_field_is_refused() {
    let model = life_copy("gate_e004");
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool(
        "create_element",
        json!({"parent": "Possessions", "type": "Possession",
               "fields": {"id": "POS-009", "status": "owned"}, "dry_run": false}),
    );
    assert_ne!(res["written"], true, "{res}");
    assert!(res.to_string().contains("E004"), "{res}");
    assert!(!model.join("Possessions/POS-009.md").exists(), "{res}");
    let new_errors = res["validationDelta"]["newErrors"].as_array().unwrap_or_else(|| panic!("{res}"));
    assert!(new_errors.iter().any(|f| f["code"] == "E004" && f["gating"] == true), "{res}");
    // A dry run still reports it, without a refusal.
    let res = mcp.call_tool(
        "create_element",
        json!({"parent": "Possessions", "type": "Possession",
               "fields": {"id": "POS-009", "status": "owned"}, "dry_run": true}),
    );
    let new_errors = res["validationDelta"]["newErrors"].as_array().unwrap_or_else(|| panic!("{res}"));
    assert!(new_errors.iter().any(|f| f["code"] == "E004"), "{res}");
    drop(mcp);
    let _ = std::fs::remove_dir_all(&model);
}

#[test]
fn update_of_a_declared_type_with_an_ill_typed_value_is_refused() {
    let model = life_copy("gate_e770");
    let before = std::fs::read_to_string(model.join("Habits/HAB-001.md")).unwrap();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool(
        "update_element",
        json!({"ref": "HAB-001", "fields": {"custom_fields": {"cadence": "hourly", "target": 20}}, "dry_run": false}),
    );
    assert_ne!(res["written"], true, "{res}");
    assert!(res["reason"].as_str().is_some_and(|r| r.contains("E770")), "{res}");
    assert_eq!(std::fs::read_to_string(model.join("Habits/HAB-001.md")).unwrap(), before);
    // A link type the declared type does not admit (E771) is refused too.
    let res = mcp.call_tool(
        "update_element",
        json!({"ref": "HAB-001", "fields": {"links": {"ownedBy": "People::Ana"}}, "dry_run": false}),
    );
    assert_ne!(res["written"], true, "{res}");
    assert!(res["reason"].as_str().is_some_and(|r| r.contains("E771")), "{res}");
    assert_eq!(std::fs::read_to_string(model.join("Habits/HAB-001.md")).unwrap(), before);
    drop(mcp);
    let _ = std::fs::remove_dir_all(&model);
}

#[test]
fn a_built_in_elements_e004_is_not_refused() {
    let model = life_copy("gate_builtin");
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool(
        "create_element",
        json!({"parent": "Goals", "type": "Requirement",
               "fields": {"id": "REQ-LIFE-009", "status": "draft"}, "dry_run": false}),
    );
    assert_eq!(res["written"], true, "{res}");
    let new_errors = res["validationDelta"]["newErrors"].as_array().unwrap_or_else(|| panic!("{res}"));
    assert!(new_errors.iter().any(|f| f["code"] == "E004" && f["gating"] == false), "{res}");
    drop(mcp);
    let _ = std::fs::remove_dir_all(&model);
}

#[test]
fn a_pre_existing_e770_does_not_block_an_unrelated_edit() {
    let model = life_copy("gate_preexisting");
    let p = model.join("Habits/HAB-002.md");
    let text = std::fs::read_to_string(&p).unwrap().replace("cadence: daily", "cadence: hourly");
    std::fs::write(&p, text).unwrap();
    let mut mcp = Mcp::start(&model);
    mcp.initialize();
    let res = mcp.call_tool("update_element", json!({"ref": "HAB-001", "fields": {"status": "paused"}, "dry_run": false}));
    assert_eq!(res["written"], true, "{res}");
    // Nor an edit of the same element that leaves its E770 as it was.
    let res = mcp.call_tool("update_element", json!({"ref": "HAB-002", "fields": {"status": "paused"}, "dry_run": false}));
    assert_eq!(res["written"], true, "{res}");
    drop(mcp);
    let _ = std::fs::remove_dir_all(&model);
}
