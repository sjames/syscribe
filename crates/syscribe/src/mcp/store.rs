//! The in-memory model store shared by every MCP tool. Mirrors the server's
//! `ModelStore` blueprint but is owned by the `syscribe mcp` subcommand.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use petgraph::graph::NodeIndex;
use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::graph::{build_graph, ModelGraph};
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::{validate_with_config, ValidationResult};
use syscribe_model::walker::walk_model;

use super::watch::{fingerprint, WatchInputs};

/// Parsed model + derived indices, rebuilt after every successful write.
pub struct McpStore {
    pub elements: Vec<RawElement>,
    pub graph: ModelGraph,
    pub node_idx: HashMap<String, NodeIndex>,
    pub resolver: Resolver,
    pub config: ValidateConfig,
    pub model_root: PathBuf,
    /// What the file watcher covers for this store (model root, peer roots,
    /// opaque package dirs) — REQ-TRS-MCP-048.
    pub inputs: WatchInputs,
    /// Fingerprint of `inputs` taken no later than the walk that built this
    /// store: a watcher reloads only when the on-disk fingerprint differs.
    pub fingerprint: u64,
    /// The live model's validation findings as a guarded write compares them, kept
    /// between writes: computing them means validating the whole model, and a write
    /// that commits already has the new model's (its candidate's). `None` until the
    /// first write, and after any reload from disk.
    pub baseline: Option<syscribe_model::mutate::Baseline>,
    /// The full validation of this model, computed on first use and kept until the model changes (GH #583):
    /// the read tools and the first write's baseline share it instead of each validating the whole model.
    validation: OnceLock<Arc<ValidationResult>>,
}

/// A model of at least this many elements is dropped from memory while a guarded
/// write builds its candidate and while it reloads, so one model is held, not two
/// (`REQ-TRS-MCP-MEM-000`). Smaller models keep the live copy: it is cheap, and it
/// avoids a rebuild after a dry run.
pub const RELEASE_ABOVE: usize = 3000;

impl McpStore {
    /// Walk `model_root`, build the graph + resolver, and load the validation config.
    pub fn load(model_root: &Path) -> anyhow::Result<Self> {
        let initial = WatchInputs { roots: vec![model_root.to_path_buf()], opaque_dirs: Vec::new() };
        Self::load_with(model_root, Some(&initial))
    }

    /// [`Self::load`], fingerprinting the inputs `prev` (those of the store being
    /// replaced) *before* the walk, so an edit racing the walk is never masked:
    /// the recorded fingerprint can only be older than what the walk read. If
    /// the fresh store's inputs differ (a new peer repo or opaque package), they
    /// are fingerprinted again after the walk.
    pub fn load_with(model_root: &Path, prev: Option<&WatchInputs>) -> anyhow::Result<Self> {
        let pre = prev.map(|p| (p.clone(), fingerprint(p)));
        let elements = walk_model(model_root)?;
        Ok(Self::from_elements(model_root, elements, pre))
    }

    /// The store of `elements`, a walk of `model_root` as it is on disk: everything but the walk of a load.
    /// `pre` is the inputs and fingerprint taken no later than the walk (see [`Self::load_with`]).
    fn from_elements(model_root: &Path, elements: Vec<RawElement>, pre: Option<(WatchInputs, u64)>) -> Self {
        // ADR-SYS-OVERLAY-001 point 6: base files of `importedFrom:` packages are read-only (no-op without one).
        syscribe_model::overlay::install_guard(model_root, &elements);
        // Load the config first: it installs the model's `[linkTypes]` vocabulary,
        // which `build_graph` reads for user-defined edges (REQ-TRS-LINKTYPE-009).
        let mut config = ValidateConfig::with_model_root(model_root);
        let (graph, node_idx) = build_graph(&elements);
        let resolver = Resolver::new(&elements);
        // Load any ingested test verdicts so coverage/evidence tools reflect them
        // (and pick up a sidecar written by ingest_results after a store rebuild).
        config.results = syscribe_model::results::ResultsData::load_sidecar(model_root);
        // ADR-SYS-REPO-001 / REQ-TRS-REPO-008: the `repoImports:` mounts, so a read tool
        // resolves a mount-path reference to a peer element. A no-op without `[repos]`.
        syscribe_model::peer_view::install_mounts(&mut config, &elements);
        let inputs = WatchInputs::derive(model_root, &elements, &config);
        let fingerprint = match pre {
            Some((p, fp)) if p == inputs => fp,
            _ => fingerprint(&inputs),
        };
        Self {
            elements,
            graph,
            node_idx,
            resolver,
            config,
            model_root: model_root.to_path_buf(),
            inputs,
            fingerprint,
            baseline: None,
            validation: OnceLock::new(),
        }
    }

    /// Take `elements` (the model a committed guarded write spliced: equal to a walk of the model root as the
    /// write left it) as the model, without walking it again (GH #583). `fingerprint` is the inputs' fingerprint
    /// read after the commit. The baseline is dropped, as by a reload: the caller sets the candidate's.
    pub fn adopt(&mut self, elements: Vec<RawElement>, fingerprint: u64) {
        let pre = Some((self.inputs.clone(), fingerprint));
        *self = Self::from_elements(&self.model_root.clone(), elements, pre);
        super::memory::release_free_memory();
    }

    /// The full validation of the model (`validate_with_config` over the elements and configuration),
    /// computed once per model.
    pub fn validation(&self) -> Arc<ValidationResult> {
        self.validation.get_or_init(|| Arc::new(validate_with_config(&self.elements, &self.config))).clone()
    }

    /// The guarded write's baseline: the kept one, else from [`Self::validation`].
    pub fn take_baseline(&mut self) -> syscribe_model::mutate::Baseline {
        match self.baseline.take() {
            Some(b) => b,
            None => syscribe_model::mutate::baseline_from_findings(&self.model_root, &self.elements, &self.config, &self.validation().findings),
        }
    }

    /// Forget the memoized validation: the elements were taken out (a guarded write holds them).
    pub fn forget_validation(&mut self) {
        self.validation = OnceLock::new();
    }

    /// Re-read the model from disk, replacing all derived state in place.
    pub fn reload(&mut self) -> anyhow::Result<()> {
        // A large model is let go first so the replacement is the only one in memory.
        // If the load then fails the store is left empty; the watcher's fingerprint
        // still differs from disk, so it tries again.
        if self.elements.len() >= RELEASE_ABOVE {
            self.release_model();
        }
        let fresh = Self::load_with(&self.model_root, Some(&self.inputs))?;
        *self = fresh;
        super::memory::release_free_memory();
        Ok(())
    }

    /// Drop the in-memory model (elements, graph, resolver), keeping the configuration
    /// and the watch state, and hand the memory back to the operating system.
    pub fn release_model(&mut self) {
        self.elements = Vec::new();
        self.validation = OnceLock::new();
        let (graph, node_idx) = build_graph(&self.elements);
        self.graph = graph;
        self.node_idx = node_idx;
        self.resolver = Resolver::new(&self.elements);
        super::memory::release_free_memory();
    }
}
