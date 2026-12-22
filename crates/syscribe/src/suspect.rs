//! `syscribe suspect` — content-baseline suspect-link management
//! (§SuspectLinks; REQ-TRS-SUS-LINKS-005/006).
//!
//! `suspect list`   — report suspect and unbaselined trace links (read-only).
//! `suspect accept` — capture/refresh a target's projection hash into the
//!                    source's `traceBaselines` map (or, for an element without a file of
//!                    its own, its anchor's `elementBaselines`), clearing the suspect flag.
//!
//! The detection/projection logic lives in `syscribe_model::suspect`; this module
//! owns the CLI surface and the surgical file write-back.

use std::path::Path;

use syscribe_model::element::RawElement;
use syscribe_model::frontmatter::{parse_frontmatter, split_frontmatter};
use syscribe_model::resolver::Resolver;
use syscribe_model::suspect::{self, LinkState, SuspectLink};

/// Dispatch `suspect <sub> ...`. Returns a process exit code (0 = success).
pub fn cmd_suspect(
    elems: &[RawElement],
    resolver: &Resolver,
    model_root: &Path,
    sub: &str,
    rest: &[String],
) -> i32 {
    match sub {
        "list" => cmd_list(elems, resolver, model_root),
        "accept" => cmd_accept(elems, resolver, model_root, rest),
        "" => {
            eprintln!("Usage: syscribe -m <root> suspect <list|accept> ...");
            1
        }
        other => {
            eprintln!("Unknown `suspect` subcommand: {other}");
            eprintln!("Usage: syscribe -m <root> suspect <list|accept> ...");
            1
        }
    }
}

/// Every suspect-trackable link of the model at `model_root`: trace links and `implementedBy:
/// path#symbol` code symbols (GH #564), in report order.
pub fn scan_all(elems: &[RawElement], resolver: &Resolver, model_root: &Path) -> Vec<SuspectLink> {
    let cfg = syscribe_model::code_symbols::path_config(model_root);
    suspect::scan_all(elems, resolver, &syscribe_model::link_types::active(), &cfg)
}

/// `suspect list` — deterministic, read-only report of suspect + unbaselined links.
fn cmd_list(elems: &[RawElement], resolver: &Resolver, model_root: &Path) -> i32 {
    let links = scan_all(elems, resolver, model_root);

    let suspect: Vec<&SuspectLink> =
        links.iter().filter(|l| l.state == LinkState::Suspect).collect();
    let unbaselined: Vec<&SuspectLink> =
        links.iter().filter(|l| l.state == LinkState::Unbaselined).collect();

    println!("# Suspect links ({})", suspect.len());
    if suspect.is_empty() {
        println!("  (none)");
    } else {
        for l in &suspect {
            println!("  SUSPECT  {} {} {}", l.source_label(), l.kind, l.target_ref);
        }
    }

    println!("\n# Unbaselined links ({})", unbaselined.len());
    if unbaselined.is_empty() {
        println!("  (none)");
    } else {
        for l in &unbaselined {
            println!("  no-baseline  {} {} {}", l.source_label(), l.kind, l.target_ref);
        }
    }

    0
}

/// A resolved single-link baseline write: which source file to edit, the authored
/// target ref used as the `traceBaselines` key, and the target's current hash.
pub struct AcceptPlan {
    /// The source element's own file (for an imported element, its base file).
    pub source_file: String,
    /// The source element's qualified name.
    pub source_qname: String,
    pub authored_key: String,
    pub hash: String,
}

/// Resolve a `(source, target)` pair to a concrete baseline write. Shared by the
/// CLI `suspect accept` and the MCP `suspect_accept` tool so both surfaces agree
/// on resolution, the stored key, and the hash. `source`/`target` accept a stable
/// id or a qualified name; `target` may also be an `implementedBy: path#symbol` entry
/// of the source, as written (GH #564), whose file resolves against `code_root` (the
/// live model root, even when the baseline is written into a candidate copy). Errors
/// (as human-readable strings) when the source does not resolve, the target is not
/// referenced by any trace link on the source, or the target does not resolve.
pub fn plan_accept(
    elems: &[RawElement],
    resolver: &Resolver,
    code_root: &Path,
    source_ref: &str,
    target_ref: &str,
) -> Result<AcceptPlan, String> {
    let source = suspect::resolve_target(elems, resolver, source_ref)
        .ok_or_else(|| format!("source `{source_ref}` does not resolve to any element"))?;
    let anchors = syscribe_model::fileless::anchors(elems);
    let is_row = || cannot_hold_baselines(elems, &anchors, source);

    // A code symbol (GH #564, REQ-TRS-CODESYM-002): an `implementedBy:` entry `path#symbol`.
    let code_entry = syscribe_model::code_symbols::split(target_ref)
        .and(source.frontmatter.implemented_by.iter().flatten().find(|e| e.trim() == target_ref.trim()));
    if let Some(entry) = code_entry.cloned() {
        if is_row() {
            return Err(format!("cannot baseline links of `{source_ref}`: {ROW_SOURCE_MSG}"));
        }
        let cfg = syscribe_model::code_symbols::path_config(code_root);
        return match syscribe_model::code_symbols::lookup(&cfg, &entry) {
            syscribe_model::code_symbols::Lookup::Found(hash) => {
                Ok(AcceptPlan { source_file: source.file_path.clone(), source_qname: source.qualified_name.clone(), authored_key: entry, hash })
            }
            syscribe_model::code_symbols::Lookup::Missing => Err(format!("`{entry}`: the file does not define the symbol (W089) — nothing to baseline")),
            syscribe_model::code_symbols::Lookup::NotJudged => Err(format!(
                "`{entry}`: the file is missing, unreadable or has no [matchers] pattern for its language — nothing to baseline"
            )),
        };
    }

    // Item-granular link (GH #453, REQ-TRS-ITEMREF-005): `REQ-X#slug`.
    if let Some((elem_part, part)) = syscribe_model::req_items::parse_ref(target_ref) {
        return plan_accept_item(elems, resolver, source, source_ref, target_ref, &elem_part, &part);
    }

    // The `traceBaselines` key must be the ref exactly as authored on the link, so
    // validation looks it up identically. Match the requested target either by the
    // exact authored string or by resolving to the same element.
    let target_elem = suspect::resolve_target(elems, resolver, target_ref);
    let authored_key = suspect::trace_links(&source.frontmatter)
        .into_iter()
        .map(|(_, r)| r)
        .find(|r| {
            r == target_ref
                || (target_elem.is_some()
                    && suspect::resolve_target(elems, resolver, r).map(|e| &e.qualified_name)
                        == target_elem.map(|e| &e.qualified_name))
        })
        .ok_or_else(|| {
            format!(
                "`{target_ref}` is not referenced by any trace link on `{source_ref}` — nothing to baseline"
            )
        })?;

    if is_row() {
        return Err(format!("cannot baseline links of `{source_ref}`: {ROW_SOURCE_MSG}"));
    }
    let tgt = suspect::resolve_target(elems, resolver, &authored_key)
        .ok_or_else(|| format!("target `{authored_key}` does not resolve to any element"))?;
    let hash = suspect::projection_hash(tgt);

    Ok(AcceptPlan { source_file: source.file_path.clone(), source_qname: source.qualified_name.clone(), authored_key, hash })
}

/// [`plan_accept`] for an item-level target `REQ-X#slug`. Only an anchor can be baselined:
/// a by-number reference moves when an item is inserted, and a question is not content.
fn plan_accept_item(
    elems: &[RawElement],
    resolver: &Resolver,
    source: &RawElement,
    source_ref: &str,
    target_ref: &str,
    elem_part: &str,
    part: &syscribe_model::req_items::Part,
) -> Result<AcceptPlan, String> {
    use syscribe_model::req_items::{self as ri, Part};
    let target = ri::resolve_elem(elems, resolver, elem_part)
        .ok_or_else(|| format!("target `{elem_part}` does not resolve to any element"))?;
    let slug = match part {
        Part::Anchor(s) => s.clone(),
        Part::Number(n) => {
            return Err(format!(
                "`{target_ref}` cites item {n} by number, which cannot be baselined — numbers shift when an item is inserted. \
                 Give the item an anchor (`{n}. {{#<slug>}} …` in {elem_part}), cite it as `{elem_part}#<slug>`, then accept that"
            ))
        }
        Part::Question(q) => {
            return Err(format!("`{target_ref}` is a question reference ({q}); only requirement items (`REQ-X#slug`) can be baselined"))
        }
        Part::Criterion(a) => {
            return Err(format!("`{target_ref}` is an acceptance-criterion reference ({a}); only requirement items (`REQ-X#slug`) can be baselined"))
        }
    };
    if !ri::applies(target, part) {
        return Err(format!("`{elem_part}` is not a Requirement; item anchors exist only in Requirement bodies"));
    }
    let item = match ri::lookup(target, part) {
        Ok(ri::Target::Item(it)) => it,
        Ok(_) => return Err(format!("`{target_ref}` is not an item")),
        Err(why) => return Err(why),
    };
    if cannot_hold_baselines(elems, &syscribe_model::fileless::anchors(elems), source) {
        return Err(format!("cannot baseline links of `{source_ref}`: {ROW_SOURCE_MSG}"));
    }
    // The key is the citation exactly as written in the source body (or an existing key).
    let cited = ri::scan_citations(&source.doc).into_iter().find(|c| {
        c.part == Part::Anchor(slug.clone())
            && ri::resolve_elem(elems, resolver, &c.elem).map(|e| &e.qualified_name) == Some(&target.qualified_name)
    });
    let stored = syscribe_model::fileless::anchors(elems).stored_baselines(elems, source);
    let existing = Some(&stored).and_then(|m| {
        m.keys().find(|k| {
            ri::parse_ref(k).is_some_and(|(e, p)| {
                p == Part::Anchor(slug.clone())
                    && ri::resolve_elem(elems, resolver, &e).map(|x| &x.qualified_name) == Some(&target.qualified_name)
            })
        })
    });
    let authored_key = match (cited, existing) {
        (Some(c), _) => c.raw,
        (None, Some(k)) => k.clone(),
        (None, None) => {
            return Err(format!(
                "`{source_ref}` does not cite `{target_ref}` in its body — nothing to baseline (write `{target_ref}` where the item is relied on)"
            ))
        }
    };
    Ok(AcceptPlan { source_file: source.file_path.clone(), source_qname: source.qualified_name.clone(), authored_key, hash: ri::item_hash(&item) })
}

/// `suspect accept <source> <target>` or `suspect accept --all[-unbaselined]`.
fn cmd_accept(
    elems: &[RawElement],
    resolver: &Resolver,
    model_root: &Path,
    rest: &[String],
) -> i32 {
    let all = rest.iter().any(|a| a == "--all");
    let all_unbaselined = rest.iter().any(|a| a == "--all-unbaselined");
    if all && all_unbaselined {
        eprintln!("error: --all and --all-unbaselined are mutually exclusive");
        return 1;
    }
    if all {
        return accept_all(elems, resolver, model_root);
    }
    if all_unbaselined {
        return accept_all_unbaselined(elems, resolver, model_root);
    }

    let positionals: Vec<&str> =
        rest.iter().filter(|a| !a.starts_with("--")).map(|s| s.as_str()).collect();
    if positionals.len() != 2 {
        eprintln!("Usage: syscribe -m <root> suspect accept <source> <target>");
        eprintln!("       syscribe -m <root> suspect accept --all");
        eprintln!("       syscribe -m <root> suspect accept --all-unbaselined");
        return 1;
    }
    let (source_ref, target_ref) = (positionals[0], positionals[1]);

    let plan = match plan_accept(elems, resolver, model_root, source_ref, target_ref) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return 1;
        }
    };

    match write_plan(elems, model_root, &plan) {
        Ok(file) => {
            println!("{} {} → {} ({})", syscribe_model::fsio::verb("baselined", "would baseline"), file, plan.authored_key, plan.hash);
            0
        }
        Err(e) => {
            eprintln!("error: failed to write baseline for {}: {e}", plan.source_file);
            1
        }
    }
}

/// True when `elem` is a row exploded from a sheet (TARA/FMEA/...) rather than the
/// element the file itself declares: its stable id differs from the file's own
/// frontmatter `id`. A `traceBaselines` entry written to that file lands on the
/// sheet, which no row reads, so such a link can never be baselined this way.
pub fn is_sheet_row(elem: &RawElement) -> bool {
    let Some(id) = elem.frontmatter.id.as_deref() else { return false };
    let Ok(content) = std::fs::read_to_string(&elem.file_path) else { return false };
    let (fm_opt, _) = split_frontmatter(&content);
    match fm_opt.and_then(|fm| parse_frontmatter(fm).ok()) {
        Some(fm) => fm.id.as_deref().is_some_and(|fid| fid != id),
        None => false,
    }
}

const ROW_SOURCE_MSG: &str = "the source is a row exploded from a sheet (e.g. a TARA/FMEA row), which cannot carry a `traceBaselines:` entry";

/// True when the links of `source` cannot be baselined: it is a sheet row ([`is_sheet_row`]) rather than an
/// element without a file of its own, whose baselines go to its anchor (GH #573).
fn cannot_hold_baselines(elems: &[RawElement], anchors: &syscribe_model::fileless::Anchors, source: &RawElement) -> bool {
    anchors.anchor_of(elems, &source.qualified_name).is_none() && is_sheet_row(source)
}

/// Drop links whose source is a sheet row, reporting them on stderr.
fn without_sheet_rows<'a>(elems: &[RawElement], links: Vec<&'a SuspectLink>) -> Vec<&'a SuspectLink> {
    let by_qname: std::collections::HashMap<&str, &RawElement> =
        elems.iter().map(|e| (e.qualified_name.as_str(), e)).collect();
    let anchors = syscribe_model::fileless::anchors(elems);
    let (rows, ok): (Vec<_>, Vec<_>) = links
        .into_iter()
        .partition(|l| by_qname.get(l.source_qname.as_str()).is_some_and(|e| cannot_hold_baselines(elems, &anchors, e)));
    if !rows.is_empty() {
        eprintln!("skipped {} link(s) — {ROW_SOURCE_MSG}:", rows.len());
        for l in &rows {
            eprintln!("  {} {} {}", l.source_label(), l.kind, l.target_ref);
        }
    }
    ok
}

/// `suspect accept --all` — re-baseline every currently-suspect link.
fn accept_all(elems: &[RawElement], resolver: &Resolver, model_root: &Path) -> i32 {
    let links = scan_all(elems, resolver, model_root);
    let suspect: Vec<&SuspectLink> =
        links.iter().filter(|l| l.state == LinkState::Suspect).collect();

    let suspect = without_sheet_rows(elems, suspect);
    if suspect.is_empty() {
        println!("no suspect links to accept");
        return 0;
    }
    match write_links(elems, model_root, &suspect) {
        Ok(count) => {
            println!("{} {count} suspect link(s)", syscribe_model::fsio::verb("re-baselined", "would re-baseline"));
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

/// `suspect accept --all-unbaselined` — onboarding: baseline every link that has
/// no baseline yet and whose target resolves (REQ-TRS-SUS-LINKS-008). It never
/// touches an existing baseline, so it cannot silently clear an outstanding
/// suspect flag; it is idempotent (a second run finds nothing unbaselined).
fn accept_all_unbaselined(elems: &[RawElement], resolver: &Resolver, model_root: &Path) -> i32 {
    let links = scan_all(elems, resolver, model_root);
    // Unbaselined links with a resolvable target carry a computed `current` hash;
    // unresolvable targets have `current == None` and are skipped.
    let onboard: Vec<&SuspectLink> = links
        .iter()
        .filter(|l| l.state == LinkState::Unbaselined && l.current.is_some())
        .collect();
    let onboard = without_sheet_rows(elems, onboard);

    if onboard.is_empty() {
        println!("no unbaselined links to onboard");
        return 0;
    }
    match write_links(elems, model_root, &onboard) {
        Ok(count) => {
            println!("{} {count} previously-unbaselined link(s)", syscribe_model::fsio::verb("baselined", "would baseline"));
            0
        }
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

/// Write the current hash of every link in `links` to its slot ([`baseline_slot`]); returns how many.
fn write_links(elems: &[RawElement], model_root: &Path, links: &[&SuspectLink]) -> Result<usize, String> {
    let mut count = 0usize;
    for l in links {
        let Some(hash) = &l.current else { continue };
        let slot = baseline_slot(elems, model_root, &l.source_qname, &l.source_file)?;
        write_baseline_at(&slot, &l.target_ref, hash)
            .map_err(|e| format!("failed to write baseline to {}: {e}", slot.file))?;
        count += 1;
    }
    Ok(count)
}

/// The file the `traceBaselines` of the source `source_qname` (whose own file is `source_file`) are written to,
/// and the text to start from when that file does not exist yet: the source's own file, or — for an element of
/// an `importedFrom:` package — its overlay, created with `baseHash` when missing (ADR-SYS-OVERLAY-001 point 6).
pub fn baseline_file(elems: &[RawElement], model_root: &Path, source_qname: &str, source_file: &str) -> Result<(String, Option<String>), String> {
    let Some(src) = elems.iter().find(|e| e.qualified_name == source_qname && e.file_path == source_file) else {
        return Ok((source_file.to_string(), None));
    };
    let view = syscribe_model::overlay::write_view(src, model_root)?;
    let initial = (view.imported.is_some() && !Path::new(&view.file_path).exists()).then(|| syscribe_model::overlay::overlay_skeleton(&view));
    Ok((view.file_path.clone(), initial))
}

/// Where the baselines of one source are written: a file, the text to start from when it does not exist
/// yet, and the frontmatter key path of the map that holds `<target>: <hash>` entries.
pub struct BaselineSlot {
    pub file: String,
    pub initial: Option<String>,
    /// `["traceBaselines"]`, or `["elementBaselines", <element qname>]` on an anchor.
    pub path: Vec<String>,
}

/// The [`BaselineSlot`] of the source `source_qname`: for an element without a file of its own (a plugin's,
/// an annotated-source package's or a SysML v2 submodel's), its anchor `_index.md`'s `elementBaselines:` entry
/// for it (GH #573, REQ-TRS-SUS-LINKS-009); otherwise the `traceBaselines:` of [`baseline_file`].
pub fn baseline_slot(elems: &[RawElement], model_root: &Path, source_qname: &str, source_file: &str) -> Result<BaselineSlot, String> {
    let anchors = syscribe_model::fileless::anchors(elems);
    if let Some(anchor) = anchors.anchor_of(elems, source_qname) {
        return Ok(BaselineSlot {
            file: anchor.file_path.clone(),
            initial: None,
            path: vec![syscribe_model::fileless::FIELD.to_string(), source_qname.to_string()],
        });
    }
    let (file, initial) = baseline_file(elems, model_root, source_qname, source_file)?;
    Ok(BaselineSlot { file, initial, path: vec!["traceBaselines".to_string()] })
}

/// Write the baseline of `plan` to its slot ([`baseline_slot`]); returns the file written.
pub fn write_plan(elems: &[RawElement], model_root: &Path, plan: &AcceptPlan) -> Result<String, String> {
    let slot = baseline_slot(elems, model_root, &plan.source_qname, &plan.source_file)?;
    write_baseline_at(&slot, &plan.authored_key, &plan.hash).map_err(|e| e.to_string())?;
    Ok(slot.file)
}

/// Write (create or overwrite) the entry `target_key: hash` of the map at `slot.path` in `slot.file`'s
/// frontmatter (REQ-TRS-SUS-LINKS-005, -009). Starts from `slot.initial` when the file does not exist yet
/// (a new overlay).
///
/// Prefers a **surgical** edit: only that map's block is added or patched; every
/// other byte — field order, quoting, list indentation, the body — is preserved,
/// so re-baselining produces a minimal diff (the ADR's diff-churn goal). Falls
/// back to a whole-frontmatter YAML round-trip only when the surgical edit can't
/// be applied safely (e.g. an inline `traceBaselines: {...}` or CRLF).
pub fn write_baseline_at(slot: &BaselineSlot, target_key: &str, hash: &str) -> anyhow::Result<()> {
    let file = Path::new(&slot.file);
    let content = match (std::fs::read_to_string(file), slot.initial.as_deref()) {
        (Ok(c), _) => c,
        (Err(_), Some(i)) => {
            if let Some(parent) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
                syscribe_model::fsio::create_dir_all(parent)?;
            }
            i.to_string()
        }
        (Err(e), None) => return Err(e.into()),
    };
    let mut path: Vec<&str> = slot.path.iter().map(String::as_str).collect();
    path.push(target_key);
    let new_content = match surgical_insert(&content, &path, hash) {
        Some(c) if baseline_present(&c, &path, hash) => c,
        _ => roundtrip_insert(&content, &path, hash)?,
    };
    syscribe_model::fsio::write(file, new_content)?;
    Ok(())
}

/// True if `content`'s frontmatter parses and carries `hash` at the key `path`.
fn baseline_present(content: &str, path: &[&str], hash: &str) -> bool {
    let (fm_opt, _) = split_frontmatter(content);
    let Some(fm) = fm_opt else { return false };
    if parse_frontmatter(fm).is_err() {
        return false;
    }
    let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(fm) else { return false };
    let mut v = &doc;
    for k in path {
        match v.get(*k) {
            Some(x) => v = x,
            None => return false,
        }
    }
    v.as_str() == Some(hash)
}

/// Surgically add/patch the entry at `path` in the frontmatter text,
/// re-splicing it into `content` by byte offset so delimiters and the body are
/// byte-identical. Returns `None` when it declines (no frontmatter, CRLF, or an
/// inline mapping on the way), signalling the caller to fall back.
fn surgical_insert(content: &str, path: &[&str], hash: &str) -> Option<String> {
    let (fm_opt, _body) = split_frontmatter(content);
    let fm = fm_opt?;
    if fm.contains('\r') {
        return None; // CRLF: let the round-trip normalize it
    }
    let mut lines: Vec<String> = fm.split('\n').map(str::to_string).collect();
    upsert_lines(&mut lines, None, path, &format!("\"{hash}\""))?;
    let new_fm = lines.join("\n");

    // Re-splice by byte offset: fm is a sub-slice of content, so the opener,
    // closing delimiter, and body around it are preserved exactly.
    let base = content.as_ptr() as usize;
    let fm_start = fm.as_ptr() as usize - base;
    let fm_end = fm_start + fm.len();
    let mut out = String::with_capacity(content.len() + new_fm.len());
    out.push_str(&content[..fm_start]);
    out.push_str(&new_fm);
    out.push_str(&content[fm_end..]);
    Some(out)
}

fn indent_of(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// Edit the frontmatter YAML *text* (no reserialization): set the scalar at the key
/// `path` (first key at the top level) to `value`. Below `parent` (a block-mapping
/// header line; `None` = the top level), find the line of `path[0]` at the block's
/// child indent and patch it, or recurse into it; when absent, insert it — at the end
/// of the frontmatter at the top level, else right below the header — creating the
/// intermediate block headers on the way. `None` when a key on the way holds an
/// inline value (e.g. `traceBaselines: {}`), which is unsafe to text-edit.
fn upsert_lines(lines: &mut Vec<String>, parent: Option<usize>, path: &[&str], value: &str) -> Option<()> {
    let (key, rest) = path.split_first()?;
    // The block's line range and child indent.
    let (start, end, child_indent) = match parent {
        None => (0, lines.len(), String::new()),
        Some(p) => {
            let p_ind = indent_of(&lines[p]);
            let mut end = p + 1;
            let mut child: Option<String> = None;
            while end < lines.len() {
                let l = &lines[end];
                if !l.trim().is_empty() {
                    let ind = indent_of(l);
                    if ind <= p_ind {
                        break;
                    }
                    if child.is_none() {
                        child = Some(l[..ind].to_string());
                    }
                }
                end += 1;
            }
            (p + 1, end, child.unwrap_or_else(|| format!("{}  ", &lines[p][..p_ind])))
        }
    };
    let found = (start..end).find(|&i| {
        let l = &lines[i];
        !l.trim().is_empty() && indent_of(l) == child_indent.len() && line_key(l.trim_start()).as_deref() == Some(*key)
    });
    let written_key = yaml_key(key);
    match (found, rest.is_empty()) {
        (Some(i), true) => {
            lines[i] = format!("{child_indent}{written_key}: {value}");
            Some(())
        }
        (Some(i), false) => {
            // A nested block header must be exactly `<key>:` with nothing inline.
            if !lines[i].trim_end().ends_with(':') {
                return None;
            }
            upsert_lines(lines, Some(i), rest, value)
        }
        (None, _) => {
            // At the top level, an inline or oddly indented occurrence → decline.
            if parent.is_none() && lines.iter().any(|l| line_key(l.trim_start()).as_deref() == Some(*key)) {
                return None;
            }
            let at = if parent.is_none() { lines.len() } else { start };
            if rest.is_empty() {
                lines.insert(at, format!("{child_indent}{written_key}: {value}"));
                Some(())
            } else {
                lines.insert(at, format!("{child_indent}{written_key}:"));
                upsert_lines(lines, Some(at), rest, value)
            }
        }
    }
}

/// `key` as a YAML mapping key: plain when that reads back as the same string, otherwise
/// double-quoted. A `repo:path#symbol` code-symbol key (GH #564) holds a `:` and is quoted.
fn yaml_key(key: &str) -> String {
    let plain = !key.is_empty()
        && !key.contains(':')
        && !key.contains(" #")
        && !key.starts_with(|c: char| "-?[]{},&*!|>'\"%@`# ".contains(c))
        && key.trim() == key;
    if plain { key.to_string() } else { serde_json::to_string(key).unwrap_or_else(|_| format!("\"{key}\"")) }
}

/// The key of a `key: value` mapping line (already left-trimmed): a quoted key up to its closing
/// quote, else the text before the first `": "` (or a trailing `:`).
fn line_key(t: &str) -> Option<String> {
    if let Some(rest) = t.strip_prefix('"') {
        let end = rest.find("\":")?;
        return serde_json::from_str::<String>(&t[..end + 2]).ok();
    }
    if let Some(rest) = t.strip_prefix('\'') {
        let end = rest.find("':")?;
        return Some(rest[..end].replace("''", "'"));
    }
    let end = t.find(": ").or_else(|| t.strip_suffix(':').map(str::len))?;
    Some(t[..end].trim().to_string())
}

/// Fallback writer: round-trip the whole frontmatter through an order-preserving
/// YAML value. Reformats cosmetically but is always correct.
fn roundtrip_insert(content: &str, path: &[&str], hash: &str) -> anyhow::Result<String> {
    let (fm_opt, body) = split_frontmatter(content);
    let fm = fm_opt.ok_or_else(|| anyhow::anyhow!("no frontmatter block"))?;

    let mut doc: serde_yaml::Value = serde_yaml::from_str(fm)?;
    let (last, parents) = path.split_last().ok_or_else(|| anyhow::anyhow!("empty key path"))?;
    let mut map = doc
        .as_mapping_mut()
        .ok_or_else(|| anyhow::anyhow!("frontmatter is not a mapping"))?;
    for k in parents {
        let entry = map
            .entry(serde_yaml::Value::String(k.to_string()))
            .or_insert_with(|| serde_yaml::Value::Mapping(serde_yaml::Mapping::new()));
        map = entry.as_mapping_mut().ok_or_else(|| anyhow::anyhow!("{k} is not a mapping"))?;
    }
    map.insert(
        serde_yaml::Value::String(last.to_string()),
        serde_yaml::Value::String(hash.to_string()),
    );

    let new_fm = serde_yaml::to_string(&doc)?; // ends with a trailing newline
    Ok(format!("---\n{new_fm}---\n\n{body}"))
}
