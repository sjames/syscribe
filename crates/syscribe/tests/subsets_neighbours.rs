//! TC-TRS-NAV-001 (GH #600, REQ-TRS-NAV-001): a `subsets:` reference — element-level or on an inline
//! `features:` entry — is a link every neighbour surface reports: `refs`, `links`, `context`, `impact`
//! (`--kinds subsets`), `follow subsets`/`subsettedBy` and the MCP `neighbors`/`impact` tools.

mod common;
use common::Mcp;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn model() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-subnav-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let w = |rel: &str, c: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    w("Lib/_index.md", "---\ntype: Package\nname: Lib\n---\n");
    w("Lib/PduDef.md", "---\ntype: PartDef\nname: PduDef\nfeatures:\n  - name: payload\n---\nA PDU.\n");
    w("Lib/Pdus.md", "---\ntype: Part\nname: Pdus\ntypedBy: Lib::PduDef\nmultiplicity: \"*\"\n---\nAll PDUs.\n");
    w("Mods/_index.md", "---\ntype: Package\nname: Mods\n---\n");
    // Element-level subsets.
    w("Mods/Container.md", "---\ntype: Part\nname: Container\ntypedBy: Lib::PduDef\nsubsets: [Lib::Pdus]\n---\nA module's PDUs.\n");
    // Subsets on inline features: one fully qualified, one naming an inherited feature (not an element).
    w(
        "Mods/ModB.md",
        "---\ntype: PartDef\nname: ModB\nsupertype: Lib::PduDef\nfeatures:\n  - name: rxPdus\n    typedBy: Lib::PduDef\n    subsets: Lib::Pdus\n  - name: more\n    subsets: [payload]\n---\nA module.\n",
    );
    root
}

fn run(root: &PathBuf, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn json_of(root: &PathBuf, args: &[&str]) -> Value {
    let (out, _) = run(root, args);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

#[test]
fn subsets_validates_clean() {
    let m = model();
    let (out, _) = run(&m, &["validate"]);
    for code in ["E112", "E018", "E226"] {
        assert!(!out.contains(code), "{code}: {out}");
    }
}

#[test]
fn refs_links_and_context_list_inline_and_element_subsets() {
    let m = model();
    let (refs, _) = run(&m, &["refs", "Lib::Pdus"]);
    assert!(refs.contains("| Mods::Container | subsets |"), "{refs}");
    assert!(refs.contains("| Mods::ModB | feature.subsets |"), "{refs}");

    let (links, _) = run(&m, &["links", "Mods::ModB"]);
    assert!(links.contains("feature.subsets") && links.contains("Lib::Pdus"), "{links}");
    let (links, _) = run(&m, &["links", "Lib::Pdus"]);
    assert!(links.contains("Mods::ModB") && links.contains("Mods::Container"), "{links}");

    let ctx = json_of(&m, &["context", "Lib::Pdus", "--format", "json"]);
    let down: Vec<(String, String)> =
        ctx["downstream"].as_array().unwrap().iter().map(|n| (n["id"].as_str().unwrap().to_string(), n["relationship"].as_str().unwrap().to_string())).collect();
    assert!(down.contains(&("Mods::Container".into(), "subsets".into())), "{down:?}");
    assert!(down.contains(&("Mods::ModB".into(), "feature.subsets".into())), "{down:?}");
}

#[test]
fn impact_and_follow_walk_subsets() {
    let m = model();
    let v = json_of(&m, &["impact", "Lib::Pdus", "--format", "json"]);
    let reached: Vec<(String, String)> =
        v["nodes"].as_array().unwrap().iter().map(|n| (n["qname"].as_str().unwrap().to_string(), n["via"].as_str().unwrap().to_string())).collect();
    assert!(reached.contains(&("Mods::Container".into(), "subsettedBy".into())), "{v}");
    assert!(reached.contains(&("Mods::ModB".into(), "subsettedBy".into())), "{v}");

    let v = json_of(&m, &["impact", "Mods::Container", "--direction", "upstream", "--kinds", "subsets", "--format", "json"]);
    assert_eq!(v["nodes"].as_array().unwrap().iter().map(|n| n["qname"].as_str().unwrap()).collect::<Vec<_>>(), ["Lib::Pdus"], "{v}");
    // --kinds without subsets leaves them out.
    let v = json_of(&m, &["impact", "Lib::Pdus", "--kinds", "supertype", "--format", "json"]);
    assert!(v["nodes"].as_array().unwrap().is_empty(), "{v}");

    let f = json_of(&m, &["follow", "Lib::Pdus", "subsettedBy", "--format", "json"]);
    let mut from: Vec<&str> = f["results"].as_array().unwrap().iter().map(|r| r["qname"].as_str().unwrap()).collect();
    from.sort();
    assert_eq!(from, ["Mods::Container", "Mods::ModB"], "{f}");
    let f = json_of(&m, &["follow", "Mods::ModB", "subsets", "--format", "json"]);
    let to: Vec<&str> = f["results"].as_array().unwrap().iter().map(|r| r["qname"].as_str().unwrap()).collect();
    assert_eq!(to, ["Lib::Pdus"], "{f}");
}

#[test]
fn mcp_neighbors_and_impact_see_subsets() {
    let m = model();
    let mut mcp = Mcp::start(&m);
    mcp.initialize();
    let n = mcp.call_tool("neighbors", json!({"ref": "Lib::Pdus", "direction": "in"}));
    let inb: Vec<(String, String)> =
        n["in"].as_array().unwrap().iter().map(|e| (e["qname"].as_str().unwrap().to_string(), e["edge"].as_str().unwrap().to_string())).collect();
    assert!(inb.contains(&("Mods::Container".into(), "subsets".into())), "{n}");
    assert!(inb.contains(&("Mods::ModB".into(), "featureSubsets".into())), "{n}");
    let i = mcp.call_tool("impact", json!({"ref": "Lib::Pdus"}));
    let hit: Vec<&str> = i["affected"].as_array().unwrap().iter().map(|a| a["qname"].as_str().unwrap()).collect();
    assert!(hit.contains(&"Mods::Container") && hit.contains(&"Mods::ModB"), "{i}");
}
