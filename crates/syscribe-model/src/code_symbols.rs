//! Code-symbol entries of `implementedBy:` (GH #564; REQ-TRS-CODESYM-001..002, spec §12.8).
//!
//! An `implementedBy:` entry may name one definition in a file as `path#symbol`. This module
//!
//! - checks that the symbol is defined in the file, with the `[matchers]` function patterns that
//!   `W009` uses (`W089`; no generic text fallback, so a file whose extension no matcher covers is
//!   not judged), and
//! - extends suspect-link detection (`ADR-SYS-SUSLINK-001`) to the symbol: the element's
//!   `traceBaselines:` (or, for an element without a file of its own, its anchor's
//!   `elementBaselines:`, [`crate::fileless`]) may hold the entry, as written, mapped to `blake3:<hex>` of the symbol's
//!   source text ([`crate::matchers::MatcherConfig::symbol_extent`]); a different current hash is
//!   suspect (`W090`).
//!
//! Remote URIs and package-registry references are never judged; a missing file is `W023`'s.

use std::path::Path;

use crate::config::{SourceLocation, ValidateConfig};
use crate::element::{ElementType, RawElement};
use crate::matchers::MatcherConfig;
use crate::suspect::{LinkState, SuspectLink};

/// The `(path, symbol)` of a local `path#symbol` entry, split at the last `#`. `None` for an entry
/// with no symbol, an empty part, or a remote URI / package-registry reference (whose `#` is a
/// URI fragment or a path inside the package).
pub fn split(entry: &str) -> Option<(&str, &str)> {
    let e = entry.trim();
    if crate::config::is_external_source_ref(e) {
        return None;
    }
    let (path, symbol) = e.rsplit_once('#')?;
    (!path.is_empty() && !symbol.is_empty()).then_some((path, symbol))
}

/// The path part of an `implementedBy:` entry: the entry without its `#symbol`, when it is a local
/// `path#symbol` entry; otherwise the entry itself. What `W023` checks on disk.
pub fn path_part(entry: &str) -> &str {
    split(entry).map_or(entry, |(p, _)| p)
}

/// The element types `implementedBy:` is checked on (as for `W023`).
pub fn is_arch(e: &RawElement) -> bool {
    matches!(
        e.frontmatter.element_type,
        Some(ElementType::Part | ElementType::PartDef | ElementType::Interface | ElementType::InterfaceDef)
    )
}

/// What a `path#symbol` entry resolves to today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// Not judged: remote, missing or unreadable file, or no matcher for its extension.
    NotJudged,
    /// The file was searched and does not define the symbol.
    Missing,
    /// The symbol's current hash, `blake3:<hex>` of its source text.
    Found(String),
}

/// Resolve one entry against the file it names.
pub fn lookup(config: &ValidateConfig, entry: &str) -> Lookup {
    let Some((path, symbol)) = split(entry) else { return Lookup::NotJudged };
    let SourceLocation::Local(p) = config.classify_source(path) else { return Lookup::NotJudged };
    if !p.is_file() {
        return Lookup::NotJudged;
    }
    match config.matchers.symbol_extent(&p, symbol) {
        None => Lookup::NotJudged,
        Some(None) => Lookup::Missing,
        Some(Some(text)) => Lookup::Found(format!("blake3:{}", blake3::hash(text.as_bytes()).to_hex())),
    }
}

/// The configuration the code-symbol functions need when no full [`ValidateConfig`] is at hand
/// (the `suspect` command, MCP, LSP): the model and repository roots and the `[matchers]` table.
pub fn path_config(model_root: &Path) -> ValidateConfig {
    let (matchers, _warn) = MatcherConfig::load_from_model_root(model_root);
    ValidateConfig { matchers, ..ValidateConfig::paths_only(model_root) }
}

/// `W089` (REQ-TRS-CODESYM-001): `(file, message)` for every `path#symbol` entry of a non-`draft`
/// `Part`/`PartDef`/`Interface`/`InterfaceDef` whose file exists and has a matcher, but does not
/// define the symbol.
pub fn missing(elements: &[RawElement], config: &ValidateConfig) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in elements.iter().filter(|e| is_arch(e) && e.frontmatter.status.as_deref() != Some("draft")) {
        for entry in e.frontmatter.implemented_by.iter().flatten() {
            if lookup(config, entry) == Lookup::Missing {
                let (path, symbol) = split(entry).unwrap_or((entry, ""));
                out.push((
                    e.file_path.clone(),
                    format!("implementedBy '{entry}': no definition of `{symbol}` found in '{path}' by the [matchers] patterns for its language"),
                ));
            }
        }
    }
    out
}

/// The code-symbol half of the suspect scan (REQ-TRS-CODESYM-002): one [`SuspectLink`] (kind
/// `implementedBy`, target the entry as written) per `path#symbol` entry that is baselined or can
/// be. An entry that is not judged or no longer found is `Unresolved` when baselined (never `W090`:
/// `W023`/`W089` own it) and left out when not.
pub fn scan(elements: &[RawElement], config: &ValidateConfig) -> Vec<SuspectLink> {
    let mut out = Vec::new();
    // An element without a file of its own keeps its baselines on its anchor (GH #573).
    let anchors = crate::fileless::anchors(elements);
    for e in elements {
        let fm = &e.frontmatter;
        if !fm.implemented_by.iter().flatten().any(|x| split(x).is_some()) {
            continue;
        }
        let baselines = anchors.stored_baselines(elements, e);
        let mut seen = std::collections::HashSet::new();
        for entry in fm.implemented_by.iter().flatten() {
            if split(entry).is_none() || !seen.insert(entry.as_str()) {
                continue;
            }
            let stored = baselines.get(entry).cloned();
            let (current, state) = match lookup(config, entry) {
                Lookup::Found(h) => {
                    let state = match &stored {
                        None => LinkState::Unbaselined,
                        Some(s) if *s == h => LinkState::Ok,
                        Some(_) => LinkState::Suspect,
                    };
                    (Some(h), state)
                }
                _ if stored.is_some() => (None, LinkState::Unresolved),
                _ => continue,
            };
            out.push(SuspectLink {
                source_qname: e.qualified_name.clone(),
                source_id: fm.id.clone(),
                source_file: e.file_path.clone(),
                kind: "implementedBy",
                target_ref: entry.clone(),
                stored,
                current,
                state,
            });
        }
    }
    out
}

/// True when `link` is a code-symbol link of [`scan`].
pub fn is_code_link(link: &SuspectLink) -> bool {
    link.kind == "implementedBy" && split(&link.target_ref).is_some()
}
