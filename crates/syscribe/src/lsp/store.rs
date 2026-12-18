//! The in-memory model store backing the `syscribe lsp` server. Same shape as
//! `crate::mcp::store::McpStore` (ADR-SYS-LSP-001 consequence: this duplicates the
//! walk→graph→resolver→config blueprint a third time; extracting a shared
//! `ModelStore` into `syscribe-model` is worth doing once, but not a v1 prerequisite).

use std::path::{Path, PathBuf};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::resolver::Resolver;
use syscribe_model::walker::walk_model;

/// Parsed model + derived indices, rebuilt in full on every reload. No graph/node
/// index here (unlike `McpStore`): v1 capabilities (diagnostics, definition,
/// references, hover, workspace/symbol) only need `elements` + `resolver` +
/// `config`. Add the containment graph back if a later capability needs
/// tree/neighbor traversal.
pub struct LspStore {
    pub elements: Vec<RawElement>,
    pub resolver: Resolver,
    pub config: ValidateConfig,
    pub model_root: PathBuf,
    /// The trace edges for the hierarchy requests (GH #385), built on first use per load.
    pub trace: std::sync::OnceLock<super::trace::TraceIndex>,
    /// The incremental revalidation of unsaved buffers (GH #429), built on first use per load.
    pub revalidator: std::sync::OnceLock<syscribe_model::incremental::Revalidator>,
}

impl LspStore {
    /// Walk `model_root` and build the resolver + validation config. `model_root` is
    /// canonicalized so `RawElement::file_path` values are absolute and comparable
    /// against `file://` document URIs from the client.
    pub fn load(model_root: &Path) -> anyhow::Result<Self> {
        let model_root = model_root.canonicalize()?;
        let elements = walk_model(&model_root)?;
        // ADR-SYS-OVERLAY-001 point 6: base files of `importedFrom:` packages are read-only (no-op without one).
        syscribe_model::overlay::install_guard(&model_root, &elements);
        let resolver = Resolver::new(&elements);
        let mut config = ValidateConfig::with_model_root(&model_root);
        // ADR-SYS-REPO-001 / REQ-TRS-REPO-008: the `repoImports:` mounts, so definition and
        // hover resolve a mount-path reference to a peer element. A no-op without `[repos]`.
        syscribe_model::peer_view::install_mounts(&mut config, &elements);
        Ok(Self { elements, resolver, config, model_root, trace: std::sync::OnceLock::new(), revalidator: std::sync::OnceLock::new() })
    }

    /// The trace index of the loaded model (GH #385).
    pub fn trace(&self) -> &super::trace::TraceIndex {
        self.trace.get_or_init(|| super::trace::TraceIndex::build(self))
    }

    /// The incremental revalidation of the loaded model (GH #429).
    pub fn revalidator(&self) -> &syscribe_model::incremental::Revalidator {
        self.revalidator.get_or_init(|| syscribe_model::incremental::Revalidator::new(&self.model_root, &self.elements))
    }

    /// Re-read the model from disk, replacing all derived state in place. On error the
    /// previous state is left untouched (REQ-TRS-LSP-007): a failed reload must not
    /// clear a good store.
    pub fn reload(&mut self) -> anyhow::Result<()> {
        let fresh = Self::load(&self.model_root)?;
        *self = fresh;
        Ok(())
    }
}
