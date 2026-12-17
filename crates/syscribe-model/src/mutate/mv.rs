//! Relocate an element or package to a new qualified name and rewrite every
//! qualified-name reference to it, atomically.
//!
//! - `source` is an element (resolved by qualified name or stable id) or a
//!   package (a namespace directory).
//! - `dest` is the new fully-qualified name. The `.md` file (element) or the
//!   directory (package, with its whole subtree) is relocated to the path
//!   derived from `dest`.
//! - References are rewritten textually within frontmatter (formatting-preserving):
//!   a YAML walk identifies which scalar values are references to `source`
//!   (value equal to it, or beginning with `source::` for descendants/sub-features),
//!   then those exact qualified-name tokens are replaced. Stable ids (`REQ-*`,
//!   `TC-*`, …) are never touched.
//! - All planned writes are computed first; on any failure the original state is
//!   restored (all-or-nothing).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::element::RawElement;
use crate::frontmatter::split_frontmatter;
use crate::resolver::Resolver;
use crate::walker::is_synthesized;

/// Free-text frontmatter keys whose scalar values are never qualified-name
/// references (so a display name equal to a qname is not rewritten).
const NON_REF_KEYS: &[&str] = &["name", "title", "shortName", "short_name", "label"];

/// A regex matching a qualified-name token (at least one `::` separator),
/// compiled once and reused across every rewrite call.
static QNAME_TOKEN_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
fn qname_token_re() -> &'static regex::Regex {
    QNAME_TOKEN_RE
        .get_or_init(|| regex::Regex::new(r"[A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)+").unwrap())
}

/// Failure planning or applying a move.
#[derive(Debug, thiserror::Error)]
pub enum MoveError {
    #[error("Source not found: {0}")]
    SourceNotFound(String),
    #[error("Source '{0}' has no file to move.")]
    SourceHasNoFile(String),
    #[error("Source '{qname}' is synthesized from a shared sheet file ({file}) — moving it would relocate every sibling entry in that file; edit the sheet directly instead.")]
    SourceIsSynthesized { qname: String, file: String },
    #[error("'{0}' is built into the tool and read-only; specialise it in a package of your own project instead.")]
    SourceIsBuiltin(String),
    /// GH #578: an element without a file of its own (a plugin's, annotated-source or SysML element, a
    /// `featureTree:` entry); the message names where it is authored.
    #[error("{0}")]
    SourceIsFileLess(String),
    /// ADR-SYS-OVERLAY-001 point 6: an imported element, a package holding one, or a destination inside an
    /// `importedFrom:` subtree. The message names the label.
    #[error("{0}")]
    Imported(String),
    #[error("Invalid destination qualified name: '{0}'")]
    InvalidDestination(String),
    #[error("Destination equals source ('{0}') — nothing to do.")]
    DestinationEqualsSource(String),
    #[error("Cannot move '{old}' into its own subtree ('{new}').")]
    DestinationInOwnSubtree { old: String, new: String },
    #[error("Destination already exists: {0}")]
    DestinationExists(String),
    #[error("Write failed for {path} ({io}); rolled back.")]
    WriteFailed {
        path: String,
        #[source]
        io: std::io::Error,
    },
    #[error("Cannot create destination directory {path} ({io}); rolled back.")]
    CreateDirFailed {
        path: String,
        #[source]
        io: std::io::Error,
    },
    #[error("Relocation failed ({io}); rolled back.")]
    RelocationFailed {
        #[source]
        io: std::io::Error,
    },
}

/// True when `q` is a syntactically valid qualified name (`Seg(::Seg)*`).
///
/// Every segment must be a non-empty run of ASCII alphanumerics and `_`. This
/// rejects `..`/`.` traversal segments, so it doubles as a path-confinement guard
/// for write paths derived from a qualified name.
pub fn valid_qname(q: &str) -> bool {
    !q.is_empty()
        && q.split("::").all(|seg| {
            !seg.is_empty()
                && seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// True when `q` is a valid *move destination*: every segment a basic name, except
/// that the **last** may instead be a stable id (`Pkg::REQ-X-001`), which is how an
/// id-identified element's `<id>.md` file is addressed (GH #185). Hyphens are
/// otherwise rejected, and `..`/`.` traversal is still impossible (a stable id is a
/// closed `[A-Z0-9-]` pattern).
pub fn valid_move_dest(q: &str) -> bool {
    if valid_qname(q) {
        return true;
    }
    match q.rsplit_once("::") {
        Some((head, leaf)) => valid_qname(head) && crate::resolver::is_stable_id(leaf),
        None => crate::resolver::is_stable_id(q),
    }
}

/// If `tok` is the moved qname or one of its descendants, return its rewritten form.
fn rewrite_qname(tok: &str, old: &str, new: &str) -> Option<String> {
    if tok == old {
        Some(new.to_string())
    } else {
        tok.strip_prefix(old)
            .filter(|rest| rest.starts_with("::"))
            .map(|rest| format!("{}{}", new, rest))
    }
}

/// Walk a YAML value collecting the exact reference scalars that must change.
fn collect_refs(
    val: &serde_yaml::Value,
    key_ctx: Option<&str>,
    old: &str,
    new: &str,
    out: &mut BTreeMap<String, String>,
) {
    match val {
        serde_yaml::Value::String(s) => {
            if let Some(k) = key_ctx {
                if NON_REF_KEYS.contains(&k) {
                    return;
                }
            }
            // A whole-scalar reference, or an expression that mentions one (`appliesWhen:
            // "F::A and not F::B"`, a `parameterConstraints:` formula): token-scanned like prose.
            if let Some(rewritten) = rewrite_qname(s, old, new).or_else(|| rewrite_qname_text(s, old, new)) {
                out.insert(s.clone(), rewritten);
            }
        }
        serde_yaml::Value::Sequence(seq) => {
            for item in seq {
                collect_refs(item, key_ctx, old, new, out);
            }
        }
        serde_yaml::Value::Mapping(map) => {
            for (k, v) in map {
                // A key can be a reference too: a `Configuration`'s `features:` and
                // `parameterBindings:` maps are keyed by feature qualified name
                // (`Pkg::Feature`, or `Pkg::Feature.parameter` for a binding).
                if let Some(ks) = k.as_str() {
                    let rewritten = rewrite_qname(ks, old, new).or_else(|| {
                        ks.strip_prefix(old).filter(|rest| rest.starts_with('.')).map(|rest| format!("{new}{rest}"))
                    });
                    if let Some(rw) = rewritten {
                        out.insert(ks.to_string(), rw);
                    }
                }
                collect_refs(v, k.as_str(), old, new, out);
            }
        }
        _ => {}
    }
}

/// Replace every whole qualified-name token `old` with `new` in `text`.
/// A token boundary is any character that is not part of a qualified name
/// (`[A-Za-z0-9_:]`), so `Pkg::Widget` does not match inside `Pkg::WidgetExtended`.
fn replace_whole_token(text: &str, old: &str, new: &str) -> String {
    if old.is_empty() {
        return text.to_string();
    }
    let is_q = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == ':';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find(old) {
        let before = &rest[..pos];
        let after = &rest[pos + old.len()..];
        let prev_ok = before.chars().next_back().is_none_or(|c| !is_q(c));
        // A single `:` after the token is a YAML key's terminator (`Pkg::Feature: true`),
        // not part of a qualified name, whose separator is `::`.
        let next_ok = match after.chars().next() {
            None => true,
            Some(':') => !after.starts_with("::"),
            Some(c) => !is_q(c),
        };
        out.push_str(before);
        out.push_str(if prev_ok && next_ok { new } else { old });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// As [`replace_whole_token`], but a line that is a `name:`-like entry (`NON_REF_KEYS`, with or
/// without a list dash) is left alone: the YAML walk skipped that value as a label, and the textual
/// pass must not rewrite it just because the same token is a real reference somewhere else.
fn replace_line_tokens(text: &str, old: &str, new: &str) -> String {
    let is_label_line = |line: &str| {
        let t = line.trim_start().trim_start_matches("- ").trim_start();
        NON_REF_KEYS.iter().any(|k| t.strip_prefix(k).is_some_and(|r| r.trim_start().starts_with(':')))
    };
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if is_label_line(line) {
            out.push_str(line);
        } else {
            out.push_str(&replace_whole_token(line, old, new));
        }
    }
    out
}

/// Rewrite the YAML frontmatter text, returning the new text if anything changed.
/// Uses a YAML walk (denylist-aware) to find exactly which scalar values are
/// references, then replaces those qualified-name tokens textually.
fn rewrite_frontmatter(fm: &str, old: &str, new: &str) -> Option<String> {
    let yaml: serde_yaml::Value = serde_yaml::from_str(fm).ok()?;
    let mut refs = BTreeMap::new();
    collect_refs(&yaml, None, old, new, &mut refs);
    if refs.is_empty() {
        return None;
    }
    // Longest first so substring qnames never interfere (boundary checks also guard).
    let mut keys: Vec<&String> = refs.keys().collect();
    keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    let mut out = fm.to_string();
    for k in keys {
        out = replace_line_tokens(&out, k, &refs[k]);
    }
    (out != fm).then_some(out)
}

/// Rewrite qualified-name references in free text (a Markdown body or an SVG
/// file). Only **multi-segment** qname tokens (containing `::`) are considered,
/// so genuine references — `` `Pkg::Sub::Widget` `` in prose, descendant
/// endpoints, and SVG attributes like `sysml:ref="Pkg::Sub::Widget"` /
/// `data-qname=` / `href=".../Pkg::Sub::Widget"` — are updated while ordinary
/// words and sanitized ids are never touched. The `rewrite_qname` boundary rules
/// ensure a prefix-sharing sibling is left alone.
fn rewrite_qname_text(text: &str, old: &str, new: &str) -> Option<String> {
    let out = qname_token_re().replace_all(text, |caps: &regex::Captures| {
        let tok = &caps[0];
        rewrite_qname(tok, old, new).unwrap_or_else(|| tok.to_string())
    });
    (out != text).then(|| out.into_owned())
}

/// Compute the new content for `path` if it references `old`; `None` if unchanged.
/// Rewrites both frontmatter (structural references) and Markdown body
/// (qualified-name mentions), preserving every other byte.
fn rewrite_file(path: &Path, old: &str, new: &str) -> Option<(String, String)> {
    let content = std::fs::read_to_string(path).ok()?;
    let (fm_opt, body) = split_frontmatter(&content);

    let new_fm = fm_opt.and_then(|fm| rewrite_frontmatter(fm, old, new));
    let new_body = rewrite_qname_text(body, old, new);

    if new_fm.is_none() && new_body.is_none() {
        return None;
    }

    // Reassemble using byte offsets into the original content, so untouched
    // regions (delimiters, BOM, spacing) are preserved exactly.
    let base = content.as_ptr() as usize;
    let body_start = body.as_ptr() as usize - base;
    let body_end = body_start + body.len();
    let body_final = new_body.as_deref().unwrap_or(body);

    let result = match fm_opt {
        Some(fm) => {
            let fm_start = fm.as_ptr() as usize - base;
            let fm_end = fm_start + fm.len();
            let fm_final = new_fm.as_deref().unwrap_or(fm);
            format!(
                "{}{}{}{}{}",
                &content[..fm_start],
                fm_final,
                &content[fm_end..body_start],
                body_final,
                &content[body_end..]
            )
        }
        None => format!("{}{}{}", &content[..body_start], body_final, &content[body_end..]),
    };
    Some((content, result))
}

/// The outcome of a (planned or applied) move: the resolved from/to qualified
/// names, the filesystem relocation, and every file whose references were rewritten.
pub struct MoveReport {
    pub from: String,
    pub to: String,
    pub is_package: bool,
    pub from_path: PathBuf,
    pub to_path: PathBuf,
    pub rewritten_files: Vec<PathBuf>,
}

/// Plan and (unless `dry_run`) apply a move of `source_key` to `dest`, rewriting
/// every qualified-name reference. Returns the [`MoveReport`] on success, or a
/// human-readable error on any planning/apply failure (the original state
/// is restored on an apply failure). Never panics, prints, or exits — the CLI and
/// the MCP server both build on this.
pub fn move_element(
    model_root: &Path,
    elements: &[RawElement],
    resolver: &Resolver,
    source_key: &str,
    dest: &str,
    dry_run: bool,
) -> Result<MoveReport, MoveError> {
    // ── Resolve the source (element id/qname, or an implicit package directory) ──
    let resolved = resolver.resolve_ref(elements, source_key);
    let (old, src_file): (String, Option<PathBuf>) = match resolved {
        Some(e) => (e.qualified_name.clone(), Some(PathBuf::from(&e.file_path))),
        None => {
            let norm = source_key.replace('/', "::");
            let dir = model_root.join(norm.replace("::", "/"));
            if dir.is_dir() {
                (norm, None)
            } else {
                return Err(MoveError::SourceNotFound(source_key.to_string()));
            }
        }
    };

    // A synthesized element (an FMEA/TARA entry, or — REQ-TRS-FM-005 — a
    // FeatureModel sheet's featureTree: entry) has no file of its own: its
    // `file_path` is the *sheet's* file, shared with every sibling entry.
    // Moving it by that path would relocate the whole sheet, mislabeled as
    // renaming one entry — refuse instead of silently doing that.
    if let Some(e) = resolved.filter(|e| e.file_path.starts_with(crate::tagged_values::BUILTIN_PREFIX)) {
        return Err(MoveError::SourceIsBuiltin(e.qualified_name.clone()));
    }
    if let Some(m) = resolved.and_then(|e| crate::fileless::write_refusal(elements, e, model_root, crate::fileless::WriteAction::Move)) {
        return Err(MoveError::SourceIsFileLess(m));
    }
    if let (Some(e), Some(f)) = (resolved, &src_file) {
        let rel = f.strip_prefix(model_root).unwrap_or(f);
        if is_synthesized(e, rel) {
            return Err(MoveError::SourceIsSynthesized { qname: old, file: e.file_path.clone() });
        }
    }

    // ADR-SYS-OVERLAY-001 point 6 (REQ-TRS-OVERLAY-008): an imported element's file is read-only — only the
    // importer writes, moves or removes it.
    if let Some(m) = resolved.and_then(|e| crate::overlay::imported_refusal(e, "move")) {
        return Err(MoveError::Imported(m));
    }

    let new = dest.replace('/', "::");

    // ── Validate destination ────────────────────────────────────────────────
    if !valid_move_dest(&new) {
        return Err(MoveError::InvalidDestination(new));
    }
    if new == old {
        return Err(MoveError::DestinationEqualsSource(old));
    }
    if new.starts_with(&format!("{old}::")) {
        return Err(MoveError::DestinationInOwnSubtree { old, new });
    }

    // ── Determine filesystem source/target (file vs package directory) ────────
    let dir_path = model_root.join(old.replace("::", "/"));
    let is_pkg = dir_path.is_dir();
    if is_pkg && !valid_qname(&new) {
        // A directory (package) is always a basic name; only a file may be `<id>.md`.
        return Err(MoveError::InvalidDestination(new));
    }
    let old_fs = if is_pkg {
        dir_path
    } else {
        match src_file {
            Some(ref p) => p.clone(),
            None => return Err(MoveError::SourceHasNoFile(old)),
        }
    };
    let new_fs = if is_pkg {
        model_root.join(new.replace("::", "/"))
    } else {
        model_root.join(format!("{}.md", new.replace("::", "/")))
    };

    if new_fs.exists() {
        return Err(MoveError::DestinationExists(new_fs.display().to_string()));
    }

    let read_only = crate::overlay::ReadOnlyTree::from_elements(elements);
    if !read_only.is_empty() {
        if is_pkg && read_only.contains_imported(&old_fs) {
            let label = read_only.subtree_label(&old_fs).map(str::to_string).or_else(|| {
                elements.iter().find(|e| e.imported.is_some() && crate::fsio::lenient_abs(Path::new(&e.file_path)).starts_with(crate::fsio::lenient_abs(&old_fs))).and_then(|e| crate::overlay::label(e).map(str::to_string))
            });
            let label = label.unwrap_or_default();
            return Err(MoveError::Imported(format!(
                "Refusing to move {old}: it holds files imported from {label}, which are read-only — change them in {label} and re-import"
            )));
        }
        if let Some(label) = read_only.subtree_label(&new_fs) {
            return Err(MoveError::Imported(format!(
                "Refusing to move {old} to {new}: the destination is inside the imported subtree of `importedFrom: {label}`, which only an importer writes"
            )));
        }
    }

    // An element that is a plain `Name.md` with a `Name/` directory of children beside it owns
    // both: moving only the directory would strand the file under the old name while every
    // reference was rewritten to the new one.
    let sibling_file: Option<(PathBuf, PathBuf)> = match (&src_file, is_pkg) {
        (Some(f), true) if f.file_name().is_some_and(|n| n != "_index.md") && f.is_file() => {
            let to = model_root.join(format!("{}.md", new.replace("::", "/")));
            if to.exists() {
                return Err(MoveError::DestinationExists(to.display().to_string()));
            }
            Some((f.clone(), to))
        }
        _ => None,
    };

    let edits = reference_edits(model_root, elements, &old, &new);

    let rewritten_files: Vec<PathBuf> = edits.iter().map(|(p, _, _)| p.clone()).collect();

    if dry_run {
        return Ok(MoveReport {
            from: old,
            to: new,
            is_package: is_pkg,
            from_path: old_fs,
            to_path: new_fs,
            rewritten_files,
        });
    }

    // ── Apply atomically: write edits, then relocate; roll back on any error ──
    // Every path is checked against the write guards before anything is written, so a refused move writes nothing.
    for p in edits.iter().map(|(p, _, _)| p.as_path()).chain([old_fs.as_path(), new_fs.as_path()]) {
        if let Err(e) = crate::fsio::check(p) {
            return Err(MoveError::WriteFailed { path: p.display().to_string(), io: e });
        }
    }
    let mut backups: Vec<(PathBuf, String)> = Vec::new();
    for (p, orig, updated) in &edits {
        backups.push((p.clone(), orig.clone()));
        if let Err(e) = crate::fsio::write(p, updated) {
            rollback(&backups);
            return Err(MoveError::WriteFailed {
                path: p.display().to_string(),
                io: e,
            });
        }
    }

    if let Some(parent) = new_fs.parent() {
        if let Err(e) = crate::fsio::create_dir_all(parent) {
            rollback(&backups);
            return Err(MoveError::CreateDirFailed {
                path: parent.display().to_string(),
                io: e,
            });
        }
    }

    if let Err(e) = crate::fsio::rename(&old_fs, &new_fs) {
        rollback(&backups);
        return Err(MoveError::RelocationFailed { io: e });
    }
    if let Some((from, to)) = &sibling_file {
        if let Err(e) = crate::fsio::rename(from, to) {
            let _ = std::fs::rename(&new_fs, &old_fs);
            rollback(&backups);
            return Err(MoveError::RelocationFailed { io: e });
        }
    }

    Ok(MoveReport {
        from: old,
        to: new,
        is_package: is_pkg,
        from_path: old_fs,
        to_path: new_fs,
        rewritten_files,
    })
}

/// Every file edit that rewrites references to `old` (a qualified name, or the prefix
/// of qualified names) so they name `new`: structural frontmatter references, map
/// keys, qualified names in Markdown bodies and companion SVG files. Returns
/// `(path, original content, rewritten content)` for each file that changes; nothing
/// is written (see [`apply_edits`]).
pub fn reference_edits(model_root: &Path, elements: &[RawElement], old: &str, new: &str) -> Vec<(PathBuf, String, String)> {
    let mut edits: Vec<(PathBuf, String, String)> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    // ADR-SYS-OVERLAY-001 point 6: a base file of an imported element is never rewritten — its text belongs to
    // the source, and a reference there to a moved native element stays as the source wrote it. Its overlay is
    // rewritten instead (below, with every other overlay file).
    let read_only = crate::overlay::ReadOnlyTree::from_elements(elements);
    for e in elements.iter().filter(|e| e.imported.is_some()) {
        seen.insert(PathBuf::from(&e.file_path));
    }
    // Element (.md) files: frontmatter (structural) + body (incl. inline SVG).
    for e in elements {
        let p = PathBuf::from(&e.file_path);
        if !seen.insert(p.clone()) {
            continue;
        }
        if let Some((orig, updated)) = rewrite_file(&p, old, new) {
            edits.push((p, orig, updated));
        }
    }
    // Companion SVG files: rewrite qname references in `sysml:ref` / `data-qname`
    // / `href` attributes and the like.
    for entry in walkdir::WalkDir::new(model_root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let p = entry.path();
        // Overlay files (`type: Overlay`) are not elements, so the loop above never sees them; a dangling one is
        // rewritten too, so it still names the element once its target is restored.
        if p.extension().is_some_and(|x| x == "md") && !seen.contains(p) && is_overlay_file(p) {
            let pb = p.to_path_buf();
            seen.insert(pb.clone());
            if let Some((orig, updated)) = rewrite_file(&pb, old, new) {
                edits.push((pb, orig, updated));
            }
            continue;
        }
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("svg")) {
            let pb = p.to_path_buf();
            if !seen.insert(pb.clone()) {
                continue;
            }
            // A companion file inside an imported subtree belongs to the source as well.
            if read_only.subtree_label(p).is_some() {
                continue;
            }
            if let Ok(content) = std::fs::read_to_string(p) {
                if let Some(updated) = rewrite_qname_text(&content, old, new) {
                    edits.push((pb, content, updated));
                }
            }
        }
    }
    edits
}

/// True when the file at `p` is an overlay (`type: Overlay`, ADR-SYS-OVERLAY-001).
fn is_overlay_file(p: &Path) -> bool {
    let Ok(content) = std::fs::read_to_string(p) else { return false };
    let (Some(fm), _) = split_frontmatter(&content) else { return false };
    fm.contains(crate::overlay::OVERLAY_TYPE)
        && serde_yaml::from_str::<serde_yaml::Mapping>(fm)
            .ok()
            .is_some_and(|m| m.get("type").and_then(serde_yaml::Value::as_str).map(str::trim) == Some(crate::overlay::OVERLAY_TYPE))
}

/// Write the edits of [`reference_edits`], restoring every file if one write fails.
pub fn apply_edits(edits: &[(PathBuf, String, String)]) -> Result<(), MoveError> {
    for (p, _, _) in edits {
        if let Err(e) = crate::fsio::check(p) {
            return Err(MoveError::WriteFailed { path: p.display().to_string(), io: e });
        }
    }
    let mut backups: Vec<(PathBuf, String)> = Vec::new();
    for (p, orig, updated) in edits {
        backups.push((p.clone(), orig.clone()));
        if let Err(e) = crate::fsio::write(p, updated) {
            rollback(&backups);
            return Err(MoveError::WriteFailed { path: p.display().to_string(), io: e });
        }
    }
    Ok(())
}

/// Restore original file contents recorded before any write.
fn rollback(backups: &[(PathBuf, String)]) {
    for (p, orig) in backups {
        let _ = std::fs::write(p, orig);
    }
}

#[cfg(test)]
mod key_rewrite_tests {
    use super::*;

    #[test]
    fn map_keys_that_name_the_moved_element_or_its_descendants_are_rewritten() {
        // A Configuration is keyed by feature qualified name; a binding by `feature.parameter`.
        let fm = "type: Configuration\nfeatures:\n  Features::Car: true\n  Features::Car::Engine: false\n  Features::Carpet: true\nparameterBindings:\n  Features::Car.speed: 3\n  Features::Car::Engine.power: 9\n";
        let out = rewrite_frontmatter(fm, "Features::Car", "Features::Vehicle").unwrap();
        assert!(out.contains("Features::Vehicle: true"), "{out}");
        assert!(out.contains("Features::Vehicle::Engine: false"), "{out}");
        assert!(out.contains("Features::Vehicle.speed: 3"), "{out}");
        assert!(out.contains("Features::Vehicle::Engine.power: 9"), "{out}");
        assert!(out.contains("Features::Carpet: true"), "a sibling that merely shares the prefix is left alone: {out}");
    }

    #[test]
    fn a_key_that_is_not_a_qualified_name_is_untouched() {
        let fm = "type: Diagram\nlayout:\n  s-features-car: {x: 1, y: 2}\n";
        assert!(rewrite_frontmatter(fm, "Features::Car", "Features::Vehicle").is_none());
    }
}
