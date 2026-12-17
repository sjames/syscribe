//! Writers on elements without a file of their own (GH #578, REQ-TRS-SETGEN-004; TC-TRS-SETGEN-004).
//!
//! A stdio plugin's elements, an annotated-source package's and a SysML v2 submodel's are authored
//! elsewhere: `set`, `move` and the MCP write tools refuse them, naming where the fields are written
//! and writing nothing. A `FeatureModel` sheet's `featureTree:` entry is edited in place in the sheet.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

fn run(model: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(model).arg("-m").arg(model).args(args).output().expect("spawn syscribe");
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code().unwrap_or(-1))
}

fn ok(model: &Path, args: &[&str]) -> String {
    let (out, err, code) = run(model, args);
    assert_eq!(code, 0, "{args:?}\n{out}\n{err}");
    out
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

const SHEET: &str = "---\ntype: FeatureModel\nname: Product\n# the product line\nfeatureTree:\n  # base platform\n  - name: Base\n    id: FEAT-BASE\n    mandatory: true   # always on\n    tags: [core]\n  - name: Base.Extra\n    groupKind: optional\n\n  - {name: Flow, id: FEAT-FLOW}\ntags: [sheet]\n---\n\nSheet.\n";

/// A plugin element `Legacy::Widget`, an annotated-source element `Firmware::Ctl` (marker at
/// `Firmware/ctrl.c:3`), a SysML v2 element `Sub::P::Rotor` and the `featureTree:` entries of
/// `Features/Product.md`.
fn fixture(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-flw-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "_index.md", "---\ntype: Package\nname: Fx\n---\n\nRoot.\n");
    write(
        &root,
        ".syscribe.toml",
        "[plugins.toydsl]\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"cat >/dev/null; echo '{\\\"elements\\\":[{\\\"qname\\\":\\\"Widget\\\",\\\"type\\\":\\\"PartDef\\\"}]}'\"]\n",
    );
    write(&root, "Legacy/_index.md", "---\ntype: Package\nname: Legacy\nforeignFormat: toydsl\n---\n\nLegacy DSL.\n");
    write(&root, "Firmware/_index.md", "---\ntype: Package\nname: Firmware\nannotationFormat: c-linecomment\nmarker: '//\\s*@syscribe\\b'\ninclude: [\"**/*.c\"]\n---\n\nAnnotated C.\n");
    write(&root, "Firmware/ctrl.c", "#include <stdint.h>\n\n// @syscribe\n// type: Part\n// name: Ctl\n// domain: software\n// doc: The controller.\n\nvoid ctl(void) {}\n");
    write(&root, "Sub/_index.md", "---\ntype: Package\nname: Sub\nsysmlSubmodel: true\n---\n\nSysML.\n");
    write(&root, "Sub/S.sysml", "package P {\n    part def Rotor {\n        doc /* The rotor. */\n    }\n}\n");
    write(&root, "Features/Product.md", SHEET);
    root
}

/// The (element, words its refusal must contain) for each kind authored elsewhere.
const REFUSED: &[(&str, &[&str])] = &[
    ("Legacy::Widget", &["toydsl", "Legacy"]),
    ("Firmware::Ctl", &["Firmware/ctrl.c:3"]),
    ("Sub::P::Rotor", &["Sub/S.sysml"]),
];

fn snapshot(m: &Path) -> Vec<String> {
    ["Legacy/_index.md", "Firmware/_index.md", "Firmware/ctrl.c", "Sub/_index.md", "Sub/S.sysml", "Features/Product.md"].iter().map(|f| read(m, f)).collect()
}

#[test]
fn set_refuses_plugin_annotated_and_sysml_elements_naming_where_they_are_authored() {
    let m = fixture("set");
    // they are elements of the model
    for (q, _) in REFUSED {
        ok(&m, &["show", q]);
    }
    let before = snapshot(&m);
    for (q, words) in REFUSED {
        for op in [&["tags.add", "x"][..], &["responsibility=ops"], &["status=approved"]] {
            for dry in [false, true] {
                let mut args = vec!["set", *q];
                args.extend_from_slice(op);
                if dry {
                    args.push("--dry-run");
                }
                let (out, err, code) = run(&m, &args);
                assert_eq!(code, 1, "{args:?}\n{out}\n{err}");
                for w in *words {
                    assert!(err.contains(w), "{args:?}: refusal names `{w}`:\n{err}");
                }
                assert!(err.contains("no file of its own"), "{err}");
            }
        }
    }
    assert_eq!(snapshot(&m), before, "nothing written");
}

#[test]
fn move_refuses_every_file_less_kind() {
    let m = fixture("move");
    let before = snapshot(&m);
    for (q, words) in REFUSED.iter().chain(&[("FEAT-BASE", &["Features/Product.md", "Base"][..])]) {
        let (out, err, code) = run(&m, &["move", q, "Elsewhere"]);
        assert_eq!(code, 1, "{q}\n{out}\n{err}");
        for w in *words {
            assert!(err.contains(w), "{q}: refusal names `{w}`:\n{err}");
        }
    }
    assert_eq!(snapshot(&m), before);
}

#[test]
fn set_edits_a_feature_tree_entry_in_place() {
    let m = fixture("ftree");
    ok(&m, &["set", "FEAT-BASE", "tags.add", "safety"]);
    ok(&m, &["set", "Features::Product::Base.Extra".replace(".Extra", "::Extra").as_str(), "responsibility=platform-team"]);
    let want = SHEET
        .replace("    tags: [core]\n", "    tags:\n      - core\n      - safety\n")
        .replace("    groupKind: optional\n\n", "    groupKind: optional\n    responsibility: platform-team\n\n");
    assert_eq!(read(&m, "Features/Product.md"), want, "only the entries' own lines changed");
    // the model reads the new value on the entry's element
    let (out, _, _) = run(&m, &["list", "FeatureDef", "--tag", "safety"]);
    assert!(out.contains("FEAT-BASE") || out.contains("Features::Product::Base"), "{out}");
    ok(&m, &["set", "FEAT-BASE", "tags.remove", "safety"]);
    assert!(read(&m, "Features/Product.md").contains("    tags:\n      - core\n  - name: Base.Extra"), "{}", read(&m, "Features/Product.md"));
    // a dry run writes nothing and prints the sheet's diff
    let before = read(&m, "Features/Product.md");
    let out = ok(&m, &["set", "FEAT-BASE", "tags.add", "dry", "--dry-run"]);
    assert!(out.contains("Features/Product.md") && out.contains("+      - dry"), "{out}");
    assert_eq!(read(&m, "Features/Product.md"), before);
    let (out, _, code) = run(&m, &["validate"]);
    assert!(code == 0 || !out.contains("Product.md | E"), "{out}");
}

#[test]
fn set_refuses_what_a_feature_tree_entry_cannot_take() {
    let m = fixture("ftree-refuse");
    let before = read(&m, "Features/Product.md");
    // its name is its place in the tree; a flow-style entry is not edited line by line
    for args in [&["set", "FEAT-BASE", "name=Other"][..], &["set", "FEAT-FLOW", "tags.add", "x"]] {
        let (out, err, code) = run(&m, args);
        assert_eq!(code, 1, "{args:?}\n{out}\n{err}");
        assert!(err.contains("Features/Product.md") || err.contains("move"), "{args:?}: {err}");
    }
    let (_, err, _) = run(&m, &["set", "FEAT-FLOW", "tags.add", "x"]);
    assert!(err.contains("Flow") && err.contains("featureTree"), "{err}");
    assert_eq!(read(&m, "Features/Product.md"), before);
}

#[test]
fn mcp_write_tools_refuse_or_edit_in_place() {
    let m = fixture("mcp");
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let before = snapshot(&m);
    for (q, words) in REFUSED {
        for (tool, args) in [
            ("update_element", json!({"ref": q, "fields": {"tags": ["x"]}, "dry_run": false})),
            ("delete_element", json!({"ref": q, "dry_run": false, "force": true})),
            ("move_element", json!({"ref": q, "dest": "Elsewhere", "dry_run": false})),
            ("apply_changes", json!({"operations": [{"op": "update", "ref": q, "fields": {"tags": ["x"]}}], "dry_run": false})),
        ] {
            let r = mcp.call_tool_raw(tool, args);
            let text = r.to_string();
            for w in *words {
                assert!(text.contains(w), "{tool} {q}: names `{w}`: {text}");
            }
            assert!(text.contains("no file of its own"), "{tool} {q}: {text}");
        }
    }
    assert_eq!(snapshot(&m), before, "nothing written");

    // a featureTree entry: update in place, delete refused
    let r: Value = mcp.call_tool("update_element", json!({"ref": "FEAT-BASE", "fields": {"responsibility": "platform-team"}, "dry_run": false}));
    assert_eq!(r["written"], true, "{r}");
    let sheet = read(&m, "Features/Product.md");
    assert_eq!(sheet, SHEET.replace("    tags: [core]\n", "    tags: [core]\n    responsibility: platform-team\n"), "{sheet}");
    let r = mcp.call_tool_raw("update_element", json!({"ref": "FEAT-BASE", "fields": {"name": "Other"}, "dry_run": false}));
    assert!(r.to_string().contains("Features/Product.md"), "{r}");
    let r = mcp.call_tool_raw("delete_element", json!({"ref": "FEAT-BASE", "dry_run": false, "force": true}));
    assert!(r.to_string().contains("Features/Product.md") && r.to_string().contains("Base"), "{r}");
    assert_eq!(read(&m, "Features/Product.md"), sheet);
}
