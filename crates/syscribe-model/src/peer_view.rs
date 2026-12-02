//! ADR-SYS-REPO-001 §6, REQ-TRS-REPO-004/008 — the front-end-neutral part of the
//! read-only peer view of a `[repos]` composition, shared by the CLI, the MCP
//! server, the language server and the web server.
//!
//! A peer element is read-only and lives in its own namespace: it is shown under
//! [`ValidateConfig::peer_display_name`] and always tagged with its repo
//! (`[repo <alias>]` in text, `"repo": "<alias>"` in JSON). With no `[repos]`
//! configured every helper here returns `None` / nothing, so single-repo output
//! is untouched.

use serde_json::{json, Value};

use crate::config::{PeerElement, ValidateConfig};
use crate::element::RawElement;
use crate::resolver::Resolver;

/// Install the `repoImports:` mounts of `elements` on `config` when `[repos]` is
/// configured, so a mount-path reference (`<package>::<as>::X`) resolves through
/// [`ValidateConfig::peer_element`]. A no-op without `[repos]`.
pub fn install_mounts(config: &mut ValidateConfig, elements: &[RawElement]) {
    if config.has_repos() {
        config.repo_mounts = crate::config::repo_mounts(elements, &config.repos);
    }
}

/// The peer element `key` names, when it does **not** resolve in the local model
/// (by exact qualified name, stable id or `resolve_ref`) and does resolve in a
/// peer. `None` whenever no `[repos]` is configured.
pub fn peer_lookup<'a>(
    elements: &[RawElement],
    resolver: &Resolver,
    vcfg: &'a ValidateConfig,
    key: &str,
) -> Option<PeerElement<'a>> {
    if vcfg.repos.is_empty() || key.trim().is_empty() {
        return None;
    }
    if resolver.get(elements, key).is_some()
        || resolver.get_by_id(elements, key).is_some()
        || resolver.resolve_ref(elements, key).is_some()
    {
        return None;
    }
    vcfg.peer_element(key)
}

/// Whether two peer lookups name the same peer element.
pub fn same(a: &PeerElement<'_>, b: &PeerElement<'_>) -> bool {
    a.repo.alias == b.repo.alias && a.elem.qualified_name == b.elem.qualified_name
}

/// `[repo <alias>]`.
pub fn tag(pe: &PeerElement<'_>) -> String {
    format!("[repo {}]", pe.repo.alias)
}

/// The `type:` label of a peer element (`?` when it has none).
pub fn type_name(pe: &PeerElement<'_>) -> &'static str {
    match pe.elem.frontmatter.element_type.as_ref() {
        Some(crate::element::ElementType::Unknown) => "Other",
        Some(t) => t.name(),
        None => "?",
    }
}

/// A peer element as JSON summary: shown under its display name (`qname`), with
/// its peer-native name (`peerQualifiedName`), its peer file, `"repo"` and
/// `"readOnly": true`.
pub fn summary_json(vcfg: &ValidateConfig, pe: &PeerElement<'_>) -> Value {
    let fm = &pe.elem.frontmatter;
    json!({
        "qname": vcfg.peer_display_name(pe),
        "peerQualifiedName": pe.elem.qualified_name,
        "id": fm.id,
        "type": fm.element_type.as_ref().map(|_| type_name(pe)),
        "name": fm.name,
        "status": fm.status,
        "file": pe.elem.file_path,
        "repo": pe.repo.alias,
        "readOnly": true,
    })
}

/// [`summary_json`] plus the Markdown body (`doc`) and the full frontmatter.
pub fn detail_json(vcfg: &ValidateConfig, pe: &PeerElement<'_>) -> Value {
    let mut v = summary_json(vcfg, pe);
    if let Some(obj) = v.as_object_mut() {
        obj.insert("doc".into(), Value::String(pe.elem.doc.clone()));
        obj.insert("frontmatter".into(), serde_json::to_value(&pe.elem.frontmatter).unwrap_or(Value::Null));
    }
    v
}

/// Every peer element of every loaded repo, in repo then model order.
pub fn all_peer_elements(vcfg: &ValidateConfig) -> impl Iterator<Item = PeerElement<'_>> {
    vcfg.repos.iter().flat_map(|repo| repo.model.elements.iter().map(move |elem| PeerElement { repo, elem }))
}

/// The refusal a writing command gives for a reference `r` that names a peer
/// element (ADR-SYS-REPO-001 §4: writes never touch a peer element), or `None`
/// when `r` does not resolve only in a peer (the caller keeps its own error).
pub fn read_only_refusal(elements: &[RawElement], resolver: &Resolver, vcfg: &ValidateConfig, r: &str) -> Option<String> {
    peer_lookup(elements, resolver, vcfg, r).map(|pe| {
        format!(
            "'{r}' is {} {}, a read-only element of repo `{}` ({}); change it in that repository",
            vcfg.peer_display_name(&pe),
            tag(&pe),
            pe.repo.alias,
            pe.elem.file_path
        )
    })
}
