//! ReqIF import (GH #241, REQ-TRS-REQIFIMP-001): create native `Requirement` elements from the
//! SPEC-OBJECTs of a ReqIF document. Counterpart of the export in `reqif.rs`.

use quick_xml::events::Event;
use quick_xml::Reader;
use serde_json::json;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use syscribe_model::element::RawElement;
use syscribe_model::fsio;
use syscribe_model::mutate::{plan_create_in, write_confined};
use syscribe_model::overlay::{self, ReadOnlyTree};

/// One requirement object read from a ReqIF document.
#[derive(Debug, Default, Clone)]
pub struct ImportedReq {
    /// OEM identifier: ForeignID / ID / SYSCRIBE_ID attribute, else the object IDENTIFIER.
    pub ext_id: String,
    pub name: String,
    pub text: String,
}

const NAME_ATTRS: &[&str] = &["name", "reqif.name", "reqif.chaptername", "title"];
const TEXT_ATTRS: &[&str] = &["desc", "reqif.text", "text", "description"];
const ID_ATTRS: &[&str] = &["reqif.foreignid", "id", "syscribe_id"];
/// Body of an object that carried no text.
const NO_TEXT: &str = "No text in the ReqIF source.";
const SKIP_TYPES: &[&str] = &["package", "testcase"];

fn attr(e: &quick_xml::events::BytesStart, key: &[u8]) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.as_ref() == key).map(|a| match a.normalized_value(quick_xml::XmlVersion::Implicit1_0) {
        Ok(v) => v.into_owned(),
        Err(_) => String::from_utf8_lossy(&a.value).into_owned(),
    })
}

fn entity(name: &str) -> Option<String> {
    match name {
        "lt" => Some("<".into()),
        "gt" => Some(">".into()),
        "amp" => Some("&".into()),
        "quot" => Some("\"".into()),
        "apos" => Some("'".into()),
        n => {
            let num = n.strip_prefix('#')?;
            let cp = match num.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => num.parse().ok()?,
            };
            char::from_u32(cp).map(|c| c.to_string())
        }
    }
}

/// Collapse an XHTML-derived text run to paragraphs separated by one blank line.
fn tidy(s: &str) -> String {
    let paras: Vec<String> = s
        .split("\n\n")
        .map(|p| p.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"))
        .filter(|p| !p.is_empty())
        .collect();
    paras.join("\n\n")
}

/// Parse the requirement objects of a ReqIF document. `Err` on malformed XML or when the
/// document holds no importable object.
pub fn parse_reqif(text: &str) -> Result<Vec<ImportedReq>, String> {
    let mut reader = Reader::from_str(text);
    let mut buf = Vec::new();
    let mut type_names: HashMap<String, String> = HashMap::new();
    let mut attr_names: HashMap<String, String> = HashMap::new();
    let mut out: Vec<ImportedReq> = Vec::new();
    let mut depth_stack: Vec<String> = Vec::new();

    // Per SPEC-OBJECT state.
    let mut in_obj = false;
    let (mut obj_id, mut obj_long, mut obj_type) = (String::new(), String::new(), String::new());
    let mut values: Vec<(String, String)> = Vec::new();
    // Per attribute value state.
    let mut in_value = false;
    let mut in_xhtml = false;
    let mut in_def = false;
    let mut cur_val = String::new();
    let mut cur_def = String::new();
    let mut ref_text_target: Option<&'static str> = None;
    // Inside THE-ORIGINAL-VALUE (the pre-edit copy of an XHTML value): not part of the text.
    let mut in_original = false;

    loop {
        let ev = reader.read_event_into(&mut buf).map_err(|e| format!("malformed XML at byte {}: {e}", reader.buffer_position()))?;
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let is_empty = matches!(ev, Event::Empty(_));
                let local = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                match local.as_str() {
                    "SPEC-OBJECT-TYPE" => {
                        if let (Some(id), Some(n)) = (attr(e, b"IDENTIFIER"), attr(e, b"LONG-NAME")) {
                            type_names.insert(id, n);
                        }
                    }
                    "SPEC-OBJECT" => {
                        in_obj = !is_empty;
                        obj_id = attr(e, b"IDENTIFIER").unwrap_or_default();
                        obj_long = attr(e, b"LONG-NAME").unwrap_or_default();
                        obj_type.clear();
                        values.clear();
                    }
                    l if l.starts_with("ATTRIBUTE-DEFINITION-") && !l.ends_with("-REF") => {
                        if let (Some(id), Some(n)) = (attr(e, b"IDENTIFIER"), attr(e, b"LONG-NAME")) {
                            attr_names.insert(id, n);
                        }
                    }
                    l if in_obj && l.starts_with("ATTRIBUTE-VALUE-") => {
                        in_value = !is_empty;
                        in_xhtml = l == "ATTRIBUTE-VALUE-XHTML";
                        cur_val = attr(e, b"THE-VALUE").unwrap_or_default();
                        cur_def.clear();
                    }
                    "DEFINITION" if in_value => in_def = true,
                    "THE-ORIGINAL-VALUE" => in_original = !is_empty,
                    "SPEC-OBJECT-TYPE-REF" if in_obj && !in_value => ref_text_target = Some("type"),
                    l if in_def && l.starts_with("ATTRIBUTE-DEFINITION-") && l.ends_with("-REF") => ref_text_target = Some("def"),
                    _ => {}
                }
                if in_xhtml && matches!(local.as_str(), "br") {
                    cur_val.push('\n');
                }
                depth_stack.push(local);
                if is_empty {
                    // an empty element has no End event
                    let l = depth_stack.pop().unwrap_or_default();
                    if l.starts_with("ATTRIBUTE-VALUE-") && in_obj {
                        in_value = false;
                        in_xhtml = false;
                    }
                }
            }
            Event::Text(ref t) => {
                let s = t.decode().map(|c| c.into_owned()).unwrap_or_default();
                match ref_text_target {
                    Some("type") => obj_type = s.trim().to_string(),
                    Some("def") => cur_def = s.trim().to_string(),
                    _ if in_xhtml && !in_original => cur_val.push_str(&s),
                    _ => {}
                }
            }
            Event::CData(ref t) => {
                let s = t.decode().map(|c| c.into_owned()).unwrap_or_default();
                match ref_text_target {
                    Some("type") => obj_type = s.trim().to_string(),
                    Some("def") => cur_def = s.trim().to_string(),
                    _ if in_xhtml && !in_original => cur_val.push_str(&s),
                    _ => {}
                }
            }
            Event::GeneralRef(ref r) => {
                if in_xhtml && !in_original {
                    if let Some(c) = r.decode().ok().and_then(|n| entity(&n)) {
                        cur_val.push_str(&c);
                    }
                }
            }
            Event::End(ref e) => {
                let local = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                depth_stack.pop();
                ref_text_target = None;
                if local == "DEFINITION" {
                    in_def = false;
                }
                if local == "THE-ORIGINAL-VALUE" {
                    in_original = false;
                }
                if in_xhtml && matches!(local.as_str(), "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre" | "ul" | "ol" | "table" | "blockquote") {
                    cur_val.push_str("\n\n");
                } else if in_xhtml && matches!(local.as_str(), "li" | "tr") {
                    cur_val.push('\n');
                } else if in_xhtml && matches!(local.as_str(), "td" | "th") {
                    cur_val.push(' ');
                }
                if local.starts_with("ATTRIBUTE-VALUE-") && in_obj {
                    let v = if in_xhtml { tidy(&cur_val) } else { cur_val.clone() };
                    values.push((cur_def.clone(), v));
                    in_value = false;
                    in_xhtml = false;
                }
                if local == "SPEC-OBJECT" && in_obj {
                    in_obj = false;
                    let tname = type_names.get(&obj_type).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
                    if SKIP_TYPES.contains(&tname.as_str()) {
                        // folders and test cases are not requirements
                    } else {
                        let by = |names: &[&str]| -> Option<String> {
                            names.iter().find_map(|n| {
                                values.iter().find(|(d, v)| !v.trim().is_empty() && attr_names.get(d).is_some_and(|ln| ln.eq_ignore_ascii_case(n))).map(|(_, v)| v.clone())
                            })
                        };
                        out.push(ImportedReq {
                            ext_id: by(ID_ATTRS).unwrap_or_else(|| obj_id.clone()),
                            name: by(NAME_ATTRS)
                                .map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "))
                                .or_else(|| Some(obj_long.trim().to_string()).filter(|n| !n.is_empty()))
                                .unwrap_or_else(|| obj_id.clone()),
                            // E012 forbids an empty normative text; say plainly that the source had none.
                            text: by(TEXT_ATTRS).unwrap_or_else(|| NO_TEXT.to_string()),
                        });
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    if out.is_empty() {
        return Err("no requirement objects found in the ReqIF document".into());
    }
    Ok(out)
}

pub struct ImportOptions<'a> {
    pub file: &'a str,
    pub into: &'a str,
    pub id_prefix: &'a str,
    pub req_class: &'a str,
    pub req_domain: &'a str,
    pub update: bool,
    pub dry_run: bool,
    /// Delete the base files of requirements missing from the document (imported packages only).
    pub prune: bool,
}

fn ext_ref_of(ext_id: &str) -> String {
    format!("reqif:{ext_id}")
}

/// Rewrite `name:` (and its wrapped continuation lines) and, when `body` is given, the body of an
/// existing requirement file; every other byte is kept. `None` for CRLF or frontmatter-less files.
fn rewrite_name_and_body(content: &str, name: &str, body: Option<&str>) -> Option<String> {
    if content.contains('\r') {
        return None; // CRLF files are not rewritten (byte preservation); the caller says so
    }
    let rest = content.strip_prefix("---\n")?;
    let end = rest.find("\n---")?;
    let (yaml, after) = rest.split_at(end);
    let after = &after[4..]; // past "\n---"
    let name_line = format!("name: {}", serde_yaml::to_string(&serde_yaml::Value::String(name.to_string())).ok()?.trim_end());
    let mut replaced = false;
    let mut in_name = false;
    let mut lines: Vec<String> = Vec::new();
    for l in yaml.lines() {
        if !replaced && l.starts_with("name:") {
            lines.push(name_line.clone());
            replaced = true;
            in_name = true;
        } else if in_name && l.starts_with([' ', '\t']) {
            // continuation of a folded/wrapped `name:` value — replaced along with it
        } else {
            in_name = false;
            lines.push(l.to_string());
        }
    }
    if !replaced {
        lines.push(name_line);
    }
    Some(match body {
        Some(b) => format!("---\n{}\n---\n\n{}\n", lines.join("\n"), b.trim_end()),
        None => format!("---\n{}\n---{}", lines.join("\n"), after),
    })
}

/// A body that has been worked on after import: headings or code fences (rationale, acceptance
/// criteria, Gherkin). `--update` keeps such a body and refreshes only the name.
pub(crate) fn body_is_enriched(doc: &str) -> bool {
    doc.lines().any(|l| l.starts_with('#') || l.trim_start().starts_with("```"))
}

const REQ_CLASSES: &[&str] = &["stakeholder", "system", "software", "hardware", "process", "regulatory", "deliverable"];
const REQ_DOMAINS: &[&str] = &["system", "hardware", "software"];

/// Entry point. Returns the process exit code.
pub fn cmd_import_reqif(model_root: &std::path::Path, elems: &[RawElement], opts: &ImportOptions) -> i32 {
    let text = match std::fs::read_to_string(opts.file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("import-reqif: cannot read {}: {e}", opts.file);
            return 1;
        }
    };
    let reqs = match parse_reqif(&text) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("import-reqif: {e}");
            return 1;
        }
    };
    if !REQ_CLASSES.contains(&opts.req_class) {
        eprintln!("import-reqif: --class '{}' is not one of {}", opts.req_class, REQ_CLASSES.join(", "));
        return 1;
    }
    if !REQ_DOMAINS.contains(&opts.req_domain) {
        eprintln!("import-reqif: --domain '{}' is not one of {}", opts.req_domain, REQ_DOMAINS.join(", "));
        return 1;
    }
    // ADR-SYS-OVERLAY-001 point 5: into an `importedFrom:` package — or a package this import creates — the
    // importer writes read-only base files and seeds overlays. Into an existing native package it behaves as it
    // always has.
    let into_dir = model_root.join(opts.into.replace("::", "/"));
    let label = ReadOnlyTree::from_elements(elems).subtree_label(&into_dir).map(str::to_string);
    if label.is_some() || !into_dir.exists() {
        return import_into_imported(model_root, elems, opts, &reqs, label, &into_dir);
    }
    if opts.prune {
        eprintln!(
            "import-reqif: --prune applies only to an imported package (one with `importedFrom:`), and {} is not one — \
             nothing was written. Run `import-reqif --adopt {}` to make it one",
            opts.into, opts.into
        );
        return 1;
    }
    // Existing native requirements by OEM identifier (`extRef: reqif:<id>`), and by their own id so
    // that a Syscribe export (SYSCRIBE_ID) imports back onto the model it came from.
    let mut existing: HashMap<String, &RawElement> = HashMap::new();
    for e in elems.iter().filter(|e| syscribe_model::resolver::Resolver::is_native_requirement(e)) {
        for r in e.frontmatter.ext_ref.iter().flatten() {
            existing.insert(r.clone(), e);
        }
        if let Some(id) = &e.frontmatter.id {
            existing.entry(ext_ref_of(id)).or_insert(e);
        }
    }
    // Next free number for the prefix.
    let pfx = format!("{}-", opts.id_prefix);
    let mut next = first_free_number(elems, &pfx);
    let (mut created, mut updated, mut skipped, mut failed, mut dups) = (0, 0, 0, 0, 0);
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for r in &reqs {
        let xr = ext_ref_of(&r.ext_id);
        if !seen.insert(xr.clone()) {
            eprintln!("import-reqif: duplicate identifier '{}' in the file — later object skipped", r.ext_id);
            dups += 1;
            continue;
        }
        if let Some(e) = existing.get(&xr) {
            let id = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
            let enriched = body_is_enriched(&e.doc);
            let name_changed = e.frontmatter.name.as_deref() != Some(r.name.as_str());
            let body_changed = !enriched && e.doc.trim() != r.text.trim();
            let changed = name_changed || body_changed;
            if !(opts.update && changed) {
                println!("exists {id} ({}){}", r.ext_id, if changed { " — text differs, use --update" } else { "" });
                skipped += 1;
                continue;
            }
            let stem_ok = std::path::Path::new(&e.file_path).file_stem().and_then(|s| s.to_str()) == e.frontmatter.id.as_deref();
            if !stem_ok {
                eprintln!("import-reqif: cannot update {id}: it is not stored in its own <id>.md file ({})", e.file_path);
                failed += 1;
                continue;
            }
            if opts.dry_run {
                println!("would update {id} ({}){}", r.ext_id, if enriched { " — name only, body kept" } else { "" });
                updated += 1;
                continue;
            }
            let Ok(old) = std::fs::read_to_string(&e.file_path) else {
                eprintln!("import-reqif: cannot read {}", e.file_path);
                failed += 1;
                continue;
            };
            let body = (!enriched).then_some(r.text.as_str());
            let Some(new) = rewrite_name_and_body(&old, &r.name, body) else {
                eprintln!("import-reqif: cannot update {id}: {} has CRLF line endings or no frontmatter", e.file_path);
                failed += 1;
                continue;
            };
            if let Err(err) = syscribe_model::fsio::write(&e.file_path, new) {
                eprintln!("import-reqif: cannot write {}: {err}", e.file_path);
                failed += 1;
                continue;
            }
            println!("updated {id} ({}){}", r.ext_id, if enriched { " — name only, body kept (it has sections of its own)" } else { "" });
            updated += 1;
            continue;
        }
        let id = format!("{pfx}{next:03}");
        next += 1;
        let fields = json!({
            "id": id, "name": r.name, "status": "draft",
            "reqClass": opts.req_class, "reqDomain": opts.req_domain,
            "extRef": [xr],
        });
        let plan = match plan_create_in(elems, Some(opts.into), None, "Requirement", Some(&fields), Some(r.text.as_str())) {
            Ok(p) => p,
            Err(e) => {
                let hint = if matches!(e, syscribe_model::mutate::CreateError::InvalidId(_)) {
                    " (a custom --id-prefix other than REQ-… must be listed under [ids.prefixes] Requirement in .syscribe.toml)"
                } else {
                    ""
                };
                eprintln!("import-reqif: cannot create {id} for {}: {e}{hint}", r.ext_id);
                failed += 1;
                // The same cause (prefix, target package) fails every object: stop rather than spam.
                break;
            }
        };
        if opts.dry_run {
            println!("would create {id} ({}) {}", r.ext_id, r.name);
            created += 1;
            continue;
        }
        if let Err(e) = write_confined(model_root, &plan.rel, &plan.content) {
            eprintln!("import-reqif: cannot write {}: {e}", plan.rel);
            failed += 1;
            break;
        }
        println!("created {id} ({}) {}", r.ext_id, r.name);
        created += 1;
    }
    let (c, u) = if opts.dry_run { ("Would create", "would update") } else { ("Created", "updated") };
    println!("{c} {created}, {u} {updated}, existing {skipped}, duplicate {dups}, failed {failed} ({} object(s) in {}).", reqs.len(), opts.file);
    i32::from(failed > 0)
}

/// The first free number after `pfx` (`REQ-IMP-`): one past the highest in use by an element's id or named by an
/// overlay's `overlays:` — even a dangling one, so an orphaned overlay never attaches to a new requirement
/// (ADR-SYS-OVERLAY-001 point 4, importer contract rule 4).
fn first_free_number(elems: &[RawElement], pfx: &str) -> u32 {
    let named = overlay::named_ids(elems);
    elems
        .iter()
        .filter_map(|e| e.frontmatter.id.as_deref())
        .chain(named.iter().map(String::as_str))
        .filter_map(|i| i.strip_prefix(pfx))
        .filter_map(|n| n.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1
}

/// The whole base file of an imported requirement, written from the source (REQ-TRS-OVERLAY-010): only the
/// source-owned fields — `type`, `id`, `name`, `extRef`, `origin` — and the source text as the body.
fn render_base(id: &str, name: &str, ext_ref: &str, document: &str, imported_at: &str, text: &str) -> String {
    use serde_yaml::{Mapping, Value};
    let s = |v: &str| Value::String(v.to_string());
    let mut origin = Mapping::new();
    origin.insert(s("document"), s(document));
    origin.insert(s("importedAt"), s(imported_at));
    let mut m = Mapping::new();
    m.insert(s("type"), s("Requirement"));
    m.insert(s("id"), s(id));
    m.insert(s("name"), s(name));
    m.insert(s("extRef"), Value::Sequence(vec![s(ext_ref)]));
    m.insert(s("origin"), Value::Mapping(origin));
    let yaml = serde_yaml::to_string(&Value::Mapping(m)).unwrap_or_default();
    format!("---\n{yaml}---\n\n{}\n", text.trim_end())
}

/// The `origin.importedAt` written in a base file's text, if any.
fn imported_at_of(content: &str) -> Option<String> {
    let yaml = syscribe_model::frontmatter::split_frontmatter(content).0?;
    let m: serde_yaml::Mapping = serde_yaml::from_str(yaml).ok()?;
    m.get("origin")?.get("importedAt")?.as_str().map(str::to_string)
}

/// A new overlay seeded by the importer for a new requirement (REQ-TRS-OVERLAY-010): `status: draft`, the
/// `--class`/`--domain` values and the `baseHash` of the base just written.
fn seeded_overlay(id: &str, base_hash: &str, req_class: &str, req_domain: &str) -> String {
    format!(
        "---\ntype: {}\noverlays: {id}\nbaseHash: {base_hash}\nstatus: draft\nreqClass: {req_class}\nreqDomain: {req_domain}\n---\n",
        overlay::OVERLAY_TYPE
    )
}

/// A package qualified name made of basic names only (`A::B`), as a package `import-reqif` creates must be.
fn is_package_qname(q: &str) -> bool {
    !q.is_empty()
        && q.split("::").all(|seg| {
            let mut c = seg.chars();
            c.next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_') && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        })
}

/// Write `content` to the base file `path` — the only writes the importer exemption covers.
fn write_base(path: &Path, content: &str) -> std::io::Result<()> {
    let _exempt = fsio::importer_exemption();
    if let Some(parent) = path.parent() {
        fsio::create_dir_all(parent)?;
    }
    fsio::write(path, content)
}

/// Import into an `importedFrom:` package (`label` is its label), or into a package that does not exist yet and is
/// created with `importedFrom: reqif` (`label` is `None`). See REQ-TRS-OVERLAY-010.
fn import_into_imported(model_root: &Path, elems: &[RawElement], opts: &ImportOptions, reqs: &[ImportedReq], label: Option<String>, into_dir: &Path) -> i32 {
    let document = Path::new(opts.file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| opts.file.to_string());
    let now = crate::claim::iso8601_now();
    let would = |done: &'static str, planned: &'static str| if opts.dry_run { planned } else { done };

    if label.is_none() {
        if !is_package_qname(opts.into) {
            eprintln!("import-reqif: --into '{}' is not a package qualified name (basic names joined by ::); nothing was written", opts.into);
            return 1;
        }
        let leaf = opts.into.rsplit("::").next().unwrap_or(opts.into);
        let index = into_dir.join("_index.md");
        if !opts.dry_run {
            if let Err(e) = write_base(&index, &format!("---\ntype: Package\nname: {leaf}\n{}: reqif\n---\n", overlay::IMPORTED_FROM)) {
                eprintln!("import-reqif: cannot write {}: {e}", index.display());
                return 1;
            }
        }
        println!("{} package {} (importedFrom: reqif)", would("created", "would create"), opts.into);
    }

    // The extRef join is limited to this package's subtree (ADR-SYS-OVERLAY-001 point 5): two imported
    // documents with overlapping foreign ids never touch each other's base files.
    let scope = fsio::lenient_abs(into_dir);
    let in_scope = |e: &&RawElement| fsio::lenient_abs(Path::new(&e.file_path)).starts_with(&scope);
    let scoped: Vec<&RawElement> = elems.iter().filter(in_scope).filter(|e| syscribe_model::resolver::Resolver::is_native_requirement(e)).collect();
    let mut existing: HashMap<String, &RawElement> = HashMap::new();
    for e in &scoped {
        for r in e.frontmatter.ext_ref.iter().flatten() {
            existing.insert(r.clone(), e);
        }
        if let Some(id) = &e.frontmatter.id {
            existing.entry(ext_ref_of(id)).or_insert(e);
        }
    }
    let pfx = format!("{}-", opts.id_prefix);
    let mut next = first_free_number(elems, &pfx);
    let (mut created, mut updated, mut skipped, mut failed, mut dups) = (0, 0, 0, 0, 0);
    let mut seen: HashSet<String> = HashSet::new();
    for r in reqs {
        let xr = ext_ref_of(&r.ext_id);
        if !seen.insert(xr.clone()) {
            eprintln!("import-reqif: duplicate identifier '{}' in the file — later object skipped", r.ext_id);
            dups += 1;
            continue;
        }
        if let Some(e) = existing.get(&xr) {
            let id = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
            let current = std::fs::read_to_string(&e.file_path).unwrap_or_default();
            let text_changed = e.frontmatter.name.as_deref() != Some(r.name.as_str()) || e.doc.trim() != r.text.trim();
            // Unchanged when re-rendering with the stamp already there gives the same bytes.
            let stamp = imported_at_of(&current).unwrap_or_else(|| now.clone());
            let same = render_base(&id, &r.name, &xr, &document, &stamp, &r.text) == current;
            if !opts.update || same {
                println!("exists {id} ({}){}", r.ext_id, if text_changed && !opts.update { " — text differs, use --update" } else { "" });
                skipped += 1;
                continue;
            }
            let new = render_base(&id, &r.name, &xr, &document, &now, &r.text);
            // The overlay is never touched; say when this change makes it stale.
            let stale = e
                .imported
                .as_deref()
                .and_then(|i| i.overlay.as_ref())
                .filter(|o| o.base_hash.as_deref().is_some_and(|h| h != overlay::base_hash_of_text(&new)))
                .map(|o| format!("; its overlay {} is now stale — review it, then `syscribe overlay accept {id}`", o.path))
                .unwrap_or_default();
            if !opts.dry_run {
                if let Err(err) = write_base(Path::new(&e.file_path), &new) {
                    eprintln!("import-reqif: cannot write {}: {err}", e.file_path);
                    failed += 1;
                    continue;
                }
            }
            println!("{} {id} ({}) — base rewritten from the source{stale}", would("updated", "would update"), r.ext_id);
            updated += 1;
            continue;
        }
        let id = format!("{pfx}{next:03}");
        next += 1;
        let fields = json!({ "id": id, "name": r.name, "extRef": [xr] });
        let plan = match plan_create_in(elems, Some(opts.into), None, "Requirement", Some(&fields), Some(r.text.as_str())) {
            Ok(p) => p,
            Err(e) => {
                let hint = if matches!(e, syscribe_model::mutate::CreateError::InvalidId(_)) {
                    " (a custom --id-prefix other than REQ-… must be listed under [ids.prefixes] Requirement in .syscribe.toml)"
                } else {
                    ""
                };
                eprintln!("import-reqif: cannot create {id} for {}: {e}{hint}", r.ext_id);
                failed += 1;
                break;
            }
        };
        let base_path = model_root.join(&plan.rel);
        let base = render_base(&id, &r.name, &xr, &document, &now, &r.text);
        let ov_path = match overlay::default_overlay_path(model_root, &base_path, Some(&id), false) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("import-reqif: cannot place the overlay of {id}: {e}");
                failed += 1;
                break;
            }
        };
        if opts.dry_run {
            println!("would create {id} ({}) {} — overlay {}", r.ext_id, r.name, ov_path.display());
            created += 1;
            continue;
        }
        if let Err(e) = write_base(&base_path, &base) {
            eprintln!("import-reqif: cannot write {}: {e}", base_path.display());
            failed += 1;
            break;
        }
        // An existing overlay is never modified (it cannot name a new id, which skips every overlay-named one,
        // but a hand-placed file at the default path is left alone too).
        let ov_note = if ov_path.exists() {
            format!(" — overlay {} exists, left unchanged", ov_path.display())
        } else {
            let seeded = seeded_overlay(&id, &overlay::base_hash_of_text(&base), opts.req_class, opts.req_domain);
            let res = ov_path.parent().map_or(Ok(()), fsio::create_dir_all).and_then(|()| fsio::write(&ov_path, seeded));
            if let Err(e) = res {
                eprintln!("import-reqif: created {id}, but cannot write its overlay {}: {e}", ov_path.display());
                failed += 1;
                continue;
            }
            format!(" — overlay {}", ov_path.display())
        };
        println!("created {id} ({}) {}{ov_note}", r.ext_id, r.name);
        created += 1;
    }

    // Requirements of this package whose object is no longer in the document (ADR-SYS-OVERLAY-001 point 5).
    let in_doc: HashSet<String> = reqs.iter().map(|r| ext_ref_of(&r.ext_id)).collect();
    let mut missing: Vec<(&RawElement, Vec<String>)> = scoped
        .iter()
        .filter_map(|e| {
            let refs: Vec<String> = e.frontmatter.ext_ref.iter().flatten().filter(|r| r.starts_with("reqif:")).cloned().collect();
            let joined_by_id = e.frontmatter.id.as_deref().is_some_and(|id| in_doc.contains(&ext_ref_of(id)));
            (!refs.is_empty() && !joined_by_id && !refs.iter().any(|r| in_doc.contains(r))).then_some((*e, refs))
        })
        .collect();
    missing.sort_by(|a, b| a.0.frontmatter.id.cmp(&b.0.frontmatter.id));
    let mut pruned = 0;
    for (e, refs) in &missing {
        let id = e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
        let ext: Vec<&str> = refs.iter().map(|r| r.trim_start_matches("reqif:")).collect();
        let ov = overlay::overlay_path(e).map(|p| format!("its overlay {p} is left in place and now raises E570 — decide what happens to it")).unwrap_or_else(|| "it had no overlay".to_string());
        if !opts.prune {
            println!("missing in source {id} ({}) — base kept; --prune deletes it", ext.join(", "));
            continue;
        }
        if !opts.dry_run {
            let _exempt = fsio::importer_exemption();
            if let Err(err) = fsio::remove_file(&e.file_path) {
                eprintln!("import-reqif: cannot delete {}: {err}", e.file_path);
                failed += 1;
                continue;
            }
        }
        println!("{} {id} ({}) — missing in source, base {} deleted; {ov}", would("pruned", "would prune"), ext.join(", "), e.file_path);
        pruned += 1;
    }

    let (c, u) = if opts.dry_run { ("Would create", "would update") } else { ("Created", "updated") };
    println!("{c} {created}, {u} {updated}, existing {skipped}, duplicate {dups}, failed {failed} ({} object(s) in {}).", reqs.len(), opts.file);
    if !missing.is_empty() {
        println!("Missing in source {}, {} {pruned}.", missing.len(), would("pruned", "would prune"));
    }
    i32::from(failed > 0)
}

// ── import-reqif --adopt (ADR-SYS-OVERLAY-001 point 10, REQ-TRS-OVERLAY-011) ─────────────────────────────────

pub struct AdoptOptions<'a> {
    /// The package to adopt (qualified name).
    pub package: &'a str,
    /// The `importedFrom:` label to set (default `reqif`).
    pub label: &'a str,
    pub dry_run: bool,
}

/// What `--adopt` does to one element file.
struct AdoptFile {
    base_path: PathBuf,
    /// The new base text, when it changes.
    new_base: Option<String>,
    /// The overlay to create, and its text.
    overlay: Option<(PathBuf, String)>,
    moved: Vec<String>,
    body_copied: bool,
}

/// `import-reqif --adopt <package>`: convert an existing package of requirements, imported with an earlier
/// `import-reqif` and edited since, to an `importedFrom:` package whose local fields live in overlays. Nothing is
/// written unless the whole plan can be made. Returns the exit code.
pub fn cmd_adopt(model_root: &Path, elems: &[RawElement], opts: &AdoptOptions) -> i32 {
    let fail = |m: String| {
        eprintln!("import-reqif --adopt: {m}; nothing was written");
        1
    };
    let label = opts.label.trim();
    if label.is_empty() || label.contains(['\n', '\r']) {
        return fail("--label must be a non-empty, one-line name of the source (e.g. reqif, dng, polarion)".to_string());
    }
    let pkg_dir = model_root.join(opts.package.replace("::", "/"));
    if !is_package_qname(opts.package) || !pkg_dir.is_dir() {
        return fail(format!("no package {} ({} is not a directory)", opts.package, pkg_dir.display()));
    }
    let tree = ReadOnlyTree::from_elements(elems);
    if let Some(l) = tree.subtree_label(&pkg_dir) {
        return fail(format!("{} is already imported (importedFrom: {l}) — adopting is a one-time switch", opts.package));
    }
    let scope = fsio::lenient_abs(&pkg_dir);
    let in_scope: Vec<&RawElement> = elems.iter().filter(|e| fsio::lenient_abs(Path::new(&e.file_path)).starts_with(&scope)).collect();
    if let Some(e) = in_scope.iter().find(|e| overlay::is_imported(e)) {
        return fail(format!("{} contains the imported element {} (importedFrom: {})", opts.package, e.qualified_name, overlay::label(e).unwrap_or("")));
    }
    let named = overlay::named_ids(elems);
    let label_yaml = serde_yaml::to_string(&serde_yaml::Value::String(label.to_string())).map(|y| y.trim_end().to_string()).unwrap_or_else(|_| label.to_string());

    // One element per file (a file the walker expands into several elements is adopted once).
    let mut files: Vec<&RawElement> = Vec::new();
    let mut seen_files: BTreeSet<&str> = BTreeSet::new();
    for e in &in_scope {
        if seen_files.insert(e.file_path.as_str()) {
            files.push(e);
        }
    }
    files.sort_by(|a, b| a.file_path.cmp(&b.file_path));

    let root_index = pkg_dir.join("_index.md");
    let mut plan: Vec<AdoptFile> = Vec::new();
    let mut root_seen = false;
    for e in files {
        let path = Path::new(&e.file_path);
        let is_pkg = path.file_name().is_some_and(|n| n == "_index.md");
        let is_root = is_pkg && fsio::lenient_abs(path) == fsio::lenient_abs(&root_index);
        root_seen |= is_root;
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(err) => return fail(format!("cannot read {}: {err}", e.file_path)),
        };
        let split = match overlay::split_local_fields(&text, is_pkg) {
            Ok(s) => s,
            Err(why) => return fail(format!("cannot adopt {}: {why}", e.file_path)),
        };
        let mut base = split.base.clone();
        if is_root {
            match overlay::add_frontmatter_line(&base, &format!("{}: {label_yaml}", overlay::IMPORTED_FROM)) {
                Some(b) => base = b,
                None => return fail(format!("cannot adopt {}: it has no frontmatter", e.file_path)),
            }
        }
        let body_copied = !is_pkg && body_is_enriched(&split.body);
        let mut ov = None;
        if !split.local_keys.is_empty() || body_copied {
            let is_req = matches!(e.frontmatter.element_type, Some(syscribe_model::element::ElementType::Requirement));
            if !is_pkg && !is_req {
                return fail(format!(
                    "{} is a {} with local fields ({}); only Requirement and Package files can have an overlay — move it out \
                     of {} first",
                    e.file_path,
                    e.frontmatter.element_type.as_ref().map(|t| t.name()).unwrap_or("element"),
                    split.local_keys.join(", "),
                    opts.package
                ));
            }
            let target = if is_pkg {
                e.qualified_name.clone()
            } else {
                match e.frontmatter.id.clone() {
                    Some(id) => id,
                    None => return fail(format!("{} has no id, and an overlay names a requirement by its id", e.file_path)),
                }
            };
            let ov_path = match overlay::default_overlay_path(model_root, path, (!is_pkg).then_some(target.as_str()), is_pkg) {
                Ok(p) => p,
                Err(err) => return fail(err),
            };
            if ov_path.exists() {
                return fail(format!("an overlay of {target} already exists ({})", ov_path.display()));
            }
            if named.contains(&target) {
                return fail(format!("an overlay already names {target} (see `syscribe overlay list`)"));
            }
            let target_yaml = serde_yaml::to_string(&serde_yaml::Value::String(target.clone())).map(|y| y.trim_end().to_string()).unwrap_or(target);
            let mut ov_text = format!(
                "---\ntype: {}\noverlays: {target_yaml}\nbaseHash: {}\n{}---\n",
                overlay::OVERLAY_TYPE,
                overlay::base_hash_of_text(&base),
                split.local_yaml
            );
            if body_copied {
                ov_text.push('\n');
                ov_text.push_str(split.body.trim_end());
                ov_text.push('\n');
            }
            ov = Some((ov_path, ov_text));
        }
        plan.push(AdoptFile { new_base: (base != text).then_some(base), base_path: path.to_path_buf(), overlay: ov, moved: split.local_keys, body_copied });
    }
    if !root_seen {
        let leaf = opts.package.rsplit("::").next().unwrap_or(opts.package);
        plan.insert(
            0,
            AdoptFile {
                base_path: root_index.clone(),
                new_base: Some(format!("---\ntype: Package\nname: {leaf}\n{}: {label_yaml}\n---\n", overlay::IMPORTED_FROM)),
                overlay: None,
                moved: Vec::new(),
                body_copied: false,
            },
        );
    }

    // Report the plan (and, unless a dry run, carry it out): overlays first, then the base files under the
    // importer exemption, the package's `importedFrom:` last of all.
    let (verb_move, verb_mark) = if opts.dry_run { ("would move", "would set") } else { ("moved", "set") };
    let mut copied: Vec<String> = Vec::new();
    for f in &plan {
        if let Some((ov_path, _)) = &f.overlay {
            let what = if f.moved.is_empty() { "no field".to_string() } else { f.moved.join(", ") };
            let body = if f.body_copied { "; body copied to local notes" } else { "" };
            println!("{verb_move} {what} from {} to {}{body}", f.base_path.display(), ov_path.display());
        }
        if f.body_copied {
            copied.push(f.base_path.display().to_string());
        }
    }
    println!("{verb_mark} importedFrom: {label} on {}", root_index.display());
    if !opts.dry_run {
        for f in &plan {
            if let Some((ov_path, text)) = &f.overlay {
                let res = ov_path.parent().map_or(Ok(()), fsio::create_dir_all).and_then(|()| fsio::write(ov_path, text));
                if let Err(err) = res {
                    eprintln!("import-reqif --adopt: cannot write {}: {err}", ov_path.display());
                    return 1;
                }
            }
        }
        // The package's own `_index.md` (which declares `importedFrom:`) is written last: until then the
        // package is still native and a failed run leaves no half-imported package.
        let mut ordered: Vec<&AdoptFile> = plan.iter().filter(|f| f.base_path != root_index).collect();
        ordered.extend(plan.iter().filter(|f| f.base_path == root_index));
        for f in ordered {
            if let Some(b) = &f.new_base {
                if let Err(err) = write_base(&f.base_path, b) {
                    eprintln!("import-reqif --adopt: cannot write {}: {err}", f.base_path.display());
                    return 1;
                }
            }
        }
    }
    let overlays = plan.iter().filter(|f| f.overlay.is_some()).count();
    println!(
        "{} {}: {overlays} overlay(s), {} base file(s) changed, {} body(ies) copied to local notes.",
        if opts.dry_run { "Would adopt" } else { "Adopted" },
        opts.package,
        plan.iter().filter(|f| f.new_base.is_some()).count(),
        copied.len()
    );
    if !copied.is_empty() {
        println!("Bodies extended locally, now kept in the overlay's local notes (the next --update rewrites the base text):");
        for c in &copied {
            println!("  {c}");
        }
    }
    0
}
