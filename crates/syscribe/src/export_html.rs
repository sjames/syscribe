//! `syscribe export-html` — generate a self-contained, offline, multi-file
//! static HTML site for the whole model (REQ-TRS-HTML-001..007).
//!
//! Every asset (stylesheet, Mermaid runtime, search) is bundled and referenced
//! by a relative path, so the output works directly from `file://` with no web
//! server and no network access. Search avoids `fetch()` (blocked for local
//! files) by embedding the element index inline in `index.html`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::{ElementType, RawElement, RawFrontmatter};
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::{self, Severity, ValidationResult};

use crate::coverage::coverage_summary;

/// Bundled offline assets (`include_str!` so the binary is self-contained).
const DEFAULT_CSS: &str = include_str!("../assets/export/style.css");
const SEARCH_JS: &str = include_str!("../assets/export/search.js");
const MERMAID_JS: &str = include_str!("../assets/export/mermaid.min.js");

/// The frontmatter (camelCase) keys whose values are cross-references to other
/// elements; their cells render as links when the target resolves.
const REF_KEYS: &[&str] = &[
    "supertype",
    "typedBy",
    "subsets",
    "references",
    "crosses",
    "redefines",
    "verifies",
    "derivedFrom",
    "satisfies",
    "allocatedFrom",
    "allocatedTo",
];

// ── small helpers ───────────────────────────────────────────────────────────

/// Map a qualified name to its element-page file stem.
fn sanitize(qname: &str) -> String {
    qname.replace("::", "__").replace('/', "__")
}

/// Escape text for safe inclusion in HTML (matches `ui.rs::html_escape`).
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The element-type label, e.g. `Requirement`, or `None` when untyped.
fn type_str(fm: &RawFrontmatter) -> Option<String> {
    serde_json::to_value(&fm.element_type)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
}

/// Model text is not trusted (peer repos, plugins and annotated source feed it), and the result is
/// emitted unescaped into the page, so raw HTML in a body is shown as text and a link or image
/// whose target uses a script-capable scheme is pointed at `#`.
fn neutralize<'a>(event: pulldown_cmark::Event<'a>) -> pulldown_cmark::Event<'a> {
    use pulldown_cmark::{CowStr, Event, Tag};
    let unsafe_target = |d: &str| {
        let t: String = d.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect::<String>().to_ascii_lowercase();
        t.starts_with("javascript:") || t.starts_with("vbscript:") || t.starts_with("data:")
    };
    match event {
        Event::Html(s) | Event::InlineHtml(s) => Event::Text(s),
        Event::Start(Tag::Link { link_type, dest_url, title, id }) if unsafe_target(&dest_url) => {
            Event::Start(Tag::Link { link_type, dest_url: CowStr::Borrowed("#"), title, id })
        }
        Event::Start(Tag::Image { link_type, dest_url, title, id }) if unsafe_target(&dest_url) => {
            Event::Start(Tag::Image { link_type, dest_url: CowStr::Borrowed("#"), title, id })
        }
        other => other,
    }
}

/// Render Markdown to HTML. Fenced ` ```mermaid ` blocks become
/// `<pre class="mermaid">…</pre>` (rendered client-side); everything else goes
/// through pulldown-cmark with tables/strikethrough/tasklists enabled. Mirrors
/// `syscribe-server`'s `ui.rs::markdown_to_html`.
fn markdown_to_html(md: &str) -> String {
    use pulldown_cmark::{html, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};

    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(md, opts);
    let mut events: Vec<Event<'_>> = Vec::new();
    let mut in_mermaid = false;

    for event in parser {
        match &event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(lang)))
                if lang.as_ref() == "mermaid" =>
            {
                in_mermaid = true;
                events.push(Event::Html(CowStr::Borrowed("<pre class=\"mermaid\">")));
            }
            Event::End(TagEnd::CodeBlock) if in_mermaid => {
                in_mermaid = false;
                events.push(Event::Html(CowStr::Borrowed("</pre>")));
            }
            // Inside a mermaid block emit the raw source text (escaped by
            // push_html), not a syntax-highlighted code element.
            Event::Text(t) if in_mermaid => {
                events.push(Event::Html(CowStr::Boxed(esc(t).into_boxed_str())));
            }
            _ => events.push(neutralize(event)),
        }
    }

    let mut out = String::with_capacity(md.len() * 2);
    html::push_html(&mut out, events.into_iter());
    out
}

/// Recursively drop `null` object members (so only set frontmatter shows).
fn strip_nulls(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(_, val)| !val.is_null())
                .map(|(k, val)| (k, strip_nulls(val)))
                .collect(),
        ),
        Value::Array(arr) => Value::Array(arr.into_iter().map(strip_nulls).collect()),
        other => other,
    }
}

/// Render a non-reference JSON frontmatter value as escaped display text.
fn render_value(v: &serde_json::Value) -> String {
    use serde_json::Value;
    match v {
        Value::String(s) => esc(s),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Null => String::new(),
        Value::Array(arr) => arr.iter().map(render_value).collect::<Vec<_>>().join(", "),
        Value::Object(_) => esc(&serde_json::to_string(v).unwrap_or_default()),
    }
}

/// Collect the string cross-references from a JSON value (a string or an array
/// of strings / objects with a string member).
fn ref_strings(v: &serde_json::Value) -> Vec<String> {
    use serde_json::Value;
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(arr) => arr.iter().flat_map(ref_strings).collect(),
        _ => Vec::new(),
    }
}

/// Render a set of cross-references as a comma-joined cell: each reference that
/// resolves becomes a link to its element page; unresolved ones stay plain text.
fn render_refs(
    refs: &[String],
    elements: &[RawElement],
    resolver: &Resolver,
    rel_root: &str,
) -> String {
    refs.iter()
        .map(|r| match resolver.resolve_ref(elements, r) {
            Some(target) => format!(
                "<a class=\"refs\" href=\"{}elements/{}.html\">{}</a>",
                rel_root,
                sanitize(&target.qualified_name),
                esc(r)
            ),
            None => format!("<span class=\"unresolved\">{}</span>", esc(r)),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// ── navigation ───────────────────────────────────────────────────────────────

/// Build the `<nav class="sitenav">` namespace tree. `current` marks the active
/// element page (empty for non-element pages).
///
/// The tree is *focused*, not complete (GH #225): embedding every qualified name
/// in every page made the site O(N²). A page lists the top-level packages, the
/// siblings along the path to `current`, and `current`'s own children; the full
/// listing lives once in `all-elements.html`.
fn build_nav(elements: &[RawElement], rel_root: &str, current: &str) -> String {
    let mut qnames: Vec<&str> = elements
        .iter()
        .map(|e| e.qualified_name.as_str())
        .filter(|q| !q.is_empty())
        .collect();
    qnames.sort_unstable();

    // `q` is shown when its parent is the root, or is `current` or one of its ancestors.
    let shown = |q: &str| match q.rsplit_once("::") {
        None => true,
        Some((parent, _)) => {
            current == parent || current.strip_prefix(parent).is_some_and(|r| r.starts_with("::"))
        }
    };

    let mut out = String::from("<nav class=\"sitenav\">\n<h2>Model</h2>\n<ul>\n");
    out.push_str(&format!(
        "<li><a href=\"{rel_root}index.html\" class=\"pkg\">Overview</a></li>\n\
<li><a href=\"{rel_root}all-elements.html\" class=\"pkg\">All elements</a></li>\n"
    ));
    for q in qnames.into_iter().filter(|q| shown(q)) {
        out.push_str(&nav_item(q, rel_root, current));
    }
    out.push_str("</ul>\n<h2>Reports</h2>\n<ul>\n");
    for (name, label) in [
        ("validation", "Validation"),
        ("coverage", "Coverage"),
        ("traceability", "Traceability"),
        ("heat", "Heat tables"),
    ] {
        out.push_str(&format!(
            "<li><a href=\"{rel_root}reports/{name}.html\">{label}</a></li>\n"
        ));
    }
    out.push_str("</ul>\n</nav>\n");
    out
}

fn nav_item(q: &str, rel_root: &str, current: &str) -> String {
    let depth = q.matches("::").count();
    let leaf = q.rsplit("::").next().unwrap_or(q);
    let active = if q == current { " active" } else { "" };
    format!(
        "<li style=\"padding-left:{}rem\"><a class=\"el{active}\" href=\"{rel_root}elements/{}.html\">{}</a></li>\n",
        depth as f32 * 0.6,
        sanitize(q),
        esc(leaf),
    )
}

/// The complete, indented element listing, written once (GH #225).
fn all_elements_page(elements: &[RawElement]) -> String {
    let rel_root = "";
    let mut qnames: Vec<&str> = elements
        .iter()
        .map(|e| e.qualified_name.as_str())
        .filter(|q| !q.is_empty())
        .collect();
    qnames.sort_unstable();
    let mut body = String::from("<h1>All elements</h1>\n<ul class=\"allel\" style=\"list-style:none\">\n");
    for q in qnames {
        body.push_str(&nav_item(q, rel_root, ""));
    }
    body.push_str("</ul>\n");
    page_shell("All elements", rel_root, &build_nav(elements, rel_root, ""), &body, "", "")
}

// ── page shell ───────────────────────────────────────────────────────────────

/// Wrap a body in the full HTML document, including the shared stylesheet and
/// the offline Mermaid runtime + init. `head_extra` / `tail_extra` allow the
/// index page to inject the inline search index and `search.js`.
fn page_shell(
    title: &str,
    rel_root: &str,
    nav: &str,
    body: &str,
    head_extra: &str,
    tail_extra: &str,
) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n\
<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<title>{title}</title>\n\
<link rel=\"stylesheet\" href=\"{rel_root}style.css\">\n{head_extra}</head>\n\
<body>\n<div class=\"layout\">\n{nav}<main class=\"content\">\n{body}\n\
<footer>Generated by syscribe export-html.</footer>\n</main>\n</div>\n\
<script src=\"{rel_root}mermaid.min.js\"></script>\n\
<script>mermaid.initialize({{startOnLoad:true}});</script>\n{tail_extra}</body>\n</html>\n",
        title = esc(title),
    )
}

// ── element pages ─────────────────────────────────────────────────────────────

/// The user-defined links entering `target`, grouped by label (the declared
/// `inverse`, else `<type> (inbound)`), each a sorted list of source labels (id,
/// else qname). Ordered by label.
fn inbound_custom_links(
    target: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
) -> Vec<(String, Vec<String>)> {
    use syscribe_model::link_types::{active, label, parse_links, LinksField};
    let reg = active();
    let mut by_label: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for src in elements {
        let LinksField::Entries(entries) = parse_links(&src.frontmatter) else { continue };
        for entry in entries.into_iter().filter(|e| e.key_ok) {
            let hits = entry.targets.unwrap_or_default().iter().any(|t| {
                resolver.resolve_ref(elements, t).is_some_and(|x| x.qualified_name == target.qualified_name)
            });
            if hits {
                let l = reg
                    .get(&entry.key)
                    .map(|d| d.inbound_label())
                    .unwrap_or_else(|| format!("{} (inbound)", entry.key));
                by_label.entry(l).or_default().push(label(src));
            }
        }
    }
    by_label
        .into_iter()
        .map(|(l, mut v)| {
            v.sort();
            v.dedup();
            (l, v)
        })
        .collect()
}

fn element_page(
    elem: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
    result: &ValidationResult,
    config: &ValidateConfig,
) -> String {
    let rel_root = "../";
    let fm = &elem.frontmatter;
    let ty = type_str(fm).unwrap_or_else(|| "Element".to_string());
    let name = fm.name.clone().unwrap_or_else(|| elem.qualified_name.clone());

    let mut body = String::new();
    body.push_str(&format!(
        "<h1>{} <span class=\"badge badge-{}\">{}</span></h1>\n",
        esc(&name),
        esc(&ty.to_lowercase()),
        esc(&ty),
    ));

    // Identity / status line.
    body.push_str("<div class=\"meta\"><code>");
    body.push_str(&esc(&elem.qualified_name));
    body.push_str("</code>");
    if let Some(id) = &fm.id {
        body.push_str(&format!(" · id <code>{}</code>", esc(id)));
    }
    if let Some(status) = &fm.status {
        body.push_str(&format!(" · status {}", esc(status)));
        if let Some(o) = syscribe_model::overlay::field_origin(elem, "status") {
            body.push_str(&format!(" <span class=\"origin\">({})</span>", o.as_str()));
        }
    }
    if let Some(url) = config.hosted_url_for(
        &elem.file_path,
        &elem.qualified_name,
        fm.id.as_deref().unwrap_or(""),
    ) {
        body.push_str(&format!(" · <a href=\"{}\">source</a>", esc(&url)));
    }
    body.push_str("</div>\n");

    // An imported element (ADR-SYS-OVERLAY-001 point 8, REQ-TRS-OVERLAY-009): its source and its overlay.
    if let Some(info) = elem.imported.as_deref() {
        body.push_str(&format!("<div class=\"imported\">imported from <b>{}</b>", esc(&info.label)));
        for (k, v) in info.origin_pairs() {
            body.push_str(&format!(" · {} <code>{}</code>", esc(&k), esc(&v)));
        }
        match (info.overlay.as_ref(), info.overlay_state()) {
            (Some(ov), Some(state)) => {
                let path = config
                    .model_root
                    .as_deref()
                    .and_then(|r| std::path::Path::new(&ov.path).strip_prefix(r).ok())
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| ov.path.clone());
                body.push_str(&format!(" · overlay <code>{}</code> <span class=\"overlay-{state}\">{state}</span>", esc(&path)));
            }
            _ => body.push_str(" · no overlay"),
        }
        body.push_str("</div>\n");
    }

    // Frontmatter table.
    let fm_json = strip_nulls(serde_json::to_value(fm).unwrap_or(serde_json::Value::Null));
    if let serde_json::Value::Object(map) = &fm_json {
        let mut rows = String::new();
        for (key, val) in map {
            // Identity already shown in the header / meta line; `links` is
            // rendered per link type below.
            // `amendments` (GH #454) gets its own table below.
            if matches!(key.as_str(), "type" | "name" | "id" | "status" | "links")
                || (key == "linkProvenance" && !syscribe_model::link_provenance::parse(fm).0.is_empty())
                || (key == "amendments" && syscribe_model::amendments::hosts(fm.element_type.as_ref()))
            {
                continue;
            }
            let cell = if REF_KEYS.contains(&key.as_str()) {
                render_refs(&ref_strings(val), elements, resolver, rel_root)
            } else {
                render_value(val)
            };
            if cell.is_empty() {
                continue;
            }
            // Where the field of an imported element came from: base, overlay or default.
            let cell = match syscribe_model::overlay::field_origin(elem, key) {
                Some(o) => format!("{cell} <span class=\"origin\">({})</span>", o.as_str()),
                None => cell,
            };
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>\n",
                esc(key),
                cell
            ));
        }
        // User-defined links (REQ-TRS-LINKTYPE-009): one row per link type,
        // `links.<type>`, its targets rendered as linked refs like `satisfies`.
        if let syscribe_model::link_types::LinksField::Entries(entries) =
            syscribe_model::link_types::parse_links(fm)
        {
            for entry in entries.into_iter().filter(|e| e.key_ok) {
                let targets = entry.targets.unwrap_or_default();
                if targets.is_empty() {
                    continue;
                }
                rows.push_str(&format!(
                    "<tr><td>links.{}</td><td>{}</td></tr>\n",
                    esc(&entry.key),
                    render_refs(&targets, elements, resolver, rel_root)
                ));
            }
        }
        if !rows.is_empty() {
            body.push_str("<h2>Frontmatter</h2>\n<table class=\"fm-table\">\n");
            body.push_str(&rows);
            body.push_str("</table>\n");
        }
    }

    // A Configuration's effective entries and where each comes from: own, inherited from an ancestor, or an override
    // of an ancestor's value, marked as `show` marks it (GH #626, `REQ-TRS-CFGVAL-017`).
    if fm.element_type == Some(syscribe_model::element::ElementType::Configuration) {
        if let Some(idx) = elements.iter().position(|e| std::ptr::eq(e, elem)) {
            body.push_str(&configuration_entries(&syscribe_model::provenance::provenance(elements, idx)));
        }
    }

    // Computed reverse indices, keyed by stable id else qname.
    let key = fm.id.as_deref().unwrap_or(elem.qualified_name.as_str());
    let mut computed = String::new();
    let mut add_computed = |label: &str, list: Option<&Vec<String>>| {
        if let Some(items) = list {
            if !items.is_empty() {
                computed.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td></tr>\n",
                    label,
                    render_refs(items, elements, resolver, rel_root)
                ));
            }
        }
    };
    add_computed("verifiedBy", result.verified_by.get(key));
    add_computed("derivedChildren", result.derived_children.get(key));
    add_computed("allocatedFrom", result.allocated_from.get(key));
    // Inbound user-defined links (REQ-TRS-LINKTYPE-009), under the type's inverse
    // or `<type> (inbound)` — as the `links` command lists them.
    for (label, sources) in inbound_custom_links(elem, elements, resolver) {
        add_computed(&esc(&label), Some(&sources));
    }
    if !computed.is_empty() {
        body.push_str("<h2>Computed references</h2>\n<table class=\"fm-table\">\n");
        body.push_str(&computed);
        body.push_str("</table>\n");
    }

    // Link provenance (ADR-SYS-LINKPROV-001).
    // An element without a file of its own keeps them on its anchor (GH #575).
    let provenance = syscribe_model::link_provenance::entries_for(elements, elem);
    if !provenance.is_empty() {
        body.push_str("<section id=\"link-provenance\">\n<h2>Link provenance</h2>\n<table class=\"fm-table\">\n<tr><th>Target</th><th>State</th><th>Provenance</th></tr>\n");
        for (target, e) in &provenance {
            let shown = if resolver.resolve_ref(elements, target).is_some() { render_refs(std::slice::from_ref(target), elements, resolver, rel_root) } else { format!("<code>{}</code>", esc(target)) };
            body.push_str(&format!("<tr><td>{shown}</td><td>{}</td><td>{}</td></tr>\n", e.state(&[]).name(), esc(&crate::linkreview::describe(e))));
        }
        body.push_str("</table>\n</section>\n");
    }

    // Amendment history (GH #454): one row per well-formed entry, in authored order; a `ref` that
    // names an element links to its page.
    let (amendments, _) = syscribe_model::amendments::parse(elem);
    if !amendments.is_empty() {
        body.push_str("<section id=\"amendments\">\n<h2>Amendments</h2>\n<table class=\"fm-table\">\n<tr><th>Date</th><th>Kind</th><th>By</th><th>Reason</th><th>Ref</th></tr>\n");
        for a in &amendments {
            let reference = match a.reference.as_deref() {
                Some(r) if resolver.resolve_ref(elements, r).is_some() => render_refs(&[r.to_string()], elements, resolver, rel_root),
                Some(r) => format!("<code>{}</code>", esc(r)),
                None => String::new(),
            };
            body.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                esc(&a.date),
                esc(&a.kind),
                esc(&a.by),
                esc(&a.reason),
                reference
            ));
        }
        body.push_str("</table>\n</section>\n");
    }

    // Documentation (rendered Markdown — also yields mermaid <pre> blocks).
    if !elem.doc.trim().is_empty() {
        body.push_str("<div class=\"doc\">\n");
        // Item anchors `{#slug}` become HTML anchors `id="item-<slug>"` (GH #453).
        // The token goes through Markdown as private-use-delimited text, then becomes the
        // anchor (only a well-formed slug matches, so model text cannot inject markup).
        // Value references `{{Elem.attr}}` render as the value and its unit (GH #452).
        let doc = syscribe_model::value_refs::render(elements, resolver, &elem.doc);
        let doc = syscribe_model::req_items::rewrite_anchors(&doc, |slug| format!("\u{E000}{slug}\u{E001}"));
        let html = markdown_to_html(&doc);
        let anchor_re = regex::Regex::new("\u{E000}([a-z][a-z0-9-]*)\u{E001}").unwrap();
        body.push_str(&anchor_re.replace_all(&html, "<a id=\"item-$1\"></a>"));
        body.push_str("</div>\n");
    }

    // The overlay body of an imported element: its local notes, after the source text (REQ-TRS-OVERLAY-009).
    if let Some(notes) = syscribe_model::overlay::local_notes(elem) {
        let notes = syscribe_model::value_refs::render(elements, resolver, notes);
        body.push_str("<section id=\"local-notes\">\n<h2>Local notes</h2>\n<div class=\"doc\">\n");
        body.push_str(&markdown_to_html(&notes));
        body.push_str("</div>\n</section>\n");
    }

    // Members (REQ-TRS-PKG-001, GH #120) — the element's direct children, generated
    // from the directory tree (never from `_index.md` prose), each linking to its
    // element page. Always present for a package (explicit empty state); for any
    // other type only when it owns children — the same rule as `show`.
    let members = syscribe_model::members::direct_members(elements, &elem.qualified_name);
    if syscribe_model::members::is_package(elem) || !members.is_empty() {
        body.push_str(&format!("<section id=\"members\">\n<h2>Members ({})</h2>\n", members.len()));
        if members.is_empty() {
            body.push_str("<p class=\"empty\">No members.</p>\n");
        } else {
            body.push_str("<table class=\"fm-table\">\n<tr><th>Element</th><th>Type</th><th>Name</th><th>Status</th></tr>\n");
            for m in &members {
                body.push_str(&format!(
                    "<tr><td><a href=\"{}elements/{}.html\">{}</a></td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                    rel_root,
                    sanitize(&m.qualified_name),
                    esc(syscribe_model::members::member_label(m)),
                    esc(&type_str(&m.frontmatter).unwrap_or_else(|| "—".to_string())),
                    esc(m.frontmatter.name.as_deref().unwrap_or("—")),
                    esc(m.frontmatter.status.as_deref().unwrap_or("—")),
                ));
            }
            body.push_str("</table>\n");
        }
        body.push_str("</section>\n");
    }

    // Diagrams: Mermaid is already in the rendered doc; an inline `PlantUML`
    // body likewise. Everything else follows the `REQ-TRS-VIS-010` fallback
    // chain: a fully pinned IR drawn by `vis::svg`, else a companion SVG, else
    // a PlantUML-rendered SVG, else a placeholder — the server never computes
    // a layout.
    if matches!(fm.element_type, Some(ElementType::Diagram))
        && !matches!(fm.diagram_kind.as_deref(), Some("Mermaid") | Some("PlantUML"))
    {
        body.push_str(&diagram_embed(elem, elements, resolver, config));
    }

    let nav = build_nav(elements, rel_root, &elem.qualified_name);
    page_shell(&name, rel_root, &nav, &body, "", "")
}

// ── diagrams ───────────────────────────────────────────────────────────────

/// The `<div class="diagram …">` for a `Diagram` element, by the first
/// applicable rule of `REQ-TRS-VIS-010`'s fallback chain as `REQ-TRS-VIS-016`
/// reduced it:
///
/// 1. the Diagram IR has shapes: it is drawn by `vis::svg` — from its pins
///    when fully pinned, else laid out by the embedded ELK — with `[links]`
///    hyperlinks on the shapes;
/// 2. else a companion SVG (`svgMode: companion` or `svgFile:` set; default
///    `<stem>.svg` beside the `.md`) that exists on disk is embedded;
/// 3. else a PlantUML-rendered `.svg` beside the companion `.puml`
///    (`pumlFile:`, default `<stem>.puml`, same stem with `.svg`) is embedded;
/// 4. else a placeholder names the diagram, its kind and subject and points
///    the reader at the syscribe-server browser.
/// The "Configuration entries" table: each effective selection and parameter value with its source.
fn configuration_entries(p: &syscribe_model::provenance::ConfigProvenance) -> String {
    use syscribe_model::provenance::Source;
    let row = |item: &str, value: String, source: &Source, stage: Option<&str>| {
        let class = match source {
            Source::Override { .. } => " class=\"override\"",
            Source::Inherited { .. } => " class=\"inherited\"",
            _ => "",
        };
        let stage = stage.map(|s| format!(" ({})", esc(s))).unwrap_or_default();
        format!("<tr{class}><td><code>{}</code></td><td>{}</td><td>{}{stage}</td></tr>\n", esc(item), esc(&value), esc(&source.describe()))
    };
    let mut rows = String::new();
    for s in &p.selections {
        rows.push_str(&row(&s.feature, s.selected.to_string(), &s.source, s.stage.as_deref()));
    }
    for q in &p.parameters {
        let v = match &q.value {
            serde_yaml::Value::String(t) => t.clone(),
            serde_yaml::Value::Bool(b) => b.to_string(),
            serde_yaml::Value::Number(n) => n.to_string(),
            other => serde_json::to_string(other).unwrap_or_default(),
        };
        rows.push_str(&row(&q.key, v, &q.source, q.stage.as_deref()));
    }
    if rows.is_empty() {
        return String::new();
    }
    format!(
        "<h2>Configuration entries</h2>\n<p class=\"meta\">Each effective feature selection and parameter value, and where it comes from; \
         an entry marked <em>overrides</em> changes the value of the <code>derivedFrom:</code> ancestor named.</p>\n\
         <table class=\"fm-table config-entries\">\n<tr><th>Feature / parameter</th><th>Value</th><th>Source</th></tr>\n{rows}</table>\n"
    )
}

fn diagram_embed(elem: &RawElement, elements: &[RawElement], resolver: &Resolver, config: &ValidateConfig) -> String {
    let fm = &elem.frontmatter;
    let md_path = Path::new(&elem.file_path);
    let md_dir = md_path.parent().unwrap_or(Path::new("."));

    if let Some((mut graph, _issues)) = syscribe_model::vis::build_graph_with(elem, elements, resolver, &config.cyber) {
        if let Some(root) = config.model_root.as_deref() {
            syscribe_model::vis::flow::apply(&mut graph, &syscribe_model::vis::flow::DiagramConfig::load(root));
        }
        if !graph.nodes.is_empty() {
            let links = crate::diagram_export::link_resolver(elements, resolver, config);
            match syscribe_model::vis::render_svg(&graph, &links) {
                Ok(svg) => {
                    let class = if graph.is_fully_pinned() { "diagram diagram-pinned" } else { "diagram diagram-laid-out" };
                    return format!("<div class=\"{class}\">\n{}\n</div>\n", svg.trim());
                }
                Err(e) => eprintln!("warning: {}: {e}; falling back to a companion picture", elem.qualified_name),
            }
        }
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    if fm.svg_mode.as_deref() == Some("companion") || fm.svg_file.is_some() {
        candidates.push(match &fm.svg_file {
            Some(sf) => md_dir.join(sf.trim_start_matches("./")),
            None => md_path.with_extension("svg"),
        });
    }
    let puml = match &fm.puml_file {
        Some(pf) => md_dir.join(pf.trim_start_matches("./")),
        None => md_path.with_extension("puml"),
    };
    candidates.push(puml.with_extension("svg"));

    for path in candidates {
        if let Ok(svg) = std::fs::read_to_string(&path) {
            let svg = strip_xml_prolog(&svg);
            if svg.contains("<svg") {
                return format!("<div class=\"diagram\">\n{}\n</div>\n", svg.trim());
            }
        }
    }

    let name = fm.name.clone().unwrap_or_else(|| elem.qualified_name.rsplit("::").next().unwrap_or(&elem.qualified_name).to_string());
    let kind = fm.diagram_kind.as_deref().unwrap_or("Custom");
    let subject = fm.subject.as_deref().unwrap_or("—");
    format!(
        "<div class=\"diagram diagram-placeholder\">\n<p><strong>{}</strong> · {} diagram · subject <code>{}</code></p>\n<p>Open this diagram in the syscribe-server browser to lay it out.</p>\n</div>\n",
        esc(&name),
        esc(kind),
        esc(subject),
    )
}

/// Drop a leading `<?xml …?>` declaration and `<!DOCTYPE …>` so a standalone
/// SVG file can be inlined into an HTML document.
fn strip_xml_prolog(svg: &str) -> String {
    let mut s = svg.trim_start();
    loop {
        if s.starts_with("<?xml") {
            match s.find("?>") {
                Some(i) => s = s[i + 2..].trim_start(),
                None => break,
            }
        } else if s.starts_with("<!DOCTYPE") {
            match s.find('>') {
                Some(i) => s = s[i + 1..].trim_start(),
                None => break,
            }
        } else {
            break;
        }
    }
    s.to_string()
}

// ── reports ────────────────────────────────────────────────────────────────

fn validation_report(
    elements: &[RawElement],
    result: &ValidationResult,
    file_to_qname: &BTreeMap<&str, &str>,
) -> String {
    let rel_root = "../";
    let mut body = String::from("<h1>Validation</h1>\n");
    body.push_str(&format!(
        "<p>{} finding(s).</p>\n",
        result.findings.len()
    ));
    body.push_str("<table>\n<tr><th>Code</th><th>Severity</th><th>File</th><th>Message</th></tr>\n");
    for f in &result.findings {
        let sev = match f.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        let file_cell = match file_to_qname.get(f.file.as_str()) {
            Some(q) => format!(
                "<a href=\"{}elements/{}.html\">{}</a>",
                rel_root,
                sanitize(q),
                esc(&f.file)
            ),
            None => esc(&f.file),
        };
        body.push_str(&format!(
            "<tr><td><code>{}</code></td><td class=\"severity-{}\">{}</td><td>{}</td><td>{}</td></tr>\n",
            esc(f.code),
            sev,
            sev,
            file_cell,
            esc(&f.message),
        ));
    }
    body.push_str("</table>\n");
    let nav = build_nav(elements, rel_root, "");
    page_shell("Validation", rel_root, &nav, &body, "", "")
}

/// The `--repos` coverage view of the coverage report (GH #543, REQ-TRS-REPO-011): the
/// composed view, its validation and its reporting view.
struct RepoCoverage {
    composed: crate::peercov::Composed,
    result: ValidationResult,
    cov: Vec<RawElement>,
}

fn coverage_report(elements: &[RawElement], result: &ValidationResult, repos: Option<&RepoCoverage>) -> String {
    let rel_root = "../";
    let summary = match repos {
        Some(r) => crate::coverage::coverage_summary_composed(&r.cov, &r.result, None, &r.composed),
        None => coverage_summary(elements, result, None),
    };
    let mut body = String::from("<h1>Coverage</h1>\n");
    body.push_str(&format!(
        "<p>Verification coverage: <strong>{}</strong> verified requirement(s), \
{} unverified leaf gap(s), {} parent(s) missing an integration test.</p>\n",
        summary.verified_count,
        summary.unverified_leaves.len(),
        summary.parents_missing_integration.len(),
    ));

    let link = |qname: &str, label: &str| -> String {
        format!(
            "<a href=\"{}elements/{}.html\">{}</a>",
            rel_root,
            sanitize(qname),
            esc(label)
        )
    };
    // A peer requirement has no page of its own: its label, tagged with its repo.
    let cell = |e: &crate::coverage::CoverageEntry| -> String {
        let label = e.id.as_deref().unwrap_or(&e.qname);
        match &e.repo {
            Some(r) => format!("{} <span class=\"badge badge-repo\">repo {}</span>", esc(label), esc(r)),
            None => link(&e.qname, label),
        }
    };

    body.push_str("<h2>Unverified leaf requirements</h2>\n");
    if summary.unverified_leaves.is_empty() {
        body.push_str("<p>None.</p>\n");
    } else {
        body.push_str("<table>\n<tr><th>Id</th><th>Name</th></tr>\n");
        for e in &summary.unverified_leaves {
            body.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>\n",
                cell(e),
                esc(e.name.as_deref().unwrap_or("")),
            ));
        }
        body.push_str("</table>\n");
    }

    body.push_str("<h2>Parents missing an integration test</h2>\n");
    if summary.parents_missing_integration.is_empty() {
        body.push_str("<p>None.</p>\n");
    } else {
        body.push_str("<table>\n<tr><th>Id</th><th>Name</th><th>Children</th></tr>\n");
        for e in &summary.parents_missing_integration {
            body.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                cell(e),
                esc(e.name.as_deref().unwrap_or("")),
                e.child_count.unwrap_or(0),
            ));
        }
        body.push_str("</table>\n");
    }

    if let Some(peers) = &summary.peer_requirements {
        body.push_str("<h2 id=\"peer-requirements\">Peer requirements referenced by local elements</h2>\n");
        if peers.is_empty() {
            body.push_str("<p>None.</p>\n");
        } else {
            body.push_str("<table>\n<tr><th>Id</th><th>Name</th><th>Repo</th><th>State</th></tr>\n");
            for (e, state) in peers {
                body.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                    esc(e.id.as_deref().unwrap_or(&e.qname)),
                    esc(e.name.as_deref().unwrap_or("")),
                    esc(e.repo.as_deref().unwrap_or("")),
                    esc(state),
                ));
            }
            body.push_str("</table>\n");
        }
    }

    let nav = build_nav(elements, rel_root, "");
    page_shell("Coverage", rel_root, &nav, &body, "", "")
}

/// FMEA / HARA / TARA heat tables (GH #223) as one report page.
fn heat_report(elements: &[RawElement], cfg: &syscribe_model::cyber_config::CyberConfig) -> String {
    use syscribe_model::heat;
    let rel_root = "../";
    let mut body = String::from("<h1>Heat tables</h1>\n");
    for g in [heat::hara_grid(elements), heat::fmea_grid(elements, None), heat::tara_grid(elements, cfg)] {
        body.push_str(&g.to_html_fragment());
    }
    let head = format!("<style>{}</style>\n", heat::HEAT_CSS);
    let nav = build_nav(elements, rel_root, "");
    page_shell("Heat tables", rel_root, &nav, &body, &head, "")
}

/// The Agenda report of `export-html --as-of D` (ADR-SYS-RECUR-001): what recurs or expires, as of D.
fn agenda_report(elements: &[RawElement], config: &ValidateConfig, as_of: syscribe_model::recurrence::Date) -> String {
    use syscribe_model::recurrence;
    let rel_root = "../";
    let ctx = recurrence::AgendaContext {
        user_types: &config.user_types,
        due: &config.due,
        results: config.results.as_ref(),
        users: &config.users,
        as_of,
        within: None,
    };
    let items = recurrence::agenda(elements, &ctx);
    let mut body = format!("<h1>Agenda as of {as_of}</h1>\n<p>What recurs or expires, sorted by due date (soon window {}); the same list as <code>syscribe due --as-of {as_of}</code>.</p>\n", config.due.within);
    if items.is_empty() {
        body.push_str("<p>Nothing recurs or expires in this model.</p>\n");
    } else {
        body.push_str("<table>\n<tr><th>State</th><th>Due</th><th>Days</th><th>Element</th><th>What</th><th>Last done</th></tr>\n");
        for i in &items {
            body.push_str(&format!(
                "<tr><td>{}{}</td><td>{}</td><td>{}</td><td><a href=\"{rel_root}elements/{}.html\">{}</a> {}</td><td>{}</td><td>{}</td></tr>\n",
                esc(i.state.name()),
                if i.draft { " (draft)" } else { "" },
                i.next_due.map(|d| d.to_string()).unwrap_or_else(|| "—".into()),
                esc(&i.days_text()),
                sanitize(&i.qualified_name),
                esc(&i.id),
                esc(&i.name),
                esc(&i.what()),
                esc(&i.last_done_text()),
            ));
        }
        body.push_str("</table>\n");
    }
    let nav = build_nav(elements, rel_root, "");
    page_shell(&format!("Agenda as of {as_of}"), rel_root, &nav, &body, "", "")
}

fn traceability_report(
    elements: &[RawElement],
    resolver: &Resolver,
    result: &ValidationResult,
) -> String {
    let rel_root = "../";
    let mut body = String::from("<h1>Traceability</h1>\n");
    body.push_str(
        "<table>\n<tr><th>Requirement</th><th>Status</th><th>Derived from</th>\
<th>Verified by</th></tr>\n",
    );
    for e in elements {
        if !Resolver::is_native_requirement(e) {
            continue;
        }
        let fm = &e.frontmatter;
        let id = fm.id.as_deref().unwrap_or("");
        let req_cell = format!(
            "<a href=\"{}elements/{}.html\">{}</a>",
            rel_root,
            sanitize(&e.qualified_name),
            esc(if id.is_empty() { e.qualified_name.as_str() } else { id }),
        );
        let derived = fm
            .derived_from
            .as_ref()
            .map(|d| render_refs(d, elements, resolver, rel_root))
            .unwrap_or_default();
        let verified = result
            .verified_by
            .get(id)
            .map(|v| render_refs(v, elements, resolver, rel_root))
            .unwrap_or_default();
        body.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            req_cell,
            esc(fm.status.as_deref().unwrap_or("")),
            derived,
            verified,
        ));
    }
    body.push_str("</table>\n");
    let nav = build_nav(elements, rel_root, "");
    page_shell("Traceability", rel_root, &nav, &body, "", "")
}

// ── search index + index page ────────────────────────────────────────────────

/// Build the search-index JSON array (`{qname,id,type,name,url}` per element).
/// `url` is relative to the site root (where index.html lives).
fn search_index(elements: &[RawElement]) -> Vec<serde_json::Value> {
    elements
        .iter()
        .map(|e| {
            let fm = &e.frontmatter;
            serde_json::json!({
                "qname": e.qualified_name,
                "id": fm.id,
                "type": type_str(fm),
                "name": fm.name,
                "url": format!("elements/{}.html", sanitize(&e.qualified_name)),
            })
        })
        .collect()
}

fn index_page(elements: &[RawElement], index_json: &str) -> String {
    let rel_root = "";
    let mut body = String::from("<h1>Model</h1>\n");
    body.push_str(&format!(
        "<p>{} element(s). Use the search box or the navigation tree.</p>\n",
        elements.len()
    ));
    body.push_str("<input id=\"search-box\" class=\"search-box\" type=\"text\" placeholder=\"Search elements…\">\n");
    body.push_str("<ul id=\"search-results\" class=\"search-results\"></ul>\n");

    // Embed the index inline so search works from file:// (no fetch()).
    let head_extra = format!("<script>window.SEARCH_INDEX={index_json};</script>\n");
    let tail_extra = "<script src=\"search.js\"></script>\n".to_string();
    let nav = build_nav(elements, rel_root, "");
    page_shell("Model", rel_root, &nav, &body, &head_extra, &tail_extra)
}

// ── command entry point ──────────────────────────────────────────────────────

/// Parse `--out <dir>` (default `html`) and `--css <file>` from the args.
/// (`--repos` is read by [`cmd_export_html`].)
fn parse_args(args: &[String]) -> (PathBuf, Option<PathBuf>) {
    let mut out = PathBuf::from("html");
    let mut css = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                if let Some(v) = args.get(i + 1) {
                    out = PathBuf::from(v);
                    i += 1;
                }
            }
            "--css" => {
                if let Some(v) = args.get(i + 1) {
                    css = Some(PathBuf::from(v));
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    (out, css)
}

/// `export-html` subcommand entry point. Writes the full static site and prints
/// the output directory and page count. Exits the process non-zero on an I/O
/// failure so a broken export does not look successful in CI.
pub fn cmd_export_html(
    elements: &[RawElement],
    resolver: &Resolver,
    config: &ValidateConfig,
    cyber: &syscribe_model::cyber_config::CyberConfig,
    args: &[String],
) {
    let (out_dir, css) = parse_args(args);
    // `--as-of D` (ADR-SYS-RECUR-001 D7): an Agenda report and the agenda codes in the validation report, as of an
    // explicit date only — the site of the same model is the same on any day without it.
    let as_of = match args.windows(2).find(|w| w[0] == "--as-of").map(|w| syscribe_model::recurrence::parse_as_of(&w[1])) {
        Some(Ok(d)) => Some(d),
        Some(Err(m)) => {
            eprintln!("export-html: --as-of {m}");
            std::process::exit(1);
        }
        None => None,
    };
    let dated;
    let config = match as_of {
        Some(d) => {
            dated = ValidateConfig { as_of: Some(d), ..config.clone() };
            &dated
        }
        None => config,
    };
    let result = validator::validate_with_config(elements, config);
    // `--repos` (REQ-TRS-REPO-011): the coverage report over the composed view (GH #543).
    let repos = args.iter().any(|a| a == "--repos").then(|| {
        let composed = crate::peercov::compose(elements, config);
        let result = validator::validate_with_config(&composed.elements, config);
        let cov = syscribe_model::link_types::coverage_view(&composed.elements, &config.link_types);
        RepoCoverage { result, cov: cov.into_owned(), composed }
    });

    if let Err(e) = write_site(elements, resolver, config, cyber, &result, &out_dir, css.as_deref(), repos.as_ref()) {
        eprintln!("Error: export-html failed: {e}");
        std::process::exit(1);
    }

    // index + one per element + four reports.
    let pages = 1 + elements.len() + 4;
    println!("{} {} pages to {}", syscribe_model::fsio::wrote(), pages, out_dir.display());
}

#[allow(clippy::too_many_arguments)]
fn write_site(
    elements: &[RawElement],
    resolver: &Resolver,
    config: &ValidateConfig,
    cyber: &syscribe_model::cyber_config::CyberConfig,
    result: &ValidationResult,
    out_dir: &Path,
    css: Option<&Path>,
    repos: Option<&RepoCoverage>,
) -> std::io::Result<()> {
    let elements_dir = out_dir.join("elements");
    let reports_dir = out_dir.join("reports");
    syscribe_model::fsio::create_dir_all(&elements_dir)?;
    syscribe_model::fsio::create_dir_all(&reports_dir)?;

    // Assets.
    match css {
        Some(path) => syscribe_model::fsio::write(out_dir.join("style.css"), std::fs::read(path)?)?,
        None => syscribe_model::fsio::write(out_dir.join("style.css"), DEFAULT_CSS)?,
    }
    syscribe_model::fsio::write(out_dir.join("mermaid.min.js"), MERMAID_JS)?;
    syscribe_model::fsio::write(out_dir.join("search.js"), SEARCH_JS)?;

    // Search index (standalone JSON + inline-embedded in index.html).
    let index = search_index(elements);
    let index_json = serde_json::to_string(&index).unwrap_or_else(|_| "[]".to_string());
    syscribe_model::fsio::write(out_dir.join("search-index.json"), &index_json)?;

    // Index page.
    syscribe_model::fsio::write(out_dir.join("index.html"), index_page(elements, &index_json))?;

    syscribe_model::fsio::write(out_dir.join("all-elements.html"), all_elements_page(elements))?;

    // Element pages.
    for elem in elements {
        let file = elements_dir.join(format!("{}.html", sanitize(&elem.qualified_name)));
        syscribe_model::fsio::write(file, element_page(elem, elements, resolver, result, config))?;
    }

    // Reports.
    let file_to_qname: BTreeMap<&str, &str> = elements
        .iter()
        .map(|e| (e.file_path.as_str(), e.qualified_name.as_str()))
        .collect();
    syscribe_model::fsio::write(
        reports_dir.join("validation.html"),
        validation_report(elements, result, &file_to_qname),
    )?;
    syscribe_model::fsio::write(
        reports_dir.join("coverage.html"),
        coverage_report(elements, result, repos),
    )?;
    syscribe_model::fsio::write(
        reports_dir.join("traceability.html"),
        traceability_report(elements, resolver, result),
    )?;
    syscribe_model::fsio::write(reports_dir.join("heat.html"), heat_report(elements, cyber))?;
    if let Some(d) = config.as_of {
        syscribe_model::fsio::write(reports_dir.join("agenda.html"), agenda_report(elements, config, d))?;
    }

    Ok(())
}
