//! Cross-tier feature constraints (`ADR-SYS-HPLE-002` decision 5, `REQ-TRS-HPLE-006`).
//!
//! An upper tier's `FeatureDef` may name, in `requires:`/`excludes:` (and so in a
//! `crossTreeConstraints:` entry, which the walker folds into them), a `FeatureDef` of a lower tier
//! reachable through `subConfigurations:` at any depth — by its peer-native qualified name, its
//! `FEAT-*` id or a `repoImports:` mount path. Such a target is judged, for each `Configuration`
//! that selects the constrained feature, against the effective selections of every
//! `Configuration` of its consolidated subtree: a `requires:` is met when at least one of them
//! selects the target (else `E219`), an `excludes:` is violated when any does (`E220`). A
//! `Configuration` with no `subConfigurations:` selects no lower-tier feature.
//!
//! [`CrossTier`] is built once per model from the loaded `[repos]` peers; the feature-model checks
//! take it so a resolved lower-tier target is neither `E212` nor judged against the local
//! selection. Only the consolidating model builds one: a lower tier names nothing above it, so its
//! own validation never sees these findings. [`CrossTier::export_findings`] is `E524` for a target
//! the lower tier's `exports:` does not offer.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use crate::config::{PeerModel, ValidateConfig};
use crate::element::{ElementType, RawElement};
use crate::validator::{Finding, Severity};

/// A lower-tier model reached through `subConfigurations:` (or configured under `[repos]`).
struct Tier {
    /// The model root, canonicalised: one tier however many paths reach it.
    root: PathBuf,
    alias: String,
    model: Arc<PeerModel>,
    exports: crate::exports::Exports,
}

/// A lower-tier `Configuration` in a consolidated subtree.
#[derive(Debug, Clone)]
struct Consolidated {
    tier: usize,
    /// `CONF-PACK-NMC (in repo 'battery')`.
    label: String,
    /// The lower-tier features its effective (closed) selection selects, qualified names.
    selected: HashSet<String>,
}

/// A lower-tier `FeatureDef` an upper-tier constraint names.
#[derive(Debug, Clone)]
struct Target {
    tier: usize,
    qname: String,
}

/// The lower tiers a model consolidates, and the cross-tier targets of its feature constraints.
#[derive(Default)]
pub struct CrossTier {
    tiers: Vec<Tier>,
    /// A constraint target (canonicalised by the local `FEAT-*` alias) → the lower-tier feature.
    targets: HashMap<String, Target>,
    /// A local Configuration's qualified name → its consolidated lower-tier Configurations.
    subtrees: HashMap<String, Vec<Consolidated>>,
}

/// One cross-tier rule a Configuration breaks.
#[derive(Debug, Clone, PartialEq)]
pub struct CrossViolation {
    pub code: &'static str,
    pub message: String,
    /// `'<feature>' requires '<target>'`, the constraint as `feature-check --deep` labels it.
    pub label: String,
}

fn canonical(p: &std::path::Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn is_cfg(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::Configuration)
}

fn local_targets(elements: &[RawElement]) -> Vec<(String, String)> {
    // (feature qname, canonical target) for every requires:/excludes: entry of every FeatureDef.
    let alias = crate::variability::feature_id_to_qname(elements);
    let mut out = Vec::new();
    for fd in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)) {
        let req = fd.frontmatter.requires.iter().flatten().filter_map(|v| v.as_str().map(str::to_string));
        let exc = fd.frontmatter.excludes.iter().flatten().cloned();
        for r in req.chain(exc) {
            out.push((fd.qualified_name.clone(), crate::variability::canon_feature_ref(&r, &alias)));
        }
    }
    out
}

impl CrossTier {
    /// Nothing is cross-tier: every target is judged locally.
    pub fn none() -> Self {
        Self::default()
    }

    /// Build the cross-tier view of `elements` from the peers `config` loads. Empty (and cheap)
    /// when no `[repos]` is configured or no constraint names a non-local feature.
    pub fn build(elements: &[RawElement], config: &ValidateConfig) -> Self {
        let mut ct = Self::default();
        if !config.has_repos() {
            return ct;
        }
        let local: HashSet<&str> = elements
            .iter()
            .filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef))
            .map(|e| e.qualified_name.as_str())
            .collect();
        let wanted: BTreeSet<String> = local_targets(elements).into_iter().map(|(_, t)| t).filter(|t| !local.contains(t.as_str())).collect();
        if wanted.is_empty() {
            return ct;
        }
        let config = crate::validator::with_repo_mounts(elements, config);
        let resolver = crate::resolver::Resolver::new(elements);
        let mut peer_configs: HashMap<PathBuf, ValidateConfig> = HashMap::new();
        for repo in config.repos.iter().filter(|r| r.exists) {
            ct.tier_of(repo);
        }
        for cfg in elements.iter().filter(|e| is_cfg(e)) {
            let mut list = Vec::new();
            let mut visiting = HashSet::new();
            ct.walk(elements, &resolver, cfg, &config, 0, &mut visiting, &mut peer_configs, &mut list);
            ct.subtrees.insert(cfg.qualified_name.clone(), list);
        }
        for w in wanted {
            if let Some(t) = ct.resolve(&config, &w) {
                ct.targets.insert(w, t);
            }
        }
        ct
    }

    fn tier_of(&mut self, repo: &crate::config::LoadedRepo) -> usize {
        let root = canonical(&repo.model_root);
        if let Some(i) = self.tiers.iter().position(|t| t.root == root) {
            return i;
        }
        self.tiers.push(Tier { root, alias: repo.alias.clone(), model: repo.model.clone(), exports: crate::exports::Exports::read(&repo.model.elements) });
        self.tiers.len() - 1
    }

    /// Collect the lower-tier Configurations `cfg` consolidates, at any depth (local hops
    /// included), mirroring `collect_reachable_feature_params`.
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        elements: &[RawElement],
        resolver: &crate::resolver::Resolver,
        cfg: &RawElement,
        config: &ValidateConfig,
        depth: u32,
        visiting: &mut HashSet<String>,
        peer_configs: &mut HashMap<PathBuf, ValidateConfig>,
        out: &mut Vec<Consolidated>,
    ) {
        if depth > crate::validator::HPLE_MAX_DEPTH {
            return;
        }
        let Some(entries) = &cfg.frontmatter.sub_configurations else { return };
        for raw in entries {
            let sc = raw.trim();
            if sc.is_empty() {
                continue;
            }
            if let Some(target) = resolver.resolve_ref(elements, sc) {
                if !is_cfg(target) {
                    continue;
                }
                let key = format!("local:{}", target.qualified_name);
                if visiting.insert(key.clone()) {
                    self.walk(elements, resolver, target, config, depth + 1, visiting, peer_configs, out);
                    visiting.remove(&key);
                }
                continue;
            }
            let Some((repo, native)) = crate::validator::sub_configuration_peer(config, sc) else { continue };
            let model = repo.model.clone();
            let peer_elements = model.elements.as_slice();
            let Some(idx) = model.resolver.resolve_ref(peer_elements, &native).and_then(|t| peer_elements.iter().position(|e| std::ptr::eq(e, t))) else {
                continue;
            };
            let target = &peer_elements[idx];
            if !is_cfg(target) {
                continue;
            }
            let key = format!("{}::{}", repo.model_root.display(), target.qualified_name);
            if !visiting.insert(key.clone()) {
                continue;
            }
            let tier = self.tier_of(repo);
            let ctx = crate::staging::StageContext::new(peer_elements);
            let selected = ctx.closed_selection(idx).into_iter().filter(|(_, on)| *on).map(|(q, _)| q).collect();
            out.push(Consolidated { tier, label: crate::validator::config_label(target, Some(&repo.alias)), selected });
            // The next tier down, through this peer's own `[repos]` (never the caller's).
            let root = repo.model_root.clone();
            if !peer_configs.contains_key(&root) {
                let saved = crate::link_types::active();
                let pc = ValidateConfig::with_model_root(root.clone());
                crate::link_types::install(&saved);
                let pc = crate::validator::with_repo_mounts(peer_elements, &pc).into_owned();
                for r in pc.repos.iter().filter(|r| r.exists) {
                    self.tier_of(r);
                }
                peer_configs.insert(root.clone(), pc);
            }
            let pc = peer_configs.get(&root).cloned().expect("inserted above");
            self.walk(peer_elements, &model.resolver, target, &pc, depth + 1, visiting, peer_configs, out);
            visiting.remove(&key);
        }
    }

    /// The lower-tier `FeatureDef` a target names: a mount path, else a qualified name or `FEAT-*`
    /// id of a loaded tier (the first, in load order).
    fn resolve(&self, config: &ValidateConfig, r: &str) -> Option<Target> {
        let is_feature = |e: &RawElement| e.frontmatter.element_type == Some(ElementType::FeatureDef);
        if let Some((repo, native)) = config.unmount(r) {
            let root = canonical(&repo.model_root);
            let tier = self.tiers.iter().position(|t| t.root == root)?;
            return self.tiers[tier].model.elements.iter().find(|e| is_feature(e) && e.qualified_name == native).map(|e| Target { tier, qname: e.qualified_name.clone() });
        }
        self.tiers.iter().enumerate().find_map(|(tier, t)| {
            t.model
                .elements
                .iter()
                .find(|e| is_feature(e) && (e.qualified_name == r || e.frontmatter.id.as_deref() == Some(r)))
                .map(|e| Target { tier, qname: e.qualified_name.clone() })
        })
    }

    /// Whether `target` (canonicalised by the local alias) names a lower-tier `FeatureDef`.
    pub fn resolves(&self, target: &str) -> bool {
        self.targets.contains_key(target)
    }

    /// Whether any target is cross-tier.
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// Every local `requires:`/`excludes:` entry that names a lower-tier feature, as `'<feature>' requires
    /// '<target>'`, sorted (`sample` needs `--base` for such a model, `ADR-SYS-SAMPLE-001` decision 6).
    pub fn constraint_labels(&self, elements: &[RawElement]) -> Vec<String> {
        if self.targets.is_empty() {
            return Vec::new();
        }
        let alias = crate::variability::feature_id_to_qname(elements);
        let canon = |r: &str| crate::variability::canon_feature_ref(r, &alias);
        let mut out = BTreeSet::new();
        for fd in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)) {
            for r in fd.frontmatter.requires.iter().flatten().filter_map(|v| v.as_str()) {
                if self.targets.contains_key(&canon(r)) {
                    out.insert(format!("'{}' requires '{r}'", fd.qualified_name));
                }
            }
            for x in fd.frontmatter.excludes.iter().flatten() {
                if self.targets.contains_key(&canon(x)) {
                    out.insert(format!("'{}' excludes '{x}'", fd.qualified_name));
                }
            }
        }
        out.into_iter().collect()
    }

    /// The local features the consolidated subtree of Configuration `cfg_qname` rules out: selecting one would break
    /// a cross-tier `requires:` (no lower-tier Configuration selects the target) or `excludes:` (one does). The
    /// subtree's selections are fixed facts, as in `feature-check --deep`. Sorted.
    pub fn forced_off(&self, elements: &[RawElement], cfg_qname: &str) -> Vec<String> {
        if self.targets.is_empty() {
            return Vec::new();
        }
        let subtree = self.subtrees.get(cfg_qname).map(Vec::as_slice).unwrap_or(&[]);
        let selected = |t: &Target| subtree.iter().any(|c| c.tier == t.tier && c.selected.contains(&t.qname));
        let alias = crate::variability::feature_id_to_qname(elements);
        let canon = |r: &str| crate::variability::canon_feature_ref(r, &alias);
        let mut out = BTreeSet::new();
        for fd in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)) {
            let broken_requires = fd.frontmatter.requires.iter().flatten().filter_map(|v| v.as_str()).any(|r| self.targets.get(&canon(r)).is_some_and(|t| !selected(t)));
            let broken_excludes = fd.frontmatter.excludes.iter().flatten().any(|x| self.targets.get(&canon(x)).is_some_and(selected));
            if broken_requires || broken_excludes {
                out.insert(fd.qualified_name.clone());
            }
        }
        out.into_iter().collect()
    }

    /// The cross-tier rules Configuration `elements[i]` breaks, judged on its closed effective
    /// selection (a feature it leaves open is not judged).
    pub fn violations(&self, elements: &[RawElement], i: usize) -> Vec<CrossViolation> {
        let mut out = Vec::new();
        if self.targets.is_empty() {
            return out;
        }
        let cfg = &elements[i];
        if cfg.frontmatter.feature_selections().is_empty() {
            return out;
        }
        let ctx = crate::staging::StageContext::new(elements);
        let sel = ctx.closed_selection(i);
        let subtree = self.subtrees.get(&cfg.qualified_name).map(Vec::as_slice).unwrap_or(&[]);
        let judged = if subtree.is_empty() {
            "it consolidates no lower-tier Configuration".to_string()
        } else {
            format!("judged: {}", subtree.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(", "))
        };
        let alias = crate::variability::feature_id_to_qname(elements);
        for fd in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)) {
            let q = fd.qualified_name.as_str();
            if sel.get(q) != Some(&true) {
                continue;
            }
            let canon = |r: &str| crate::variability::canon_feature_ref(r, &alias);
            let selecting = |t: &Target| -> Vec<&str> {
                subtree.iter().filter(|c| c.tier == t.tier && c.selected.contains(&t.qname)).map(|c| c.label.as_str()).collect()
            };
            for r in fd.frontmatter.requires.iter().flatten().filter_map(|v| v.as_str()) {
                let r = canon(r);
                let Some(t) = self.targets.get(&r) else { continue };
                if selecting(t).is_empty() {
                    out.push(CrossViolation {
                        code: "E219",
                        message: format!(
                            "feature '{q}' is selected but its required lower-tier feature '{r}' ('{}' in repo '{}') is selected by no consolidated Configuration ({judged})",
                            t.qname, self.tiers[t.tier].alias
                        ),
                        label: format!("'{q}' requires '{r}' (selected by no consolidated Configuration)"),
                    });
                }
            }
            for x in fd.frontmatter.excludes.iter().flatten() {
                let x = canon(x);
                let Some(t) = self.targets.get(&x) else { continue };
                let by = selecting(t);
                if !by.is_empty() {
                    out.push(CrossViolation {
                        code: "E220",
                        message: format!(
                            "feature '{q}' is selected but its excluded lower-tier feature '{x}' ('{}' in repo '{}') is selected by consolidated Configuration {}",
                            t.qname, self.tiers[t.tier].alias, by.join(", ")
                        ),
                        label: format!("'{q}' excludes '{x}' (selected by {})", by.join(", ")),
                    });
                }
            }
        }
        out
    }

    /// `E524`: a constraint naming a lower-tier `FeatureDef` its tier's governing `exports:` does
    /// not list (`REQ-TRS-HPLE-009`), once per (feature, target).
    pub fn export_findings(&self, elements: &[RawElement]) -> Vec<Finding> {
        let mut f = Vec::new();
        if self.targets.is_empty() {
            return f;
        }
        let mut seen = HashSet::new();
        let files: HashMap<&str, &str> = elements.iter().map(|e| (e.qualified_name.as_str(), e.file_path.as_str())).collect();
        for (feature, r) in local_targets(elements) {
            let Some(t) = self.targets.get(&r) else { continue };
            if !seen.insert((feature.clone(), r.clone())) {
                continue;
            }
            let tier = &self.tiers[t.tier];
            if let Err(d) = tier.exports.check_feature(&t.qname) {
                let pkg = if d.package.is_empty() { "the model root".to_string() } else { format!("package '{}'", d.package) };
                f.push(Finding {
                    code: "E524",
                    file: files.get(feature.as_str()).copied().unwrap_or_default().to_string(),
                    message: format!(
                        "requires/excludes entry '{r}' on '{feature}' names lower-tier feature '{}' of repo '{}', which its interface does not export — {pkg} exports: {} (ADR-SYS-HPLE-002)",
                        t.qname, tier.alias, d.listing()
                    ),
                    severity: Severity::Error,
                });
            }
        }
        f
    }
}
