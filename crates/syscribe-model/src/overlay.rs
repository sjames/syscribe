//! Imported read-only requirements with local overlays (ADR-SYS-OVERLAY-001, phase 1;
//! REQ-TRS-OVERLAY-001..007).
//!
//! A `Package` `_index.md` that declares `importedFrom: <label>` makes every element file
//! in its directory subtree a read-only **base file**: it holds only the source-owned
//! fields ([`SOURCE_OWNED`], plus `importedFrom` on a package `_index.md`). Everything the
//! model adds lives in a separate `type: Overlay` file — `overlays: <exact id | exact
//! package qname>`, an optional `baseHash:`, local fields, and a body that is the
//! element's *local notes*. The walker merges each overlay into its base at the YAML
//! mapping level before deserialization ([`Collector::apply`]), so every downstream
//! consumer sees one ordinary element.
//!
//! An overlay is never an element: it has no qualified name and takes no part in name
//! resolution. Its findings (`E570`–`E573`, `W570`, `W571`) are filed against the overlay
//! file and carried on the target element's `derive_findings` (or, when there is no
//! target, on the nearest package element). After validation, [`place_findings`] moves
//! findings about an imported element to its overlay, except the source-content codes of
//! [`SOURCE_CONTENT_CODES`], which stay on the base with a "fix in <label> and re-import"
//! hint.
//!
//! Everything here is a no-op when no `importedFrom:` package and no `type: Overlay` file
//! exist: the [`Collector`] stays empty and [`place_findings`] finds no imported element.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_yaml::{Mapping, Value};

use crate::element::{ElementType, RawElement};

/// Frontmatter keys a base file may carry (REQ-TRS-OVERLAY-002). A package `_index.md`
/// base also carries [`IMPORTED_FROM`].
pub const SOURCE_OWNED: &[&str] = &["type", "id", "name", "extRef", "sourceStatus", "origin"];

/// The package field that marks a subtree as imported (REQ-TRS-OVERLAY-001).
pub const IMPORTED_FROM: &str = "importedFrom";

/// Keys left out of `baseHash` (REQ-TRS-OVERLAY-006): informational, never normative.
pub const BASE_HASH_EXCLUDED: &[&str] = &["origin", "sourceStatus"];

/// The `type:` of an overlay file.
pub const OVERLAY_TYPE: &str = "Overlay";

/// Overlay bookkeeping keys, stripped from the merged element.
const OVERLAY_KEYS: &[&str] = &["type", "overlays", "baseHash"];

/// The optional keys of an `origin:` block; any other key is `W572`.
const ORIGIN_KEYS: &[&str] = &["document", "importedAt"];

/// Codes whose subject is source-owned content (REQ-TRS-OVERLAY-007): a finding with one
/// of these codes about an imported element stays on its base file and gains the hint
/// "fix in <label> and re-import" — only the source tool can fix it.
pub const SOURCE_CONTENT_CODES: &[&str] = &[
    "E001", // no frontmatter delimiter
    "E002", // unparseable YAML
    "E006", // id does not match the pattern
    "E012", // requirement body has no normative text
    "E023", // id numeric suffix too long
    "W042", // name segment not a basic name
    "E101", // duplicate id
    "E108", // duplicate qualified name
    "W572", // malformed `origin:` block
    // Findings about the base body text, which only the source tool can change.
    "W001", // normative text has no `shall`
    "E331", // unresolvable `{{Elem.attr}}` value reference in the body
    "W092", // dangling item/question citation in the body
    "W095", // body copies an attribute value
    "W096", // body states a stale attribute value
];

/// Codes about the base file itself that stay on it without the re-import hint: the
/// remedy is to move the field into the overlay, not to change the source.
const BASE_FILE_CODES: &[&str] = &["E574"];

/// The message prefix of a dangling `E570`; [`dangling_target`] reads the target back so
/// the validator can turn it into `E571` when it names a `[repos]` peer element.
const DANGLING_PREFIX: &str = "overlay names `overlays: ";

/// Where a merged field's value came from (ADR-SYS-OVERLAY-001 point 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldOrigin {
    Base,
    Overlay,
    Default,
}

/// The overlay merged into an imported element.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayAttachment {
    /// Path of the overlay file, in the same form as the element's `file_path`.
    pub path: String,
    /// The overlay's `baseHash:` as written; `None` when it is unbaselined.
    pub base_hash: Option<String>,
    /// The overlay body: the element's local notes, kept apart from the base body.
    pub notes: String,
}

/// Import provenance of a base-file element (`RawElement::imported`).
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedInfo {
    /// The `importedFrom:` label of the nearest imported package.
    pub label: String,
    /// The well-formed `origin:` block, if any.
    pub origin: Option<Mapping>,
    /// The current `baseHash` of the base file (computed before the merge).
    pub base_hash: String,
    /// Per merged top-level field: base, overlay or injected default.
    pub field_origins: BTreeMap<String, FieldOrigin>,
    /// The merged overlay, if any.
    pub overlay: Option<OverlayAttachment>,
}

impl ImportedInfo {
    /// The local notes (overlay body), when an overlay is merged and has a non-blank body.
    pub fn local_notes(&self) -> Option<&str> {
        self.overlay.as_ref().map(|o| o.notes.as_str()).filter(|n| !n.trim().is_empty())
    }
}

/// The local notes of `e`, if it is an overlaid imported element with a non-blank body.
pub fn local_notes(e: &RawElement) -> Option<&str> {
    e.imported.as_deref().and_then(ImportedInfo::local_notes)
}

/// The overlay file path of `e`, if it is an overlaid imported element.
pub fn overlay_path(e: &RawElement) -> Option<&str> {
    e.imported.as_deref().and_then(|i| i.overlay.as_ref()).map(|o| o.path.as_str())
}

/// The target of a dangling `E570` message, as written in `overlays:`.
pub fn dangling_target(message: &str) -> Option<&str> {
    message.strip_prefix(DANGLING_PREFIX).and_then(|r| r.split_once('`')).map(|(t, _)| t)
}

fn is_index(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "_index.md")
}

fn is_source_owned(key: &str, package_base: bool) -> bool {
    SOURCE_OWNED.contains(&key) || (package_base && key == IMPORTED_FROM)
}

fn parse_mapping(yaml: &str) -> Option<Mapping> {
    serde_yaml::from_str::<Mapping>(yaml).ok()
}

fn str_of<'a>(m: &'a Mapping, key: &str) -> Option<&'a str> {
    m.get(key).and_then(Value::as_str).map(str::trim)
}

/// True when `e` is a package-shaped element defined by an `_index.md`.
fn is_package_index(e: &RawElement) -> bool {
    is_index(Path::new(&e.file_path)) && matches!(e.frontmatter.element_type, None | Some(ElementType::Package))
}

fn type_label(e: &RawElement) -> &'static str {
    e.frontmatter.element_type.as_ref().map(ElementType::name).unwrap_or("Package")
}

/// Check the shape of an `origin:` block: a map whose keys are among [`ORIGIN_KEYS`] and
/// whose values are strings. The values themselves are never checked.
fn check_origin(v: &Value) -> Result<Mapping, String> {
    let Value::Mapping(m) = v else { return Err("is not a map".to_string()) };
    for (k, val) in m {
        let Some(k) = k.as_str() else { return Err("has a non-string key".to_string()) };
        if !ORIGIN_KEYS.contains(&k) {
            return Err(format!("has the unknown key '{k}' (allowed: document, importedAt)"));
        }
        if !val.is_string() {
            return Err(format!("has a non-string value for '{k}'"));
        }
    }
    Ok(m.clone())
}

struct BaseFile {
    idx: usize,
    label: String,
    mapping: Mapping,
    is_index: bool,
}

struct OverlayFile {
    path: PathBuf,
    mapping: Mapping,
    body: String,
}

/// Walk-time collector: sees every file as the walker reads it, sets overlay files aside
/// and remembers which elements are base files; [`Collector::apply`] merges afterwards.
#[derive(Default)]
pub(crate) struct Collector {
    /// `(directory, label)` of every package with a well-formed `importedFrom:`.
    imported_dirs: Vec<(PathBuf, String)>,
    bases: Vec<BaseFile>,
    overlays: Vec<OverlayFile>,
    /// `(element index, code, message)`, filed against that element's own file.
    pending: Vec<(usize, &'static str, String)>,
}

impl Collector {
    /// The label of the nearest imported package containing `path`.
    fn label_for(&self, path: &Path) -> Option<&str> {
        self.imported_dirs
            .iter()
            .filter(|(d, _)| path.starts_with(d))
            .max_by_key(|(d, _)| d.components().count())
            .map(|(_, l)| l.as_str())
    }

    /// Inspect one model file before it becomes an element. Returns `true` when it is an
    /// overlay (set aside — the caller must not make it an element). Otherwise the caller
    /// pushes the file's element at index `next_idx`. Files are seen shallowest first,
    /// a package's `_index.md` before its members (the walker's sort order).
    pub(crate) fn inspect(&mut self, path: &Path, yaml: Option<&str>, body: &str, next_idx: usize) -> bool {
        let mut map: Option<Option<Mapping>> = None;
        if let Some(y) = yaml {
            if y.contains(OVERLAY_TYPE) {
                let m = parse_mapping(y);
                if let Some(m) = &m {
                    if str_of(m, "type") == Some(OVERLAY_TYPE) {
                        self.overlays.push(OverlayFile { path: path.to_path_buf(), mapping: m.clone(), body: body.to_string() });
                        return true;
                    }
                }
                map = Some(m);
            }
            if is_index(path) && y.contains(IMPORTED_FROM) {
                if let Some(m) = map.get_or_insert_with(|| parse_mapping(y)) {
                    if let Some(v) = m.get(IMPORTED_FROM) {
                        if matches!(str_of(m, "type"), None | Some("Package")) {
                            match v.as_str().map(str::trim) {
                                Some(label) if !label.is_empty() => {
                                    let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
                                    self.imported_dirs.push((dir, label.to_string()));
                                }
                                _ => self.pending.push((
                                    next_idx,
                                    "W572",
                                    "`importedFrom:` must be a non-empty string naming the source (e.g. `importedFrom: reqif`) — \
                                     the field is ignored and this package's subtree is not imported"
                                        .to_string(),
                                )),
                            }
                        }
                    }
                }
            }
        }
        if let Some(label) = self.label_for(path).map(str::to_string) {
            let mapping = match map {
                Some(m) => m,
                None => yaml.and_then(parse_mapping),
            }
            .unwrap_or_default();
            self.bases.push(BaseFile { idx: next_idx, label, mapping, is_index: is_index(path) });
        }
        false
    }

    /// Mark base files, merge every overlay into its base and report the overlay findings.
    /// Must run before any pass that adds, removes or reorders elements, because it
    /// addresses elements by the index they had when [`Collector::inspect`] saw them.
    pub(crate) fn apply(self, elements: &mut [RawElement]) {
        if self.bases.is_empty() && self.overlays.is_empty() && self.pending.is_empty() {
            return;
        }
        let Collector { imported_dirs, bases, overlays, pending } = self;
        let probe = Collector { imported_dirs, ..Default::default() };

        for (idx, code, msg) in pending {
            let file = elements[idx].file_path.clone();
            elements[idx].derive_findings.push((code.to_string(), file, msg));
        }

        // ── Base files: provenance, baseHash, E574, origin shape (W572) ──────────
        let mut base_maps: HashMap<usize, (Mapping, bool)> = HashMap::new();
        for b in bases {
            let e = &mut elements[b.idx];
            let file = e.file_path.clone();
            let base_hash = crate::suspect::element_hash(e, BASE_HASH_EXCLUDED);
            let mut field_origins = BTreeMap::new();
            let mut local: Vec<String> = Vec::new();
            for k in b.mapping.keys().filter_map(Value::as_str) {
                field_origins.insert(k.to_string(), FieldOrigin::Base);
                if !is_source_owned(k, b.is_index) {
                    local.push(k.to_string());
                }
            }
            local.sort();
            for k in local {
                e.derive_findings.push((
                    "E574".to_string(),
                    file.clone(),
                    format!(
                        "base file of an imported element (`importedFrom: {}`) carries the local field '{k}' — a base file \
                         holds only source-owned fields (type, id, name, extRef, sourceStatus, origin; importedFrom on a \
                         package); move '{k}' into the element's overlay (`type: Overlay`), or run \
                         `import-reqif --adopt <package>` for a whole package",
                        b.label
                    ),
                ));
            }
            let mut mapping = b.mapping;
            let origin = match mapping.get("origin") {
                None => None,
                Some(v) => match check_origin(v) {
                    Ok(m) => Some(m),
                    Err(why) => {
                        e.derive_findings.push((
                            "W572".to_string(),
                            file.clone(),
                            format!(
                                "malformed `origin:` block — it {why}; expected an optional map `{{document, importedAt}}` \
                                 of strings. The block is ignored"
                            ),
                        ));
                        e.frontmatter.extra.remove("origin");
                        mapping.remove("origin");
                        None
                    }
                },
            };
            e.imported = Some(Box::new(ImportedInfo { label: b.label, origin, base_hash, field_origins, overlay: None }));
            base_maps.insert(b.idx, (mapping, b.is_index));
        }

        if !overlays.is_empty() {
            merge_overlays(elements, &probe, &base_maps, overlays);
        }

        // ── Status is local: inject `draft` where neither file sets it (REQ-TRS-OVERLAY-005).
        for e in elements.iter_mut() {
            if e.imported.is_none() || e.frontmatter.status.is_some() || is_package_index(e) {
                continue;
            }
            if let Some(info) = e.imported.as_deref_mut() {
                info.field_origins.insert("status".to_string(), FieldOrigin::Default);
                e.frontmatter.status = Some("draft".to_string());
            }
        }

        // ── W570: the base changed since the overlay's `baseHash` (draft-suppressed).
        for e in elements.iter_mut() {
            let Some(info) = e.imported.as_deref() else { continue };
            let Some(ov) = info.overlay.as_ref() else { continue };
            let Some(stored) = ov.base_hash.as_deref() else { continue };
            if stored == info.base_hash || e.frontmatter.status.as_deref() == Some("draft") {
                continue;
            }
            let target = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
            let msg = format!(
                "stale overlay: the base of `{target}` (imported from {}) changed since this overlay's `baseHash` was \
                 recorded — the local decisions here were made against different text. Review them, then run \
                 `syscribe overlay accept {target}`",
                info.label
            );
            let path = ov.path.clone();
            e.derive_findings.push(("W570".to_string(), path, msg));
        }
    }
}

/// Match each overlay to its target, report `E570`/`E571`/`E573`/`W571`, and merge every
/// uniquely-claimed one into its base (`E572` for a source-owned field it tries to set).
fn merge_overlays(elements: &mut [RawElement], probe: &Collector, base_maps: &HashMap<usize, (Mapping, bool)>, overlays: Vec<OverlayFile>) {
    let mut by_id: HashMap<String, usize> = HashMap::new();
    let mut by_qname: HashMap<String, usize> = HashMap::new();
    let mut index_dirs: HashMap<PathBuf, usize> = HashMap::new();
    for (i, e) in elements.iter().enumerate() {
        if let Some(id) = e.frontmatter.id.as_deref() {
            by_id.entry(id.to_string()).or_insert(i);
        }
        by_qname.entry(e.qualified_name.clone()).or_insert(i);
        let p = Path::new(&e.file_path);
        if is_index(p) {
            if let Some(d) = p.parent() {
                index_dirs.entry(d.to_path_buf()).or_insert(i);
            }
        }
    }
    // The element that carries a finding of an overlay with no target: the nearest
    // enclosing package, else the first element.
    let carrier = |p: &Path| -> Option<usize> {
        p.ancestors().skip(1).find_map(|a| index_dirs.get(a).copied()).or(if elements.is_empty() { None } else { Some(0) })
    };

    // (carrier element, code, overlay file, message)
    let mut findings: Vec<(Option<usize>, &'static str, String, String)> = Vec::new();
    let mut claims: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (oi, ov) in overlays.iter().enumerate() {
        let file = ov.path.display().to_string();
        let target = str_of(&ov.mapping, "overlays").filter(|t| !t.is_empty());
        let hit = target.and_then(|t| by_id.get(t).or_else(|| by_qname.get(t)).copied());
        if let Some(label) = probe.label_for(&ov.path) {
            findings.push((
                hit.or_else(|| carrier(&ov.path)),
                "W571",
                file.clone(),
                format!(
                    "overlay sits inside the imported subtree of `importedFrom: {label}`, where a re-import could \
                     overwrite or delete it — move it outside (by default under `Overlays/`, mirroring the base's path)"
                ),
            ));
        }
        let Some(t) = target else {
            findings.push((
                carrier(&ov.path),
                "E570",
                file,
                "overlay has no `overlays:` field naming its target (an imported requirement's stable id, or an imported \
                 package's qualified name); it is not merged"
                    .to_string(),
            ));
            continue;
        };
        let Some(ti) = hit else {
            findings.push((
                carrier(&ov.path),
                "E570",
                file,
                format!(
                    "{DANGLING_PREFIX}{t}`, which matches no element — the target is matched exactly by stable id, or by \
                     qualified name for a package (no trailing-segment matching); a requirement pruned from the source \
                     leaves its overlay dangling. The overlay is not merged"
                ),
            ));
            continue;
        };
        let te = &elements[ti];
        let supported = te.imported.is_some()
            && (matches!(te.frontmatter.element_type, Some(ElementType::Requirement)) || is_package_index(te));
        if !supported {
            let what = if te.imported.is_some() {
                format!("a {} in an imported package", type_label(te))
            } else {
                format!("a native {} — a native element is edited directly", type_label(te))
            };
            findings.push((
                Some(ti),
                "E571",
                file,
                format!(
                    "overlay targets `{t}`, {what}; phase 1 overlays only imported Requirement and Package base files \
                     (in a package with `importedFrom:`). The overlay is not merged"
                ),
            ));
            continue;
        }
        claims.entry(ti).or_default().push(oi);
    }

    for (ti, ois) in claims {
        if ois.len() > 1 {
            for &oi in &ois {
                let others: Vec<String> =
                    ois.iter().filter(|&&o| o != oi).map(|&o| overlays[o].path.display().to_string()).collect();
                let target = elements[ti].frontmatter.id.clone().unwrap_or_else(|| elements[ti].qualified_name.clone());
                findings.push((
                    Some(ti),
                    "E573",
                    overlays[oi].path.display().to_string(),
                    format!(
                        "more than one overlay names `{target}` (also {}); an element has at most one overlay, so \
                         neither is merged — combine them into one file",
                        others.join(", ")
                    ),
                ));
            }
            continue;
        }
        let ov = &overlays[ois[0]];
        let (base_map, is_index_base) = base_maps.get(&ti).cloned().unwrap_or_default();
        findings.extend(merge_one(&mut elements[ti], base_map, is_index_base, ov).into_iter().map(|(c, f, m)| (Some(ti), c, f, m)));
    }

    for (carrier, code, file, msg) in findings {
        if let Some(i) = carrier {
            elements[i].derive_findings.push((code.to_string(), file, msg));
        }
    }
}

/// Merge one overlay into its base element. Returns the overlay's own findings.
fn merge_one(e: &mut RawElement, base_map: Mapping, package_base: bool, ov: &OverlayFile) -> Vec<(&'static str, String, String)> {
    let file = ov.path.display().to_string();
    let mut out = Vec::new();
    let mut merged = base_map;
    let mut added: Vec<String> = Vec::new();
    for (k, v) in &ov.mapping {
        let Some(key) = k.as_str() else { continue };
        if OVERLAY_KEYS.contains(&key) {
            continue;
        }
        if is_source_owned(key, true) {
            out.push((
                "E572",
                file.clone(),
                format!(
                    "overlay sets the source-owned field '{key}' — an overlay only adds local fields and never overrides \
                     the source (type, id, name, extRef, sourceStatus, origin, importedFrom); the field is ignored. \
                     Change it in the source tool and re-import"
                ),
            ));
            continue;
        }
        merged.insert(k.clone(), v.clone());
        added.push(key.to_string());
    }
    let is_pkg = package_base || is_package_index(e);
    let inject_status = !is_pkg && !merged.contains_key("status");
    if inject_status {
        merged.insert(Value::String("status".to_string()), Value::String("draft".to_string()));
    }
    // A base that failed to parse keeps its parse issue (E001/E002); only the notes attach.
    if e.parse_issue.is_none() {
        let reparsed = serde_yaml::to_string(&Value::Mapping(merged))
            .map_err(|err| err.to_string())
            .and_then(|y| crate::frontmatter::parse_frontmatter(&y).map_err(|err| format!("{err:#}")));
        match reparsed {
            Ok(fm) => {
                let extra_origin_ok = e.imported.as_deref().is_some_and(|i| i.origin.is_some());
                e.frontmatter = fm;
                if !extra_origin_ok {
                    e.frontmatter.extra.remove("origin");
                }
                if let Some(info) = e.imported.as_deref_mut() {
                    for k in &added {
                        info.field_origins.insert(k.clone(), FieldOrigin::Overlay);
                    }
                    if inject_status {
                        info.field_origins.insert("status".to_string(), FieldOrigin::Default);
                    }
                }
            }
            Err(err) => out.push((
                "E002",
                file.clone(),
                format!("overlay fields do not merge into a valid {}: {err}; the overlay's fields are ignored", type_label(e)),
            )),
        }
    }
    let base_hash = str_of(&ov.mapping, "baseHash").map(str::to_string);
    if let Some(info) = e.imported.as_deref_mut() {
        info.overlay = Some(OverlayAttachment { path: file, base_hash, notes: ov.body.clone() });
    }
    out
}

/// REQ-TRS-OVERLAY-007 post-pass: findings about an imported element move to its overlay
/// file when it has one, except [`SOURCE_CONTENT_CODES`] (which stay on the base and gain
/// the re-import hint) and base-file codes such as `E574`. A `W047` about a key written in
/// the base file stays there too. A no-op for a model with no imported element.
pub fn place_findings(findings: &mut [crate::validator::Finding], elements: &[RawElement]) {
    let by_file: HashMap<&str, &ImportedInfo> =
        elements.iter().filter_map(|e| e.imported.as_deref().map(|i| (e.file_path.as_str(), i))).collect();
    if by_file.is_empty() {
        return;
    }
    for f in findings.iter_mut() {
        let Some(info) = by_file.get(f.file.as_str()) else { continue };
        if SOURCE_CONTENT_CODES.contains(&f.code) {
            let hint = format!("fix in {} and re-import", info.label);
            if !f.message.contains(&hint) {
                f.message = format!("{} — {hint}", f.message);
            }
            continue;
        }
        if BASE_FILE_CODES.contains(&f.code) {
            continue;
        }
        if f.code == "W047" {
            let key = f.message.split('\'').nth(1).unwrap_or("");
            if info.field_origins.get(key) == Some(&FieldOrigin::Base) {
                continue;
            }
        }
        if let Some(ov) = info.overlay.as_ref() {
            f.file = ov.path.clone();
        }
    }
}

/// The local-field projection of an overlay file's text, for `W324` (REQ-TRS-OVERLAY-007):
/// `(status, projection hash)` of the overlay's own fields, without its bookkeeping keys
/// and without its body (local notes are not normative).
pub(crate) fn project_overlay(content: &str, qualified_name: &str, file_path: &str) -> Option<(Option<String>, String)> {
    let (Some(yaml), _) = crate::frontmatter::split_frontmatter(content) else { return None };
    let mut m = parse_mapping(yaml)?;
    for k in OVERLAY_KEYS {
        m.remove(*k);
    }
    let text = serde_yaml::to_string(&Value::Mapping(m)).ok()?;
    let fm = crate::frontmatter::parse_frontmatter(&text).ok()?;
    let e = RawElement {
        qualified_name: qualified_name.to_string(),
        file_path: file_path.to_string(),
        frontmatter: fm,
        doc: String::new(),
        parse_issue: None,
        derived: Default::default(),
        derive_findings: Vec::new(),
        locale_docs: Default::default(),
        about_notes: Vec::new(),
        imported: None,
    };
    Some((e.frontmatter.status.clone(), crate::suspect::projection_hash(&e)))
}

// ── Phase 2: write paths (ADR-SYS-OVERLAY-001 point 6, REQ-TRS-OVERLAY-008) ─────────────────

/// The default directory, relative to the model root, that tools create overlays in.
pub const DEFAULT_OVERLAYS_DIR: &str = "Overlays";

#[derive(serde::Deserialize, Default)]
struct OverlaysToml {
    #[serde(default)]
    dir: Option<String>,
}

#[derive(serde::Deserialize, Default)]
struct OverlaysRootToml {
    #[serde(default)]
    overlays: OverlaysToml,
}

/// The `[overlays] dir` of `<model_root>/.syscribe.toml` (default [`DEFAULT_OVERLAYS_DIR`]), relative to the
/// model root (an absolute value is used as is).
pub fn overlays_dir(model_root: &Path) -> PathBuf {
    let dir = std::fs::read_to_string(model_root.join(".syscribe.toml"))
        .ok()
        .and_then(|t| toml::from_str::<OverlaysRootToml>(&t).ok())
        .and_then(|r| r.overlays.dir)
        .map(|d| d.trim().trim_end_matches(['/', '\\']).to_string())
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| DEFAULT_OVERLAYS_DIR.to_string());
    model_root.join(dir)
}

/// True when `e` is an element of an `importedFrom:` package (a base file).
pub fn is_imported(e: &RawElement) -> bool {
    e.imported.is_some()
}

/// The `importedFrom:` label of an imported element.
pub fn label(e: &RawElement) -> Option<&str> {
    e.imported.as_deref().map(|i| i.label.as_str())
}

/// What an overlay of `e` names in `overlays:`: the stable id of a requirement, the qualified name of a package.
pub fn overlay_target_ref(e: &RawElement) -> String {
    if is_package_index(e) {
        return e.qualified_name.clone();
    }
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// `true` when `field` is source-owned on `e` (an imported element): it may be changed only in the source tool.
pub fn is_source_owned_field(e: &RawElement, field: &str) -> bool {
    e.imported.is_some() && is_source_owned(field, true)
}

/// The refusal for a write of the source-owned `field` of an imported element, or `None` when `e` is native or
/// `field` is local.
pub fn source_owned_refusal(e: &RawElement, field: &str) -> Option<String> {
    let label = label(e)?;
    if !is_source_owned(field, true) {
        return None;
    }
    let who = overlay_target_ref(e);
    Some(format!(
        "Refusing: '{field}' of {who} is source-owned (imported from {label}) — change it in {label} and re-import. \
         Local fields are written to the element's overlay."
    ))
}

/// The refusal for an operation (`what`: "move", "delete", …) on the base file of an imported element, or
/// `None` when `e` is native.
pub fn imported_refusal(e: &RawElement, what: &str) -> Option<String> {
    let label = label(e)?;
    Some(format!(
        "Refusing to {what} {}: it is imported from {label} and its file ({}) is read-only — change it in {label} \
         and re-import",
        overlay_target_ref(e),
        e.file_path
    ))
}

/// The local write target of `e` (REQ-TRS-OVERLAY-008): `Ok(None)` for a native element (its own file is the
/// target), otherwise the path its local fields are written to — its overlay, or the path where its overlay
/// will be created: `<[overlays] dir>/<base directory relative to the model root>/<id>.md` for a requirement,
/// `.../_index.md` of the mirrored directory for a package. The path has the same form as `file_path`. `Err`
/// for an imported element of a type no overlay can target in this phase.
pub fn local_write_target(e: &RawElement, model_root: &Path) -> Result<Option<PathBuf>, String> {
    let Some(info) = e.imported.as_deref() else { return Ok(None) };
    if let Some(ov) = info.overlay.as_ref() {
        return Ok(Some(PathBuf::from(&ov.path)));
    }
    let package = is_package_index(e);
    if !package && !matches!(e.frontmatter.element_type, Some(ElementType::Requirement)) {
        return Err(format!(
            "Refusing: {} is a {} imported from {} — its file is read-only, and only an imported Requirement or \
             Package can carry local fields (in an overlay) in this phase. Change it in {} and re-import",
            e.qualified_name,
            type_label(e),
            info.label,
            info.label
        ));
    }
    let base = Path::new(&e.file_path);
    let rel = base
        .strip_prefix(model_root)
        .map(Path::to_path_buf)
        .or_else(|_| crate::fsio::lenient_abs(base).strip_prefix(crate::fsio::lenient_abs(model_root)).map(Path::to_path_buf))
        .map_err(|_| format!("{} is not under the model root {}", e.file_path, model_root.display()))?;
    let dir = overlays_dir(model_root).join(rel.parent().unwrap_or(Path::new("")));
    let name = if package {
        "_index.md".to_string()
    } else {
        match e.frontmatter.id.as_deref() {
            Some(id) => format!("{id}.md"),
            None => rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "overlay.md".to_string()),
        }
    };
    Ok(Some(dir.join(name)))
}

/// The text of a new overlay of `e`: `type: Overlay`, `overlays:` and the current `baseHash` (REQ-TRS-OVERLAY-006),
/// with no local field yet. Writers add their field to it with the same line-wise edits they make on any file.
pub fn overlay_skeleton(e: &RawElement) -> String {
    let hash = e.imported.as_deref().map(|i| i.base_hash.clone()).unwrap_or_default();
    let target = overlay_target_ref(e);
    let target = serde_yaml::to_string(&Value::String(target.clone())).map(|y| y.trim_end().to_string()).unwrap_or(target);
    format!("---\ntype: {OVERLAY_TYPE}\noverlays: {target}\nbaseHash: {hash}\n---\n")
}

/// `e` as a writer of local fields sees it: a native element unchanged; an imported one as a copy whose
/// `file_path` is its local write target ([`local_write_target`]). Read that file with [`read_for_edit`], which
/// gives a new overlay's [`overlay_skeleton`] when it does not exist yet. `Err` is a refusal.
pub fn write_view<'a>(e: &'a RawElement, model_root: &Path) -> Result<std::borrow::Cow<'a, RawElement>, String> {
    match local_write_target(e, model_root)? {
        None => Ok(std::borrow::Cow::Borrowed(e)),
        Some(p) => {
            let mut v = e.clone();
            v.file_path = p.to_string_lossy().into_owned();
            Ok(std::borrow::Cow::Owned(v))
        }
    }
}

/// The current text of `e`'s file — for an imported element's [`write_view`], its overlay, or the skeleton of a
/// new one when the overlay does not exist yet. Empty when a native element's file cannot be read.
pub fn read_for_edit(e: &RawElement) -> String {
    match std::fs::read_to_string(&e.file_path) {
        Ok(s) => s,
        Err(_) if e.imported.is_some() && !Path::new(&e.file_path).exists() => overlay_skeleton(e),
        Err(_) => String::new(),
    }
}

/// The `contentHash` of `e` that `show`/`get_element` print and `--expect-hash` compares: the hash of its file,
/// or for an overlaid imported element the hash of its base and overlay together, so a change to either is seen.
pub fn content_hash(e: &RawElement) -> Option<String> {
    let base = std::fs::read(&e.file_path).ok()?;
    match overlay_path(e).and_then(|p| std::fs::read(p).ok()) {
        None => Some(crate::fsio::content_hash(&base)),
        Some(ov) => {
            let mut all = base;
            all.extend_from_slice(b"\n\0overlay\0\n");
            all.extend_from_slice(&ov);
            Some(crate::fsio::content_hash(&all))
        }
    }
}

/// The read-only part of a loaded model: its base files and its `importedFrom:` subtrees (as absolute paths,
/// see [`crate::fsio::lenient_abs`]), each with its label.
#[derive(Debug, Default, Clone)]
pub struct ReadOnlyTree {
    files: HashMap<PathBuf, String>,
    dirs: Vec<(PathBuf, String)>,
}

impl ReadOnlyTree {
    /// Collect the base files and imported subtrees of `elements`. Empty for a model without `importedFrom:`.
    pub fn from_elements(elements: &[RawElement]) -> Self {
        let mut t = ReadOnlyTree::default();
        for e in elements {
            let Some(info) = e.imported.as_deref() else { continue };
            let p = Path::new(&e.file_path);
            let abs = crate::fsio::lenient_abs(p);
            if is_index(p) {
                if let Some(d) = abs.parent() {
                    t.dirs.push((d.to_path_buf(), info.label.clone()));
                }
            }
            t.files.insert(abs, info.label.clone());
        }
        t
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.dirs.is_empty()
    }

    /// The label of the subtree `path` lies in (or is the root directory of), if any.
    pub fn subtree_label(&self, path: &Path) -> Option<&str> {
        let abs = crate::fsio::lenient_abs(path);
        self.dirs.iter().filter(|(d, _)| abs.starts_with(d)).max_by_key(|(d, _)| d.components().count()).map(|(_, l)| l.as_str())
    }

    /// The label of the base file at `path`, if it is one.
    pub fn base_label(&self, path: &Path) -> Option<&str> {
        self.files.get(&crate::fsio::lenient_abs(path)).map(String::as_str)
    }

    /// `true` when `dir` contains a base file or an imported subtree (moving or deleting it moves base files).
    pub fn contains_imported(&self, dir: &Path) -> bool {
        let abs = crate::fsio::lenient_abs(dir);
        self.files.keys().any(|f| f.starts_with(&abs)) || self.dirs.iter().any(|(d, _)| d.starts_with(&abs))
    }

    /// Why a write, removal or rename of `path` is refused, or `None`: a base file is read-only, and no new file
    /// or directory is created inside an imported subtree.
    pub fn refusal(&self, path: &Path) -> Option<String> {
        if let Some(label) = self.base_label(path) {
            return Some(format!(
                "{} is the base file of an element imported from {label} and is read-only — local fields go to the \
                 element's overlay (`syscribe set`, which writes it), source-owned content is changed in {label} and \
                 re-imported",
                path.display()
            ));
        }
        if !path.exists() {
            if let Some(label) = self.subtree_label(path) {
                return Some(format!(
                    "{} would be created inside the imported subtree of `importedFrom: {label}`, which only an \
                     importer writes — put local content in an overlay (under `{DEFAULT_OVERLAYS_DIR}/` by default)",
                    path.display()
                ));
            }
        }
        None
    }
}

/// Install the `fsio` guard of the model at `model_root` (REQ-TRS-OVERLAY-008): every write, rename or removal
/// of one of its base files, and the creation of a file inside one of its `importedFrom:` subtrees, is refused
/// — by every writer in the process, whatever guard it otherwise has. Replaces the guard of an earlier load of
/// the same model and removes it when the model has no imported package, so it is a no-op for a model without
/// the feature. Call it in every process after loading (and reloading) a model.
pub fn install_guard(model_root: &Path, elements: &[RawElement]) {
    let tree = ReadOnlyTree::from_elements(elements);
    if tree.is_empty() {
        crate::fsio::set_model_guard(model_root, None);
        return;
    }
    crate::fsio::set_model_guard(model_root, Some(std::sync::Arc::new(move |p: &Path| tree.refusal(p).map_or(Ok(()), Err))));
}

/// The local part of a field/body update of an imported element `e` (MCP `update_element`, web `PUT`): the
/// fields that are local, with any source-owned field that is unchanged (a client sending back the whole
/// frontmatter) dropped. `Err` when it would change a source-owned field or the body, which only the source
/// tool changes.
pub fn local_update_fields(e: &RawElement, fields: Option<&serde_json::Value>, doc: Option<&str>) -> Result<Option<serde_json::Value>, String> {
    let Some(label) = label(e) else { return Ok(fields.cloned()) };
    let who = overlay_target_ref(e);
    if let Some(d) = doc {
        if d.trim() != e.doc.trim() {
            return Err(format!(
                "Refusing: the body of {who} is source-owned (imported from {label}) — change it in {label} and re-import. \
                 Local notes belong in the body of its overlay"
            ));
        }
    }
    let Some(serde_json::Value::Object(o)) = fields else { return Ok(fields.cloned()) };
    // The base file's own values, to tell an unchanged source-owned field from a change.
    let base: Mapping = std::fs::read_to_string(&e.file_path)
        .ok()
        .and_then(|c| crate::frontmatter::split_frontmatter(&c).0.and_then(parse_mapping))
        .unwrap_or_default();
    let mut local = serde_json::Map::new();
    for (k, v) in o {
        if is_source_owned(k, true) {
            let current = base.get(k.as_str()).and_then(|b| serde_json::to_value(b).ok());
            let same = match (&current, v) {
                (Some(c), v) if c == v => true,
                (Some(serde_json::Value::String(a)), serde_json::Value::String(b)) => a.trim() == b.trim(),
                (None, serde_json::Value::Null) => true,
                _ => false,
            };
            if same {
                continue;
            }
            return Err(source_owned_refusal(e, k).unwrap_or_default());
        }
        if OVERLAY_KEYS.contains(&k.as_str()) {
            return Err(format!("Refusing: '{k}' is overlay bookkeeping, not a field of {who}; `syscribe overlay accept` refreshes `baseHash`"));
        }
        local.insert(k.clone(), v.clone());
    }
    Ok(Some(serde_json::Value::Object(local)))
}

/// Apply a field/body update to the element `e` of the model at `root` the way the guarded write tools do: a
/// native element's own file; an imported element's overlay ([`local_write_target`], created with `baseHash`
/// when missing), after [`local_update_fields`] has refused any change to source-owned content. Returns the
/// file written. Plain `std::fs` I/O: callers run it inside the guarded-write engine, whose `fsio` backstop
/// sees every file it changes.
pub fn apply_update_to(e: &RawElement, root: &Path, fields: Option<&serde_json::Value>, doc: Option<&str>) -> Result<PathBuf, String> {
    if e.imported.is_none() {
        let path = PathBuf::from(&e.file_path);
        let content = std::fs::read_to_string(&path).map_err(|err| err.to_string())?;
        let new = crate::mutate::apply_update_fields(&content, fields, doc).map_err(|err| err.to_string())?;
        std::fs::write(&path, new).map_err(|err| err.to_string())?;
        return Ok(path);
    }
    let local = local_update_fields(e, fields, doc)?;
    let view = write_view(e, root)?;
    let path = PathBuf::from(&view.file_path);
    let content = read_for_edit(&view);
    let new = crate::mutate::apply_update_fields(&content, local.as_ref(), None).map_err(|err| err.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    std::fs::write(&path, new).map_err(|err| err.to_string())?;
    Ok(path)
}

/// The refusal for creating an element file at `rel` (relative to `model_root`) inside an `importedFrom:`
/// subtree of `elements`, or `None`.
pub fn create_refusal(elements: &[RawElement], model_root: &Path, rel: &str) -> Option<String> {
    let tree = ReadOnlyTree::from_elements(elements);
    let label = tree.subtree_label(&model_root.join(rel))?;
    Some(format!(
        "Refusing to create {rel}: it is inside the imported subtree of `importedFrom: {label}`, which only an importer \
         writes — create the element in a native package, or add it in {label} and re-import"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dangling_target_round_trips() {
        let msg = format!("{DANGLING_PREFIX}REQ-X-001`, which matches no element");
        assert_eq!(dangling_target(&msg), Some("REQ-X-001"));
        assert_eq!(dangling_target("something else"), None);
    }

    #[test]
    fn origin_shape() {
        let v: Value = serde_yaml::from_str("{document: d, importedAt: yesterday}").unwrap();
        assert!(check_origin(&v).is_ok());
        for bad in ["a string", "{document: d, hash: abc}", "{document: 42}"] {
            let v: Value = serde_yaml::from_str(bad).unwrap();
            assert!(check_origin(&v).is_err(), "{bad}");
        }
    }
}
