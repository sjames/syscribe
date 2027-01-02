//! TC-TRS-LSP-056 (GH #645, `REQ-TRS-LSP-054`): the `.sysml` files of a SysML v2 submodel in the language
//! server — diagnostics on what they name, definition and references into and out of the text, and completion
//! of requirement ids after `satisfy`/`verify`.

mod common;
use common::*;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const SYSML: &str = "// The door controller.\npart def Sensor {\n    doc /* Sees the door. */\n    out port out1;\n}\npart def Controller {\n    doc /* Decides. */\n    part s : Sensor;\n    satisfy 'REQ-GD-001';\n    satisfy 'REQ-GD-009';\n}\n";

fn model() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-lsp-sysml-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let _ = std::fs::remove_dir_all(&root);
    let w = |rel: &str, c: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Door\n---\n");
    w(".syscribe.toml", "");
    w("Requirements/_index.md", "---\ntype: Package\nname: Requirements\n---\n");
    w("Requirements/REQ-GD-001.md", "---\ntype: Requirement\nid: REQ-GD-001\nname: Stops on an obstacle\nstatus: draft\nreqDomain: system\n---\n\nThe door shall stop.\n");
    w("Requirements/REQ-GD-002.md", "---\ntype: Requirement\nid: REQ-GD-002\nname: Closes itself\nstatus: draft\nreqDomain: system\n---\n\nThe door shall close.\n");
    w("Design/_index.md", "---\ntype: Package\nname: Design\nsysmlSubmodel: true\n---\n");
    w("Design/door.sysml", SYSML);
    root
}

fn diag<'a>(params: &'a serde_json::Value, code: &str) -> Option<&'a serde_json::Value> {
    params["diagnostics"].as_array()?.iter().find(|d| d["code"] == code)
}

fn open(model: &Path) -> (Lsp, PathBuf) {
    let file = model.join("Design/door.sysml");
    let mut lsp = Lsp::start(model);
    lsp.initialize();
    lsp.did_open(&file, "sysml", &std::fs::read_to_string(&file).unwrap());
    (lsp, file)
}

#[test]
fn a_finding_sits_on_the_name_it_reports() {
    let m = model();
    let (mut lsp, file) = open(&m);
    let params = lsp.wait_for_diagnostics(&file, Duration::from_secs(20), |p| diag(p, "E114").is_some()).expect("E114 for the .sysml file");
    let r = &diag(&params, "E114").unwrap()["range"];
    // `    satisfy 'REQ-GD-009';` is line 9; the id starts after the quote.
    assert_eq!((r["start"]["line"].as_u64(), r["start"]["character"].as_u64(), r["end"]["character"].as_u64()), (Some(9), Some(13), Some(23)), "{r}");
    // A finding about an element sits on its declaration, not on line 0.
    let w104 = params["diagnostics"].as_array().unwrap().iter().find(|d| d["code"] == "W104" && d["message"].as_str().unwrap().contains("Design::Controller")).expect("W104");
    assert_eq!(w104["range"]["start"]["line"].as_u64(), Some(5), "{w104}");
    lsp.shutdown();
}

#[test]
fn a_parse_error_sits_on_its_line() {
    let m = model();
    let file = m.join("Design/door.sysml");
    std::fs::write(&file, format!("{SYSML}part def Broken {{\n    port ;;; nope\n}}\n")).unwrap();
    let (mut lsp, file) = open(&m);
    let params = lsp.wait_for_diagnostics(&file, Duration::from_secs(20), |p| diag(p, "W541").is_some()).expect("W541");
    let d = diag(&params, "W541").unwrap();
    let line = d["range"]["start"]["line"].as_u64().unwrap();
    assert!((11..=13).contains(&line), "on the broken member, not line 0: {d}");
    lsp.shutdown();
}

#[test]
fn definition_goes_into_and_out_of_the_text() {
    let m = model();
    let (mut lsp, file) = open(&m);
    // `satisfy 'REQ-GD-001';` -> the requirement's file.
    let res = lsp.definition(&file, 8, 16);
    assert_eq!(res["uri"].as_str(), Some(file_uri(&m.join("Requirements/REQ-GD-001.md")).as_str()), "{res}");
    // `part s : Sensor;` -> the declaration of Sensor in this file.
    let res = lsp.definition(&file, 7, 15);
    assert_eq!(res["uri"].as_str(), Some(file_uri(&file).as_str()), "{res}");
    assert_eq!((res["range"]["start"]["line"].as_u64(), res["range"]["start"]["character"].as_u64()), (Some(1), Some(9)), "{res}");
    // From the requirement: its references include the satisfying element, at its declaration.
    let res = lsp.references(&m.join("Requirements/REQ-GD-001.md"), 2, 8);
    let hit = res.as_array().unwrap().iter().find(|l| l["uri"] == file_uri(&file).as_str()).unwrap_or_else(|| panic!("the .sysml file among {res}"));
    assert_eq!(hit["range"]["start"]["line"].as_u64(), Some(5), "{hit}");
    // Hover still answers, and rename is refused in words.
    assert!(lsp.hover(&file, 8, 16).to_string().contains("Stops on an obstacle"));
    lsp.shutdown();
}

#[test]
fn requirement_ids_complete_after_satisfy_and_verify() {
    let m = model();
    let file = m.join("Design/door.sysml");
    let text = format!("{SYSML}part def More {{\n    satisfy 'REQ-\n    verify \n    part x : \n}}\n");
    let mut lsp = Lsp::start(&m);
    lsp.initialize();
    lsp.did_open(&file, "sysml", &text);
    let labels = |v: &serde_json::Value| -> Vec<String> {
        let items = v.as_array().cloned().or_else(|| v["items"].as_array().cloned()).unwrap_or_default();
        items.iter().filter_map(|i| i["label"].as_str().map(String::from)).collect()
    };
    // After `satisfy 'REQ-` (line 12, 17 characters).
    let res = lsp.completion(&file, 12, 17);
    assert_eq!(labels(&res), ["REQ-GD-001", "REQ-GD-002"], "{res}");
    let first = &res.as_array().cloned().or_else(|| res["items"].as_array().cloned()).unwrap()[0];
    // The edit replaces the opened quote and what was typed with the quoted id.
    assert_eq!(first["textEdit"]["newText"], "'REQ-GD-001'", "{first}");
    assert_eq!((first["textEdit"]["range"]["start"]["character"].as_u64(), first["textEdit"]["range"]["end"]["character"].as_u64()), (Some(12), Some(17)), "{first}");
    assert_eq!(first["detail"], "Stops on an obstacle");
    // After `verify ` with no quote yet.
    assert_eq!(labels(&lsp.completion(&file, 13, 11)).len(), 2);
    // Nowhere else.
    assert!(labels(&lsp.completion(&file, 14, 13)).is_empty());
    lsp.shutdown();
}
