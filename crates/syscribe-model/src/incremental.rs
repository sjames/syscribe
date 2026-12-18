//! Incremental revalidation of a loaded model under unsaved edits (GH #429,
//! `REQ-TRS-LSP-053`, `ADR-SYS-LSP-006`).
//!
//! A [`Revalidator`] is built once per load of a model. Given the open documents whose text
//! differs from their files (the *overlay*), it produces the elements a fresh walk of the edited
//! model would produce and the findings a full validation of them gives, without reading the rest
//! of the model again:
//!
//! - **Parse** is incremental: only the edited documents are parsed ([`walker::parse_document`]);
//!   their elements replace the old ones of the same file at the position the walker gives them
//!   (a new file at its walk-order position, a sheet's synthesized rows where the old rows were).
//!   The whole-model walker passes that read other elements (stereotype profiles and the
//!   `StdMetadata` library, the `derive:` pass, Configuration inheritance) run again over the
//!   result. An edit those passes cannot be redone for in place (an overlay or imported base, a
//!   §3.10 locale variant or `about:` comment, a package handed to a SysML/plugin/annotation
//!   ingestion pass, a sheet growing rows it did not have) falls back to
//!   [`walker::walk_model_with_overlay`].
//! - **Validation** is the full [`validate_with_config`] (or
//!   [`projection::validate_projected`]) over the spliced elements, the reference itself, so the
//!   findings are identical to a full validation by construction. It is linear in the model size;
//!   GH #429 removed the quadratic passes that made it slow.
//! - **Findings are memoized** per overlay content and selection, so the passes that ask again for
//!   the same state (every open document's publish, quick-fix verification, a buffer reverted to
//!   its file) do not validate again.
//!
//! The guarded write (`mutate::guarded_write_live`, GH #583) uses [`Revalidator::splice`]: the same
//! splice, by moving the loaded elements instead of copying them, with removed files, and back again
//! after a dry run or refusal.
//!
//! The lookup the splice needs (which elements a file holds) is indexed once per load instead of
//! scanned per edit.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::config::ValidateConfig;
use crate::element::RawElement;
use crate::projection::Selection;
use crate::validator::{validate_with_config, Finding};
use crate::walker::{parse_document, walk_model_with_overlay, walk_order};

/// How many overlay states keep their findings.
const MEMO_SLOTS: usize = 4;

/// The splice of one edited document, or the reason it needs a re-walk.
enum Splice {
    /// Replace `old` (indices into the base elements) with `new`.
    Replace { old: Vec<usize>, new: Vec<RawElement> },
    Walk,
}

/// Where a splice puts its elements ([`Revalidator::layout`]).
struct Layout {
    at: HashMap<usize, Vec<RawElement>>,
    keep: Vec<bool>,
}

/// The per-load index and memo of the incremental revalidation (see the module docs).
pub struct Revalidator {
    model_root: PathBuf,
    /// The indices of the elements each file holds, in element order.
    by_file: HashMap<String, Vec<usize>>,
    /// Indices of the first element of each file (its own element), in element order: the
    /// walk-ordered prefix a new file is placed in.
    mains: Vec<usize>,
    /// Directories whose `_index.md` hands its subtree to a whole-model pass (SysML, plugin or
    /// annotation ingestion) or imports it (`importedFrom:`).
    handed_over: HashSet<PathBuf>,
    /// The model attaches files to elements by identity (§3.10 locale variants and `about:`
    /// comments, overlays): an edit that changes an element's identity re-walks.
    attaches: bool,
    /// The model uses `derive:` blocks.
    derives: bool,
    /// Files on disk that the indexed state does not hold ([`Self::with_absent`]): the guarded write's reverse
    /// splice indexes a candidate from which they were removed, so re-adding one is a new file, not a folded one.
    absent: HashSet<PathBuf>,
    memo: Mutex<Vec<(u64, Arc<Vec<Finding>>)>>,
    /// The last overlay's elements.
    spliced: Mutex<Option<(u64, Arc<Vec<RawElement>>)>>,
}

/// The model with an overlay laid over it ([`Revalidator::elements`]): the loaded elements, or a
/// spliced copy shared with the revalidator's cache.
pub enum Overlaid<'a> {
    Base(&'a [RawElement]),
    Spliced(Arc<Vec<RawElement>>),
}

impl std::ops::Deref for Overlaid<'_> {
    type Target = [RawElement];
    fn deref(&self) -> &[RawElement] {
        match self {
            Overlaid::Base(b) => b,
            Overlaid::Spliced(s) => s,
        }
    }
}

impl Overlaid<'_> {
    /// The elements, owned (a copy unless this is the only reference to a spliced model).
    pub fn into_owned(self) -> Vec<RawElement> {
        match self {
            Overlaid::Base(b) => b.to_vec(),
            Overlaid::Spliced(s) => Arc::try_unwrap(s).unwrap_or_else(|s| (*s).clone()),
        }
    }
}

impl Revalidator {
    /// Index `elements`, the walk of `model_root`.
    pub fn new(model_root: &Path, elements: &[RawElement]) -> Self {
        let mut by_file: HashMap<String, Vec<usize>> = HashMap::with_capacity(elements.len());
        let mut mains = Vec::new();
        let mut in_prefix = true;
        let mut handed_over = HashSet::new();
        let mut attaches = false;
        for (i, e) in elements.iter().enumerate() {
            let list = by_file.entry(e.file_path.clone()).or_default();
            // The walker reads each file into one element, in walk order; the passes after it
            // append (sheet rows, ingested and built-in elements). The prefix ends at the first
            // element that is not a file's own.
            in_prefix = in_prefix && list.is_empty() && is_walked_file(model_root, e);
            if in_prefix {
                mains.push(i);
            }
            list.push(i);
            let fm = &e.frontmatter;
            if e.file_path.ends_with("_index.md")
                && (fm.sysml_submodel == Some(true) || fm.foreign_format.is_some() || fm.annotation_format.is_some() || e.imported.is_some())
            {
                if let Some(dir) = Path::new(&e.file_path).parent() {
                    handed_over.insert(dir.to_path_buf());
                }
            }
            attaches |= !e.locale_docs.is_empty()
                || !e.about_notes.is_empty()
                || e.imported.is_some()
                || fm.about.is_some()
                || fm.locale.is_some()
                || fm.qualified_name.is_some()
                || e.derive_findings.iter().any(|(c, _, _)| c.starts_with("E57") || c.starts_with("W57") || matches!(c.as_str(), "E026" | "E027"));
        }
        let derives = elements.iter().any(|e| e.frontmatter.derive.is_some());
        Self {
            model_root: model_root.to_path_buf(),
            by_file,
            mains,
            handed_over,
            attaches,
            derives,
            absent: HashSet::new(),
            memo: Mutex::new(Vec::new()),
            spliced: Mutex::new(None),
        }
    }

    /// Mark `paths` as absent from the indexed state although they exist on disk (see [`Self::splice`]).
    pub fn with_absent(mut self, paths: impl IntoIterator<Item = PathBuf>) -> Self {
        self.absent.extend(paths);
        self
    }

    fn in_handed_over_package(&self, path: &Path) -> bool {
        let mut dir = path.parent();
        while let Some(d) = dir {
            if !d.starts_with(&self.model_root) {
                break;
            }
            if self.handed_over.contains(d) {
                return true;
            }
            dir = d.parent();
        }
        false
    }

    /// `text` is the file's new text, `None` when the file is removed.
    fn splice_one(&self, base: &[RawElement], path: &Path, text: Option<&str>) -> Option<Splice> {
        // A removed file parses to no elements; whether it is a model file at all is asked of its old text's
        // parse, so an ignored or non-model path stays outside the splice either way.
        let doc = parse_document(&self.model_root, path, text.unwrap_or(""))?;
        let (doc_elements, needs_walk) = match text {
            Some(_) => (doc.elements, doc.needs_walk),
            None => (Vec::new(), false),
        };
        let key = path.display().to_string();
        let old: Vec<usize> = self.by_file.get(&key).cloned().unwrap_or_default();
        // A file on disk with no element of its own was folded into another one by a walker pass.
        let folded = old.is_empty() && path.exists() && !self.absent.contains(path);
        if needs_walk || folded || old.iter().any(|&i| base[i].imported.is_some()) || self.in_handed_over_package(path) {
            return Some(Splice::Walk);
        }
        // An attachment pass resolves by identity: a new element, or one whose id or type
        // changed, may gain or lose what another file attaches to it.
        if self.attaches {
            let same_identity = !old.is_empty()
                && old.len() == doc_elements.len()
                && old.iter().zip(&doc_elements).all(|(&o, n)| {
                    let o = &base[o];
                    o.qualified_name == n.qualified_name && o.frontmatter.id == n.frontmatter.id && o.frontmatter.element_type == n.frontmatter.element_type
                });
            if !same_identity {
                return Some(Splice::Walk);
            }
        }
        // A sheet's rows sit with the rows of the other sheets: in place of its old rows, so rows
        // where there were none need the walk to place them.
        if doc_elements.len() > 1 && old.len() <= 1 {
            return Some(Splice::Walk);
        }
        let mut new = doc_elements;
        // What other files attached to the element (§3.10 locale variants, `about:` comments) stays.
        for n in &mut new {
            if let Some(&o) = old.iter().find(|&&o| base[o].qualified_name == n.qualified_name) {
                n.locale_docs = base[o].locale_docs.clone();
                n.about_notes = base[o].about_notes.clone();
            }
        }
        Some(Splice::Replace { old, new })
    }

    /// The elements a walk of the model with `dirty` (path, unsaved text) in place of those files
    /// would give: `base` itself when there is no overlay. The last overlay's elements are kept, so
    /// the findings and the other requests of one pass splice once.
    pub fn elements<'a>(&self, base: &'a [RawElement], dirty: &[(PathBuf, String)]) -> Overlaid<'a> {
        if dirty.is_empty() {
            return Overlaid::Base(base);
        }
        let key = Self::memo_key(dirty, None);
        if let Some(hit) = self.spliced.lock().ok().and_then(|s| s.as_ref().filter(|(k, _)| *k == key).map(|(_, e)| e.clone())) {
            return Overlaid::Spliced(hit);
        }
        let elements = Arc::new(self.overlay(base, dirty));
        if let Ok(mut s) = self.spliced.lock() {
            *s = Some((key, elements.clone()));
        }
        Overlaid::Spliced(elements)
    }

    fn overlay(&self, base: &[RawElement], dirty: &[(PathBuf, String)]) -> Vec<RawElement> {
        let changes: Vec<(&Path, Option<&str>)> = dirty.iter().map(|(p, t)| (p.as_path(), Some(t.as_str()))).collect();
        match self.plan(base, &changes) {
            None => self.walk(base, dirty),
            // Only non-model paths: the walk would read the files unchanged.
            Some(splices) if splices.is_empty() => base.to_vec(),
            Some(splices) => {
                let layout = self.layout(base, splices);
                self.assemble(base.iter().cloned(), layout)
            }
        }
    }

    /// The splices of `changes`, or `None` when one of them needs the re-walk.
    fn plan<'p>(&self, base: &[RawElement], changes: &[(&'p Path, Option<&str>)]) -> Option<Vec<(&'p Path, Vec<usize>, Vec<RawElement>)>> {
        let mut splices = Vec::new();
        for &(path, text) in changes {
            match self.splice_one(base, path, text) {
                None => {}
                Some(Splice::Walk) => return None,
                Some(Splice::Replace { old, new }) => splices.push((path, old, new)),
            }
        }
        Some(splices)
    }

    /// Where `splices` go in `base`: the elements to insert before each base index (the base's length = at the
    /// end), and which base elements stay.
    fn layout(&self, base: &[RawElement], splices: Vec<(&Path, Vec<usize>, Vec<RawElement>)>) -> Layout {
        // Slot per base element: what to put there instead (None = keep), and insertions before
        // a base index (len = at the end of the walk-ordered prefix).
        let mut removed = vec![false; base.len()];
        let mut at: HashMap<usize, Vec<RawElement>> = HashMap::new();
        for (path, old, mut new) in splices {
            for &o in &old {
                removed[o] = true;
            }
            let rows = if new.len() > 1 { new.split_off(1) } else { Vec::new() };
            let own = new.pop();
            match old.first() {
                Some(&o) => {
                    at.entry(o).or_default().extend(own);
                    if let Some(&r) = old.get(1) {
                        at.entry(r).or_default().extend(rows);
                    }
                }
                None => {
                    // A new file: before the first file that walks after it.
                    let pos = self
                        .mains
                        .iter()
                        .copied()
                        .find(|&m| walk_order(path, Path::new(&base[m].file_path)) == std::cmp::Ordering::Less)
                        .unwrap_or_else(|| self.mains.last().map_or(0, |&m| m + 1));
                    // Several new files in one gap keep the walk's order among themselves.
                    let slot = at.entry(pos).or_default();
                    if let Some(e) = own {
                        let i = slot.iter().position(|o| walk_order(Path::new(&e.file_path), Path::new(&o.file_path)) == std::cmp::Ordering::Less);
                        slot.insert(i.unwrap_or(slot.len()), e);
                    }
                }
            }
        }
        let builtin = |e: &RawElement| e.file_path.starts_with(crate::tagged_values::BUILTIN_PREFIX);
        let keep: Vec<bool> = base.iter().enumerate().map(|(i, e)| !removed[i] && !builtin(e)).collect();
        Layout { at, keep }
    }

    /// The model `elements` (the base, in order: cloned or moved) laid out by `layout`, the walker passes rerun.
    fn assemble(&self, elements: impl Iterator<Item = RawElement>, layout: Layout) -> Vec<RawElement> {
        let Layout { mut at, keep } = layout;
        let mut out = Vec::with_capacity(keep.len() + 1);
        for (i, e) in elements.enumerate() {
            if let Some(ins) = at.remove(&i) {
                out.extend(ins);
            }
            if keep[i] {
                out.push(e);
            }
        }
        if let Some(ins) = at.remove(&keep.len()) {
            out.extend(ins);
        }
        self.finish(&mut out);
        out
    }

    /// The elements a fresh walk of the model would give with `changes` (path, new text or `None` for a removed
    /// file) made to its files, spliced into `base` (the walk this revalidator indexed) by moving its elements, so
    /// only one model is held (GH #583: the guarded write). `Err(base)`, unchanged, when a change needs the
    /// re-walk (see the module docs); a path that is not a model file is left out, so a caller whose change may
    /// matter beyond the documents (configuration, sidecars, companion files) must walk instead.
    pub fn splice(&self, base: Vec<RawElement>, changes: &[(PathBuf, Option<String>)]) -> Result<Vec<RawElement>, Vec<RawElement>> {
        let changes: Vec<(&Path, Option<&str>)> = changes.iter().map(|(p, t)| (p.as_path(), t.as_deref())).collect();
        let Some(splices) = self.plan(&base, &changes) else { return Err(base) };
        if splices.is_empty() {
            return Ok(base);
        }
        let layout = self.layout(&base, splices);
        Ok(self.assemble(base.into_iter(), layout))
    }

    /// The walker passes after parsing that read other elements, again over the spliced model.
    fn finish(&self, elements: &mut Vec<RawElement>) {
        crate::tagged_values::finish_walk(elements, &self.model_root);
        if self.derives || elements.iter().any(|e| e.frontmatter.derive.is_some()) {
            for e in elements.iter_mut() {
                e.derived.clear();
                e.derive_findings.retain(|(code, _, _)| !matches!(code.as_str(), "E504" | "E505" | "E506"));
            }
            crate::derive::derive_pass(elements);
        }
        crate::config_inherit::apply_configuration_inheritance(elements);
        for e in elements.iter_mut() {
            e.frontmatter.shrink();
        }
    }

    fn walk(&self, base: &[RawElement], dirty: &[(PathBuf, String)]) -> Vec<RawElement> {
        let map: HashMap<PathBuf, String> = dirty.iter().cloned().collect();
        walk_model_with_overlay(&self.model_root, &map).unwrap_or_else(|_| base.to_vec())
    }

    fn memo_key(dirty: &[(PathBuf, String)], selection: Option<&Selection>) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        dirty.hash(&mut h);
        selection.hash(&mut h);
        // A projection reads the Configuration its selection was resolved from (this thread's).
        selection.map(|_| crate::projection::current_config()).hash(&mut h);
        h.finish()
    }

    fn memoized(&self, key: u64, compute: impl FnOnce() -> Vec<Finding>) -> Arc<Vec<Finding>> {
        if let Some((_, f)) = self.memo.lock().ok().and_then(|m| m.iter().find(|(k, _)| *k == key).cloned()) {
            return f;
        }
        let f = Arc::new(compute());
        if let Ok(mut m) = self.memo.lock() {
            m.retain(|(k, _)| *k != key);
            m.insert(0, (key, f.clone()));
            m.truncate(MEMO_SLOTS);
        }
        f
    }

    /// The findings of the whole model with `dirty` laid over it: equal to a full validation of a
    /// fresh walk of the edited model.
    pub fn findings(&self, base: &[RawElement], config: &ValidateConfig, dirty: &[(PathBuf, String)]) -> Arc<Vec<Finding>> {
        self.memoized(Self::memo_key(dirty, None), || validate_with_config(&self.elements(base, dirty), config).findings)
    }

    /// [`Self::findings`] of the variant `selection` projects (`projection::validate_projected`).
    pub fn projected_findings(
        &self,
        base: &[RawElement],
        config: &ValidateConfig,
        dirty: &[(PathBuf, String)],
        selection: &Selection,
    ) -> Arc<Vec<Finding>> {
        self.memoized(Self::memo_key(dirty, Some(selection)), || {
            crate::projection::validate_projected(&self.elements(base, dirty), config, selection)
        })
    }
}

/// True when `e` is the element the walker read from its own `.md` file under `model_root`.
fn is_walked_file(model_root: &Path, e: &RawElement) -> bool {
    let p = Path::new(&e.file_path);
    p.extension().is_some_and(|x| x == "md")
        && p.strip_prefix(model_root).is_ok_and(|rel| crate::walker::derive_qname(rel) == e.qualified_name)
}
