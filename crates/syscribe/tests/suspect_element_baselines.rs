//! Suspect-link baselines of elements without a file of their own (GH #573,
//! REQ-TRS-SUS-LINKS-009; TC-TRS-SUS-LINKS-102).
//!
//! A stdio plugin's elements (the AIDL example; skipped without `python3`), an
//! annotated-source package's and a SysML v2 submodel's have no `.md` of their
//! own: their baselines live on the anchor `_index.md` under `elementBaselines:`,
//! keyed by the element's qualified name. A `FeatureModel` sheet's `featureTree:`
//! entries have the same problem and keep theirs on the sheet. `suspect accept` writes there, and
//! `validate` (`W090`) and `suspect list` read there; so do the MCP tools.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

const STALE: &str = "blake3:0000000000000000000000000000000000000000000000000000000000000000";

fn run(model: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .arg("-m")
        .arg(model)
        .args(args)
        .output()
        .expect("spawn syscribe");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn edit(root: &Path, rel: &str, from: &str, to: &str) {
    let s = read(root, rel);
    assert!(s.contains(from), "`{from}` not in {rel}:\n{s}");
    write(root, rel, &s.replacen(from, to, 1));
}

/// The validate report's lines carrying `code`.
fn findings(model: &Path, code: &str) -> Vec<String> {
    let (out, _err, _code) = run(model, &["validate"]);
    out.lines().filter(|l| l.contains(&format!("| {code} |"))).map(str::to_string).collect()
}

fn accept(model: &Path, src: &str, tgt: &str) {
    let (out, err, code) = run(model, &["suspect", "accept", src, tgt]);
    assert_eq!(code, 0, "suspect accept {src} {tgt} failed:\n{out}\n{err}");
}

fn requirement(id: &str) -> String {
    format!(
        "---\ntype: Requirement\nid: {id}\nname: \"Requirement {id}\"\nstatus: approved\nreqDomain: software\n\
         reqClass: system\n---\n\nThe system shall do {id}.\n"
    )
}

/// A model with an annotated-source package (`Firmware`, element `Firmware::Ctl`) and a SysML v2
/// submodel (`Sub`, element `Sub::P::Rotor`), plus a native `PartDef` `Probe` that links to `Sub`.
fn fixture(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-elembl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "_index.md", "---\ntype: Package\nname: Fx\n---\n\nRoot.\n");
    for id in ["REQ-AN-001", "REQ-AN-002", "REQ-SY-001"] {
        write(&root, &format!("Requirements/{id}.md"), &requirement(id));
    }
    write(
        &root,
        "Firmware/_index.md",
        "---\ntype: Package\nname: Firmware\nannotationFormat: c-linecomment\nmarker: '//\\s*@syscribe\\b'\n\
         include: [\"**/*.c\"]\n---\n\nAnnotated C.\n",
    );
    write(
        &root,
        "Firmware/ctrl.c",
        "#include <stdint.h>\n\n// @syscribe\n// type: Part\n// name: Ctl\n// domain: software\n\
         // satisfies: [REQ-AN-001]\n// implementedBy: \"Firmware/ctrl.c#ctl_set\"\n// doc: The controller.\n\n\
         static uint32_t target;\n\nvoid ctl_set(uint32_t v) {\n    target = v;\n}\n\n\
         uint32_t ctl_get(void) {\n    return target;\n}\n",
    );
    write(&root, "Sub/_index.md", "---\ntype: Package\nname: Sub\nsysmlSubmodel: true\n---\n\nSysML.\n");
    write(
        &root,
        "Sub/S.sysml",
        "package P {\n    part def Rotor {\n        doc /* The rotor. */\n        satisfy 'REQ-SY-001';\n    }\n}\n",
    );
    write(&root, "Probe.md", "---\ntype: PartDef\nname: Probe\nsubsets: [Sub]\n---\n\nA native element linking to the anchor.\n");
    root
}

// ── annotated source ─────────────────────────────────────────────────────────

#[test]
fn annotated_element_baselines_go_to_the_anchor_and_drift_is_w090() {
    let m = fixture("annot");
    let (out, _, _) = run(&m, &["suspect", "list"]);
    assert!(out.contains("no-baseline  Firmware::Ctl satisfies REQ-AN-001"), "{out}");

    accept(&m, "Firmware::Ctl", "REQ-AN-001");
    accept(&m, "Firmware::Ctl", "Firmware/ctrl.c#ctl_set");
    let anchor = read(&m, "Firmware/_index.md");
    assert!(anchor.contains("elementBaselines:\n  \"Firmware::Ctl\":\n"), "{anchor}");
    assert!(anchor.contains("    REQ-AN-001: \"blake3:") && anchor.contains("    Firmware/ctrl.c#ctl_set: \"blake3:"), "{anchor}");
    assert!(!anchor.contains("traceBaselines"), "nothing on the anchor's own traceBaselines:\n{anchor}");
    assert!(!read(&m, "Firmware/ctrl.c").contains("Baselines"), "the source file is untouched");
    assert!(findings(&m, "W090").is_empty());
    assert!(findings(&m, "W047").is_empty(), "elementBaselines on an annotationFormat anchor is recognised");
    let (out, _, _) = run(&m, &["suspect", "list"]);
    assert!(!out.contains("Firmware::Ctl"), "both links are baselined now:\n{out}");

    // An edit elsewhere: another requirement, another function of the file.
    edit(&m, "Requirements/REQ-AN-002.md", "shall do", "shall always do");
    edit(&m, "Firmware/ctrl.c", "    return target;", "    return target; /* getter */");
    assert!(findings(&m, "W090").is_empty(), "{:?}", findings(&m, "W090"));

    // The code symbol changes.
    edit(&m, "Firmware/ctrl.c", "    target = v;", "    target = v + 1;");
    let w = findings(&m, "W090");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("suspect code symbol") && w[0].contains("Firmware::Ctl"), "{w:?}");

    // The requirement changes.
    edit(&m, "Requirements/REQ-AN-001.md", "shall do", "shall quickly do");
    let w = findings(&m, "W090");
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w.iter().any(|l| l.contains("satisfies `REQ-AN-001`")), "{w:?}");
    let (out, _, _) = run(&m, &["suspect", "list"]);
    assert!(out.contains("SUSPECT  Firmware::Ctl satisfies REQ-AN-001"), "{out}");

    // Re-accepting clears it, in place.
    run(&m, &["suspect", "accept", "--all"]);
    assert!(findings(&m, "W090").is_empty());
    assert_eq!(read(&m, "Firmware/_index.md").matches("\"Firmware::Ctl\":").count(), 1);
}

// ── SysML v2 submodel ────────────────────────────────────────────────────────

#[test]
fn sysml_element_baselines_go_to_the_anchor_and_drift_is_w090() {
    let m = fixture("sysml");
    accept(&m, "Probe", "Sub");
    accept(&m, "Sub::P::Rotor", "REQ-SY-001");
    let anchor = read(&m, "Sub/_index.md");
    assert!(anchor.contains("elementBaselines:\n  \"Sub::P::Rotor\":\n    REQ-SY-001: \"blake3:"), "{anchor}");
    assert!(!read(&m, "Sub/S.sysml").contains("Baselines"));
    // The new key is outside the projection: writing it did not make `Probe subsets Sub` suspect.
    assert!(findings(&m, "W090").is_empty(), "{:?}", findings(&m, "W090"));

    edit(&m, "Requirements/REQ-AN-001.md", "shall do", "shall always do");
    assert!(findings(&m, "W090").is_empty());

    edit(&m, "Requirements/REQ-SY-001.md", "shall do", "shall quickly do");
    let w = findings(&m, "W090");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("Sub/S.sysml") && w[0].contains("`Sub::P::Rotor` satisfies `REQ-SY-001`"), "{w:?}");
}

// ── featureTree: entries (same bug, same fix) ────────────────────────────────

#[test]
fn feature_tree_entry_baselines_go_to_the_sheet_and_drift_is_w090() {
    let m = fixture("ftree");
    write(
        &m,
        "Features/Product.md",
        "---\ntype: FeatureModel\nname: Product\nfeatureTree:\n  - name: Base\n    id: FEAT-BASE\n    refines: [REQ-AN-002]\n---\n\nSheet.\n",
    );
    accept(&m, "FEAT-BASE", "REQ-AN-002");
    let sheet = read(&m, "Features/Product.md");
    assert!(sheet.contains("elementBaselines:\n  \"Features::Product::Base\":\n    REQ-AN-002: \"blake3:"), "{sheet}");
    assert!(!sheet.contains("traceBaselines"), "{sheet}");
    let (out, _, _) = run(&m, &["suspect", "list"]);
    assert!(!out.contains("FEAT-BASE"), "baselined:\n{out}");
    assert!(findings(&m, "W090").is_empty());
    assert!(findings(&m, "W047").is_empty() && findings(&m, "W097").is_empty());

    edit(&m, "Requirements/REQ-AN-002.md", "shall do", "shall quickly do");
    let w = findings(&m, "W090");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("Features/Product.md") && w[0].contains("`FEAT-BASE` refines `REQ-AN-002`"), "{w:?}");
}

// ── --all-unbaselined, stale qnames, W047, earlier misplaced baselines ────────

#[test]
fn all_unbaselined_fills_the_anchor_and_never_overwrites() {
    let m = fixture("onboard");
    edit(
        &m,
        "Firmware/_index.md",
        "include: [\"**/*.c\"]\n",
        &format!("include: [\"**/*.c\"]\nelementBaselines:\n  \"Firmware::Ctl\":\n    REQ-AN-001: \"{STALE}\"\n"),
    );
    assert_eq!(findings(&m, "W090").len(), 1, "the stale entry is read");

    let (out, err, code) = run(&m, &["suspect", "accept", "--all-unbaselined"]);
    assert_eq!(code, 0, "{out}{err}");
    let anchor = read(&m, "Firmware/_index.md");
    assert!(anchor.contains(&format!("REQ-AN-001: \"{STALE}\"")), "the existing entry is kept:\n{anchor}");
    assert!(anchor.contains("Firmware/ctrl.c#ctl_set: \"blake3:"), "the unbaselined symbol is onboarded:\n{anchor}");
    assert!(read(&m, "Sub/_index.md").contains("\"Sub::P::Rotor\":\n    REQ-SY-001: \"blake3:"));
    assert_eq!(findings(&m, "W090").len(), 1, "still suspect");

    let (out, _, _) = run(&m, &["suspect", "accept", "--all-unbaselined"]);
    assert!(out.contains("no unbaselined links to onboard"), "idempotent:\n{out}");
}

#[test]
fn an_entry_for_a_missing_qname_is_w097_and_elsewhere_the_key_is_w047() {
    let m = fixture("stale");
    edit(
        &m,
        "Firmware/_index.md",
        "include: [\"**/*.c\"]\n",
        &format!("include: [\"**/*.c\"]\nelementBaselines:\n  \"Firmware::Gone\":\n    REQ-AN-001: \"{STALE}\"\n"),
    );
    edit(&m, "_index.md", "name: Fx\n", &format!("name: Fx\nelementBaselines:\n  \"Probe\":\n    Sub: \"{STALE}\"\n"));
    let w097 = findings(&m, "W097");
    assert_eq!(w097.len(), 1, "{w097:?}");
    assert!(w097[0].contains("Firmware/_index.md") && w097[0].contains("Firmware::Gone"), "{w097:?}");
    let w047 = findings(&m, "W047");
    assert_eq!(w047.len(), 1, "{w047:?}");
    assert!(w047[0].contains("elementBaselines"), "{w047:?}");
    assert!(findings(&m, "W090").is_empty(), "an ordinary package's elementBaselines is never read");
}

#[test]
fn a_baseline_on_the_anchors_own_trace_baselines_is_not_read_for_its_elements() {
    // What the earlier release wrote for a plugin element: the entry on the anchor's own traceBaselines.
    let m = fixture("legacy");
    edit(
        &m,
        "Firmware/_index.md",
        "include: [\"**/*.c\"]\n",
        &format!("include: [\"**/*.c\"]\ntraceBaselines:\n  REQ-AN-001: \"{STALE}\"\n  \"Firmware/ctrl.c#ctl_set\": \"{STALE}\"\n"),
    );
    let (out, _, _) = run(&m, &["suspect", "list"]);
    assert!(out.contains("no-baseline  Firmware::Ctl satisfies REQ-AN-001"), "{out}");
    assert!(out.contains("no-baseline  Firmware::Ctl implementedBy Firmware/ctrl.c#ctl_set"), "{out}");
    assert!(findings(&m, "W090").is_empty());
}

// ── MCP ──────────────────────────────────────────────────────────────────────

fn listed(v: &Value, key: &str, src: &str, tgt: &str) -> bool {
    v[key].as_array().is_some_and(|a| a.iter().any(|l| l["sourceQname"] == src && l["target"] == tgt))
}

#[test]
fn mcp_suspect_tools_use_the_anchor() {
    let m = fixture("mcp");
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();

    let res = mcp.call_tool("suspect_list", json!({"include_unbaselined": true}));
    assert!(listed(&res, "unbaselined", "Firmware::Ctl", "Firmware/ctrl.c#ctl_set"), "{res}");

    let res = mcp.call_tool("suspect_accept", json!({"source": "Firmware::Ctl", "target": "Firmware/ctrl.c#ctl_set", "dry_run": false}));
    assert_eq!(res["written"], true, "{res}");
    assert!(read(&m, "Firmware/_index.md").contains("\"Firmware::Ctl\":\n    Firmware/ctrl.c#ctl_set: \"blake3:"));
    let res = mcp.call_tool("suspect_accept", json!({"source": "Sub::P::Rotor", "target": "REQ-SY-001", "dry_run": false}));
    assert_eq!(res["written"], true, "{res}");
    assert!(read(&m, "Sub/_index.md").contains("\"Sub::P::Rotor\":\n    REQ-SY-001: \"blake3:"));

    let res = mcp.call_tool("suspect_list", json!({"include_unbaselined": true}));
    assert!(!listed(&res, "unbaselined", "Firmware::Ctl", "Firmware/ctrl.c#ctl_set"), "{res}");
    assert!(!listed(&res, "unbaselined", "Sub::P::Rotor", "REQ-SY-001"), "{res}");
    drop(mcp);

    edit(&m, "Requirements/REQ-SY-001.md", "shall do", "shall quickly do");
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let res = mcp.call_tool("suspect_list", json!({}));
    assert!(listed(&res, "suspect", "Sub::P::Rotor", "REQ-SY-001"), "{res}");
}

// ── stdio plugin (the AIDL example) ──────────────────────────────────────────

fn python3() -> bool {
    Command::new("python3").arg("--version").output().is_ok_and(|o| o.status.success())
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_name() == "__pycache__" {
            continue;
        }
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

#[test]
fn plugin_element_baselines_go_to_the_anchor_and_drift_is_w090() {
    if !python3() {
        eprintln!("skipped: python3 is not on PATH");
        return;
    }
    let dir = std::env::temp_dir().join(format!("syscribe-elembl-aidl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stdio-plugins/aidl"), &dir);
    let m = dir.join("model");
    const ITEM: &str = "Interfaces::com::example::car::media::MediaItem";
    const SYM: &str = "Interfaces/com/example/car/media/MediaItem.aidl#MediaItem";
    const FILE: &str = "Interfaces/com/example/car/media/MediaItem.aidl";

    let (out, _, _) = run(&m, &["suspect", "list"]);
    assert!(out.contains(&format!("no-baseline  {ITEM} implementedBy {SYM}")), "{out}");

    accept(&m, ITEM, SYM);
    let anchor = read(&m, "Interfaces/_index.md");
    assert!(anchor.contains(&format!("elementBaselines:\n  \"{ITEM}\":\n    {SYM}: \"blake3:")), "{anchor}");
    assert!(!anchor.contains("traceBaselines"), "{anchor}");
    assert!(findings(&m, "W090").is_empty());
    assert!(findings(&m, "W097").is_empty());

    // An edit outside the declaration.
    edit(&m, FILE, " * Invented example for the Syscribe AIDL plugin.", " * Invented example (edited header).");
    assert!(findings(&m, "W090").is_empty(), "{:?}", findings(&m, "W090"));

    // An edit inside it.
    edit(&m, FILE, "    String title;\n", "    String title;\n    int trackNumber;\n");
    let w = findings(&m, "W090");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("Interfaces/_index.md") && w[0].contains(ITEM), "{w:?}");

    // --all-unbaselined onboards the others and leaves the suspect entry alone.
    let before = read(&m, "Interfaces/_index.md");
    let stored = before.lines().find(|l| l.contains(SYM)).unwrap().to_string();
    let (out, err, code) = run(&m, &["suspect", "accept", "--all-unbaselined"]);
    assert_eq!(code, 0, "{out}{err}");
    let after = read(&m, "Interfaces/_index.md");
    assert!(after.contains(&stored), "the existing entry is unchanged:\n{after}");
    assert_eq!(after.matches("blake3:").count(), 6, "every declaration is baselined once:\n{after}");
    assert_eq!(findings(&m, "W090").len(), 1, "still suspect");
}
