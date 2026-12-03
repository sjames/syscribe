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

/// The local elements whose outbound references (built-in fields and `links:`,
/// [`crate::outbound::outbound_refs`]) resolve — local-first, then through the
/// peers — to `target`, as `(source, relationship)` pairs in model order,
/// deduplicated. Links inside the peer model are never followed.
pub fn local_referrers<'e>(
    elements: &'e [RawElement],
    resolver: &Resolver,
    vcfg: &ValidateConfig,
    target: &PeerElement<'_>,
) -> Vec<(&'e RawElement, String)> {
    let mut out: Vec<(&RawElement, String)> = Vec::new();
    for e in elements {
        for (rel, r) in crate::outbound::outbound_refs(e) {
            let hit = peer_lookup(elements, resolver, vcfg, &r).is_some_and(|pe| same(&pe, target));
            if hit && !out.iter().any(|(s, l)| std::ptr::eq(*s, e) && *l == rel) {
                out.push((e, rel));
            }
        }
    }
    out
}

/// The local elements plus one stand-in for a peer element, so a local graph
/// walk (`follow`, `context`) can start at the peer element (REQ-TRS-REPO-011).
pub struct StandInView {
    /// The local elements (the referrers' references to the peer element
    /// rewritten to [`StandInView::qname`]) followed by the stand-in.
    pub elements: Vec<RawElement>,
    /// The stand-in's qualified name, `repo:<alias>::<peer-native qname>`, which
    /// no local package can contain.
    pub qname: String,
}

fn replace_strings(v: &mut serde_yaml::Value, from: &[String], to: &str) {
    match v {
        serde_yaml::Value::String(s) if from.iter().any(|f| f == s) => *s = to.to_string(),
        serde_yaml::Value::Sequence(seq) => seq.iter_mut().for_each(|x| replace_strings(x, from, to)),
        serde_yaml::Value::Mapping(m) => m.iter_mut().for_each(|(_, x)| replace_strings(x, from, to)),
        _ => {}
    }
}

/// Build the [`StandInView`] of `pe`. The stand-in carries the peer element's
/// identity (type, `id` unless a local element has it, name, status, domain),
/// body and file, and **none** of its outbound references, so the peer element is
/// a leaf: only the local elements linking to it are reached from it.
pub fn stand_in_view(elements: &[RawElement], resolver: &Resolver, vcfg: &ValidateConfig, pe: &PeerElement<'_>) -> StandInView {
    let qname = format!("repo:{}::{}", pe.repo.alias, pe.elem.qualified_name);
    let mut out: Vec<RawElement> = elements.to_vec();
    for (i, e) in elements.iter().enumerate() {
        let refs: Vec<String> = crate::outbound::outbound_refs(e)
            .into_iter()
            .map(|(_, r)| r)
            .filter(|r| peer_lookup(elements, resolver, vcfg, r).is_some_and(|p| same(&p, pe)))
            .collect();
        if refs.is_empty() {
            continue;
        }
        if let Ok(mut v) = serde_yaml::to_value(&e.frontmatter) {
            replace_strings(&mut v, &refs, &qname);
            if let Ok(fm) = serde_yaml::from_value(v) {
                out[i].frontmatter = fm;
            }
        }
    }
    let fm = &pe.elem.frontmatter;
    let keep_id = fm.id.as_deref().is_none_or(|id| resolver.get_by_id(elements, id).is_none());
    let mut si = pe.elem.clone();
    si.qualified_name = qname.clone();
    si.frontmatter = crate::element::RawFrontmatter {
        element_type: fm.element_type.clone(),
        id: if keep_id { fm.id.clone() } else { None },
        name: fm.name.clone(),
        status: fm.status.clone(),
        req_domain: fm.req_domain.clone(),
        ..Default::default()
    };
    if fm.domain.is_some() {
        si.frontmatter.domain = fm.domain.clone();
    }
    if fm.test_level.is_some() {
        si.frontmatter.test_level = fm.test_level.clone();
    }
    si.derive_findings.clear();
    si.derived.clear();
    out.push(si);
    StandInView { elements: out, qname }
}

/// `{source, relationship}` rows for [`local_referrers`]: the "linked from" list
/// of a peer element, each `{qname, id, type, name, relationship}`.
pub fn referrers_json(elements: &[RawElement], resolver: &Resolver, vcfg: &ValidateConfig, pe: &PeerElement<'_>) -> Vec<Value> {
    local_referrers(elements, resolver, vcfg, pe)
        .into_iter()
        .map(|(e, rel)| {
            json!({
                "qname": e.qualified_name,
                "id": e.frontmatter.id,
                "type": e.frontmatter.element_type.as_ref().map(|t| match t {
                    crate::element::ElementType::Unknown => "Other",
                    t => t.name(),
                }),
                "name": e.frontmatter.name,
                "relationship": rel,
            })
        })
        .collect()
}
