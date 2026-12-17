//! TC-TRS-CODESYM-001 / REQ-TRS-CODESYM-001 (GH #564): the symbol of an `implementedBy: path#symbol`
//! entry must be defined in the file (`W089`), found with the `[matchers]` patterns `W009` uses.
//! Also the symbol extent that code-symbol drift hashes (REQ-TRS-CODESYM-002).
//!
//! Written before the implementation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::config::ValidateConfig;
use syscribe_model::validator::validate_with_config;
use syscribe_model::walker::walk_model;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-codesym-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

const LIB_RS: &str = "pub fn parse(x: u8) -> u8 {\n    x + 1\n}\n\npub fn other() {}\n";

/// A model root holding `src/lib.rs` and one PartDef with the given status and `implementedBy:` entry.
/// Returns the findings with `code`.
fn findings(status: &str, entry: &str, code: &str) -> Vec<String> {
    let r = tempdir();
    write(&r, "src/lib.rs", LIB_RS);
    write(&r, "src/notes.txt", "parse is described here\n");
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "Unit.md", &format!("---\ntype: PartDef\nname: Unit\nstatus: {status}\nimplementedBy: \"{entry}\"\n---\n\nUnit.\n"));
    let els = walk_model(&r).unwrap();
    let cfg = ValidateConfig { model_root: Some(r.clone()), repo_root: Some(r.clone()), ..ValidateConfig::default() };
    validate_with_config(&els, &cfg).findings.into_iter().filter(|f| f.code == code).map(|f| f.message).collect()
}

#[test]
fn a_present_symbol_is_clean() {
    assert!(findings("approved", "src/lib.rs#parse", "W089").is_empty());
    // W023 judges the path part only.
    assert!(findings("approved", "src/lib.rs#parse", "W023").is_empty());
    // A qualified symbol is matched by its last segment, as for testFunctions.
    assert!(findings("approved", "src/lib.rs#crate::Parser::parse", "W089").is_empty());
}

#[test]
fn a_missing_symbol_is_w089() {
    let w = findings("approved", "src/lib.rs#decode", "W089");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("src/lib.rs#decode"), "{w:?}");
}

#[test]
fn a_draft_element_is_not_judged() {
    assert!(findings("draft", "src/lib.rs#decode", "W089").is_empty());
}

#[test]
fn no_matcher_for_the_language_says_nothing() {
    // `.txt` has no matcher: no generic text match, so no W089 either way.
    assert!(findings("approved", "src/notes.txt#decode", "W089").is_empty());
}

#[test]
fn a_remote_entry_or_missing_file_is_not_w089() {
    assert!(findings("approved", "https://example.com/src/lib.rs#decode", "W089").is_empty());
    assert!(findings("approved", "crates.io:foo@1.0.0#decode", "W089").is_empty());
    assert!(findings("approved", "src/gone.rs#decode", "W089").is_empty());
    assert_eq!(findings("approved", "src/gone.rs#decode", "W023").len(), 1);
}

// ── the extent drift hashes (REQ-TRS-CODESYM-002) ─────────────────────────

#[test]
fn the_extent_is_the_brace_balanced_definition() {
    let m = syscribe_model::matchers::MatcherConfig::default();
    let r = tempdir();
    let p = r.join("a.rs");
    std::fs::write(&p, "// head\n#[inline]\npub fn parse(x: u8) -> u8 {\n    if x > 0 { x } else { 1 }\n}\n// trailing\n\npub fn other() {}\n").unwrap();
    let ext = m.symbol_extent(&p, "parse").expect("matcher").expect("found");
    assert_eq!(ext, "pub fn parse(x: u8) -> u8 {\n    if x > 0 { x } else { 1 }\n}");
    // A trait method with no body runs to the next definition.
    std::fs::write(&p, "trait T {\n    fn parse(&self);\n    fn other(&self);\n}\n").unwrap();
    assert_eq!(m.symbol_extent(&p, "parse").unwrap().unwrap(), "fn parse(&self);");
    // Not found, and no matcher.
    assert_eq!(m.symbol_extent(&p, "gone").unwrap(), None);
    assert!(m.symbol_extent(&r.join("x.txt"), "parse").is_none());
}
