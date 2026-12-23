//! Suspect-link detection (§SuspectLinks; REQ-TRS-SUS-LINKS-000..007).
//!
//! A **suspect link** is a trace link whose target changed after the link was
//! last reviewed. Review captures a **baseline** — a BLAKE3 hash of a canonical
//! *projection* of the target — stored on the source in `traceBaselines`
//! (REQ-TRS-SUS-LINKS-001). Validation recomputes the projection hash and
//! compares; a mismatch is *suspect* and surfaces as warning `W090`
//! (REQ-TRS-SUS-LINKS-004).
//!
//! The projection (REQ-TRS-SUS-LINKS-002) hashes the markdown body plus the
//! normative frontmatter fields, **excluding** editorial/presentation fields so
//! cosmetic edits do not produce suspect storms. v1 uses a single default
//! projection for every element type.

use std::collections::{BTreeSet, HashSet};

use crate::element::{RawElement, RawFrontmatter};
use crate::link_types::LinkTypeRegistry;
use crate::resolver::Resolver;

/// Frontmatter fields excluded from the normative projection (v1 default,
/// REQ-TRS-SUS-LINKS-002). These are editorial/presentation or self-referential:
/// changing only these must **not** flip a link suspect. Keys are the serialized
/// (camelCase) frontmatter names.
const EXCLUDED_KEYS: &[&str] = &[
    "name",           // human label, not normative meaning
    "displayOrder",   // §3.16 presentation ordinal
    "extRef",         // external-tool pointer
    "title",          // removed label field (parsed only for E025)
    "traceBaselines", // the baselines themselves
    "elementBaselines", // GH #573: an anchor's baselines of its elements without a file of their own
    "layout",         // diagram layout coordinates
    "shapes",         // diagram geometry
    "edges",          // diagram geometry
    "svgFile",        // rendered-artifact pointer
    "pumlFile",       // rendered-artifact pointer
    // Workflow state (GH #251): promoting or claiming an element is not a change to
    // the content a downstream link depends on. `status` is excluded only while it is
    // ordinary lifecycle progress; see `RETIRING_STATUSES`.
    "status",
    "claimedBy",
    "claimedAt",
    "assignedTo",
    // GH #454: the amendment record documents a change; it is not itself one. Adding an entry
    // must not flip links to the amended ADR or requirement suspect — the edit it records does.
    "amendments",
    // ADR-SYS-RECUR-001 D7: logging an occurrence of a recurring element is not a change to what it says
    // (its `recurs:` period is normative and stays in the projection).
    "completions",
    // ADR-SYS-REQLINT-001 D5: a waiver of a lint finding is editorial; adding one must not
    // flip the links to the requirement suspect.
    "lintWaivers",
    // ADR-SYS-LINKPROV-001: who asserted or reviewed a link is not the content it links.
    "linkProvenance",
    // GH #575: an anchor's link provenance of its elements without a file of their own.
    "elementLinkProvenance",
    // ADR-SYS-OVERLAY-001: informational provenance of an imported base file. A re-import
    // that only re-stamps `origin.importedAt`, or a changed source status, is no change.
    "origin",
    "sourceStatus",
];

/// Statuses that retire or dispose of an element rather than progress it. A link to a
/// target in one of these states must still go suspect, so `status` stays in the
/// projection for them (GH #251 review): a requirement or ADR being deprecated or
/// superseded, a threat/vulnerability being closed as `wont_fix`/`false_positive`/
/// `not_affected`.
const RETIRING_STATUSES: &[&str] = &[
    "deprecated",
    "superseded",
    "obsolete",
    "rejected",
    "withdrawn",
    "wont_fix",
    "false_positive",
    "not_affected",
];

/// State of a single trace link relative to its stored baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkState {
    /// Baselined and the target's current projection hash matches.
    Ok,
    /// Baselined but the target's current projection hash differs → W090.
    Suspect,
    /// No baseline stored — silent during validation (REQ-TRS-SUS-LINKS-004),
    /// surfaced only on demand by `suspect list`.
    Unbaselined,
    /// Baselined, but the target does not resolve. Not reported as W090
    /// (REQ-TRS-SUS-LINKS-004 — "missing" ≠ "changed"); the existing
    /// unresolved-cross-reference handling owns this case.
    Unresolved,
}

/// One resolved-or-attempted trace link with its baseline state.
#[derive(Debug, Clone)]
pub struct SuspectLink {
    /// Source element's qualified name.
    pub source_qname: String,
    /// Source element's stable id, when it has one.
    pub source_id: Option<String>,
    /// Source element's file path (used as the finding location).
    pub source_file: String,
    /// The link kind (`verifies`, `derivedFrom`, …).
    pub kind: &'static str,
    /// The target identifier exactly as authored on the link — the `traceBaselines` key.
    pub target_ref: String,
    /// The stored baseline hash, if any.
    pub stored: Option<String>,
    /// The target's current projection hash, if the target resolves.
    pub current: Option<String>,
    /// Classification of this link.
    pub state: LinkState,
}

impl SuspectLink {
    /// A stable, human-facing label for the source (stable id if present, else qname).
    pub fn source_label(&self) -> &str {
        self.source_id.as_deref().unwrap_or(&self.source_qname)
    }
}

/// Compute the algorithm-prefixed content baseline of an element's normative
/// projection (REQ-TRS-SUS-LINKS-002): `blake3:<hex>`.
///
/// The projection is: the included frontmatter fields serialized to canonical
/// JSON (sorted keys, `null`s stripped) followed by the line-ending-normalized
/// markdown body. Two elements whose projections are byte-identical after
/// canonicalization hash identically; a change confined to an excluded field
/// does not change the hash.
pub fn projection_hash(elem: &RawElement) -> String {
    if elem.frontmatter.element_type == Some(crate::element::ElementType::FeatureDef) {
        // ADR-SYS-FEATLIFE-001, REQ-TRS-FEATLIFE-001 #suspect: a feature's `status:` is its catalogue lifecycle
        // (proposed/active/deprecated/retired), not workflow progress, and `replacedBy:` only points at its
        // successor. Neither changes what the feature is, so neither — retiring statuses included — makes a link
        // to it suspect. `Term.replacedBy` and every other type keep the rules above.
        let mut keys: Vec<&str> = EXCLUDED_KEYS.to_vec();
        keys.push("replacedBy");
        return element_hash(elem, &keys);
    }
    match elem.frontmatter.status.as_deref() {
        Some(st) if RETIRING_STATUSES.contains(&st) => {
            let keys: Vec<&str> = EXCLUDED_KEYS.iter().copied().filter(|k| *k != "status").collect();
            element_hash(elem, &keys)
        }
        _ => element_hash(elem, EXCLUDED_KEYS),
    }
}

/// Full-content hash of an element for release baselines (REQ-TRS-BL-002): freezes
/// all frontmatter *and* body byte-exactly (editorial fields included). The exclusions
/// are a `Baseline`'s own `seal` block, which cannot hash itself, and the `completions:`
/// occurrence log of a recurring element (ADR-SYS-RECUR-001 D7).
///
/// An overlaid imported element's local notes (its overlay body, ADR-SYS-OVERLAY-001) are
/// part of the seal: a baseline freezes everything the model says, editorial content
/// included. An element without local notes hashes exactly as before.
pub fn content_hash(elem: &RawElement) -> String {
    // `completions:` (ADR-SYS-RECUR-001 D7) is the occurrence log of a recurring element: appending to it is not a
    // change to frozen content, so a sealed scope does not drift when an occurrence is recorded.
    let h = element_hash(elem, &["seal", "completions"]);
    match crate::overlay::local_notes(elem) {
        None => h,
        Some(notes) => {
            let mut hasher = blake3::Hasher::new();
            hasher.update(h.as_bytes());
            hasher.update(b"\n\x1e\x1elocal-notes\n");
            hasher.update(normalize_body(notes).as_bytes());
            format!("blake3:{}", hasher.finalize().to_hex())
        }
    }
}

/// Canonical BLAKE3 hash of an element's projected content: serialize the
/// frontmatter to JSON, drop `excluded_keys`, canonicalize (sorted keys,
/// null-stripped), and append the normalized body. Shared by the suspect
/// projection (editorial-exclusion set) and the baseline seal (`["seal"]`).
pub fn element_hash(elem: &RawElement, excluded_keys: &[&str]) -> String {
    let mut fm_json = serde_json::to_value(&elem.frontmatter).unwrap_or(serde_json::Value::Null);
    if let serde_json::Value::Object(ref mut map) = fm_json {
        for k in excluded_keys {
            map.remove(*k);
        }
    }
    let mut canonical = String::new();
    write_canonical(&fm_json, &mut canonical);

    let body = normalize_body(&elem.doc);

    let mut hasher = blake3::Hasher::new();
    hasher.update(canonical.as_bytes());
    hasher.update(b"\n\x1e\n"); // record separator between frontmatter and body
    hasher.update(body.as_bytes());
    format!("blake3:{}", hasher.finalize().to_hex())
}

/// Normalize the markdown body so cosmetic reformatting does not change the hash:
/// CRLF (and lone CR) → LF, and leading/trailing whitespace trimmed. Trimming both
/// ends makes a CRLF-reformatted body — whose frontmatter split can leave differently
/// interleaved leading newlines than the LF form — canonicalize identically.
fn normalize_body(doc: &str) -> String {
    doc.replace("\r\n", "\n").replace('\r', "\n").trim().to_string()
}

/// Deterministic, `null`-stripped JSON serialization: object keys are emitted in
/// sorted order and `null` members are dropped. Independent of `serde_json`'s
/// map-ordering feature, so the digest is stable across builds.
fn write_canonical(v: &serde_json::Value, out: &mut String) {
    match v {
        serde_json::Value::Null => out.push_str("null"),
        serde_json::Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        serde_json::Value::Number(n) => out.push_str(&n.to_string()),
        serde_json::Value::String(s) => {
            out.push_str(&serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()))
        }
        serde_json::Value::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        serde_json::Value::Object(map) => {
            let keys: BTreeSet<&String> = map
                .iter()
                .filter(|(_, val)| !val.is_null())
                .map(|(k, _)| k)
                .collect();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".into()));
                out.push(':');
                write_canonical(&map[*k], out);
            }
            out.push('}');
        }
    }
}

/// Every trace link declared on a source frontmatter, as `(kind, target_ref)`
/// pairs (REQ-TRS-SUS-LINKS-003). Covers all link kinds; the target ref is the
/// string exactly as authored (the `traceBaselines` key). Deterministic order.
/// User-defined `links:` instances are included per the process-wide active
/// link-type vocabulary (see [`trace_links_with`]).
pub fn trace_links(fm: &RawFrontmatter) -> Vec<(&'static str, String)> {
    trace_links_with(fm, &crate::link_types::active())
}

/// [`trace_links`] against an explicit link-type vocabulary. Custom `links:`
/// targets are trace links like any other (REQ-TRS-LINKTYPE-011), kind = the
/// declared type name, unless the type declares `suspect = false`.
pub fn trace_links_with(fm: &RawFrontmatter, link_types: &LinkTypeRegistry) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();

    let mut push_list = |kind: &'static str, list: &Option<Vec<String>>| {
        if let Some(v) = list {
            for r in v {
                out.push((kind, r.clone()));
            }
        }
    };

    push_list("verifies", &fm.verifies);
    push_list("derivedFrom", &fm.derived_from);
    push_list("satisfies", &fm.satisfies);
    push_list("satisfiedBy", &fm.satisfied_by);
    push_list("refines", &fm.refines);
    push_list("models", &fm.models);
    push_list("implementedBy", &fm.implemented_by);
    push_list("subsets", &fm.subsets);
    push_list("references", &fm.references);
    push_list("crosses", &fm.crosses);
    push_list("hazardRef", &fm.hazard_ref);
    push_list("mitigatedBy", &fm.mitigated_by);
    push_list("supports", &fm.supports);
    // Argument.evidence is a flat list of scalar element refs (suspect-trackable
    // like any other trace link); PlanningItem.evidence's ref:/path:/rationale:
    // mappings share the same YAML key/field but are not scalar refs, so they
    // are filtered out here (out of scope for suspect-link baselining) before
    // reusing push_list's Vec<String> shape.
    let evidence_refs: Option<Vec<String>> = fm
        .evidence
        .as_ref()
        .map(|ev| ev.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
    push_list("evidence", &evidence_refs);
    push_list("confirms", &fm.confirms);

    // Structural links carried as `serde_yaml::Value` (string or list).
    for r in yaml_refs(&fm.supertype) {
        out.push(("supertype", r));
    }
    for r in yaml_refs(&fm.redefines) {
        out.push(("redefines", r));
    }
    for r in yaml_refs(&fm.typed_by) {
        out.push(("typedBy", r));
    }

    // Scalar single-target links.
    if let Some(adr) = &fm.breakdown_adr {
        out.push(("breakdownAdr", adr.clone()));
    }

    // User-defined links (REQ-TRS-LINKTYPE-011), in authored order.
    for (ti, targets) in crate::link_types::declared_links(fm, link_types) {
        let decl = &link_types.types()[ti];
        if !decl.suspect {
            continue;
        }
        let kind = crate::link_types::static_str(&decl.name);
        for t in targets {
            out.push((kind, t));
        }
    }

    out
}

/// Resolve a trace-link target (or a user-supplied source/target on the CLI) to
/// an element. Uses the standard resolver first; if that misses — e.g. a stable
/// id whose segments are shorter than the strict pattern allows, so it is indexed
/// only by its path-derived qualified name — it falls back to an exact declared
/// `id` match, then to a unique trailing qualified-name segment. The fallbacks are
/// only consulted on a strict miss and require a *unique* candidate, so they never
/// change which element an already-resolvable reference points to.
pub fn resolve_target<'a>(
    elements: &'a [RawElement],
    resolver: &Resolver,
    r: &str,
) -> Option<&'a RawElement> {
    if let Some(e) = resolver.resolve_ref(elements, r) {
        return Some(e);
    }
    let by_id: Vec<&RawElement> = elements
        .iter()
        .filter(|e| e.frontmatter.id.as_deref() == Some(r))
        .collect();
    if by_id.len() == 1 {
        return Some(by_id[0]);
    }
    let by_seg: Vec<&RawElement> = elements
        .iter()
        .filter(|e| e.qualified_name.rsplit("::").next() == Some(r))
        .collect();
    if by_seg.len() == 1 {
        return Some(by_seg[0]);
    }
    None
}

/// The current hash of an item-level link key `REQ-X#slug`: [`crate::req_items::item_hash`]
/// of that item, or `None` when the key is not an anchor reference, the element does not
/// resolve to a Requirement, or the anchor is not defined.
pub fn item_link_hash(elements: &[RawElement], resolver: &Resolver, key: &str) -> Option<String> {
    let (elem, part) = crate::req_items::parse_ref(key)?;
    if !matches!(part, crate::req_items::Part::Anchor(_)) {
        return None;
    }
    let t = crate::req_items::resolve_elem(elements, resolver, &elem)?;
    if !crate::req_items::applies(t, &part) {
        return None;
    }
    match crate::req_items::lookup(t, &part).ok()? {
        crate::req_items::Target::Item(it) => Some(crate::req_items::item_hash(&it)),
        crate::req_items::Target::Question(_) | crate::req_items::Target::Criterion(_) => None,
    }
}

/// Extract reference strings from an optional YAML value that is either a scalar
/// string or a sequence of strings.
fn yaml_refs(v: &Option<serde_yaml::Value>) -> Vec<String> {
    match v {
        Some(serde_yaml::Value::String(s)) => vec![s.clone()],
        Some(serde_yaml::Value::Sequence(seq)) => {
            seq.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()
        }
        _ => Vec::new(),
    }
}

/// Scan every trace link in the model and classify it against its stored baseline
/// (REQ-TRS-SUS-LINKS-004). Where the same target is referenced by more than one
/// link kind from the same source, only the first (deterministically ordered)
/// occurrence is kept, since the baseline is a property of the target alone
/// (REQ-TRS-SUS-LINKS-003). Output is sorted for stable, diffable reporting.
pub fn scan(elements: &[RawElement], resolver: &Resolver) -> Vec<SuspectLink> {
    scan_with(elements, resolver, &crate::link_types::active())
}

/// [`scan`] against an explicit link-type vocabulary (the validator passes its
/// config's, REQ-TRS-LINKTYPE-011).
pub fn scan_with(elements: &[RawElement], resolver: &Resolver, link_types: &LinkTypeRegistry) -> Vec<SuspectLink> {
    scan_inner(elements, resolver, link_types, false)
}

/// The links of [`scan_with`] that have a stored baseline, each with the state [`scan_with`] gives
/// it: what `validate` reads for `W090`. An unbaselined link is never resolved or hashed (GH #429).
fn scan_baselined(elements: &[RawElement], resolver: &Resolver, link_types: &LinkTypeRegistry) -> Vec<SuspectLink> {
    scan_inner(elements, resolver, link_types, true)
}

fn scan_inner(elements: &[RawElement], resolver: &Resolver, link_types: &LinkTypeRegistry, baselined_only: bool) -> Vec<SuspectLink> {
    let mut out: Vec<SuspectLink> = Vec::new();
    // An element without a file of its own keeps its baselines on its anchor (GH #573).
    let anchors = crate::fileless::anchors(elements);

    for src in elements {
        let fm = &src.frontmatter;
        let baselines = anchors.stored_baselines(elements, src);
        // `implementedBy: path#symbol` entries are code symbols (GH #564), classified by
        // [`crate::code_symbols::scan`], which needs the model's paths and matchers.
        let mut seen: HashSet<String> = fm
            .implemented_by
            .iter()
            .flatten()
            .filter(|e| crate::code_symbols::split(e).is_some())
            .cloned()
            .collect();

        for (kind, target_ref) in trace_links_with(fm, link_types) {
            // One baseline entry per target regardless of link kind.
            if !seen.insert(target_ref.clone()) {
                continue;
            }
            let stored = baselines.get(&target_ref).cloned();
            if baselined_only && stored.is_none() {
                continue;
            }

            let (current, state) = match resolve_target(elements, resolver, &target_ref) {
                None => (
                    None,
                    if stored.is_some() { LinkState::Unresolved } else { LinkState::Unbaselined },
                ),
                Some(tgt) => {
                    let current = projection_hash(tgt);
                    let state = match &stored {
                        None => LinkState::Unbaselined,
                        Some(s) if *s == current => LinkState::Ok,
                        Some(_) => LinkState::Suspect,
                    };
                    (Some(current), state)
                }
            };

            out.push(SuspectLink {
                source_qname: src.qualified_name.clone(),
                source_id: fm.id.clone(),
                source_file: src.file_path.clone(),
                kind,
                target_ref,
                stored,
                current,
                state,
            });
        }

        // Item-granular links (GH #453, REQ-TRS-ITEMREF-005): a `REQ-X#slug` citation in
        // the body, or a `traceBaselines` key of that form, baselines that one item only.
        // Every baselined item key is among the `traceBaselines` keys added below.
        let cited = if baselined_only { Vec::new() } else { crate::req_items::scan_citations(&src.doc) };
        let mut item_keys: Vec<String> = cited
            .into_iter()
            .filter(|c| matches!(c.part, crate::req_items::Part::Anchor(_)))
            .filter(|c| {
                crate::req_items::resolve_elem(elements, resolver, &c.elem)
                    .is_some_and(|t| crate::req_items::applies(t, &c.part))
            })
            .map(|c| c.raw)
            .collect();
        item_keys.extend(baselines.keys().filter(|k| k.contains('#')).cloned());
        for key in item_keys {
            if !seen.insert(key.clone()) {
                continue;
            }
            let stored = baselines.get(&key).cloned();
            if baselined_only && stored.is_none() {
                continue;
            }
            let current = item_link_hash(elements, resolver, &key);
            let state = match (&current, &stored) {
                (None, _) => if stored.is_some() { LinkState::Unresolved } else { LinkState::Unbaselined },
                (Some(_), None) => LinkState::Unbaselined,
                (Some(c), Some(s)) if c == s => LinkState::Ok,
                (Some(_), Some(_)) => LinkState::Suspect,
            };
            out.push(SuspectLink {
                source_qname: src.qualified_name.clone(),
                source_id: fm.id.clone(),
                source_file: src.file_path.clone(),
                kind: "cites",
                target_ref: key,
                stored,
                current,
                state,
            });
        }
    }

    sort_links(&mut out);
    out
}

/// The deterministic order of a suspect report: source label, qualified name, target, kind.
pub fn sort_links(links: &mut [SuspectLink]) {
    links.sort_by(|a, b| {
        a.source_label()
            .cmp(b.source_label())
            .then_with(|| a.source_qname.cmp(&b.source_qname))
            .then_with(|| a.target_ref.cmp(&b.target_ref))
            .then_with(|| a.kind.cmp(b.kind))
    });
}

/// Every suspect-trackable link: the trace links of [`scan_with`] and the `implementedBy:
/// path#symbol` code symbols of [`crate::code_symbols::scan`] (GH #564), in report order.
/// `config` supplies the paths and `[matchers]` the code symbols resolve with.
pub fn scan_all(
    elements: &[RawElement],
    resolver: &Resolver,
    link_types: &LinkTypeRegistry,
    config: &crate::config::ValidateConfig,
) -> Vec<SuspectLink> {
    let mut out = scan_with(elements, resolver, link_types);
    out.extend(crate::code_symbols::scan(elements, config));
    sort_links(&mut out);
    out
}

/// The links of [`scan_all`] whose state is [`LinkState::Suspect`], in report order: what
/// `validate` turns into `W090`. Hashes only baselined targets (GH #429).
pub fn suspects(
    elements: &[RawElement],
    resolver: &Resolver,
    link_types: &LinkTypeRegistry,
    config: &crate::config::ValidateConfig,
) -> Vec<SuspectLink> {
    let mut out = scan_baselined(elements, resolver, link_types);
    out.extend(crate::code_symbols::scan(elements, config));
    out.retain(|l| matches!(l.state, LinkState::Suspect));
    sort_links(&mut out);
    out
}
