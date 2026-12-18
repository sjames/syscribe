use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use petgraph::graph::NodeIndex;
use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::graph::{build_graph, ModelGraph};
use syscribe_model::mutate::{compute_baseline, guarded_write_cached, guarded_write_live, Baseline, GuardedWriteOutcome, LiveModel};
use syscribe_model::resolver::Resolver;
use syscribe_model::walker::walk_model;

pub struct ModelStore {
    pub elements: Vec<RawElement>,
    pub graph: ModelGraph,
    pub node_idx: HashMap<String, NodeIndex>,
    pub resolver: Resolver,
    /// The `<defs>…</defs>` block from `_diagram-symbols.svg`, injected into
    /// every served diagram SVG so that `<use href="#sym-*">` resolves.
    pub symbol_defs: String,
    /// Validation config carrying the model root and the `[links]` table
    /// (REQ-TRS-LINK-001/005). Used to resolve a per-element hosted source URL
    /// for the detail panel's "view source" icon; `[links]`-inert by default.
    pub config: ValidateConfig,
    /// Root directory the model was walked from. Needed by the guarded-write
    /// routes (`routes::mutate`) to drive `syscribe_model::mutate::guard::
    /// guarded_write` (candidate copy + commit both happen against real
    /// filesystem roots, not just in-memory state) and by [`ModelStore::reload`]
    /// to re-walk after a successful commit.
    pub model_root: PathBuf,
    /// The same broadcast sender `new_state` hands back separately (for
    /// `main.rs`'s watcher task and the `/ws` route's `Extension<ReloadTx>`),
    /// stashed here too so [`ModelStore::commit`] can push a reload event
    /// itself right after a successful guarded write, without every mutation
    /// handler in `routes::mutate` threading its own copy of the sender
    /// through as a separate extractor.
    pub reload_tx: ReloadTx,
    /// The live model's validation findings as a guarded write compares them, kept
    /// between writes (a commit already has the new model's) and dropped by any
    /// reload from disk. See `syscribe mcp`'s store, which does the same.
    pub baseline: Option<Baseline>,
    /// [`fingerprint`] of the model directory as last loaded. The file watcher skips a change event
    /// whose fingerprint equals it, so the server's own guarded write (which already reloaded) does
    /// not trigger a second reload, a third page refresh and a dropped baseline.
    pub fingerprint: u64,
    /// Elements at or above which a guarded write drops the live model while it builds the
    /// candidate; [`RELEASE_ABOVE`] unless a test lowers it.
    pub release_above: usize,
    /// Bumped by every [`ModelStore::reload`]: the model version the explorer cache belongs to.
    pub version: u64,
    /// The Requirements Explorer's answers for this model version (GH #362,
    /// `REQ-TRS-REQGRAPH-002`); replaced, so emptied, by every reload.
    pub req_graph_cache: std::sync::Mutex<crate::routes::req_graph::ReqGraphCache>,
}

/// A model of at least this many elements is dropped from memory while a guarded
/// write builds its candidate, so one model is held, not two (`REQ-TRS-MCP-MEM-000`).
pub const RELEASE_ABOVE: usize = 3000;

pub type SharedState = Arc<RwLock<ModelStore>>;

/// Channel used to broadcast "model reloaded" events to WebSocket clients.
/// The String payload is a JSON event (e.g. `{"event":"reload"}`).
pub type ReloadTx = broadcast::Sender<String>;

/// Extract the `<defs>…</defs>` block from `_diagram-symbols.svg` in the model
/// root. Returns an empty string if the file is absent or malformed.
///
/// Shared by the initial load in `main`, the file-watcher's reload, and
/// [`ModelStore::reload`] — the one place any of them needs to recompute the
/// symbol defs from disk.
pub fn load_symbol_defs(model_root: &Path) -> String {
    let path = model_root.join("_diagram-symbols.svg");
    let Ok(content) = std::fs::read_to_string(&path) else {
        return String::new();
    };
    if let (Some(start), Some(end)) = (content.find("<defs>"), content.find("</defs>")) {
        content[start..end + 7].to_string() // 7 = len("</defs>")
    } else {
        String::new()
    }
}

/// A cheap hash of every file under `root` (relative path, size, modification time), skipping VCS and
/// build directories. Two equal fingerprints mean nothing the model reads has changed.
pub fn fingerprint(root: &Path) -> u64 {
    fingerprint_hash(&fingerprint_entries(root))
}

/// One file as [`fingerprint`] sees it: relative path, size, modification time.
pub type FingerprintEntry = (PathBuf, u64, Option<u128>);

/// The files [`fingerprint`] hashes, in its order.
pub fn fingerprint_entries(root: &Path) -> Vec<FingerprintEntry> {
    fn visit(dir: &Path, root: &Path, out: &mut Vec<FingerprintEntry>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let name = e.file_name();
            let name = name.to_string_lossy();
            if matches!(name.as_ref(), ".git" | "target" | "node_modules") {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&p) else { continue };
            if meta.is_dir() {
                visit(&p, root, out);
            } else {
                let mtime = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos());
                out.push((p.strip_prefix(root).unwrap_or(&p).to_path_buf(), meta.len(), mtime));
            }
        }
    }
    let mut out = Vec::new();
    visit(root, root, &mut out);
    out
}

/// [`fingerprint`] of entries already read.
pub fn fingerprint_hash(entries: &[FingerprintEntry]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (p, len, mtime) in entries {
        p.hash(&mut h);
        len.hash(&mut h);
        mtime.hash(&mut h);
    }
    h.finish()
}

/// True when the files differ between `before` and `after` only at `changed` (model-root-relative paths): a
/// committed write keeps the model it spliced only if nothing else was written meanwhile (GH #583).
fn only_changed(before: &[FingerprintEntry], after: &[FingerprintEntry], changed: &[String]) -> bool {
    let index = |v: &[FingerprintEntry]| -> HashMap<PathBuf, (u64, Option<u128>)> { v.iter().map(|(p, l, m)| (p.clone(), (*l, *m))).collect() };
    let (b, a) = (index(before), index(after));
    let allowed: std::collections::HashSet<PathBuf> = changed.iter().map(PathBuf::from).collect();
    b.keys().chain(a.keys()).all(|k| b.get(k) == a.get(k) || allowed.contains(k))
}

pub fn new_state(
    elements: Vec<RawElement>,
    symbol_defs: String,
    config: ValidateConfig,
    model_root: PathBuf,
) -> (SharedState, ReloadTx) {
    // ADR-SYS-REPO-001 / REQ-TRS-REPO-008: the `repoImports:` mounts, so a mount-path
    // reference resolves to a peer element. A no-op without `[repos]`.
    let mut config = config;
    syscribe_model::peer_view::install_mounts(&mut config, &elements);
    // ADR-SYS-OVERLAY-001 point 6: base files of `importedFrom:` packages are read-only (no-op without one).
    syscribe_model::overlay::install_guard(&model_root, &elements);
    let (graph, node_idx) = build_graph(&elements);
    let resolver = Resolver::new(&elements);
    let model_root_for_fp = model_root.clone();
    let (tx, _) = broadcast::channel(64);
    let store = Arc::new(RwLock::new(ModelStore {
        elements,
        graph,
        node_idx,
        resolver,
        symbol_defs,
        config,
        model_root,
        reload_tx: tx.clone(),
        baseline: None,
        fingerprint: fingerprint(&model_root_for_fp),
        release_above: RELEASE_ABOVE,
        version: 0,
        req_graph_cache: Default::default(),
    }));
    (store, tx)
}

impl ModelStore {
    /// Re-walk `self.model_root` and refresh every derived field in place:
    /// elements, graph, resolver, symbol defs, and validation config.
    ///
    /// This is the one "rebuild the store from disk" code path — both the
    /// file-watcher's reload (`main.rs::spawn_watcher`) and every guarded-write
    /// mutation route (`routes::mutate`) call this after a successful on-disk
    /// change, so there is never a second, independently-drifting copy of the
    /// rebuild logic.
    pub fn reload(&mut self) -> anyhow::Result<()> {
        let elements = walk_model(&self.model_root)?;
        self.rebuild(elements, fingerprint(&self.model_root));
        Ok(())
    }

    /// Everything [`Self::reload`] derives from the elements, for `elements` read or spliced (GH #583: a
    /// committed guarded write keeps its spliced model); `fingerprint` is the model directory's.
    fn rebuild(&mut self, elements: Vec<RawElement>, fingerprint: u64) {
        syscribe_model::overlay::install_guard(&self.model_root, &elements);
        // Config first: it (re)installs the `[linkTypes]` vocabulary that
        // `build_graph` reads for user-defined edges (REQ-TRS-LINKTYPE-009).
        let mut config = ValidateConfig::with_model_root(&self.model_root);
        syscribe_model::peer_view::install_mounts(&mut config, &elements);
        let (graph, node_idx) = build_graph(&elements);
        let resolver = Resolver::new(&elements);
        let symbol_defs = load_symbol_defs(&self.model_root);
        self.elements = elements;
        self.graph = graph;
        self.node_idx = node_idx;
        self.resolver = resolver;
        self.symbol_defs = symbol_defs;
        self.config = config;
        self.baseline = None;
        self.fingerprint = fingerprint;
        self.version += 1;
        self.req_graph_cache = Default::default();
    }

    /// Run a guarded write against this store's model root and, on a
    /// successful commit, reload the in-memory state and broadcast a reload
    /// event to every `/ws` subscriber — the single orchestration point every
    /// mutating handler in `routes::mutate` now calls, replacing what used to
    /// be a `guarded_write(...) -> if outcome.written { self.reload() }` block
    /// duplicated verbatim in all six handlers.
    ///
    /// `apply` is invoked once against a throwaway candidate copy (to compute
    /// the validation delta) and, only on a clean commit, a second time
    /// against the real model root — see `guarded_write`'s own doc comment
    /// for the full dry-run/gate semantics.
    pub fn commit<F>(
        &mut self,
        dry_run: bool,
        gate: bool,
        allow_new_errors: bool,
        apply: F,
    ) -> GuardedWriteOutcome
    where
        F: Fn(&Path) -> Result<(), String>,
    {
        self.run_guarded(dry_run, gate, allow_new_errors, apply, None::<&dyn Fn(&[RawElement]) -> ()>, |_| true).0
    }

    /// The guarded write against this store's kept baseline. When the store is in step with the disk it is
    /// revalidated incrementally (GH #583, `guarded_write_live`): the edited files are spliced into the model,
    /// which is moved into the write (one model held), spliced back after a dry run or refusal, and kept after a
    /// commit when nothing but the write's own files changed meanwhile. Otherwise (a store out of step, an edit
    /// the splice cannot reproduce) the copy is walked, a large model dropped while it is, and the store read
    /// again afterwards. After a commit the candidate's findings are the next baseline and a reload event is
    /// broadcast.
    fn run_guarded<F, I>(
        &mut self,
        dry_run: bool,
        gate: bool,
        allow_new_errors: bool,
        apply: F,
        inspect: Option<&dyn Fn(&[RawElement]) -> I>,
        proceed: impl Fn(&Option<I>) -> bool,
    ) -> (GuardedWriteOutcome, Option<I>)
    where
        F: Fn(&Path) -> Result<(), String>,
    {
        let baseline = match self.baseline.take() {
            Some(b) => b,
            None => compute_baseline(&self.model_root, &self.elements, &self.config),
        };
        let before = fingerprint_entries(&self.model_root);
        // A store emptied by a failed reload holds no model to splice into.
        if self.elements.is_empty() || fingerprint_hash(&before) != self.fingerprint {
            return self.run_reference(baseline, dry_run, gate, allow_new_errors, apply, inspect, proceed);
        }
        let mut elements = std::mem::take(&mut self.elements);
        let lw = guarded_write_live(&self.model_root, &mut elements, self.release_above, &baseline, &self.config, dry_run, gate, allow_new_errors, apply, inspect, proceed);
        match lw.live {
            LiveModel::Unchanged => {
                // The model as it was: everything built from it still holds.
                self.elements = elements;
                self.baseline = Some(baseline);
            }
            LiveModel::Committed => {
                let after = fingerprint_entries(&self.model_root);
                if only_changed(&before, &after, &lw.changed) {
                    self.rebuild(elements, fingerprint_hash(&after));
                } else {
                    drop(elements);
                    if let Err(e) = self.reload() {
                        tracing::warn!("model reload after commit failed: {e}");
                        return (lw.outcome, lw.inspected);
                    }
                }
                self.baseline = lw.candidate;
                let _ = self.reload_tx.send(r#"{"event":"reload"}"#.to_string());
            }
            LiveModel::Reload => {
                drop(elements);
                self.req_graph_cache = Default::default();
                if let Err(e) = self.reload() {
                    tracing::warn!("rebuilding the model after a guarded write failed: {e}");
                } else if lw.outcome.written {
                    self.baseline = lw.candidate;
                    let _ = self.reload_tx.send(r#"{"event":"reload"}"#.to_string());
                }
                if !lw.outcome.written {
                    self.baseline = Some(baseline);
                }
            }
        }
        (lw.outcome, lw.inspected)
    }

    /// The reference path of [`Self::run_guarded`]: the candidate copy walked, a large model's live copy
    /// dropped while it is, the store read again after a commit (and after anything else when dropped).
    #[allow(clippy::too_many_arguments)]
    fn run_reference<F, I>(
        &mut self,
        baseline: Baseline,
        dry_run: bool,
        gate: bool,
        allow_new_errors: bool,
        apply: F,
        inspect: Option<&dyn Fn(&[RawElement]) -> I>,
        proceed: impl Fn(&Option<I>) -> bool,
    ) -> (GuardedWriteOutcome, Option<I>)
    where
        F: Fn(&Path) -> Result<(), String>,
    {
        let released = self.elements.len() >= self.release_above;
        if released {
            self.elements = Vec::new();
            self.req_graph_cache = Default::default();
            let (graph, node_idx) = build_graph(&self.elements);
            self.graph = graph;
            self.node_idx = node_idx;
            self.resolver = Resolver::new(&self.elements);
        }
        let (outcome, inspected, candidate) =
            guarded_write_cached(&self.model_root, &baseline, &self.config, dry_run, gate, allow_new_errors, apply, inspect, proceed);
        if outcome.written {
            if let Err(e) = self.reload() {
                tracing::warn!("model reload after commit failed: {e}");
            } else {
                self.baseline = candidate;
                let _ = self.reload_tx.send(r#"{"event":"reload"}"#.to_string());
            }
        } else {
            if released {
                if let Err(e) = self.reload() {
                    tracing::warn!("rebuilding the model after a refused write failed: {e}");
                }
            }
            self.baseline = Some(baseline);
        }
        (outcome, inspected)
    }

    /// [`Self::commit`] that also inspects the candidate model and lets the caller
    /// veto the commit after seeing it (`REQ-TRS-FMED-004`: the feature editor
    /// previews an edit's effect on the model's validity). `proceed` returning
    /// `false` leaves the model untouched, as a dry run does.
    #[allow(clippy::too_many_arguments)]
    pub fn commit_inspect<F, I>(
        &mut self,
        dry_run: bool,
        gate: bool,
        apply: F,
        inspect: &dyn Fn(&[RawElement]) -> I,
        proceed: impl Fn(&Option<I>) -> bool,
    ) -> (GuardedWriteOutcome, Option<I>)
    where
        F: Fn(&Path) -> Result<(), String>,
    {
        self.run_guarded(dry_run, gate, false, apply, Some(inspect), proceed)
    }
}

#[cfg(test)]
mod fingerprint_tests {
    use super::*;

    #[test]
    fn the_fingerprint_follows_the_files_and_ignores_vcs_directories() {
        let root = std::env::temp_dir().join(format!("syscribe-fp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join("A.md"), "---\ntype: Package\nname: A\n---\n").unwrap();
        let a = fingerprint(&root);
        assert_eq!(a, fingerprint(&root), "stable while nothing changes");
        std::fs::write(root.join(".git/HEAD"), "x").unwrap();
        assert_eq!(a, fingerprint(&root), "version-control files do not count");
        std::fs::write(root.join("A.md"), "---\ntype: Package\nname: Changed\n---\n").unwrap();
        assert_ne!(a, fingerprint(&root), "an edit changes it");
        std::fs::write(root.join("B.md"), "x").unwrap();
        let b = fingerprint(&root);
        std::fs::remove_file(root.join("B.md")).unwrap();
        assert_ne!(b, fingerprint(&root), "a deletion changes it");
        let _ = std::fs::remove_dir_all(&root);
    }
}
