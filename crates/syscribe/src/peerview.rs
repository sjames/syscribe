//! ADR-SYS-REPO-001 §6, REQ-TRS-REPO-004 — the read queries over peer
//! elements of a `[repos]` composition: `check-ref`, `show`, `links`, `trace`
//! and `who-verifies` with a peer element as their root, plus the helpers the
//! other commands (`find`, `list --repos`, `impact`, `n2`, `connectivity`) use
//! to recognise a reference that resolves only in a peer.
//!
//! A peer element is read-only and lives in its own namespace: it is shown under
//! [`ValidateConfig::peer_display_name`] and always tagged with its repo
//! (`[repo <alias>]` in text, `"repo": "<alias>"` in JSON). Links inside the peer
//! model are never followed; only the **local** elements that link to a peer
//! element are reported. With no `[repos]` configured every helper here returns
//! `None` / nothing, so single-repo output is untouched.

use syscribe_model::config::{PeerElement, ValidateConfig};
use syscribe_model::element::RawElement;
use syscribe_model::resolver::Resolver;

use crate::query::type_label;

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

/// The type label of a peer element (`?` when it has none).
pub fn type_of(pe: &PeerElement<'_>) -> &'static str {
    pe.elem.frontmatter.element_type.as_ref().map(type_label).unwrap_or("?")
}

/// The local elements whose outbound references (built-in fields and `links:`)
/// resolve — local-first, then through the peers — to `target`, as
/// `(source, relationship)` pairs in model order, deduplicated.
pub fn local_referrers<'e>(
    elements: &'e [RawElement],
    resolver: &Resolver,
    vcfg: &ValidateConfig,
    target: &PeerElement<'_>,
) -> Vec<(&'e RawElement, String)> {
    let mut out: Vec<(&RawElement, String)> = Vec::new();
    for e in elements {
        for (rel, r) in crate::query::outbound_refs(e) {
            let hit = peer_lookup(elements, resolver, vcfg, &r).is_some_and(|pe| same(&pe, target));
            if hit && !out.iter().any(|(s, l)| std::ptr::eq(*s, e) && *l == rel) {
                out.push((e, rel));
            }
        }
    }
    out
}

fn label_of(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

fn local_type(e: &RawElement) -> &'static str {
    e.frontmatter.element_type.as_ref().map(type_label).unwrap_or("?")
}

// ── check-ref ────────────────────────────────────────────────────────────────

/// `check-ref <peer ref>`: resolved, naming the element, its type and its repo.
pub fn check_ref(vcfg: &ValidateConfig, pe: &PeerElement<'_>) {
    println!("resolved  {} {}", vcfg.peer_display_name(pe), tag(pe));
    println!("type      {}", type_of(pe));
    println!("repo      {} (read-only)", pe.repo.alias);
    println!("peerName  {}", pe.elem.qualified_name);
    println!("file      {}", pe.elem.file_path);
}

/// `check-ref <peer element>#<item|Qn>` (GH #546): the item or question looked up
/// in the peer element's own body, read-only. Exits 1 when it does not exist.
pub fn check_item_ref(vcfg: &ValidateConfig, pe: &PeerElement<'_>, key: &str, part: &syscribe_model::req_items::Part) {
    use syscribe_model::req_items::{self as ri, Target};
    let shown = vcfg.peer_display_name(pe);
    if !ri::applies(pe.elem, part) {
        println!(
            "unresolved: '{key}' — {shown} {} is a {}; item references (`#slug`, `#5`, `item 5`) need a Requirement, question references (`#Qn`) a PlanningItem",
            tag(pe),
            type_of(pe)
        );
        std::process::exit(1);
    }
    match ri::lookup(pe.elem, part) {
        Ok(Target::Item(it)) => {
            println!("resolved  {shown}{} {}", part.suffix(), tag(pe));
            println!("type      Requirement item");
            println!("item      {}{}", it.number, it.anchor.as_deref().map(|a| format!(" {{#{a}}}")).unwrap_or_default());
            println!("text      {}", it.text.lines().next().unwrap_or("").trim());
            println!("repo      {} (read-only)", pe.repo.alias);
            println!("file      {}", pe.elem.file_path);
        }
        Ok(Target::Question(q)) => {
            println!("resolved  {shown}#{} {}", q.id, tag(pe));
            println!("type      PlanningItem question");
            println!("status    {}", q.status);
            println!("text      {}", q.text);
            if let Some(a) = &q.answer {
                println!("answer    {a}");
            }
            println!("repo      {} (read-only)", pe.repo.alias);
            println!("file      {}", pe.elem.file_path);
        }
        Err(why) => {
            println!("unresolved: '{key}' {} — {why}", tag(pe));
            std::process::exit(1);
        }
    }
}

// ── show ─────────────────────────────────────────────────────────────────────

fn yaml_cell(v: &serde_yaml::Value) -> Option<String> {
    use serde_yaml::Value;
    match v {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Sequence(seq) if seq.is_empty() => None,
        Value::Sequence(seq) if seq.iter().all(|x| !matches!(x, Value::Mapping(_) | Value::Sequence(_))) => {
            Some(seq.iter().filter_map(yaml_cell).collect::<Vec<_>>().join(", "))
        }
        Value::Mapping(m) if m.is_empty() => None,
        other => serde_json::to_string(other).ok(),
    }
}

/// `show <peer ref>`: the peer element's fields and body, with its repo and
/// peer file, marked read-only. No reverse indices (the composing model has
/// none for a peer element); the local elements linking to it are listed instead.
pub fn show(elements: &[RawElement], resolver: &Resolver, vcfg: &ValidateConfig, pe: &PeerElement<'_>) {
    let elem = pe.elem;
    println!("# {} {}", vcfg.peer_display_name(pe), tag(pe));
    println!();
    println!("| Field | Value |");
    println!("|---|---|");
    println!("| **type** | {} |", type_of(pe));
    println!("| **repo** | {} (read-only peer element) |", pe.repo.alias);
    println!("| **peerName** | {} |", elem.qualified_name);
    println!("| **file** | {} |", elem.file_path);
    if let Ok(serde_yaml::Value::Mapping(m)) = serde_yaml::to_value(&elem.frontmatter) {
        for (k, v) in &m {
            let Some(k) = k.as_str() else { continue };
            if k == "type" {
                continue;
            }
            if let Some(cell) = yaml_cell(v) {
                println!("| **{}** | {} |", k, cell.replace('|', "\\|"));
            }
        }
    }
    println!();
    let refs = local_referrers(elements, resolver, vcfg, pe);
    if !refs.is_empty() {
        println!("## Local elements linking to it");
        println!();
        println!("| Source | Relationship | Source Type |");
        println!("|---|---|---|");
        for (src, rel) in &refs {
            println!("| {} | {} | {} |", label_of(src), rel, local_type(src));
        }
        println!();
    }
    let doc = elem.doc.trim();
    if !doc.is_empty() {
        println!("## Documentation");
        println!();
        println!("{doc}");
        println!();
    }
    println!("_Read-only: this element belongs to repo `{}`; change it in that repository._", pe.repo.alias);
}

// ── links ────────────────────────────────────────────────────────────────────

/// `links <peer ref>`: the peer element's own outbound references (typed in the
/// peer's namespace, not followed further) and the local elements referencing it.
pub fn links(elements: &[RawElement], resolver: &Resolver, vcfg: &ValidateConfig, pe: &PeerElement<'_>) {
    println!("# Links: {} {}", vcfg.peer_display_name(pe), tag(pe));
    println!();
    println!("**Type:** {} | **File:** {} | **Repo:** {} (read-only)", type_of(pe), pe.elem.file_path, pe.repo.alias);
    println!();
    println!("## Outbound relationships");
    println!();
    let out = crate::query::outbound_refs(pe.elem);
    if out.is_empty() {
        println!("_(none)_");
    } else {
        println!("| Relationship | Target | Target Type |");
        println!("|---|---|---|");
        for (rel, target) in &out {
            let ttype = pe
                .repo
                .model
                .resolve_scoped(&pe.elem.qualified_name, target)
                .map(|t| format!("{} {}", local_type(t), tag(pe)))
                .unwrap_or_else(|| "(unresolved in its repo)".to_string());
            println!("| {} | {} | {} |", rel, target, ttype);
        }
    }
    println!();
    println!("## Inbound relationships (local)");
    println!();
    let refs = local_referrers(elements, resolver, vcfg, pe);
    if refs.is_empty() {
        println!("_(none)_");
    } else {
        println!("| Source | Relationship | Source Type |");
        println!("|---|---|---|");
        for (src, rel) in &refs {
            println!("| {} | {} | {} |", src.qualified_name, rel, local_type(src));
        }
    }
    println!();
}

// ── who-verifies ─────────────────────────────────────────────────────────────

/// `who-verifies <peer ref>`: the local TestCases whose `verifies:` names it.
pub fn who_verifies(elements: &[RawElement], resolver: &Resolver, vcfg: &ValidateConfig, pe: &PeerElement<'_>) {
    let fm = &pe.elem.frontmatter;
    let id = fm.id.clone().unwrap_or_else(|| vcfg.peer_display_name(pe));
    println!("# Verification: {} {}", id, tag(pe));
    println!();
    println!("**Title:** {}", fm.name.as_deref().unwrap_or("(no name)"));
    println!();
    let mut tcs: Vec<&RawElement> = local_referrers(elements, resolver, vcfg, pe)
        .into_iter()
        .filter(|(_, rel)| rel == "verifies")
        .map(|(s, _)| s)
        .collect();
    tcs.sort_by_key(|e| label_of(e));
    tcs.dedup_by(|a, b| std::ptr::eq(*a, *b));
    if tcs.is_empty() {
        println!("No local test cases verify this element.");
        return;
    }
    println!("| TC ID | Name | Level | Gherkin Scenarios | Status |");
    println!("|---|---|---|---|---|");
    for tc in tcs {
        let name = tc.frontmatter.name.as_deref().unwrap_or_else(|| tc.qualified_name.rsplit("::").next().unwrap_or("—"));
        println!(
            "| {} | {} | {} | {} | {} |",
            label_of(tc),
            name,
            tc.frontmatter.test_level.as_deref().unwrap_or("—"),
            crate::query::gherkin_count(&tc.doc),
            tc.frontmatter.status.as_deref().unwrap_or("—"),
        );
    }
    println!();
}

// ── trace ────────────────────────────────────────────────────────────────────

/// `trace <peer ref>`: the peer element's header and the local elements tracing
/// to it, grouped by relationship. Links inside the peer are not followed.
pub fn trace(elements: &[RawElement], resolver: &Resolver, vcfg: &ValidateConfig, pe: &PeerElement<'_>) {
    let fm = &pe.elem.frontmatter;
    let id = fm.id.clone().unwrap_or_else(|| vcfg.peer_display_name(pe));
    println!("# Trace: {} {}", id, tag(pe));
    println!();
    println!("**Title:** {}  ", fm.name.as_deref().unwrap_or("(no name)"));
    println!("**Type:** {} (peer element, read-only)  ", type_of(pe));
    println!(
        "**Status:** {} · domain: {} · SIL: {} · ASIL: {}  ",
        fm.status.as_deref().unwrap_or("—"),
        fm.req_domain.as_deref().or(fm.domain.as_deref()).unwrap_or("—"),
        fm.sil_level.map(|v| v.to_string()).unwrap_or("—".into()),
        fm.asil_level.as_deref().unwrap_or("—"),
    );
    println!("**Repo:** {} · **File:** {}", pe.repo.alias, pe.elem.file_path);
    println!();
    let refs = local_referrers(elements, resolver, vcfg, pe);
    let sections: [(&str, &[&str]); 6] = [
        ("Verified by", &["verifies"]),
        ("Satisfied by", &["satisfies"]),
        ("Refined by", &["refines"]),
        ("Derived children", &["derivedFrom"]),
        ("Typed or specialised by", &["typedBy", "supertype", "feature.typedBy", "feature.typed_by", "feature.supertype", "subsets", "redefines"]),
        ("Allocated from", &["allocatedTo"]),
    ];
    let mut shown: Vec<usize> = Vec::new();
    for (title, rels) in sections {
        let rows: Vec<(usize, &(&RawElement, String))> =
            refs.iter().enumerate().filter(|(_, (_, r))| rels.contains(&r.as_str())).collect();
        if rows.is_empty() {
            continue;
        }
        println!("## {title} (local)");
        println!();
        println!("| Element | Type | Status | Via |");
        println!("|---|---|---|---|");
        for (i, (src, rel)) in rows {
            shown.push(i);
            println!(
                "| {} | {} | {} | {} |",
                label_of(src),
                local_type(src),
                src.frontmatter.status.as_deref().unwrap_or("—"),
                rel
            );
        }
        println!();
    }
    let other: Vec<&(&RawElement, String)> = refs.iter().enumerate().filter(|(i, _)| !shown.contains(i)).map(|(_, r)| r).collect();
    if !other.is_empty() {
        println!("## Other local references");
        println!();
        println!("| Element | Type | Relationship |");
        println!("|---|---|---|");
        for (src, rel) in other {
            println!("| {} | {} | {} |", label_of(src), local_type(src), rel);
        }
        println!();
    }
    if refs.is_empty() {
        println!("No local element links to this peer element.");
        println!();
    }
}
