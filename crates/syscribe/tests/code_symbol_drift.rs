//! TC-TRS-CODESYM-002 / REQ-TRS-CODESYM-002 (GH #564): code-symbol drift. An `implementedBy:
//! path#symbol` entry can be baselined in `traceBaselines:` like a trace link; a change to the
//! symbol's source is then `W090`.
//!
//! Black-box: each test builds a model in a fresh temp directory and drives the binary.
//! Written before the implementation.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const STALE: &str = "blake3:0000000000000000000000000000000000000000000000000000000000000000";

const LIB_RS: &str = "pub fn parse(x: u8) -> u8 {\n    x + 1\n}\n\npub fn other() -> u8 {\n    7\n}\n";

fn new_model() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir()
        .join(format!("syscribe-codesym-drift-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)))
        .join("model");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    write(&root, "_index.md", "---\ntype: Package\nname: CS\n---\n\nCode-symbol test model.\n");
    write(&root, "src/lib.rs", LIB_RS);
    root
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

/// A PartDef `name` implemented by `entries`, with the given `traceBaselines:` entries.
fn write_part(root: &Path, name: &str, entries: &[&str], baselines: &[(&str, &str)]) {
    let mut fm = format!("---\ntype: PartDef\nname: {name}\nstatus: approved\nimplementedBy:\n");
    for e in entries {
        fm.push_str(&format!("  - \"{e}\"\n"));
    }
    if !baselines.is_empty() {
        fm.push_str("traceBaselines:\n");
        for (k, v) in baselines {
            fm.push_str(&format!("  \"{k}\": \"{v}\"\n"));
        }
    }
    fm.push_str("---\n\nA part.\n");
    write(root, &format!("{name}.md"), &fm);
}

fn run(root: &Path, args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().expect("spawn syscribe");
    (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code().unwrap_or(-1))
}

fn w090(root: &Path) -> Vec<String> {
    let (o, e, _) = run(root, &["validate"]);
    format!("{o}\n{e}").lines().filter(|l| l.contains("W090")).map(str::to_string).collect()
}

fn list(root: &Path) -> String {
    let (o, _, code) = run(root, &["suspect", "list"]);
    assert_eq!(code, 0);
    o
}

#[test]
fn an_unbaselined_symbol_is_silent_and_listed() {
    let root = new_model();
    write_part(&root, "Unit", &["src/lib.rs#parse"], &[]);
    assert!(w090(&root).is_empty(), "{:?}", w090(&root));
    let l = list(&root);
    assert!(l.contains("no-baseline  Unit implementedBy src/lib.rs#parse"), "{l}");
}

#[test]
fn accept_then_edit_the_symbol_is_w090() {
    let root = new_model();
    write_part(&root, "Unit", &["src/lib.rs#parse"], &[]);
    let (o, e, code) = run(&root, &["suspect", "accept", "Unit", "src/lib.rs#parse"]);
    assert_eq!(code, 0, "{o}{e}");
    let text = read(&root, "Unit.md");
    assert!(text.contains("src/lib.rs#parse") && text.contains("blake3:"), "{text}");
    assert!(w090(&root).is_empty(), "fresh baseline is current: {:?}", w090(&root));
    assert!(!list(&root).contains("src/lib.rs#parse"), "a current symbol is not listed");

    write(&root, "src/lib.rs", &LIB_RS.replace("x + 1", "x + 2"));
    let w = w090(&root);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("code symbol") && w[0].contains("src/lib.rs#parse"), "{w:?}");
    assert!(list(&root).contains("SUSPECT  Unit implementedBy src/lib.rs#parse"));

    // --all re-baselines it.
    let (_, _, code) = run(&root, &["suspect", "accept", "--all"]);
    assert_eq!(code, 0);
    assert!(w090(&root).is_empty(), "{:?}", w090(&root));
}

#[test]
fn an_edit_elsewhere_in_the_file_does_not_trip_it() {
    let root = new_model();
    write_part(&root, "Unit", &["src/lib.rs#parse"], &[]);
    let (_, _, code) = run(&root, &["suspect", "accept", "Unit", "src/lib.rs#parse"]);
    assert_eq!(code, 0);
    write(&root, "src/lib.rs", &format!("// a new header comment\n{}\npub fn added() {{}}\n", LIB_RS.replace("    7", "    8")));
    assert!(w090(&root).is_empty(), "{:?}", w090(&root));
}

#[test]
fn all_unbaselined_never_overwrites_an_existing_baseline() {
    let root = new_model();
    write_part(&root, "Unit", &["src/lib.rs#parse", "src/lib.rs#other"], &[("src/lib.rs#parse", STALE)]);
    assert_eq!(w090(&root).len(), 1, "precondition: the stale symbol is suspect");
    let (o, e, code) = run(&root, &["suspect", "accept", "--all-unbaselined"]);
    assert_eq!(code, 0, "{o}{e}");
    let text = read(&root, "Unit.md");
    assert!(text.contains(STALE), "the stale baseline is kept:\n{text}");
    assert_eq!(text.matches("blake3:").count(), 2, "the unbaselined symbol gained a baseline:\n{text}");
    let w = w090(&root);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("src/lib.rs#parse"), "{w:?}");
}

#[test]
fn a_missing_symbol_is_not_w090() {
    let root = new_model();
    write_part(&root, "Unit", &["src/lib.rs#parse"], &[("src/lib.rs#parse", STALE)]);
    write(&root, "src/lib.rs", "pub fn renamed() {}\n");
    assert!(w090(&root).is_empty(), "missing is W089, not W090: {:?}", w090(&root));
}

#[test]
fn a_prefixed_entry_is_written_as_a_quoted_key_and_patched_in_place() {
    let root = new_model();
    std::fs::write(root.join("Unit.md"), "---\ntype: PartDef\nname: Unit\nstatus: approved\nimplementedBy: \"model:src/lib.rs#parse\"\n---\n\nA part.\n").unwrap();
    let (o, e, code) = run(&root, &["suspect", "accept", "Unit", "model:src/lib.rs#parse"]);
    assert_eq!(code, 0, "{o}{e}");
    write(&root, "src/lib.rs", &LIB_RS.replace("x + 1", "x + 2"));
    assert_eq!(w090(&root).len(), 1);
    let (o, e, code) = run(&root, &["suspect", "accept", "Unit", "model:src/lib.rs#parse"]);
    assert_eq!(code, 0, "{o}{e}");
    let text = read(&root, "Unit.md");
    assert_eq!(text.matches("\"model:src/lib.rs#parse\": \"blake3:").count(), 1, "one quoted key, patched in place:\n{text}");
    assert!(text.starts_with("---\ntype: PartDef\nname: Unit\nstatus: approved\nimplementedBy: \"model:src/lib.rs#parse\"\ntraceBaselines:\n"), "{text}");
    assert!(w090(&root).is_empty());
}
