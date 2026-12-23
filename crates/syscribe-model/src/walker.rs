use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use anyhow::Result;
use walkdir::WalkDir;
use tracing::{warn, debug};
use crate::element::{ElementType, ParseIssue, RawElement, RawFrontmatter};
use crate::frontmatter::{split_frontmatter, parse_frontmatter};

/// Derive a qualified name from a file path relative to the model root.
/// `_index.md` contributes no name segment (represents the directory itself).
pub fn derive_qname(rel_path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    let components: Vec<_> = rel_path.components().collect();
    let total = components.len();
    for (i, comp) in components.iter().enumerate() {
        let s = comp.as_os_str().to_string_lossy();
        let is_last = i + 1 == total;
        if is_last {
            // File component
            let stem = s.strip_suffix(".md").unwrap_or(&s);
            if stem == "_index" {
                // Don't add a segment — the directory name is already added
            } else {
                parts.push(stem.to_string());
            }
        } else {
            // rel_path is already relative to model_root; all directory
            // components are real namespace segments.
            parts.push(s.to_string());
        }
    }
    parts.join("::")
}

/// True when `elem` was synthesized from a multi-element sheet (an FMEA/TARA
/// entry, or — REQ-TRS-FM-005 — a `FeatureModel` sheet's `featureTree:`
/// entry) rather than being that file's own 1:1 element: its qualified name
/// doesn't match what [`derive_qname`] on `rel_path` (its own `file_path`,
/// already made relative to the model root by the caller) would produce,
/// because that file's *real*, path-derived qname belongs to the sheet, not
/// to this entry.
///
/// A single-file-at-a-time write (find an element's `file_path` by qname,
/// then rewrite or remove that whole file — `update_element`, `move_element`,
/// `delete_element` in both `syscribe-server`'s routes and the MCP tools)
/// must refuse when this is true: pointed at a synthesized element it would
/// otherwise silently patch/move/delete the *sheet's* file — wrong field for
/// an update (patches the sheet's own top-level frontmatter, not the buried
/// list entry), and every sibling entry lost for a delete or move (the whole
/// sheet file is removed/relocated).
pub fn is_synthesized(elem: &RawElement, rel_path: &Path) -> bool {
    derive_qname(rel_path) != elem.qualified_name
}

/// Load ignore patterns from `<model_root>/.sysmlignore` (one gitignore-style pattern per line).
fn load_sysmlignore(model_root: &Path) -> Vec<String> {
    let path = model_root.join(".sysmlignore");
    match std::fs::read_to_string(&path) {
        Ok(content) => content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_string)
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Return true if `rel` (relative to model root) matches any of the patterns.
/// Supports: exact filename (`README.md`), directory prefix (`Draft/`), simple glob (`*.log`).
fn is_ignored(rel: &Path, patterns: &[String]) -> bool {
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    let filename = rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for pat in patterns {
        if pat.ends_with('/') {
            // Directory pattern: any path whose first component matches
            let dir = pat.trim_end_matches('/');
            if rel_str.starts_with(&format!("{}/", dir)) {
                return true;
            }
        } else if pat.contains('*') {
            // Simple glob on filename only
            let re_src = regex::escape(pat).replace("\\*", ".*");
            if let Ok(re) = regex::Regex::new(&format!("^{}$", re_src)) {
                if re.is_match(&filename) {
                    return true;
                }
            }
        } else {
            // Exact filename or exact relative path
            if filename == *pat || rel_str == *pat {
                return true;
            }
        }
    }
    false
}

/// The order the walker reads files in, and so the order of their elements: shallower paths
/// first, `_index.md` before its siblings at the same depth, then by path.
pub fn walk_order(a: &Path, b: &Path) -> std::cmp::Ordering {
    let da = a.components().count();
    let db = b.components().count();
    da.cmp(&db).then_with(|| {
        let a_is_index = a.file_name().is_some_and(|n| n == "_index.md");
        let b_is_index = b.file_name().is_some_and(|n| n == "_index.md");
        b_is_index.cmp(&a_is_index).then_with(|| a.cmp(b))
    })
}

/// Walk `model_root`, parse every `.md` file, return `Vec<RawElement>`.
pub fn walk_model(model_root: &Path) -> Result<Vec<RawElement>> {
    walk_model_with_overlay(model_root, &HashMap::new())
}

/// [`walk_model`], reading the text of each path in `overlay` (an editor's unsaved buffer,
/// GH #382) instead of the file; an overlay path with no file yet is added as a new file when it
/// is a model file (an `.md` under `model_root`, not `.sysmlignore`d). Nothing is written.
pub fn walk_model_with_overlay(model_root: &Path, overlay: &HashMap<PathBuf, String>) -> Result<Vec<RawElement>> {
    // Declared project types (`[types]`, ADR-SYS-USERTYPE-001) must be known before any element is
    // classified: parse this model's files against its own vocabulary.
    let user_types = std::sync::Arc::new(crate::user_types::UserTypeRegistry::load(model_root));
    crate::user_types::with_registry(user_types, || walk_model_inner(model_root, overlay))
}

fn walk_model_inner(model_root: &Path, overlay: &HashMap<PathBuf, String>) -> Result<Vec<RawElement>> {
    let mut elements = Vec::new();
    let ignore_patterns = load_sysmlignore(model_root);

    // Two-pass: collect all paths first, sort so _index.md comes before siblings
    // An unreadable directory is an error, not a silent gap: skipping it would
    // present a model with whole subtrees missing (and make a failed LSP reload
    // replace a good store with a truncated one).
    let mut entries = Vec::new();
    for e in WalkDir::new(model_root).follow_links(false) {
        match e {
            Ok(e) => entries.push(e),
            Err(err) => {
                return Err(anyhow::anyhow!(
                    "cannot read {}: {}",
                    err.path().map(|p| p.display().to_string()).unwrap_or_default(),
                    err
                ))
            }
        }
    }
    let mut paths: Vec<PathBuf> = entries
        .into_iter()
        .filter(|e| e.file_type().is_file())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "md"))
        .filter(|e| {
            if ignore_patterns.is_empty() { return true; }
            let rel = e.path().strip_prefix(model_root).unwrap_or(e.path());
            !is_ignored(rel, &ignore_patterns)
        })
        .map(|e| e.into_path())
        .collect();

    for p in overlay.keys() {
        if !paths.contains(p) && is_model_file(model_root, p, &ignore_patterns) {
            paths.push(p.clone());
        }
    }

    paths.sort_by(|a, b| walk_order(a, b));

    // Imported read-only requirements with local overlays (ADR-SYS-OVERLAY-001): sees
    // every file as it is read, sets `type: Overlay` files aside and remembers base files.
    let mut overlays = crate::overlay::Collector::default();

    for path in &paths {
        let rel = path.strip_prefix(model_root).unwrap_or(path);
        let qname = derive_qname(rel);
        let file_path = path.display().to_string();

        let content = match overlay.get(path) {
            Some(text) => text.clone(),
            None => match std::fs::read_to_string(path) {
                Ok(c) => c,
                Err(e) => {
                    warn!("Cannot read {}: {}", file_path, e);
                    continue;
                }
            },
        };

        let (fm_str, body) = split_frontmatter(&content);
        if overlays.inspect(path, fm_str, body, elements.len()) {
            continue; // an overlay is never an element of its own
        }
        elements.push(parse_file(qname, file_path, fm_str, body));
    }

    // Merge each overlay into its base (ADR-SYS-OVERLAY-001). First: it addresses
    // elements by walk index, and it must precede tagged-value completion, the derive
    // pass and configuration inheritance. A no-op without the feature.
    overlays.apply(&mut elements);
    // §3.10 locale documentation variants: fold each `locale:` + `qualifiedName:`
    // file into its target's `locale_docs` before any synthesis pass runs.
    attach_locale_variants(&mut elements);
    explode_fmea_entries(&mut elements);
    explode_tara_entries(&mut elements);
    explode_feature_model_trees(&mut elements);
    explode_glossary_sheets(&mut elements);
    // Native SysML v2/KerML submodel scoping (ADR-SYS-SYSMLV2-001): strip stray
    // nested `_index.md`s out of any `sysmlSubmodel: true` package's subtree.
    crate::sysmlv2::apply_sysmlv2_submodels(&mut elements, model_root);
    // Parse and merge `.sysml`/`.kerml` content in each surviving subtree into
    // real RawElements (REQ-TRS-SYSMLV2-002).
    crate::sysmlv2::ingest_sysml_submodels(&mut elements, model_root);
    // Foreign-format ingestion via stdio-subprocess plugins (ADR-SYS-PLUGIN-002).
    crate::plugins::apply_foreign_plugins(&mut elements, model_root);
    // Annotated-source ingestion: in-process comment-marker scan (ADR-SYS-ANNOTATE-001).
    crate::annotations::apply_annotation_scans(&mut elements, model_root);
    // Stereotype profiles enabled in `[metadata]`, and the built-in `StdMetadata` library.
    crate::tagged_values::finish_walk(&mut elements, model_root);
    // §3.10 `about:` comments (REQ-TRS-PARSE-011): after every synthesis pass
    // so a comment can annotate a synthesized element too.
    attach_about_comments(&mut elements);
    // Derive pass: evaluate `derive:` blocks; findings stored in each element's derive_findings.
    crate::derive::derive_pass(&mut elements);
    // Configuration inheritance through `derivedFrom:` (§9.8, GH #137): after
    // every other pass so a plugin-/sheet-synthesized Configuration takes part.
    crate::config_inherit::apply_configuration_inheritance(&mut elements);
    // A pass that took a mutable view of a rarely-set field may have left its block
    // allocated but empty; drop it so the element stays one pointer wide.
    for e in &mut elements {
        e.frontmatter.shrink();
    }
    Ok(elements)
}

/// One file's own element, as the walker reads it: the frontmatter (or the reason there is none)
/// and the body. The whole-model passes run afterwards.
fn parse_file(qualified_name: String, file_path: String, fm_str: Option<&str>, body: &str) -> RawElement {
    let (frontmatter, parse_issue) = match fm_str {
        None => {
            debug!("No frontmatter in {}", file_path);
            (Default::default(), Some(ParseIssue::NoFrontmatter))
        }
        Some(yaml) => match parse_frontmatter(yaml) {
            Ok(fm) => (fm, None),
            Err(e) => {
                warn!("Frontmatter parse error in {}: {}", file_path, e);
                (Default::default(), Some(ParseIssue::YamlError(format!("{:#}", e))))
            }
        },
    };
    RawElement {
        qualified_name,
        file_path,
        frontmatter,
        doc: body.to_string(),
        parse_issue,
        derived: Default::default(),
        derive_findings: Vec::new(),
        locale_docs: Default::default(),
        about_notes: Default::default(),
        imported: None,
    }
}

/// True for an `.md` file under `model_root` that `.sysmlignore` does not exclude.
fn is_model_file(model_root: &Path, path: &Path, ignore_patterns: &[String]) -> bool {
    if path.extension().is_none_or(|e| e != "md") {
        return false;
    }
    match path.strip_prefix(model_root) {
        Ok(rel) => ignore_patterns.is_empty() || !is_ignored(rel, ignore_patterns),
        Err(_) => false,
    }
}

/// One document parsed on its own, as [`walk_model`] would parse it (GH #382: an editor's unsaved
/// buffer validated without re-reading the model).
pub struct ParsedDocument {
    /// The document's own elements: its element, and the rows a sheet synthesizes (FMEA, TARA,
    /// a `FeatureModel`'s `featureTree:`). The whole-model passes have not run.
    pub elements: Vec<RawElement>,
    /// The document takes part in a pass that needs the rest of the model, so splicing its
    /// elements into a loaded model would be wrong: an `Overlay` file, an `importedFrom:` package,
    /// a file carrying §3.10 `locale:`, `qualifiedName:` or `about:` (checked by the locale and
    /// comment passes), or a package that hands its subtree to
    /// `sysmlSubmodel:`, `foreignFormat:` or `annotationFormat:`. Re-walk with
    /// [`walk_model_with_overlay`] instead.
    pub needs_walk: bool,
}

/// Parse `text` as the file `path` of the model at `model_root`. `None` when `path` is not a
/// model file (not an `.md` under `model_root`, or `.sysmlignore`d).
pub fn parse_document(model_root: &Path, path: &Path, text: &str) -> Option<ParsedDocument> {
    if !is_model_file(model_root, path, &load_sysmlignore(model_root)) {
        return None;
    }
    let rel = path.strip_prefix(model_root).ok()?;
    let (fm_str, body) = split_frontmatter(text);
    let mut collector = crate::overlay::Collector::default();
    if collector.inspect(path, fm_str, body, 0) {
        return Some(ParsedDocument { elements: Vec::new(), needs_walk: true });
    }
    let user_types = std::sync::Arc::new(crate::user_types::UserTypeRegistry::load(model_root));
    let elem = crate::user_types::with_registry(user_types, || parse_file(derive_qname(rel), path.display().to_string(), fm_str, body));
    let fm = &elem.frontmatter;
    let needs_walk = !collector.is_trivial()
        || fm.locale.is_some()
        || fm.qualified_name.is_some()
        || fm.about.is_some()
        || fm.sysml_submodel == Some(true)
        || fm.foreign_format.is_some()
        || fm.annotation_format.is_some();
    let mut elements = vec![elem];
    explode_fmea_entries(&mut elements);
    explode_tara_entries(&mut elements);
    explode_feature_model_trees(&mut elements);
    explode_glossary_sheets(&mut elements);
    for e in &mut elements {
        e.frontmatter.shrink();
    }
    Some(ParsedDocument { elements, needs_walk })
}

/// Frontmatter keys a §3.10 locale variant may carry. Anything else would
/// redefine the element's structure, which a variant never does (W051).
const LOCALE_VARIANT_KEYS: &[&str] = &["type", "name", "locale", "qualifiedName"];

/// True when `elem` is a §3.10 locale documentation variant: it carries both
/// `locale:` and a `qualifiedName:` naming the element it documents.
pub fn is_locale_variant(elem: &RawElement) -> bool {
    elem.frontmatter.locale.is_some() && elem.frontmatter.qualified_name.is_some()
}

/// Top-level frontmatter keys of `file` outside `allowed`, sorted. Re-reads
/// the file: variants and `about:` comments are rare, and the typed
/// `RawFrontmatter` cannot tell an authored key from a defaulted one.
fn frontmatter_extra_keys(file: &str, allowed: &[&str]) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string(file) else { return Vec::new() };
    let (Some(yaml), _) = split_frontmatter(&content) else { return Vec::new() };
    let Ok(map) = serde_yaml::from_str::<serde_yaml::Mapping>(yaml) else { return Vec::new() };
    let mut keys: Vec<String> = map
        .keys()
        .filter_map(|k| k.as_str())
        .filter(|k| !allowed.contains(k))
        .map(str::to_string)
        .collect();
    keys.sort();
    keys
}

/// §3.10 locale documentation variants (REQ-TRS-PARSE-010, GH #160).
///
/// A file with both `locale:` and `qualifiedName:` contributes its Markdown
/// body as the `locale` documentation of the file-backed element whose
/// (path-derived) qualified name equals `qualifiedName:`; it does not define
/// an element of its own, so it is removed from `elements`. Findings go to
/// the target's `derive_findings`, filed against the variant's path:
///
/// - `W051` — the target already has documentation for that locale (an
///   earlier variant in walk order, or the element's own `locale:`; the
///   first wins), the variant's `type:` differs from the target's, or the
///   variant declares fields other than [`LOCALE_VARIANT_KEYS`] (ignored).
/// - `E026` — `qualifiedName:` names no element. The variant is then kept as
///   its own element (the pre-#160 behaviour) carrying the error, so it is
///   never silently dropped.
fn attach_locale_variants(elements: &mut Vec<RawElement>) {
    if !elements.iter().any(is_locale_variant) {
        return;
    }
    // Targets: every non-variant element by qualified name (first wins on a
    // duplicate, which is E108 anyway).
    let mut by_qname: HashMap<String, usize> = HashMap::new();
    for (i, e) in elements.iter().enumerate() {
        if !is_locale_variant(e) {
            by_qname.entry(e.qualified_name.clone()).or_insert(i);
        }
    }

    let mut attached: Vec<usize> = Vec::new();
    for i in 0..elements.len() {
        if !is_locale_variant(&elements[i]) {
            continue;
        }
        let variant = &elements[i];
        let file = variant.file_path.clone();
        let locale = variant.frontmatter.locale.clone().unwrap_or_default().trim().to_string();
        let target_q = variant.frontmatter.qualified_name.clone().unwrap_or_default().trim().to_string();

        let Some(&t) = by_qname.get(&target_q) else {
            let msg = format!(
                "locale variant (locale '{}') names `qualifiedName: {}`, which resolves to no element — \
                 its documentation cannot be attached, so the file is treated as its own element (§3.10)",
                locale, target_q
            );
            elements[i].derive_findings.push(("E026".to_string(), file, msg));
            continue;
        };

        let mut findings: Vec<(String, String, String)> = Vec::new();
        let extras = frontmatter_extra_keys(&file, LOCALE_VARIANT_KEYS);
        if !extras.is_empty() {
            findings.push((
                "W051".to_string(),
                file.clone(),
                format!(
                    "locale variant of '{}' declares {} — a variant contributes documentation only and never \
                     redefines the element's structure; ignored (allowed: type, name, locale, qualifiedName)",
                    target_q,
                    extras.iter().map(|k| format!("'{}'", k)).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
        if let (Some(vt), Some(tt)) =
            (&variant.frontmatter.element_type, &elements[t].frontmatter.element_type)
        {
            if vt != tt {
                findings.push((
                    "W051".to_string(),
                    file.clone(),
                    format!(
                        "locale variant declares `type: {}` but its target '{}' is a {}; the variant's type is ignored",
                        vt.name(),
                        target_q,
                        tt.name()
                    ),
                ));
            }
        }
        let body = variant.doc.clone();
        let target = &mut elements[t];
        let own_locale = target.frontmatter.locale.as_deref().map(str::trim) == Some(locale.as_str());
        if own_locale || target.locale_docs.contains_key(&locale) {
            findings.push((
                "W051".to_string(),
                file.clone(),
                format!(
                    "'{}' already has '{}' documentation ({}); this locale variant is ignored",
                    target_q,
                    locale,
                    if own_locale { "its own body is tagged with that locale" } else { "from an earlier variant file" }
                ),
            ));
        } else {
            target.locale_docs.insert(locale, body);
        }
        target.derive_findings.extend(findings);
        attached.push(i);
    }

    for i in attached.into_iter().rev() {
        elements.remove(i);
    }
}

/// Frontmatter keys a §3.10 `about:` comment may carry. A comment defines no
/// element, so anything else would be silently meaningless (W052).
const ABOUT_COMMENT_KEYS: &[&str] = &["type", "name", "about", "locale"];

fn is_index_file(elem: &RawElement) -> bool {
    Path::new(&elem.file_path).file_name().is_some_and(|n| n == "_index.md")
}

/// True when `elem` is a §3.10 `about:` comment: a file (not a package
/// `_index.md`, which defines its package) whose frontmatter carries
/// `about:` and which is not a locale variant.
pub fn is_about_comment(elem: &RawElement) -> bool {
    elem.frontmatter.about.is_some() && !is_locale_variant(elem) && !is_index_file(elem)
}

/// The entries of an `about:` value (a string or a list): the usable
/// (non-empty string) entries, and a description of each unusable one.
fn about_entries(v: &serde_yaml::Value) -> (Vec<String>, Vec<String>) {
    let items: Vec<&serde_yaml::Value> = match v {
        serde_yaml::Value::Sequence(seq) => seq.iter().collect(),
        other => vec![other],
    };
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for item in items {
        match item.as_str().map(str::trim) {
            Some(s) if !s.is_empty() => ok.push(s.to_string()),
            _ => bad.push(
                serde_yaml::to_string(item).unwrap_or_default().trim().replace('\n', " "),
            ),
        }
    }
    (ok, bad)
}

/// §3.10 `about:` comments (REQ-TRS-PARSE-011, GH #164).
///
/// A file (other than a package `_index.md`) carrying `about:` and not a
/// locale variant is a cross-element comment — SysML v2 `comment … about
/// X, Y`. Each `about:` entry resolves against the elements' qualified names,
/// falling back to a stable `id:`; the comment (name, file, locale, body) is
/// attached as an [`AboutNote`](crate::element::AboutNote) to every resolved
/// element and the file is removed from `elements`. Findings, filed against
/// the comment's path, go to the first resolved target's `derive_findings`:
///
/// - `E027` — an entry resolves to no element. When no entry resolves the
///   comment is kept as its own element (carrying the errors) so it is never
///   silently dropped.
/// - `W052` — the comment declares fields other than [`ABOUT_COMMENT_KEYS`]
///   (ignored), or an entry is not a non-empty string; and, on a package
///   `_index.md` (which stays the package), the `about:` field itself.
fn attach_about_comments(elements: &mut Vec<RawElement>) {
    // `about:` on a package `_index.md`: the file defines its package and is
    // never a comment — report and ignore the field.
    for e in elements.iter_mut() {
        if e.frontmatter.about.is_some() && is_index_file(e) && !is_locale_variant(e) {
            let file = e.file_path.clone();
            e.derive_findings.push((
                "W052".to_string(),
                file,
                format!(
                    "`about:` on a package `_index.md` is ignored — the `_index.md` defines the package '{}' \
                     and is never a comment; put the comment in its own file (§3.10)",
                    e.qualified_name
                ),
            ));
        }
    }
    if !elements.iter().any(is_about_comment) {
        return;
    }
    // Targets: every non-comment element, by qualified name and by stable id
    // (first wins on a duplicate, which E108/E101 report anyway).
    let mut by_qname: HashMap<String, usize> = HashMap::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for (i, e) in elements.iter().enumerate() {
        if is_about_comment(e) {
            continue;
        }
        by_qname.entry(e.qualified_name.clone()).or_insert(i);
        if let Some(id) = e.frontmatter.id.as_deref() {
            by_id.entry(id.trim().to_string()).or_insert(i);
        }
    }

    let mut attached: Vec<usize> = Vec::new();
    for i in 0..elements.len() {
        if !is_about_comment(&elements[i]) {
            continue;
        }
        let comment = &elements[i];
        let file = comment.file_path.clone();
        let (entries, bad) = about_entries(comment.frontmatter.about.as_ref().unwrap_or(&serde_yaml::Value::Null));

        let mut findings: Vec<(String, String, String)> = Vec::new();
        let extras = frontmatter_extra_keys(&file, ABOUT_COMMENT_KEYS);
        if !extras.is_empty() {
            findings.push((
                "W052".to_string(),
                file.clone(),
                format!(
                    "`about:` comment declares {} — a comment annotates the elements it lists and defines no \
                     element of its own; ignored (allowed: type, name, about, locale)",
                    extras.iter().map(|k| format!("'{}'", k)).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
        for b in &bad {
            findings.push((
                "W052".to_string(),
                file.clone(),
                format!("`about:` entry `{}` is not a qualified name or id (a non-empty string); ignored", b),
            ));
        }
        let mut targets: Vec<usize> = Vec::new();
        for entry in &entries {
            match by_qname.get(entry).or_else(|| by_id.get(entry)) {
                Some(&t) => {
                    if !targets.contains(&t) {
                        targets.push(t);
                    }
                }
                None => findings.push((
                    "E027".to_string(),
                    file.clone(),
                    format!(
                        "`about:` comment names '{}', which resolves to no element — the comment cannot be \
                         attached to it (§3.10)",
                        entry
                    ),
                )),
            }
        }

        let Some(&first) = targets.first() else {
            // Nothing to attach to: keep the file as its own element so it is
            // never silently lost.
            if entries.is_empty() && bad.is_empty() {
                findings.push((
                    "W052".to_string(),
                    file.clone(),
                    "`about:` lists no element; the file is treated as its own element (§3.10)".to_string(),
                ));
            }
            elements[i].derive_findings.extend(findings);
            continue;
        };
        let stem = Path::new(&file)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let note = crate::element::AboutNote {
            name: comment.frontmatter.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or(stem),
            file: file.clone(),
            locale: comment.frontmatter.locale.as_ref().map(|l| l.trim().to_string()),
            body: comment.doc.clone(),
        };
        for &t in &targets {
            elements[t].about_notes.push(note.clone());
        }
        elements[first].derive_findings.extend(findings);
        attached.push(i);
    }

    for i in attached.into_iter().rev() {
        elements.remove(i);
    }
}

/// Common fields a sheet states once for all its rows (GH #229, REQ-TRS-SHEET-001):
/// `responsibility`, `appliesWhen` and `tags` are inherited by a row that does not set
/// them; a row's own value (including its own `tags` list) wins. For TARA rows that is any
/// of the three; FMEA entries have no per-row keys for them, so they always inherit. `status` is handled by
/// the callers.
fn inherit_sheet_common_fields(row: &mut RawFrontmatter, sheet: &RawFrontmatter) {
    if row.responsibility.is_none() {
        row.responsibility = sheet.responsibility.clone();
    }
    if row.applies_when.is_none() && sheet.applies_when.is_some() {
        row.applies_when = sheet.applies_when.clone();
        row.applies_when_inherited = true;
    }
    if row.tags.is_none() {
        row.tags = sheet.tags.clone();
    }
}

/// Post-processing pass: for each TARASheet, synthesise DamageScenario, ThreatScenario,
/// CybersecurityGoal, and SecurityControl elements from the four section tables.
/// Each row must have an `id` key; rows without one are skipped.
///
/// Because the YAML keys in each row match the camelCase serde field names already
/// defined in RawFrontmatter, we deserialise directly via serde_yaml::from_value
/// and then override element_type.
fn explode_tara_entries(elements: &mut Vec<RawElement>) {
    let mut synthetic: Vec<RawElement> = Vec::new();

    for sheet in elements.iter() {
        if !matches!(sheet.frontmatter.element_type, Some(ElementType::TARASheet)) {
            continue;
        }

        let sections: &[(&[serde_yaml::Value], ElementType)] = &[
            (
                sheet.frontmatter.asset_table.as_deref().unwrap_or(&[]),
                ElementType::Asset,
            ),
            (
                sheet.frontmatter.damage_table.as_deref().unwrap_or(&[]),
                ElementType::DamageScenario,
            ),
            (
                sheet.frontmatter.threat_table.as_deref().unwrap_or(&[]),
                ElementType::ThreatScenario,
            ),
            (
                sheet.frontmatter.goal_table.as_deref().unwrap_or(&[]),
                ElementType::CybersecurityGoal,
            ),
            (
                sheet.frontmatter.control_table.as_deref().unwrap_or(&[]),
                ElementType::SecurityControl,
            ),
        ];

        for (rows, elem_type) in sections {
            for row_val in *rows {
                // Require an id key to identify the row
                let entry_id = match row_val
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                {
                    Some(id) => id,
                    None => continue,
                };

                // Deserialise the row mapping into RawFrontmatter, then override type
                let mut fm: RawFrontmatter =
                    serde_yaml::from_value(row_val.clone()).unwrap_or_default();
                fm.element_type = Some(elem_type.clone());
                // Inherit sheet status when row has none
                if fm.status.is_none() {
                    fm.status = sheet.frontmatter.status.clone();
                }
                inherit_sheet_common_fields(&mut fm, &sheet.frontmatter);

                synthetic.push(RawElement {
                    qualified_name: format!("{}::{}", sheet.qualified_name, entry_id),
                    file_path: sheet.file_path.clone(),
                    frontmatter: fm,
                    doc: String::new(),
                    parse_issue: None,
                    derived: Default::default(),
                    derive_findings: Vec::new(),
                    locale_docs: Default::default(),
                    about_notes: Default::default(),
                    imported: None,
                });
            }
        }
    }

    elements.extend(synthetic);
}

/// Post-processing pass: for each FMEASheet, synthesise a FMEAEntry RawElement
/// for every item in its `entries:` list.  Each entry must have an `id` key;
/// entries without one are dropped here and reported by the validator as
/// `E923` on the sheet (GH #132). When S, O and D are all present the computed
/// RPN wins over an explicit `rpn:`; a disagreeing explicit value is `W928`.
fn explode_fmea_entries(elements: &mut Vec<RawElement>) {
    let mut synthetic: Vec<RawElement> = Vec::new();

    for sheet in elements.iter() {
        if !matches!(sheet.frontmatter.element_type, Some(ElementType::FMEASheet)) {
            continue;
        }
        let entries = match &sheet.frontmatter.entries {
            Some(v) if !v.is_empty() => v.clone(),
            _ => continue,
        };

        for entry_val in &entries {
            let map = match entry_val {
                serde_yaml::Value::Mapping(m) => m,
                _ => continue,
            };

            // Helpers for extracting typed values from the mapping
            let str_val = |key: &str| -> Option<String> {
                map.get(serde_yaml::Value::String(key.into()))
                    .and_then(|v| v.as_str())
                    .map(String::from)
            };
            let u8_val = |key: &str| -> Option<u8> {
                map.get(serde_yaml::Value::String(key.into()))
                    .and_then(|v| v.as_u64())
                    .map(|n| n.min(255) as u8)
            };
            let f64_val = |key: &str| -> Option<f64> {
                map.get(serde_yaml::Value::String(key.into())).and_then(|v| v.as_f64())
            };
            let strings_val = |key: &str| -> Option<Vec<String>> {
                match map.get(serde_yaml::Value::String(key.into())) {
                    Some(serde_yaml::Value::String(s)) => Some(vec![s.clone()]),
                    Some(serde_yaml::Value::Sequence(seq)) => Some(
                        seq.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
                    ),
                    _ => None,
                }
            };

            let entry_id = match str_val("id") {
                Some(id) => id,
                None => continue,
            };

            let failure_mode = str_val("failureMode");
            let label = failure_mode
                .clone()
                .or_else(|| str_val("name"))
                .unwrap_or_else(|| entry_id.clone());

            let s = u8_val("fmeaSeverity").or_else(|| u8_val("severity"));
            let o = u8_val("occurrence");
            let d = u8_val("detection");
            // Compute RPN if all three components are present; otherwise take explicit value
            let rpn: Option<u32> = match (s, o, d) {
                (Some(sv), Some(oc), Some(dt)) => Some(sv as u32 * oc as u32 * dt as u32),
                _ => map
                    .get(serde_yaml::Value::String("rpn".into()))
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32),
            };

            const KNOWN_FMEA_ENTRY_KEYS: &[&str] = &[
                "id", "ref", "name", "failureMode", "status", "effect", "cause",
                "fmeaSeverity", "severity", "occurrence", "detection", "rpn",
                "recommendedAction", "satisfies", "ftaRef",
                "failureRate", "diagnosticCoverage", "latentDiagnosticCoverage",
                "injection", "appliesWhen", "rateSource", "rateStatus",
            ];
            let unknown_fmea_keys: Vec<String> = map
                .keys()
                .filter_map(|k| k.as_str())
                .filter(|k| !KNOWN_FMEA_ENTRY_KEYS.contains(k))
                .map(String::from)
                .collect();

            let fm = {
                let mut fm = RawFrontmatter {
                element_type: Some(ElementType::FMEAEntry),
                id: Some(entry_id.clone()),
                name: Some(label),
                status: str_val("status").or_else(|| sheet.frontmatter.status.clone()),
                subject: str_val("ref"),
                satisfies: strings_val("satisfies"),
                ..Default::default()
                };
                fm.failure_mode = failure_mode;
                fm.effect = str_val("effect");
                fm.cause = str_val("cause");
                fm.fmea_severity = s;
                fm.occurrence = o;
                fm.detection = d;
                fm.rpn = rpn;
                fm.recommended_action = str_val("recommendedAction");
                fm.fta_ref = str_val("ftaRef");
                // FMEDA data on a row (GH #218): feeds `metrics` via `ftaRef`.
                fm.failure_rate = f64_val("failureRate");
                fm.diagnostic_coverage = f64_val("diagnosticCoverage");
                fm.latent_diagnostic_coverage = f64_val("latentDiagnosticCoverage");
                fm.rate_source = str_val("rateSource");
                fm.rate_status = str_val("rateStatus");
                fm.injection = map.get(serde_yaml::Value::String("injection".into())).cloned();
                // a row may be gated by its own `appliesWhen:` (GH #313); else it follows the sheet
                fm.applies_when = map.get(serde_yaml::Value::String("appliesWhen".into())).cloned();
                fm.unknown_fmea_keys = unknown_fmea_keys;
                inherit_sheet_common_fields(&mut fm, &sheet.frontmatter);
                fm
            };

            synthetic.push(RawElement {
                qualified_name: format!("{}::{}", sheet.qualified_name, entry_id),
                file_path: sheet.file_path.clone(),
                frontmatter: fm,
                doc: String::new(),
                parse_issue: None,
                derived: Default::default(),
                derive_findings: Vec::new(),
                locale_docs: Default::default(),
                about_notes: Default::default(),
                imported: None,
            });
        }
    }

    elements.extend(synthetic);
}


/// Post-processing pass (REQ-TRS-FM-005): for each `type: FeatureModel` sheet,
/// explode its **flat** `featureTree:` list into ordinary `FeatureDef`
/// `RawElement`s — one per entry — so a whole feature model can be authored as
/// one file instead of a directory-per-feature tree. An entry's `name:` is a
/// **dot-separated relative path** from the sheet (e.g. `Platform.CortexM`,
/// not a single basic name); splitting it on `.` and joining with `::` under
/// the sheet's own qname produces exactly the qname a directory-per-feature
/// layout would produce for the same tree shape (`Features::Platform::CortexM`).
/// The synthesized element's own `name:` is rewritten to just the last path
/// segment — the same leaf label a per-file `FeatureDef` would carry — so every
/// downstream consumer (validator, `feature-check`, `matrix`, the web UI) sees
/// the same kind of `FeatureDef` element either way. An ancestor path prefix
/// need not have its own entry, exactly as an ancestor directory need not be a
/// `FeatureDef` today: `feature_model::parent_of` already treats "no FeatureDef
/// at that qname" as "no parent", so this flat form and the multi-file form
/// share that same fallback with no extra logic here.
///
/// An entry with no `name:`, or whose path has an empty segment (leading,
/// trailing, or doubled `.`), cannot be placed in the qname tree; it is dropped
/// and flagged `E231` on the sheet. Two entries that resolve to the same
/// qualified name are flagged `E232`. `featureTree:` declared on any element
/// type other than `FeatureModel` is inert and flagged `W048`.
///
/// A sheet may also declare `crossTreeConstraints:` — a flat list of
/// `{ feature, requires, excludes }` entries, kept separate from the
/// structural `featureTree:` so requires/excludes edges can be reviewed as one
/// section (see `RawFrontmatter::cross_tree_constraints`'s doc comment for the
/// reference-resolution rule). Each entry's resolved `requires`/`excludes` are
/// merged into the matching synthesized `FeatureDef`'s own field; a `feature:`
/// that doesn't resolve to a `FeatureDef` synthesized from *this* sheet is
/// `E233`.
fn explode_feature_model_trees(elements: &mut Vec<RawElement>) {
    let mut synthetic: Vec<RawElement> = Vec::new();
    // (sheet index, code, message) — folded into that sheet's `derive_findings`
    // once the borrow over `elements` for reading is done.
    let mut findings: Vec<(usize, &'static str, String)> = Vec::new();
    // Every qname already in use — pre-existing elements plus whatever this
    // pass has synthesized so far — so cross-sheet collisions are caught too.
    let mut seen_qnames: HashSet<String> =
        elements.iter().map(|e| e.qualified_name.clone()).collect();

    for (idx, sheet) in elements.iter().enumerate() {
        let is_feature_model = sheet.frontmatter.element_type == Some(ElementType::FeatureModel);
        let has_tree = sheet.frontmatter.feature_tree.is_some();
        let has_constraints = sheet.frontmatter.cross_tree_constraints.is_some();
        if !has_tree && !has_constraints {
            continue;
        }

        if !is_feature_model {
            let field = match (has_tree, has_constraints) {
                (true, true) => "'featureTree:'/'crossTreeConstraints:' are",
                (true, false) => "'featureTree:' is",
                (false, true) => "'crossTreeConstraints:' is",
                (false, false) => unreachable!("guarded by the has_tree/has_constraints check above"),
            };
            findings.push((
                idx,
                "W048",
                format!("{} only recognized on a 'type: FeatureModel' element; ignored here", field),
            ));
            continue;
        }

        // This sheet's own entries land at `synthetic[sheet_start..]` — that
        // range is what `crossTreeConstraints:` below is allowed to attach to.
        let sheet_start = synthetic.len();
        if let Some(tree) = &sheet.frontmatter.feature_tree {
            // The qnames this sheet's entries will get, so an inline
            // requires:/excludes: path can be checked against siblings that are
            // exploded after the entry naming them.
            let sheet_entries: HashSet<String> = tree
                .iter()
                .filter_map(|e| e.get("name").and_then(|v| v.as_str()))
                .filter(|n| !n.split('.').any(str::is_empty))
                .map(|n| join_under_sheet(&sheet.qualified_name, &n.split('.').collect::<Vec<_>>().join("::")))
                .collect();
            for entry in tree {
                explode_feature_entry(
                    entry,
                    &sheet.qualified_name,
                    &sheet_entries,
                    &sheet.file_path,
                    idx,
                    &mut seen_qnames,
                    &mut synthetic,
                    &mut findings,
                );
            }
        }

        if let Some(constraints) = &sheet.frontmatter.cross_tree_constraints {
            let by_qname: HashMap<String, usize> = synthetic[sheet_start..]
                .iter()
                .enumerate()
                .map(|(i, e)| (e.qualified_name.clone(), sheet_start + i))
                .collect();
            for c in constraints {
                apply_cross_tree_constraint(c, &sheet.qualified_name, idx, &by_qname, &mut synthetic, &mut findings);
            }
        }
    }

    for (idx, code, message) in findings {
        let file = elements[idx].file_path.clone();
        elements[idx].derive_findings.push((code.to_string(), file, message));
    }
    elements.extend(synthetic);
}

/// The `TERM-*` id derived from a glossary entry's `name` (`ADR-SYS-REQLINT-001` D3): words
/// (runs of letters and digits) uppercased, a one-letter word joined to the next (the last to the
/// one before), each segment cut to 12 characters, joined with `-`, prefixed `TERM-`
/// ("normal band" → `TERM-NORMAL-BAND`). A result that is grammar-invalid or collides is left to
/// `E006`/`E131`.
pub fn derive_term_id(name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_ascii_uppercase())
        .collect();
    let mut segs: Vec<String> = Vec::new();
    let mut carry = String::new();
    for w in words {
        if w.len() == 1 {
            carry.push_str(&w);
            continue;
        }
        segs.push(format!("{carry}{w}"));
        carry.clear();
    }
    if !carry.is_empty() {
        match segs.last_mut() {
            Some(last) => last.push_str(&carry),
            None => segs.push(carry),
        }
    }
    let segs: Vec<String> = segs.into_iter().map(|s| s.chars().take(12).collect()).collect();
    format!("TERM-{}", segs.join("-"))
}

/// Post-processing pass (`ADR-SYS-REQLINT-001` D3): each `type: Glossary` sheet's flat `terms:`
/// list becomes ordinary `Term` elements, qualified name `<sheet>::<id>`, the entry's `definition:`
/// their body. An entry that is not a mapping or has no `name:` is `E130` on the sheet and skipped;
/// an entry whose qualified name is already taken is `E131` and skipped. `terms:` on any other type
/// is `W048` and ignored. An omitted `id:` is [`derive_term_id`]; an explicit one wins.
fn explode_glossary_sheets(elements: &mut Vec<RawElement>) {
    let mut synthetic: Vec<RawElement> = Vec::new();
    let mut findings: Vec<(usize, &'static str, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (idx, sheet) in elements.iter().enumerate() {
        let Some(terms) = sheet.frontmatter.terms.as_ref() else { continue };
        if sheet.frontmatter.element_type != Some(ElementType::Glossary) {
            findings.push((idx, "W048", "'terms:' is only recognized on a 'type: Glossary' element; ignored here".to_string()));
            continue;
        }
        if seen.is_empty() {
            seen = elements.iter().map(|e| e.qualified_name.clone()).collect();
        }
        let serde_yaml::Value::Sequence(list) = terms else {
            findings.push((idx, "E130", format!("'terms:' on Glossary '{}' must be a list of term entries", sheet.qualified_name)));
            continue;
        };
        for (n, entry) in list.iter().enumerate() {
            let n = n + 1;
            let serde_yaml::Value::Mapping(map) = entry else {
                findings.push((idx, "E130", format!("terms: entry {n} of Glossary '{}' is not a mapping — skipped", sheet.qualified_name)));
                continue;
            };
            let mut map = map.clone();
            let name = map.get("name").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
            let Some(name) = name else {
                findings.push((idx, "E130", format!("terms: entry {n} of Glossary '{}' has no 'name:' — skipped", sheet.qualified_name)));
                continue;
            };
            let doc = match map.remove("definition") {
                Some(serde_yaml::Value::String(d)) => d,
                Some(serde_yaml::Value::Null) | None => String::new(),
                Some(other) => serde_yaml::to_string(&other).unwrap_or_default(),
            };
            let id_absent = match map.get("id") {
                None | Some(serde_yaml::Value::Null) => true,
                Some(serde_yaml::Value::String(s)) => s.trim().is_empty(),
                Some(_) => false,
            };
            if id_absent {
                map.insert("id".into(), derive_term_id(&name).into());
            }
            let id = map.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let qname = join_under_sheet(&sheet.qualified_name, &id);
            if !seen.insert(qname.clone()) {
                findings.push((idx, "E131", format!("terms: entry '{name}' of Glossary '{}' has the id {id}, which another element already has — give it an explicit `id:`", sheet.qualified_name)));
                continue;
            }
            let (frontmatter, parse_issue) = match serde_yaml::from_value::<RawFrontmatter>(serde_yaml::Value::Mapping(map)) {
                Ok(mut fm) => {
                    fm.element_type = Some(ElementType::Term);
                    if fm.tags.is_none() {
                        fm.tags = sheet.frontmatter.tags.clone();
                    }
                    (fm, None)
                }
                Err(e) => (RawFrontmatter::default(), Some(ParseIssue::YamlError(format!("terms: entry '{name}': {e}")))),
            };
            synthetic.push(RawElement {
                qualified_name: qname,
                file_path: sheet.file_path.clone(),
                frontmatter,
                doc,
                parse_issue,
                derived: Default::default(),
                derive_findings: Vec::new(),
                locale_docs: Default::default(),
                about_notes: Default::default(),
                imported: None,
            });
        }
    }
    for (idx, code, message) in findings {
        let file = elements[idx].file_path.clone();
        elements[idx].derive_findings.push((code.to_string(), file, message));
    }
    elements.extend(synthetic);
}

/// Join a sheet's qname with a relative suffix without introducing a leading
/// `::` when the sheet sits at the model root (qname `""` — a `FeatureModel`
/// `_index.md` placed directly at the model root, no wrapping directory).
fn join_under_sheet(sheet_qname: &str, suffix: &str) -> String {
    if sheet_qname.is_empty() {
        suffix.to_string()
    } else {
        format!("{}::{}", sheet_qname, suffix)
    }
}

/// Resolve one `featureTree:`/`crossTreeConstraints:` reference string:
/// containing `::` → already an absolute qname; starting with `FEAT` → a
/// stable id; otherwise → a dot-separated path relative to `sheet_qname`.
/// Returns `None` for a relative path with an empty segment.
fn resolve_feature_ref(raw: &str, sheet_qname: &str) -> Option<String> {
    if raw.contains("::") || raw.starts_with("FEAT") {
        return Some(raw.to_string());
    }
    let segments: Vec<&str> = raw.split('.').collect();
    if raw.is_empty() || segments.iter().any(|s| s.is_empty()) {
        return None;
    }
    Some(join_under_sheet(sheet_qname, &segments.join("::")))
}

/// Explode one flat `featureTree:` entry into a synthetic `FeatureDef`
/// `RawElement`, appending to `synthetic`/`findings`.
fn explode_feature_entry(
    entry: &serde_yaml::Value,
    sheet_qname: &str,
    sheet_entries: &HashSet<String>,
    sheet_file: &str,
    sheet_idx: usize,
    seen_qnames: &mut HashSet<String>,
    synthetic: &mut Vec<RawElement>,
    findings: &mut Vec<(usize, &'static str, String)>,
) {
    let serde_yaml::Value::Mapping(map) = entry else {
        findings.push((
            sheet_idx,
            "E231",
            format!("a featureTree: entry under '{}' is not a mapping — skipped", sheet_qname),
        ));
        return;
    };
    let mut map = map.clone();
    let doc = map
        .remove("doc")
        .and_then(|v| v.as_str().map(|s| s.to_string()))
        .unwrap_or_default();

    let raw_name = map.get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
    let Some(raw_name) = raw_name else {
        findings.push((
            sheet_idx,
            "E231",
            format!(
                "a featureTree: entry under '{}' has no 'name:' — cannot be placed in the qualified-name tree",
                sheet_qname
            ),
        ));
        return;
    };

    let segments: Vec<&str> = raw_name.split('.').collect();
    if segments.iter().any(|s| s.is_empty()) {
        findings.push((
            sheet_idx,
            "E231",
            format!(
                "featureTree: entry name '{}' under '{}' has an empty path segment (leading, trailing, or doubled '.')",
                raw_name, sheet_qname
            ),
        ));
        return;
    }

    let qname = join_under_sheet(sheet_qname, &segments.join("::"));
    let leaf_name = *segments.last().unwrap();

    if !seen_qnames.insert(qname.clone()) {
        findings.push((
            sheet_idx,
            "E232",
            format!("featureTree: entry '{}' collides with an existing element of the same qualified name", qname),
        ));
        return;
    }

    // REQ-TRS-FM-006: `id:` is optional on a featureTree: entry — unlike a
    // plain per-file FeatureDef, where E201 still requires one — because
    // retyping one per entry is where a flat, potentially large list stings
    // most. When absent (missing, `null`, or empty string; anything else,
    // e.g. a non-string value, is left alone and handled by the normal
    // deserialize path below), derive one from the entry's own dotted path:
    // segments uppercased, non-[A-Z0-9] characters stripped (so a basic-name
    // underscore is dropped, not preserved), joined with `-`, prefixed
    // `FEAT-`. The result is assigned exactly as if hand-authored, so E006
    // (grammar) and E101 (duplicate) already apply with no new code needed.
    let id_absent = match map.get("id") {
        None | Some(serde_yaml::Value::Null) => true,
        Some(serde_yaml::Value::String(s)) => s.is_empty(),
        Some(_) => false,
    };
    if id_absent {
        let seg_id = |s: &str| -> String {
            // GH #227: a FEAT id segment is 2-12 characters, so a long name is
            // cut to 12 (a resulting collision is E101); a 1-character name
            // still needs an explicit `id:` and is reported by E006.
            s.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect::<String>().to_uppercase()
        };
        let derived_id = format!("FEAT-{}", segments.iter().map(|s| seg_id(s)).collect::<Vec<_>>().join("-"));
        map.insert("id".into(), derived_id.into());
    }

    map.insert("name".into(), leaf_name.into());
    // GH #325: inside the sheet a feature is *named* by its dotted tree path, so
    // an inline `requires:`/`excludes:` may name a sibling that way
    // (`Protection.Afci`), as a `crossTreeConstraints:` value can. The path is
    // rewritten only when it names an entry of this sheet; anything else
    // (a qname, a `FEAT-` id, a feature outside the sheet) is left as written,
    // so a reference that resolved before still means the same feature.
    // `replacedBy:` (ADR-SYS-FEATLIFE-001) names features the same way.
    for key in ["requires", "excludes", "replacedBy"] {
        let to_qname = |v: &mut serde_yaml::Value| {
            if let serde_yaml::Value::String(r) = v {
                if let Some(q) = resolve_feature_ref(r, sheet_qname).filter(|q| sheet_entries.contains(q)) {
                    *r = q;
                }
            }
        };
        match map.get_mut(key) {
            Some(serde_yaml::Value::Sequence(seq)) => seq.iter_mut().for_each(to_qname),
            Some(v) => to_qname(v),
            None => {}
        }
    }
    // A type-mismatched field anywhere in the entry (e.g. `mandatory: "yes"`)
    // fails the *whole* deserialize — `unwrap_or_default()` would silently
    // discard every other field (id, groupKind, requires, ...) with no
    // diagnostic beyond a confusing downstream `E201`. Surface it exactly as
    // a real malformed `.md` file would: `parse_issue: YamlError` → the
    // existing generic `E002`, naming this entry's qname and the concrete
    // deserialize error, and skip synthesizing a FeatureDef we can't trust.
    match serde_yaml::from_value::<RawFrontmatter>(serde_yaml::Value::Mapping(map)) {
        Ok(mut fm) => {
            fm.element_type = Some(ElementType::FeatureDef);
            synthetic.push(RawElement {
                qualified_name: qname,
                file_path: sheet_file.to_string(),
                frontmatter: fm,
                doc,
                parse_issue: None,
                derived: Default::default(),
                derive_findings: Vec::new(),
                locale_docs: Default::default(),
                about_notes: Default::default(),
                imported: None,
            });
        }
        Err(e) => {
            synthetic.push(RawElement {
                qualified_name: qname,
                file_path: sheet_file.to_string(),
                frontmatter: RawFrontmatter::default(),
                doc,
                parse_issue: Some(ParseIssue::YamlError(format!("featureTree: entry '{}': {}", raw_name, e))),
                derived: Default::default(),
                derive_findings: Vec::new(),
                locale_docs: Default::default(),
                about_notes: Default::default(),
                imported: None,
            });
        }
    }
}

/// Merge one `crossTreeConstraints:` entry's `requires`/`excludes` into the
/// matching synthesized `FeatureDef`'s own field, or flag `E233` when its
/// `feature:` doesn't resolve within this sheet.
fn apply_cross_tree_constraint(
    c: &serde_yaml::Value,
    sheet_qname: &str,
    sheet_idx: usize,
    by_qname: &HashMap<String, usize>,
    synthetic: &mut [RawElement],
    findings: &mut Vec<(usize, &'static str, String)>,
) {
    let serde_yaml::Value::Mapping(map) = c else {
        findings.push((
            sheet_idx,
            "E233",
            format!("a crossTreeConstraints: entry under '{}' is not a mapping — skipped", sheet_qname),
        ));
        return;
    };

    let strings_of = |key: &str| -> Vec<String> {
        match map.get(key) {
            Some(serde_yaml::Value::String(s)) => vec![s.clone()],
            Some(serde_yaml::Value::Sequence(seq)) => {
                seq.iter().filter_map(|v| v.as_str().map(String::from)).collect()
            }
            _ => Vec::new(),
        }
    };

    let Some(raw_feature) = map.get("feature").and_then(|v| v.as_str()) else {
        findings.push((
            sheet_idx,
            "E233",
            format!("a crossTreeConstraints: entry under '{}' has no 'feature:'", sheet_qname),
        ));
        return;
    };
    let Some(feature_qname) = resolve_feature_ref(raw_feature, sheet_qname) else {
        findings.push((
            sheet_idx,
            "E233",
            format!("crossTreeConstraints: 'feature: {}' under '{}' has an empty path segment", raw_feature, sheet_qname),
        ));
        return;
    };
    let Some(&target_idx) = by_qname.get(&feature_qname) else {
        findings.push((
            sheet_idx,
            "E233",
            format!(
                "crossTreeConstraints: feature '{}' does not resolve to a FeatureDef synthesized from this sheet's own featureTree:",
                feature_qname
            ),
        ));
        return;
    };

    let mut requires: Vec<String> = Vec::new();
    for r in strings_of("requires") {
        match resolve_feature_ref(&r, sheet_qname) {
            Some(resolved) => requires.push(resolved),
            None => findings.push((
                sheet_idx,
                "E233",
                format!("crossTreeConstraints: 'requires: {}' under '{}' has an empty path segment", r, sheet_qname),
            )),
        }
    }
    let mut excludes: Vec<String> = Vec::new();
    for x in strings_of("excludes") {
        match resolve_feature_ref(&x, sheet_qname) {
            Some(resolved) => excludes.push(resolved),
            None => findings.push((
                sheet_idx,
                "E233",
                format!("crossTreeConstraints: 'excludes: {}' under '{}' has an empty path segment", x, sheet_qname),
            )),
        }
    }

    let target = &mut synthetic[target_idx];
    if !requires.is_empty() {
        let list = target.frontmatter.requires.get_or_insert_with(Vec::new);
        list.extend(requires.into_iter().map(serde_yaml::Value::String));
    }
    if !excludes.is_empty() {
        target.frontmatter.excludes.get_or_insert_with(Vec::new).extend(excludes);
    }
}
