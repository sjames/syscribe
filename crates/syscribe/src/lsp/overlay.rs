//! Validating unsaved buffers (GH #382, `REQ-TRS-LSP-022`..`024`).
//!
//! The open documents whose text differs from their file are an overlay on the disk-backed
//! store: the whole-model pass splices each such document's freshly parsed elements into a copy
//! of the loaded elements (or, for a document that takes part in a whole-model walker pass,
//! re-walks with the buffers in place of the files) and validates that copy in memory, the way
//! `rename` validates its candidate. The document-local pass validates the document's own
//! elements alone and keeps only the findings that depend on nothing else ([`LOCAL_CODES`]).
//! Nothing here writes a file, and the store itself is never changed: it stays the disk state.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tower_lsp::lsp_types::Url;

use syscribe_model::element::RawElement;
use syscribe_model::validator::{validate_with_config, Finding};
use syscribe_model::walker::{parse_document, walk_model_with_overlay};

use super::store::LspStore;

/// The codes a document's own text decides: frontmatter syntax, the type inventory, the id
/// pattern, required and unknown fields, enumerated values and body structure. The
/// document-local pass publishes these; every other finding comes from the whole-model pass.
/// `local_codes_agree_with_the_whole_model` keeps this list honest.
pub(super) const LOCAL_CODES: &[&str] = &[
    "E001", "E002", "E004", "E005", "E006", "E007", "E008", "E009", "E010", "E011", "E012", "E013", "E014", "E015", "E019", "E020",
    "E021", "E022", "E023", "E025", "E106", "E200", "E201", "W001", "W006", "W008", "W041", "W047", "W048", "W049", "W065",
];

pub(super) fn is_local(code: &str) -> bool {
    LOCAL_CODES.contains(&code)
}

/// The debounce used when the client sets none: 300 ms, or `SYSCRIBE_LSP_VALIDATE_DEBOUNCE_MS`.
fn default_debounce_ms() -> u64 {
    std::env::var("SYSCRIBE_LSP_VALIDATE_DEBOUNCE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(300)
}

/// The client's choice in `initializationOptions`: `{validateOnType, validateDebounceMs}`, at the
/// top level or under `syscribe` (the shape of an editor's settings section).
pub(super) fn settings(options: Option<&serde_json::Value>) -> (bool, Duration) {
    let get = |k: &str| options.and_then(|o| o.get("syscribe").and_then(|s| s.get(k)).or_else(|| o.get(k)));
    let on = get("validateOnType").and_then(|v| v.as_bool()).unwrap_or(true);
    let ms = get("validateDebounceMs").and_then(|v| v.as_u64()).unwrap_or_else(default_debounce_ms);
    (on, Duration::from_millis(ms))
}

/// The model file `uri` names, as the store spells its paths (under the canonical model root),
/// or `None` for anything that is not an `.md` under the root.
pub(super) fn model_path(root: &Path, uri: &Url) -> Option<PathBuf> {
    let p = uri.to_file_path().ok()?;
    if p.extension().is_none_or(|e| e != "md") {
        return None;
    }
    if p.starts_with(root) {
        return Some(p);
    }
    let c = p.parent()?.canonicalize().ok()?.join(p.file_name()?);
    c.starts_with(root).then_some(c)
}

/// The key `Finding::file` uses for `uri`.
pub(super) fn file_key(root: &Path, uri: &Url) -> Option<String> {
    model_path(root, uri).or_else(|| uri.to_file_path().ok()).map(|p| p.to_string_lossy().to_string())
}

/// The open buffers that differ from their file (or have none yet): the overlay.
pub(super) fn dirty(root: &Path, buffers: &HashMap<Url, String>) -> Vec<(PathBuf, String)> {
    let mut out: Vec<(PathBuf, String)> = buffers
        .iter()
        .filter_map(|(uri, text)| {
            let p = model_path(root, uri)?;
            (std::fs::read_to_string(&p).ok().as_deref() != Some(text.as_str())).then(|| (p, text.clone()))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Findings of the whole model with `dirty` laid over it. Without a dirty buffer this is the
/// disk model's validation.
#[cfg(test)]
pub(super) fn model_findings(store: &LspStore, dirty: &[(PathBuf, String)]) -> Vec<Finding> {
    if dirty.is_empty() {
        return validate_with_config(&store.elements, &store.config).findings;
    }
    validate_with_config(&overlay_elements(store, dirty), &store.config).findings
}

/// The elements the whole-model pass validates: the loaded ones, with `dirty` laid over them.
pub(super) fn elements<'a>(store: &'a LspStore, dirty: &[(PathBuf, String)]) -> std::borrow::Cow<'a, [RawElement]> {
    if dirty.is_empty() {
        std::borrow::Cow::Borrowed(&store.elements)
    } else {
        std::borrow::Cow::Owned(overlay_elements(store, dirty))
    }
}

/// True when a package above `path` hands its subtree to a whole-model ingestion pass.
fn in_handed_over_package(store: &LspStore, path: &Path) -> bool {
    let mut dir = path.parent();
    while let Some(d) = dir {
        if !d.starts_with(&store.model_root) {
            break;
        }
        let index = d.join("_index.md").display().to_string();
        if let Some(e) = store.elements.iter().find(|e| e.file_path == index) {
            let fm = &e.frontmatter;
            if fm.sysml_submodel == Some(true) || fm.foreign_format.is_some() || fm.annotation_format.is_some() {
                return true;
            }
        }
        dir = d.parent();
    }
    false
}

/// The loaded elements with each dirty document's elements replaced by its buffer's.
fn overlay_elements(store: &LspStore, dirty: &[(PathBuf, String)]) -> Vec<RawElement> {
    let mut parsed: Vec<(String, Vec<RawElement>)> = Vec::new();
    let mut walk = false;
    for (path, text) in dirty {
        let Some(doc) = parse_document(&store.model_root, path, text) else { continue };
        let key = path.display().to_string();
        let old: Vec<&RawElement> = store.elements.iter().filter(|e| e.file_path == key).collect();
        // A file on disk with no element of its own was folded into another one by a walker pass.
        let folded = old.is_empty() && path.exists();
        if doc.needs_walk || folded || old.iter().any(|e| e.imported.is_some()) || in_handed_over_package(store, path) {
            walk = true;
        }
        parsed.push((key, doc.elements));
    }
    if walk {
        let map: HashMap<PathBuf, String> = dirty.iter().cloned().collect();
        if let Ok(elements) = walk_model_with_overlay(&store.model_root, &map) {
            return elements;
        }
    }
    let mut elements = store.elements.clone();
    for (key, mut new) in parsed {
        // What other files attached to the element (§3.10 locale variants, `about:` comments) stays.
        for n in &mut new {
            if let Some(o) = store.elements.iter().find(|e| e.file_path == key && e.qualified_name == n.qualified_name) {
                n.locale_docs = o.locale_docs.clone();
                n.about_notes = o.about_notes.clone();
            }
        }
        let at = elements.iter().position(|e| e.file_path == key).unwrap_or(elements.len());
        elements.retain(|e| e.file_path != key);
        let at = at.min(elements.len());
        elements.splice(at..at, new);
    }
    // The whole-model walker passes that read other elements run again over the result.
    if elements.iter().any(|e| e.frontmatter.derive.is_some()) {
        for e in &mut elements {
            e.derived.clear();
            e.derive_findings.retain(|(code, _, _)| !matches!(code.as_str(), "E504" | "E505" | "E506"));
        }
        syscribe_model::derive::derive_pass(&mut elements);
    }
    syscribe_model::tagged_values::finish_walk(&mut elements, &store.model_root);
    syscribe_model::config_inherit::apply_configuration_inheritance(&mut elements);
    elements
}

/// The document-local findings of `text` as the file `path`: its own elements validated alone,
/// kept to [`LOCAL_CODES`] and to this file.
pub(super) fn local_findings(store: &LspStore, path: &Path, text: &str) -> Vec<Finding> {
    let Some(doc) = parse_document(&store.model_root, path, text) else { return Vec::new() };
    let key = path.display().to_string();
    validate_with_config(&doc.elements, &store.config).findings.into_iter().filter(|f| is_local(f.code) && f.file == key).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every document-local finding the fast pass reports for a file is the one the whole-model
    /// pass reports, and the other way round: over this repository's own model and the test fixture.
    #[test]
    fn local_codes_agree_with_the_whole_model() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let broken = broken_fixture("local");
        for root in [broken.clone(), manifest.join("tests/fixtures/model"), manifest.join("../../model")] {
            let store = LspStore::load(&root).expect("load model");
            let all = validate_with_config(&store.elements, &store.config).findings;
            let mut files: Vec<&str> = store.elements.iter().map(|e| e.file_path.as_str()).filter(|f| f.ends_with(".md")).collect();
            files.sort();
            files.dedup();
            let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for file in files {
                let text = std::fs::read_to_string(file).expect("read");
                let mut local: Vec<(String, String)> = local_findings(&store, Path::new(file), &text).into_iter().map(|f| (f.code.to_string(), f.message)).collect();
                let mut whole: Vec<(String, String)> =
                    all.iter().filter(|f| f.file == file && is_local(f.code)).map(|f| (f.code.to_string(), f.message.clone())).collect();
                local.sort();
                whole.sort();
                assert_eq!(local, whole, "document-local findings of {file}");
                seen.extend(local.into_iter().map(|(c, _)| c));
            }
            if root == broken {
                let want = ["E001", "E002", "E004", "E006", "E007", "E008", "E011", "E013", "E020", "E025", "W001", "W006", "W008", "W047", "W048"];
                let missing: Vec<&str> = want.iter().copied().filter(|c| !seen.contains(*c)).collect();
                assert!(missing.is_empty(), "the broken documents exercise {missing:?} (seen {seen:?})");
            }
        }
        let _ = std::fs::remove_dir_all(broken.parent().unwrap());
    }

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                copy_dir(&e.path(), &to.join(e.file_name()));
            } else {
                std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
            }
        }
    }

    /// An edit validated as an overlay gives the findings the same edit gives once saved and
    /// reloaded: the splice (and the re-walk fallback) reproduce the walker.
    #[test]
    fn the_overlay_validates_like_the_saved_edit() {
        let root = broken_fixture("saved");
        let edits: [(&str, &str, &str); 5] = [
            ("Requirements/REQ-FXPARENT-001.md", "id: REQ-FXPARENT-001", "id: REQ-FXPARENT-009"),
            ("Configurations/CONF-FX-001.md", "Features::Link::Sat: false", "Features::Link::Sat: true"),
            ("Features/Link/LoRa.md", "id: FEAT-FXLORA", "id: FEAT-FXLORA2"),
            ("Requirements/REQ-FXCHILD-001.md", "derivedFrom: [REQ-FXPARENT-001]", "derivedFrom: [REQ-FXNONE-001]"),
            ("_index.md", "name: FX", "name: FX\nabout: Parts::Base"),
        ];
        let key = |fs: Vec<Finding>| {
            let mut v: Vec<(String, String, String)> = fs.into_iter().map(|f| (f.code.to_string(), f.file, f.message)).collect();
            v.sort();
            v
        };
        for (rel, from, to) in edits {
            let store = LspStore::load(&root).expect("load");
            let path = store.model_root.join(rel);
            let disk = std::fs::read_to_string(&path).unwrap();
            assert!(disk.contains(from), "{rel} contains {from}");
            let edited = disk.replacen(from, to, 1);
            let overlay = key(model_findings(&store, &[(path.clone(), edited.clone())]));
            std::fs::write(&path, &edited).unwrap();
            let saved = LspStore::load(&root).expect("reload");
            let expected = key(validate_with_config(&saved.elements, &saved.config).findings);
            std::fs::write(&path, &disk).unwrap();
            assert_eq!(overlay, expected, "overlay of {rel} ({from} -> {to})");
        }
        // A new, unsaved file is added to the model.
        let store = LspStore::load(&root).expect("load");
        let path = store.model_root.join("Requirements/REQ-FXNEW-001.md");
        let text = "---\ntype: Requirement\nid: REQ-FXNEW-001\nname: \"N\"\nstatus: draft\nreqDomain: software\nreqClass: system\nderivedFrom: [REQ-FX-001]\n---\n\nThe system shall be new.\n";
        let overlay = key(model_findings(&store, &[(path.clone(), text.to_string())]));
        std::fs::write(&path, text).unwrap();
        let saved = LspStore::load(&root).expect("reload");
        let expected = key(validate_with_config(&saved.elements, &saved.config).findings);
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
        assert_eq!(overlay, expected, "overlay of a new file");
    }

    /// The test fixture plus documents that raise document-local findings.
    fn broken_fixture(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("syscribe-lsp-overlay-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("model");
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/model"), &root);
        let req = |id: &str, extra: &str, body: &str| {
            format!("---\ntype: Requirement\nid: {id}\nname: \"N\"\nstatus: draft\nreqDomain: software\nreqClass: system\n{extra}---\n\n{body}\n")
        };
        let files = [
            ("Requirements/REQ-FXBAD-001.md", req("REQ-FXBAD-1", "", "The system shall work.")),
            ("Requirements/REQ-FXBAD-002.md", req("REQ-FXBAD-002", "title: \"old\"\nreqDomian: software\n", "The system works.")),
            ("Requirements/REQ-FXBAD-003.md", req("REQ-FXBAD-003", "silLevel: 2\nasilLevel: B\nverificationMethod: guess\n", "## Only a heading")),
            ("Requirements/REQ-FXBAD-004.md", "---\ntype: Requirement\nid: REQ-FXBAD-004\nstatus: bogus\n---\n\nThe system shall.\n".to_string()),
            ("Requirements/REQ-FXBAD-005.md", "---\ntype: Requirement\nid: [unclosed\n---\n".to_string()),
            ("Requirements/NoFrontmatter.md", "Just text.\n".to_string()),
            ("Requirements/REQ-FXBAD-006.md", req("REQ-FXBAD-007", "", "The system shall differ.")),
            ("Verification/TC-FXBAD-001.md", "---\ntype: TestCase\nid: TC-FXBAD-001\nname: \"T\"\nstatus: draft\ntestLevel: L9\n---\n\nNo gherkin.\n".to_string()),
            ("Parts/Bad-Name.md", "---\ntype: PartDef\nfeatureTree: []\n---\n".to_string()),
            ("Parts/NoType.md", "---\nname: NoType\n---\n".to_string()),
        ];
        for (rel, text) in files {
            std::fs::write(root.join(rel), text).unwrap();
        }
        root
    }

    #[test]
    fn settings_read_both_shapes_and_default_to_on() {
        let (on, _) = settings(None);
        assert!(on);
        let (on, d) = settings(Some(&serde_json::json!({"validateOnType": false, "validateDebounceMs": 5})));
        assert!(!on);
        assert_eq!(d, Duration::from_millis(5));
        let (on, d) = settings(Some(&serde_json::json!({"syscribe": {"validateOnType": false, "validateDebounceMs": 7}})));
        assert!(!on);
        assert_eq!(d, Duration::from_millis(7));
    }

    #[test]
    fn an_unchanged_overlay_validates_like_the_disk_model() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/model");
        let store = LspStore::load(&root).expect("load");
        let file = store.elements.iter().find(|e| e.frontmatter.id.as_deref() == Some("REQ-FX-001")).unwrap().file_path.clone();
        let text = std::fs::read_to_string(&file).unwrap();
        let key = |fs: Vec<Finding>| {
            let mut v: Vec<(String, String, String)> = fs.into_iter().map(|f| (f.code.to_string(), f.file, f.message)).collect();
            v.sort();
            v
        };
        let disk = key(model_findings(&store, &[]));
        let overlay = key(model_findings(&store, &[(PathBuf::from(&file), text)]));
        assert_eq!(disk, overlay);
    }
}
