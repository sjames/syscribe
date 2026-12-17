//! Elements without a file of their own (GH #573, REQ-TRS-SUS-LINKS-009).
//!
//! Three subsystems synthesize elements that no `.md` file declares:
//!
//! - a `foreignFormat:` package's stdio plugin (`ADR-SYS-PLUGIN-002`) — the element's
//!   `file_path` is the anchor `_index.md`;
//! - an `annotationFormat:` package's comment-marker scan (`ADR-SYS-ANNOTATE-001`) — the
//!   element's `file_path` is the scanned source file (model-root-relative);
//! - a `sysmlSubmodel: true` package's `.sysml`/`.kerml` ingestion (`ADR-SYS-SYSMLV2-001`)
//!   — the element's `file_path` is the `.sysml`/`.kerml` source.
//!
//! Each subsystem already records which elements it synthesized
//! ([`crate::plugins::synthesized_qnames`], [`crate::annotations::synthesized_qnames`],
//! [`crate::sysmlv2::synthesized_qnames`]). [`anchors`] maps each of them to its **anchor**,
//! the package `_index.md` that declares the plugin, annotation format or submodel: the one
//! file such an element's per-element data can be written to. The suspect-link baselines
//! of these elements live there, under [`FIELD`], keyed by the element's qualified name.
//!
//! A fourth kind shares the problem: the `FeatureDef`s a `type: FeatureModel` sheet's
//! `featureTree:` explodes into (§9.6a) carry the sheet's `file_path` but none of its own
//! frontmatter, so they go through the same map, with the sheet as their anchor. Rows of an
//! FMEA/TARA sheet are not covered: a row's stable id differs from its sheet's (both required),
//! and the `suspect` command refuses to baseline them.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::element::RawElement;

/// The frontmatter key on an anchor `_index.md` holding the baselines of its elements:
/// `<element qname>: {<target as authored>: blake3:<hex>}`.
pub const FIELD: &str = "elementBaselines";

/// Which subsystem an anchor hands its subtree to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorKind {
    /// `foreignFormat: <alias>` — a stdio plugin.
    Plugin,
    /// `annotationFormat: <label>` — annotated source.
    Annotation,
    /// `sysmlSubmodel: true` — SysML v2/KerML files.
    SysmlSubmodel,
    /// A `type: FeatureModel` sheet with `featureTree:` — its exploded `FeatureDef` entries.
    FeatureTree,
}

/// The kind of anchor `e` is, if it is the package `_index.md` of a `foreignFormat:`,
/// `annotationFormat:` or `sysmlSubmodel: true` package, or a `FeatureModel` sheet with a
/// `featureTree:`.
pub fn anchor_kind(e: &RawElement) -> Option<AnchorKind> {
    let fm = &e.frontmatter;
    if fm.element_type == Some(crate::element::ElementType::FeatureModel) && fm.feature_tree.is_some() {
        return Some(AnchorKind::FeatureTree);
    }
    if Path::new(&e.file_path).file_name().is_none_or(|n| n != "_index.md") {
        return None;
    }
    if fm.foreign_format.is_some() {
        Some(AnchorKind::Plugin)
    } else if fm.annotation_format.is_some() {
        Some(AnchorKind::Annotation)
    } else if fm.sysml_submodel == Some(true) {
        Some(AnchorKind::SysmlSubmodel)
    } else {
        None
    }
}

/// Every element without a file of its own, by qualified name, mapped to the index of its
/// anchor in the `elements` slice [`anchors`] was built from.
#[derive(Debug, Default, Clone)]
pub struct Anchors {
    by_qname: HashMap<String, usize>,
}

/// True if `qname` lies strictly under the package `pkg`.
fn nested_under(qname: &str, pkg: &str) -> bool {
    qname.len() > pkg.len() && qname.starts_with(pkg) && qname[pkg.len()..].starts_with("::")
}

/// Build the anchor map of `elements` from the three provenance sets.
pub fn anchors(elements: &[RawElement]) -> Anchors {
    let anchor_list: Vec<(usize, AnchorKind)> =
        elements.iter().enumerate().filter_map(|(i, e)| anchor_kind(e).map(|k| (i, k))).collect();
    let mut by_qname = HashMap::new();
    if anchor_list.is_empty() {
        return Anchors { by_qname };
    }

    // Plugin and annotation elements: the innermost anchor of that kind whose qname encloses theirs
    // (the derivation their provenance sets use).
    for (kind, set) in [
        (AnchorKind::Plugin, crate::plugins::synthesized_qnames(elements)),
        (AnchorKind::Annotation, crate::annotations::synthesized_qnames(elements)),
    ] {
        for q in set {
            let owner = anchor_list
                .iter()
                .filter(|(i, k)| *k == kind && nested_under(&q, &elements[*i].qualified_name))
                .max_by_key(|(i, _)| elements[*i].qualified_name.len());
            if let Some((i, _)) = owner {
                by_qname.insert(q, *i);
            }
        }
    }

    // SysML v2 elements: the innermost `sysmlSubmodel: true` anchor whose directory holds the
    // `.sysml`/`.kerml` file the element was read from.
    let sysml = crate::sysmlv2::synthesized_qnames(elements);
    if !sysml.is_empty() {
        for e in elements.iter().filter(|e| sysml.contains(&e.qualified_name)) {
            let owner = anchor_list
                .iter()
                .filter(|(_, k)| *k == AnchorKind::SysmlSubmodel)
                .filter_map(|(i, _)| Path::new(&elements[*i].file_path).parent().map(|d| (*i, d)))
                .filter(|(_, dir)| !dir.as_os_str().is_empty() && Path::new(&e.file_path).starts_with(dir))
                .max_by_key(|(_, dir)| dir.components().count());
            if let Some((i, _)) = owner {
                by_qname.insert(e.qualified_name.clone(), i);
            }
        }
    }
    // `featureTree:` entries: the elements other than the sheet itself that carry the sheet's file.
    for (i, _) in anchor_list.iter().filter(|(_, k)| *k == AnchorKind::FeatureTree) {
        let sheet = &elements[*i];
        for e in elements.iter().filter(|e| {
            e.file_path == sheet.file_path
                && e.qualified_name != sheet.qualified_name
                && e.frontmatter.element_type == Some(crate::element::ElementType::FeatureDef)
        }) {
            by_qname.insert(e.qualified_name.clone(), *i);
        }
    }
    Anchors { by_qname }
}

impl Anchors {
    /// The anchor of the element `qname`, when it has no file of its own. `elements` must be the
    /// slice the map was built from.
    pub fn anchor_of<'a>(&self, elements: &'a [RawElement], qname: &str) -> Option<&'a RawElement> {
        self.by_qname.get(qname).and_then(|i| elements.get(*i))
    }

    /// True when no element of the model lacks a file of its own.
    pub fn is_empty(&self) -> bool {
        self.by_qname.is_empty()
    }

    /// The baselines stored for `src`, merged: for an element without a file of its own, its
    /// anchor's `elementBaselines:` entry, then (for a key the anchor has no entry for) the
    /// element's own `traceBaselines:`, if its source format carries one; for any other element,
    /// its own `traceBaselines:`.
    pub fn stored_baselines(&self, elements: &[RawElement], src: &RawElement) -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = src.frontmatter.trace_baselines.clone().unwrap_or_default();
        if let Some(entry) = self.anchor_of(elements, &src.qualified_name).and_then(|a| element_entry(a, &src.qualified_name)) {
            out.extend(entry.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        out
    }
}

/// The anchor file of `elem` when it has no file of its own — the one helper all three sources
/// go through (for one element; build [`anchors`] once to look up many).
pub fn anchor_of<'a>(elements: &'a [RawElement], elem: &RawElement) -> Option<&'a RawElement> {
    // Cheap exits: only a model with an anchor has such elements.
    if !elements.iter().any(|e| anchor_kind(e).is_some()) {
        return None;
    }
    anchors(elements).anchor_of(elements, &elem.qualified_name)
}

/// The `elementBaselines:` entry of `anchor` for the element `qname`.
pub fn element_entry<'a>(anchor: &'a RawElement, qname: &str) -> Option<&'a BTreeMap<String, String>> {
    anchor.frontmatter.element_baselines.as_ref().and_then(|m| m.get(qname))
}

/// `W097` (REQ-TRS-SUS-LINKS-009, GH #575): `(file, message)` for every `elementBaselines:` or
/// `elementLinkProvenance:` key of an anchor that is not the qualified name of an element without a
/// file of its own under that anchor — the element was renamed or removed, so the entry is never read.
pub fn stale_entries(elements: &[RawElement]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let holders: Vec<&RawElement> = elements
        .iter()
        .filter(|e| (e.frontmatter.element_baselines.is_some() || e.frontmatter.element_link_provenance.is_some()) && anchor_kind(e).is_some())
        .collect();
    if holders.is_empty() {
        return out;
    }
    let map = anchors(elements);
    for a in holders {
        let baselines = a.frontmatter.element_baselines.iter().flat_map(|m| m.keys().cloned()).map(|q| (FIELD, q, "baseline the element's links again with `suspect accept`"));
        let provenance = crate::link_provenance::parse_elements(&a.frontmatter)
            .0
            .into_iter()
            .map(|(q, _)| (crate::link_provenance::ELEMENT_FIELD, q, "record its links' provenance again with `link-review`"));
        for (field, qname, again) in baselines.chain(provenance) {
            let owned = map
                .anchor_of(elements, &qname)
                .is_some_and(|o| o.qualified_name == a.qualified_name && o.file_path == a.file_path);
            if !owned {
                out.push((
                    a.file_path.clone(),
                    format!(
                        "`{field}:` entry `{qname}` names no element without a file of its own under `{}` \
                         (renamed or removed?) — the entry is never read. Remove it, and {again} under the \
                         element's current name",
                        a.qualified_name
                    ),
                ));
            }
        }
    }
    out
}

// ── Writes (GH #578, REQ-TRS-SETGEN-004) ─────────────────────────────────────

/// What a writer is asked to do to an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteAction {
    /// Change its fields (`set`, `update_element`).
    Edit,
    /// Move or rename it.
    Move,
    /// Delete it.
    Delete,
}

/// Where the fields of an element without a file of its own are authored.
#[derive(Debug, Clone)]
pub enum Authored<'a> {
    /// Emitted by the stdio plugin `alias` of the package `anchor`.
    Plugin { alias: String, anchor: &'a RawElement },
    /// Declared by a marker comment in `source` (model-root-relative), at `line` when found.
    Annotation { source: String, line: Option<usize>, anchor: &'a RawElement },
    /// Read from the SysML v2/KerML file `source` (model-root-relative) of the submodel `anchor`.
    Sysml { source: String, anchor: &'a RawElement },
    /// The `featureTree:` entry `entry` (its dotted `name:`) of the `FeatureModel` sheet `sheet`.
    FeatureTreeEntry { sheet: &'a RawElement, entry: String },
}

/// `path` relative to `model_root` when it lies under it, with `/` separators.
fn display_rel(model_root: &Path, path: &str) -> String {
    let p = Path::new(path);
    let root = std::fs::canonicalize(model_root).unwrap_or_else(|_| model_root.to_path_buf());
    let rel = p.strip_prefix(model_root).or_else(|_| p.strip_prefix(&root)).unwrap_or(p);
    rel.to_string_lossy().replace('\\', "/")
}

/// The dotted `name:` of the `featureTree:` entry `qname` of the sheet `sheet_qname`.
pub fn entry_path(sheet_qname: &str, qname: &str) -> String {
    let rel = if sheet_qname.is_empty() { qname } else { qname.strip_prefix(&format!("{sheet_qname}::")).unwrap_or(qname) };
    rel.replace("::", ".")
}

/// Where `elem`'s fields are authored, when it has no file of its own.
pub fn authored<'a>(elements: &'a [RawElement], elem: &RawElement, model_root: &Path) -> Option<Authored<'a>> {
    let anchor = anchor_of(elements, elem)?;
    Some(match anchor_kind(anchor)? {
        AnchorKind::Plugin => Authored::Plugin { alias: anchor.frontmatter.foreign_format.clone().unwrap_or_default(), anchor },
        AnchorKind::Annotation => {
            let source = display_rel(model_root, &elem.file_path);
            let line = crate::annotations::marker_line(model_root, anchor, &elem.file_path, &elem.qualified_name);
            Authored::Annotation { source, line, anchor }
        }
        AnchorKind::SysmlSubmodel => Authored::Sysml { source: display_rel(model_root, &elem.file_path), anchor },
        AnchorKind::FeatureTree => Authored::FeatureTreeEntry { sheet: anchor, entry: entry_path(&anchor.qualified_name, &elem.qualified_name) },
    })
}

/// The refusal for `action` on `elem` when it has no file of its own, naming where its fields are
/// authored. `None` for an element with a file of its own, and for an edit of a `featureTree:`
/// entry, which the writers make in place ([`edit_feature_entry`]).
pub fn write_refusal(elements: &[RawElement], elem: &RawElement, model_root: &Path, action: WriteAction) -> Option<String> {
    let q = &elem.qualified_name;
    let verb = match action {
        WriteAction::Edit => "changed",
        WriteAction::Move => "moved or renamed",
        WriteAction::Delete => "deleted",
    };
    Some(match authored(elements, elem, model_root)? {
        Authored::Plugin { alias, anchor } => format!(
            "`{q}` has no file of its own: the `{alias}` plugin (`foreignFormat: {alias}` on package `{}`, {}) emits it from that package's source files, so it can only be {verb} there. Nothing was written.",
            anchor.qualified_name,
            display_rel(model_root, &anchor.file_path)
        ),
        Authored::Annotation { source, line, anchor } => format!(
            "`{q}` has no file of its own: it is declared by the marker comment at {source}{} (package `{}`, `annotationFormat: {}`), so it can only be {verb} by editing that comment. Nothing was written.",
            line.map(|l| format!(":{l}")).unwrap_or_default(),
            anchor.qualified_name,
            anchor.frontmatter.annotation_format.as_deref().unwrap_or("")
        ),
        Authored::Sysml { source, anchor } => format!(
            "`{q}` has no file of its own: it is read from the SysML v2 file {source} (submodel `{}`), so it can only be {verb} by editing its declaration there. Nothing was written.",
            anchor.qualified_name
        ),
        Authored::FeatureTreeEntry { sheet, entry } => {
            let how = match action {
                WriteAction::Edit => return None,
                WriteAction::Move => "rename or move it with the feature editor (MCP `edit_feature` `rename`/`move`) or by editing the entry's `name:`",
                WriteAction::Delete => "remove it with the feature editor (MCP `edit_feature` `remove`) or by deleting the entry",
            };
            format!(
                "`{q}` has no file of its own: it is the entry `name: {entry}` of the `featureTree:` of {} (sheet `{}`); {how}. Nothing was written.",
                display_rel(model_root, &sheet.file_path),
                sheet.qualified_name
            )
        }
    })
}

/// One `featureTree:` item in a sheet's text.
struct EntryText {
    /// Byte range of its lines in the sheet (the last line's newline excluded).
    start: usize,
    end: usize,
    /// Its lines.
    lines: Vec<String>,
    /// Column of the `-`.
    dash: usize,
    /// Spaces between the `-` and the first key.
    gap: usize,
}

impl EntryText {
    fn key_col(&self) -> usize {
        self.dash + 1 + self.gap
    }

    /// The entry as a YAML mapping at column 0, when it is a block mapping that can be edited line by line.
    fn dedented(&self) -> Option<String> {
        let first = self.lines.first()?;
        let rest = first.get(self.key_col()..)?;
        if rest.trim().is_empty() || rest.starts_with(['{', '[', '-', '#', '&', '*', '!', '|', '>']) {
            return None;
        }
        let mut out = vec![rest.to_string()];
        for l in &self.lines[1..] {
            let indent = l.len() - l.trim_start().len();
            if l.trim().is_empty() {
                out.push(String::new());
            } else if indent >= self.key_col() {
                out.push(l[self.key_col()..].to_string());
            } else if l.trim_start().starts_with('#') {
                out.push(l.trim_start().to_string());
            } else {
                return None;
            }
        }
        Some(out.join("\n"))
    }

    /// The entry's `name:`, read as YAML.
    fn name(&self) -> Option<String> {
        let text: Vec<&str> = self.lines.iter().map(|l| if indent_of(l) >= self.dash { &l[self.dash..] } else { l.trim_start() }).collect();
        let v: serde_yaml::Value = serde_yaml::from_str(&text.join("\n")).ok()?;
        v.as_sequence()?.first()?.get("name")?.as_str().map(String::from)
    }
}

fn indent_of(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

fn is_comment_or_blank(l: &str) -> bool {
    let t = l.trim();
    t.is_empty() || t.starts_with('#')
}

/// Every item of the block list `featureTree:` in the frontmatter of `content`.
fn feature_tree_items(content: &str) -> Result<Vec<EntryText>, String> {
    let (Some(yaml), _) = crate::frontmatter::split_frontmatter(content) else {
        return Err("it has no YAML frontmatter".to_string());
    };
    let base = yaml.as_ptr() as usize - content.as_ptr() as usize;
    // (byte offset in content, line)
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut off = base;
    for l in yaml.split('\n') {
        lines.push((off, l.strip_suffix('\r').unwrap_or(l)));
        off += l.len() + 1;
    }
    let Some(k) = lines.iter().position(|(_, l)| l.strip_prefix("featureTree:").is_some_and(|r| r.trim().is_empty() || r.trim_start().starts_with('#'))) else {
        return Err("its `featureTree:` is not a block list".to_string());
    };
    let mut items: Vec<(usize, usize)> = Vec::new(); // (first line, end line exclusive)
    let mut dash: Option<usize> = None;
    let mut i = k + 1;
    while i < lines.len() {
        let l = lines[i].1;
        if is_comment_or_blank(l) {
            i += 1;
            continue;
        }
        let ind = indent_of(l);
        let d = *dash.get_or_insert(ind);
        let starts_item = ind == d && l[ind..].starts_with('-');
        if ind < d || (ind == d && !starts_item) {
            break;
        }
        if starts_item {
            if let Some(last) = items.last_mut() {
                last.1 = i;
            }
            items.push((i, i + 1));
        }
        i += 1;
    }
    if let Some(last) = items.last_mut() {
        last.1 = i;
    }
    let dash = dash.unwrap_or(0);
    Ok(items
        .into_iter()
        .map(|(a, mut b)| {
            // Trailing blank and comment lines stay outside the entry.
            while b > a + 1 && is_comment_or_blank(lines[b - 1].1) {
                b -= 1;
            }
            let first = lines[a].1;
            let gap = first[dash + 1..].len() - first[dash + 1..].trim_start().len();
            EntryText {
                start: lines[a].0,
                end: lines[b - 1].0 + lines[b - 1].1.len(),
                lines: lines[a..b].iter().map(|(_, l)| l.to_string()).collect(),
                dash,
                gap: gap.max(1),
            }
        })
        .collect())
}

fn find_item(content: &str, entry: &str) -> Result<EntryText, String> {
    feature_tree_items(content)?
        .into_iter()
        .find(|it| it.name().as_deref() == Some(entry))
        .ok_or_else(|| format!("no `featureTree:` entry has `name: {entry}`"))
}

/// The `featureTree:` entry `entry` (its dotted `name:`) of the sheet text `content`, as a
/// stand-alone document (`---\n<the entry's keys at column 0>\n---\n`) that the ordinary
/// frontmatter writers can edit. `Err` when the entry is missing or is not a block mapping.
pub fn feature_entry_document(content: &str, entry: &str) -> Result<String, String> {
    let item = find_item(content, entry)?;
    let yaml = item
        .dedented()
        .ok_or_else(|| format!("the entry `name: {entry}` is not written as a block mapping (one key per line), so it cannot be edited line by line"))?;
    Ok(format!("---\n{yaml}\n---\n"))
}

/// Edit the `featureTree:` entry `entry` of the sheet text `content` in place: `edit` gets the
/// entry as a document ([`feature_entry_document`]) and returns it changed; only the entry's own
/// lines of the sheet are replaced. A document with a body is refused (an entry has none).
pub fn edit_feature_entry(content: &str, entry: &str, edit: impl FnOnce(&str) -> Result<String, String>) -> Result<String, String> {
    let item = find_item(content, entry)?;
    let doc = feature_entry_document(content, entry)?;
    let new_doc = edit(&doc)?;
    let (Some(yaml), body) = crate::frontmatter::split_frontmatter(&new_doc) else {
        return Err("the edited entry has no frontmatter".to_string());
    };
    if !body.trim().is_empty() {
        return Err(format!("a `featureTree:` entry has no body; set its `doc:` key instead (entry `name: {entry}`)"));
    }
    let key_col = " ".repeat(item.key_col());
    let mut out: Vec<String> = Vec::new();
    for (n, l) in yaml.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).enumerate() {
        if n == 0 {
            out.push(format!("{}-{}{l}", " ".repeat(item.dash), " ".repeat(item.gap)));
        } else if l.trim().is_empty() {
            out.push(String::new());
        } else {
            out.push(format!("{key_col}{l}"));
        }
    }
    Ok(format!("{}{}{}", &content[..item.start], out.join("\n"), &content[item.end..]))
}

#[cfg(test)]
mod write_tests {
    use super::*;

    const SHEET: &str = "---\ntype: FeatureModel\nname: P\nfeatureTree:\n  # first\n  - name: Base\n    id: FEAT-BASE   # kept\n    tags: [a]\n  -   name: Base.X\n      groupKind: optional\n\n  - {name: Flow}\ntags: [s]\n---\n\nBody.\n";

    #[test]
    fn an_entry_reads_as_a_document_and_writes_back_byte_identical() {
        let d = feature_entry_document(SHEET, "Base").unwrap();
        assert_eq!(d, "---\nname: Base\nid: FEAT-BASE   # kept\ntags: [a]\n---\n");
        assert_eq!(edit_feature_entry(SHEET, "Base", |d| Ok(d.to_string())).unwrap(), SHEET);
        let d = feature_entry_document(SHEET, "Base.X").unwrap();
        assert_eq!(d, "---\nname: Base.X\ngroupKind: optional\n---\n");
        let out = edit_feature_entry(SHEET, "Base.X", |d| Ok(d.replace("optional", "or\nmandatory: true"))).unwrap();
        assert_eq!(out, SHEET.replace("      groupKind: optional\n", "      groupKind: or\n      mandatory: true\n"));
    }

    #[test]
    fn flow_entries_missing_entries_and_bodies_are_refused() {
        assert!(feature_entry_document(SHEET, "Flow").unwrap_err().contains("block mapping"));
        assert!(feature_entry_document(SHEET, "Nope").unwrap_err().contains("Nope"));
        assert!(edit_feature_entry(SHEET, "Base", |d| Ok(format!("{d}\nbody"))).unwrap_err().contains("no body"));
        assert!(feature_entry_document("---\nfeatureTree: []\n---\n", "Base").is_err());
    }

    #[test]
    fn a_zero_indented_list_is_found() {
        let s = "---\nfeatureTree:\n- name: A\n  x: 1\n- name: B\ntags: [t]\n---\n";
        assert_eq!(feature_entry_document(s, "B").unwrap(), "---\nname: B\n---\n");
        assert_eq!(edit_feature_entry(s, "A", |d| Ok(d.replace("x: 1", "x: 2"))).unwrap(), s.replace("x: 1", "x: 2"));
    }
}
