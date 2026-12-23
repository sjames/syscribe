use axum::{
    extract::{Path, Query, State},
    response::Html,
};
use askama::Template;
use serde::Deserialize;
use syscribe_model::vis::DEFAULT_DIAGRAM_KIND;
use syscribe_model::frontmatter::split_frontmatter;
use crate::state::SharedState;

/// Extract the content of the first fenced code block with the given language tag.
/// Looks for ` ```{lang} ` … ` ``` ` and returns the interior (without the fence lines).
fn extract_fenced_block(doc: &str, lang: &str) -> Option<String> {
    let open_tag = format!("```{}", lang);
    let start = doc.find(&open_tag)?;
    // Advance past the opening fence line (to the newline after the tag).
    let after_open = &doc[start + open_tag.len()..];
    // Skip optional trailing characters on the fence line (e.g. a space or alias).
    let newline = after_open.find('\n')?;
    let content_start = &after_open[newline + 1..];
    // Find the closing ``` on its own line.
    let end = content_start.find("\n```")?;
    Some(content_start[..end].to_string())
}

/// Escape characters that are special in HTML so mermaid source is safe inside <pre>.
fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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

/// Render Markdown to HTML.  Fenced ` ```mermaid ` blocks are emitted as
/// `<pre class="mermaid">…</pre>` so that Mermaid.js can render them
/// client-side.  All other content goes through pulldown-cmark's standard
/// HTML renderer with tables and strikethrough enabled.
fn markdown_to_html(md: &str) -> String {
    use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd, html};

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
                events.push(Event::Html(CowStr::Borrowed(
                    "<pre class=\"mermaid\">",
                )));
            }
            Event::End(TagEnd::CodeBlock) if in_mermaid => {
                in_mermaid = false;
                events.push(Event::Html(CowStr::Borrowed("</pre>")));
            }
            _ => {
                events.push(neutralize(event));
            }
        }
    }

    let mut out = String::with_capacity(md.len() * 2);
    html::push_html(&mut out, events.into_iter());
    out
}

#[derive(Debug)]
pub struct TreeNode {
    pub qualified_name: String,
    pub display_name: String,
    pub element_type: String,
    pub is_package: bool,
    pub is_diagram: bool,
    /// `diagramKind` frontmatter (e.g. `Mermaid`, `BDD`, `Requirement`, …),
    /// defaulted to `"SVG"` like `routes::ui::diagram`'s own fallback. Lets
    /// the client (`openDiagram` in `base.html`) decide, without an extra
    /// round trip, whether to mount the sprotty editor (any non-`Mermaid`
    /// kind, `REQ-TRS-DE-004`) or keep using the legacy Mermaid HTML path.
    pub diagram_kind: String,
    pub url_path: String,
}

#[derive(Template)]
#[template(path = "index.html")]
pub struct IndexTemplate {}

#[derive(Template)]
#[template(path = "tree_items.html")]
pub struct TreeItemsTemplate {
    pub items: Vec<TreeNode>,
}

#[derive(Template)]
#[template(path = "element_detail.html")]
pub struct ElementDetailTemplate {
    /// GH #223 — the element has a derived safety diagram (a fault tree, an
    /// attack tree or a GSN argument) the panel embeds from `/ui/diagram/…`.
    pub has_safety_diagram: bool,
    pub name: String,
    pub element_type: String,
    pub qualified_name: String,
    pub elem_id: String,
    pub doc_html: String,  // rendered HTML, emitted with |safe
    pub doc_raw: String,   // raw markdown, used in the edit textarea
    pub badge_class: String,
    /// Custom fields (GH #39) — read-only key/value pairs for the detail panel.
    /// Each value is pre-rendered (scalars inline, lists comma-joined). Empty when
    /// the element declares no `custom_fields`. Not editable via the PUT editor.
    pub custom_fields: Vec<(String, String)>,
    /// The custom-field section's heading: `Custom Fields`, or `<Type> fields` for an element of a
    /// declared project type (ADR-SYS-USERTYPE-001), whose declared fields come first, typed.
    pub custom_fields_label: String,
    /// REQ-TRS-LINK-005 — the element's resolved hosted source URL, or `None`.
    /// `Some` only when `[links]` is configured and the element is file-backed;
    /// drives the conditional "view source" icon in the detail panel header.
    pub source_url: Option<String>,
    /// Phase 8 (`ADR-SYS-DE-001` follow-on) — the element's on-disk
    /// frontmatter, minus `name` (edited via its own field), rendered as YAML
    /// text for the edit-mode `#edit-extra` textarea. Empty when the file has
    /// no frontmatter or couldn't be read.
    pub extra_yaml: String,
    /// REQ-TRS-PKG-001 (GH #120) — whether to render the generated "Members"
    /// list: always for a package, else only when the element owns children.
    pub show_members: bool,
    /// The element's direct members (`syscribe_model::members::direct_members`),
    /// sorted by qualified name — generated from the directory tree, never from
    /// `_index.md` prose. Each row links to that member's detail panel.
    pub members: Vec<MemberRow>,
    /// ADR-SYS-REPO-001 / REQ-TRS-REPO-008 — the repo alias when this is a
    /// read-only peer element of a `[repos]` composition: the panel tags it and
    /// renders no edit controls. `None` for every local element.
    pub peer_repo: Option<String>,
    /// The peer element's own file (shown in the read-only notice); empty for a local element.
    pub peer_file: String,
    /// REQ-TRS-REPO-011 — for a peer element, the local elements linking to it
    /// ("linked from"); always empty for a local element, so its panel is unchanged.
    pub linked_from: Vec<LinkedFromRow>,
    /// ADR-SYS-OVERLAY-001 point 8 / REQ-TRS-OVERLAY-009 — the import provenance of an element of an
    /// `importedFrom:` package; `None` for every native element, so its panel is unchanged.
    pub imported: Option<ImportedPanel>,
    /// GH #601 (REQ-TRS-VARVAL-005 #show) — the values that differ between products: every alternative of an
    /// `appliesWhen:`-gated group with its condition, and every value bound to a feature parameter, as
    /// `(attribute, value, condition)`. Empty for an element with neither, so its panel is unchanged.
    pub variant_values: Vec<(String, String, String)>,
    /// Recurrence and expiry (ADR-SYS-RECUR-001): (what, next due, state, last done) as of today.
    pub due_rows: Vec<(String, String, String, String)>,
}

/// The import provenance block of the detail panel (REQ-TRS-OVERLAY-009).
pub struct ImportedPanel {
    /// The `importedFrom:` label.
    pub label: String,
    /// The `origin:` block, `(key, value)` in written order.
    pub origin: Vec<(String, String)>,
    /// The overlay file relative to the model root; empty when the element has no overlay.
    pub overlay_path: String,
    /// `current` | `stale` | `unbaselined`; empty with no overlay.
    pub state: String,
    pub stale: bool,
    /// `(field, base|overlay|default)`, sorted by field.
    pub field_origins: Vec<(String, String)>,
    /// The overlay body (local notes) rendered as HTML; empty when there are none.
    pub notes_html: String,
}

impl ImportedPanel {
    fn of(e: &syscribe_model::element::RawElement, store: &crate::state::ModelStore) -> Option<ImportedPanel> {
        let info = e.imported.as_deref()?;
        let (overlay_path, state) = match (info.overlay.as_ref(), info.overlay_state()) {
            (Some(ov), Some(state)) => {
                let p = std::path::Path::new(&ov.path);
                let rel = p.strip_prefix(&store.model_root).map(|r| r.to_string_lossy().into_owned()).unwrap_or_else(|_| ov.path.clone());
                (rel, state.as_str().to_string())
            }
            _ => (String::new(), String::new()),
        };
        let notes_html = syscribe_model::overlay::local_notes(e)
            .map(|n| markdown_to_html(syscribe_model::value_refs::render(&store.elements, &store.resolver, n).trim()))
            .unwrap_or_default();
        Some(ImportedPanel {
            label: info.label.clone(),
            origin: info.origin_pairs(),
            stale: state == "stale",
            overlay_path,
            state,
            field_origins: info.field_origins.iter().map(|(k, o)| (k.clone(), o.as_str().to_string())).collect(),
            notes_html,
        })
    }
}

/// One local element linking to a peer element (the peer detail panel's "linked from").
pub struct LinkedFromRow {
    pub qualified_name: String,
    /// Stable id, else qualified name.
    pub label: String,
    pub element_type: String,
    pub relationship: String,
}

/// One row of the detail panel's generated member list (REQ-TRS-PKG-001).
pub struct MemberRow {
    pub qualified_name: String,
    /// Stable id, else qualified name.
    pub label: String,
    pub element_type: String,
    pub name: String,
    pub status: String,
}

/// Serialize an element's on-disk frontmatter minus the `name` key as YAML
/// text, for the edit-mode `#edit-extra` textarea. Reads the file directly
/// (rather than re-serializing the typed `RawFrontmatter`, which would round-
/// trip every unset field as an explicit `null`) so the textarea shows
/// exactly what's on disk today.
fn extra_frontmatter_yaml(file_path: &str) -> String {
    let Ok(content) = std::fs::read_to_string(file_path) else {
        return String::new();
    };
    let (fm_opt, _) = split_frontmatter(&content);
    let mut yaml_val: serde_yaml::Value = match fm_opt {
        Some(s) => serde_yaml::from_str(s)
            .unwrap_or_else(|_| serde_yaml::Value::Mapping(serde_yaml::Mapping::new())),
        None => serde_yaml::Value::Mapping(serde_yaml::Mapping::new()),
    };
    if let serde_yaml::Value::Mapping(ref mut map) = yaml_val {
        map.remove("name");
    }
    serde_yaml::to_string(&yaml_val).unwrap_or_default()
}

/// Render a single YAML scalar (string/number/bool/null) as plain text.
fn yaml_scalar_string(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::Null => "null".to_string(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_yaml::to_string(other).unwrap_or_default().trim().to_string(),
    }
}

/// Render a custom-field value for the detail panel: scalars inline, lists joined.
fn custom_field_display(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::Sequence(items) => items
            .iter()
            .map(yaml_scalar_string)
            .collect::<Vec<_>>()
            .join(", "),
        other => yaml_scalar_string(other),
    }
}

#[derive(Deserialize)]
pub struct TreeQuery {
    pub parent: Option<String>,
}

/// The heading of the detail panel's field section (ADR-SYS-USERTYPE-001).
fn custom_fields_label(config: &syscribe_model::config::ValidateConfig, e: &syscribe_model::element::RawElement) -> String {
    match config.user_types.of(e.frontmatter.element_type.as_ref()) {
        Some(d) => format!("{} fields", d.name),
        None => "Custom Fields".to_string(),
    }
}

/// The detail panel's field rows: for an element of a declared type its declared fields (value in the
/// declared unit, `(default)` marked) then any undeclared key; otherwise every `custom_fields` entry.
fn custom_fields_rows(config: &syscribe_model::config::ValidateConfig, e: &syscribe_model::element::RawElement) -> Vec<(String, String)> {
    let Some(d) = config.user_types.of(e.frontmatter.element_type.as_ref()) else {
        return e.frontmatter.custom_fields.iter().map(|(k, v)| (k.clone(), custom_field_display(v))).collect();
    };
    let mut rows: Vec<(String, String)> = syscribe_model::user_types::field_rows(e, d)
        .into_iter()
        .map(|r| (r.name, if r.is_default { format!("{} (default)", r.value) } else { r.value }))
        .collect();
    rows.extend(
        e.frontmatter.custom_fields.iter().filter(|(k, _)| d.field_for_key(k).is_none()).map(|(k, v)| (k.clone(), custom_field_display(v))),
    );
    rows
}

fn badge_class_for(element_type: &str) -> String {
    if element_type.ends_with("Def") {
        "badge-def".to_string()
    } else if element_type == "Requirement"
        || element_type.starts_with("Requirement")
    {
        "badge-req".to_string()
    } else if element_type == "Package"
        || element_type == "LibraryPackage"
        || element_type == "Namespace"
    {
        "badge-pkg".to_string()
    } else {
        "badge-act".to_string()
    }
}

pub async fn index() -> Html<String> {
    let tmpl = IndexTemplate {};
    Html(tmpl.render().unwrap_or_default())
}

pub async fn tree_items(
    State(state): State<SharedState>,
    Query(query): Query<TreeQuery>,
) -> Html<String> {
    let store = state.read().await;
    let mut ordered: Vec<&syscribe_model::element::RawElement> = store.elements.iter().collect();
    // REQ-TRS-ORDER-001 — present siblings by displayOrder (ascending, unset last),
    // tie-broken by qualified name; the walker's file order is otherwise arbitrary.
    ordered.sort_by(|a, b| {
        a.frontmatter
            .display_order_key()
            .total_cmp(&b.frontmatter.display_order_key())
            .then_with(|| a.qualified_name.cmp(&b.qualified_name))
    });
    let items: Vec<TreeNode> = ordered
        .into_iter()
        .filter(|e| {
            let qn = &e.qualified_name;
            if let Some(ref parent) = query.parent {
                // Children: qualified names that start with parent:: and have
                // exactly one more segment.
                let prefix = format!("{}::", parent);
                if qn.starts_with(&prefix) {
                    let rest = &qn[prefix.len()..];
                    !rest.contains("::")
                } else {
                    false
                }
            } else {
                // Top level: no "::" in qualified name
                !qn.contains("::")
            }
        })
        .map(|e| {
            let et = e
                .frontmatter
                .element_type
                .as_ref()
                .map(|t| format!("{:?}", t))
                .unwrap_or_default();
            let is_package = matches!(
                et.as_str(),
                "Package" | "LibraryPackage" | "Namespace"
            );
            let is_diagram = et == "Diagram";
            let url_path = e.qualified_name.replace("::", "/");
            let diagram_kind = e
                .frontmatter
                .diagram_kind
                .clone()
                .unwrap_or_else(|| DEFAULT_DIAGRAM_KIND.to_string());
            TreeNode {
                display_name: e
                    .frontmatter
                    .name
                    .clone()
                    .unwrap_or_else(|| e.qualified_name.clone()),
                qualified_name: e.qualified_name.clone(),
                element_type: et,
                is_package,
                is_diagram,
                diagram_kind,
                url_path,
            }
        })
        .collect();

    let tmpl = TreeItemsTemplate { items };
    Html(tmpl.render().unwrap_or_default())
}

pub async fn element_detail(
    State(state): State<SharedState>,
    Path(qname): Path<String>,
) -> Html<String> {
    let store = state.read().await;
    let qname_norm = qname.replace('/', "::");
    match store.elements.iter().find(|e| e.qualified_name == qname_norm) {
        None => match syscribe_model::peer_view::peer_lookup(&store.elements, &store.resolver, &store.config, &qname_norm) {
            Some(pe) => Html(peer_detail_html(&store.elements, &store.resolver, &store.config, &pe)),
            None => Html(r#"<p class="detail-empty">Element not found.</p>"#.to_string()),
        },
        Some(e) => {
            let element_type = e
                .frontmatter
                .element_type
                .as_ref()
                .map(|t| format!("{:?}", t))
                .unwrap_or_else(|| "Unknown".to_string());
            let badge_class = badge_class_for(&element_type);
            // REQ-TRS-LINK-005 — resolve the hosted source URL for the
            // "view source" icon. `None` when `[links]` is unconfigured or the
            // element is not file-backed, in which case no icon is rendered.
            let source_url = if e.file_path.is_empty() {
                None
            } else {
                store.config.hosted_url_for(
                    &e.file_path,
                    &e.qualified_name,
                    e.frontmatter.id.as_deref().unwrap_or(""),
                )
            };
            // REQ-TRS-PKG-001 — generated member list (same helper as `show`).
            let members: Vec<MemberRow> = syscribe_model::members::direct_members(&store.elements, &e.qualified_name)
                .into_iter()
                .map(|m| MemberRow {
                    qualified_name: m.qualified_name.clone(),
                    label: syscribe_model::members::member_label(m).to_string(),
                    element_type: m
                        .frontmatter
                        .element_type
                        .as_ref()
                        .map(|t| format!("{:?}", t))
                        .unwrap_or_else(|| "Unknown".to_string()),
                    name: m.frontmatter.name.clone().unwrap_or_else(|| "—".to_string()),
                    status: m.frontmatter.status.clone().unwrap_or_else(|| "—".to_string()),
                })
                .collect();
            let tmpl = ElementDetailTemplate {
                has_safety_diagram: !syscribe_model::vis::embedded_kinds_of(e, &store.elements, &store.resolver).is_empty(),
                name: e
                    .frontmatter
                    .name
                    .clone()
                    .unwrap_or_else(|| e.qualified_name.clone()),
                element_type,
                qualified_name: e.qualified_name.clone(),
                elem_id: e.frontmatter.id.clone().unwrap_or_default(),
                doc_html: markdown_to_html(syscribe_model::value_refs::render(&store.elements, &store.resolver, &syscribe_model::req_items::strip_anchors(&e.doc)).trim()),
                doc_raw: e.doc.trim().to_string(),
                badge_class,
                custom_fields_label: custom_fields_label(&store.config, e),
                custom_fields: custom_fields_rows(&store.config, e),
                source_url,
                extra_yaml: extra_frontmatter_yaml(&e.file_path),
                show_members: syscribe_model::members::is_package(e) || !members.is_empty(),
                members,
                peer_repo: None,
                peer_file: String::new(),
                linked_from: Vec::new(),
                imported: ImportedPanel::of(e, &store),
                variant_values: syscribe_model::variant_values::variant_values(&store.elements, &store.resolver, e)
                    .into_iter()
                    .map(|v| (v.path, v.value, v.when.unwrap_or_else(|| "(ungated)".into())))
                    .collect(),
                due_rows: due_rows(&store, e),
            };
            Html(tmpl.render().unwrap_or_default())
        }
    }
}

/// The detail panel for a read-only peer element of a `[repos]` composition
/// (ADR-SYS-REPO-001 §6, REQ-TRS-REPO-008): shown under its display name, tagged
/// with its repo, with a read-only notice and no edit controls. Links inside the
/// peer are not followed, so it carries no members or embedded diagram.
fn peer_detail_html(
    elements: &[syscribe_model::element::RawElement],
    resolver: &syscribe_model::resolver::Resolver,
    vcfg: &syscribe_model::config::ValidateConfig,
    pe: &syscribe_model::config::PeerElement<'_>,
) -> String {
    let e = pe.elem;
    // The local elements linking to it (REQ-TRS-REPO-011); links inside the peer are not followed.
    let linked_from: Vec<LinkedFromRow> = syscribe_model::peer_view::local_referrers(elements, resolver, vcfg, pe)
        .into_iter()
        .map(|(src, rel)| LinkedFromRow {
            qualified_name: src.qualified_name.clone(),
            label: src.frontmatter.id.clone().unwrap_or_else(|| src.qualified_name.clone()),
            element_type: src.frontmatter.element_type.as_ref().map(|t| format!("{:?}", t)).unwrap_or_else(|| "Unknown".to_string()),
            relationship: rel,
        })
        .collect();
    let element_type = e.frontmatter.element_type.as_ref().map(|t| format!("{:?}", t)).unwrap_or_else(|| "Unknown".to_string());
    let shown = vcfg.peer_display_name(pe);
    let tmpl = ElementDetailTemplate {
        has_safety_diagram: false,
        name: e.frontmatter.name.clone().unwrap_or_else(|| shown.clone()),
        badge_class: badge_class_for(&element_type),
        element_type,
        qualified_name: shown,
        elem_id: e.frontmatter.id.clone().unwrap_or_default(),
        // Value references resolve in the peer's own namespace.
        doc_html: markdown_to_html(
            syscribe_model::value_refs::render(&pe.repo.model.elements, &pe.repo.model.resolver, &syscribe_model::req_items::strip_anchors(&e.doc)).trim(),
        ),
        doc_raw: String::new(),
        custom_fields: e.frontmatter.custom_fields.iter().map(|(k, v)| (k.clone(), custom_field_display(v))).collect(),
        custom_fields_label: "Custom Fields".to_string(),
        source_url: None,
        extra_yaml: String::new(),
        show_members: false,
        members: Vec::new(),
        peer_repo: Some(pe.repo.alias.clone()),
        peer_file: e.file_path.clone(),
        linked_from,
        imported: None,
        variant_values: Vec::new(),
        due_rows: Vec::new(),
    };
    tmpl.render().unwrap_or_default()
}

/// One inline feature, as shown on an element card (`REQ-TRS-VIS-026`).
pub struct FeatureCard {
    pub name: String,
    pub owner: String,
    /// Declared properties (`type`, `typedBy`, `direction`, `multiplicity`, `unit`), as written.
    pub props: Vec<(String, String)>,
    /// When the documentation shown is the feature's type's rather than its owner's.
    pub doc_from: Option<String>,
}

#[derive(Template)]
#[template(path = "element_card.html")]
pub struct ElementCardTemplate {
    pub found: bool,
    /// What was asked for, shown when it names nothing.
    pub reference: String,
    pub name: String,
    pub element_type: String,
    pub badge_class: String,
    pub qualified_name: String,
    pub elem_id: String,
    pub status: String,
    pub doc_html: String,
    pub feature: Option<FeatureCard>,
}

/// The inline feature `name` declared in `owner`'s `features:`, as `(properties, typedBy)`.
fn declared_feature(owner: &syscribe_model::element::RawElement, name: &str) -> Option<(Vec<(String, String)>, Option<String>)> {
    let list = owner.frontmatter.features.as_ref()?;
    for v in list {
        let serde_yaml::Value::Mapping(m) = v else { continue };
        let get = |k: &str| m.get(serde_yaml::Value::String(k.into())).and_then(|x| match x {
            serde_yaml::Value::String(s) => Some(s.clone()),
            serde_yaml::Value::Number(n) => Some(n.to_string()),
            serde_yaml::Value::Bool(b) => Some(b.to_string()),
            _ => None,
        });
        if get("name").as_deref() != Some(name) {
            continue;
        }
        let props: Vec<(String, String)> = ["type", "typedBy", "direction", "multiplicity", "unit"]
            .iter()
            .filter_map(|k| get(k).map(|v| (k.to_string(), v)))
            .collect();
        let typed_by = get("typedBy");
        return Some((props, typed_by));
    }
    None
}

/// `GET /ui/element-card/{*qname}` — the read-only card the diagram editor's side
/// panel shows for a clicked shape or edge (`REQ-TRS-VIS-026`): identity and the
/// element's Markdown body rendered. A reference that names an inline feature
/// (a port, part usage or attribute) resolves to its owner and shows the
/// feature's declared properties; one that names nothing says so.
pub async fn element_card(
    State(state): State<SharedState>,
    Path(qname): Path<String>,
) -> Html<String> {
    let store = state.read().await;
    let reference = qname.replace('/', "::");
    let find = |q: &str| store.elements.iter().find(|e| e.qualified_name == q);

    let card = |e: &syscribe_model::element::RawElement, feature: Option<FeatureCard>, doc_of: &syscribe_model::element::RawElement| {
        let element_type = e.frontmatter.element_type.as_ref().map(|t| format!("{:?}", t)).unwrap_or_else(|| "Unknown".to_string());
        ElementCardTemplate {
            found: true,
            reference: reference.clone(),
            name: e.frontmatter.name.clone().unwrap_or_else(|| e.qualified_name.rsplit("::").next().unwrap_or(&e.qualified_name).to_string()),
            badge_class: badge_class_for(&element_type),
            element_type,
            qualified_name: e.qualified_name.clone(),
            elem_id: e.frontmatter.id.clone().unwrap_or_default(),
            status: e.frontmatter.status.clone().unwrap_or_default(),
            doc_html: markdown_to_html(syscribe_model::value_refs::render(&store.elements, &store.resolver, &syscribe_model::req_items::strip_anchors(&doc_of.doc)).trim()),
            feature,
        }
    };

    if let Some(e) = find(&reference) {
        return Html(card(e, None, e).render().unwrap_or_default());
    }

    // An inline feature: walk up to the nearest owning element, then down its
    // `features:` (following `typedBy:` for a nested path such as `battery::powerOut`).
    let segs: Vec<&str> = reference.split("::").collect();
    for split in (1..segs.len()).rev() {
        let owner_q = segs[..split].join("::");
        let Some(owner) = find(&owner_q) else { continue };
        let mut declaring = owner;
        let mut found: Option<(String, Vec<(String, String)>, Option<String>, String)> = None;
        for (i, seg) in segs[split..].iter().enumerate() {
            let Some((props, typed_by)) = declared_feature(declaring, seg) else {
                found = None;
                break;
            };
            found = Some((seg.to_string(), props, typed_by.clone(), declaring.qualified_name.clone()));
            if i + 1 < segs[split..].len() {
                match typed_by.as_deref().and_then(|t| store.resolver.resolve_ref(&store.elements, t)) {
                    Some(next) => declaring = next,
                    None => {
                        found = None;
                        break;
                    }
                }
            }
        }
        if let Some((fname, props, typed_by, declared_in)) = found {
            let typed = typed_by.as_deref().and_then(|t| store.resolver.resolve_ref(&store.elements, t));
            let (doc_of, doc_from) = match typed {
                Some(t) => (t, Some(t.qualified_name.clone())),
                None => (store.elements.iter().find(|e| e.qualified_name == declared_in).unwrap_or(owner), None),
            };
            let feature = FeatureCard { name: fname, owner: declared_in, props, doc_from };
            return Html(card(doc_of, Some(feature), doc_of).render().unwrap_or_default());
        }
    }

    let tmpl = ElementCardTemplate {
        found: false,
        reference: reference.clone(),
        name: reference.rsplit("::").next().unwrap_or(&reference).to_string(),
        element_type: String::new(),
        badge_class: String::new(),
        qualified_name: String::new(),
        elem_id: String::new(),
        status: String::new(),
        doc_html: String::new(),
        feature: None,
    };
    Html(tmpl.render().unwrap_or_default())
}

#[derive(Template)]
#[template(path = "planning.html")]
pub struct PlanningTemplate {}

#[derive(Template)]
#[template(path = "planning_board.html")]
pub struct PlanningBoardTemplate {
    pub board: crate::planning::Board,
}

#[derive(Deserialize)]
pub struct PlanningQuery {
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub done: String,
}

#[derive(Template)]
#[template(path = "features.html")]
pub struct FeaturesTemplate {}

/// `GET /features` — the feature model viewer (`REQ-TRS-FMED-001`).
pub async fn features_page() -> Html<String> {
    Html(FeaturesTemplate {}.render().unwrap_or_default())
}

/// `GET /planning` — the live planning dashboard page (`REQ-TRS-VIS-027`).
pub async fn planning() -> Html<String> {
    Html(PlanningTemplate {}.render().unwrap_or_default())
}

/// `GET /ui/planning/board` — the refreshable board fragment.
pub async fn planning_board(State(state): State<SharedState>, Query(q): Query<PlanningQuery>) -> Html<String> {
    let store = state.read().await;
    let board = crate::planning::build_board(&store.elements, &store.config.users, &q.who, q.done == "1");
    Html(PlanningBoardTemplate { board }.render().unwrap_or_default())
}

/// The heading of a safety diagram view.
fn safety_kind_title(kind: syscribe_model::vis::DiagramKind) -> &'static str {
    use syscribe_model::vis::DiagramKind as K;
    match kind {
        K::FaultTree => "Fault tree",
        K::AttackTree => "Attack tree",
        K::SafetyCase => "Safety case (GSN)",
        K::Traceability => "Hazard-to-test traceability",
        K::ZoneConduit => "Zones and conduits (IEC 62443)",
        K::ThreatGraph => "Threat graph (TARA)",
        _ => "Diagram",
    }
}

/// The HTML fragment embedding the derived safety diagrams of `element`
/// (`/ui/diagram/<element>` for a non-`Diagram`, GH #223): one titled static SVG
/// per kind (the same IR and ELK layout the editor and `diagram export` use),
/// each node an `<a href="/ui/detail/<qname>">` that the page's delegated click
/// handler opens in the detail panel. A view with nothing to draw says why.
fn safety_views(
    store: &crate::state::ModelStore,
    element: &syscribe_model::element::RawElement,
    kinds: &[syscribe_model::vis::DiagramKind],
) -> String {
    use syscribe_model::vis;
    let links = |r: &str| {
        store
            .resolver
            .resolve_ref(&store.elements, r)
            .map(|e| format!("/ui/detail/{}", e.qualified_name))
    };
    let mut out = String::new();
    for &kind in kinds {
        let (graph, issues) = vis::build_subject_graph_in(element, kind, &store.elements, &store.resolver, &store.model_root);
        let title = safety_kind_title(kind);
        out.push_str(&format!(r#"<div class="safety-diagram" data-diagram-kind="{}"><div class="detail-section-label">{title}</div>"#, kind.as_str()));
        match vis::render_svg(&graph, &links) {
            Ok(svg) => out.push_str(&svg),
            Err(e) => {
                let why = issues.first().map(|i| format!("{}: {}", i.code, i.message)).unwrap_or_else(|| e.to_string());
                out.push_str(&format!(r#"<p class="diagram-empty">Nothing to draw — {}</p>"#, html_escape(&why)));
            }
        }
        out.push_str("</div>");
    }
    out
}

pub async fn diagram(
    State(state): State<SharedState>,
    Path(qname): Path<String>,
) -> Html<String> {
    let store = state.read().await;
    let qname_norm = qname.replace('/', "::");
    let element = match store.elements.iter().find(|e| e.qualified_name == qname_norm) {
        None => return Html(r#"<p class="diagram-empty">Diagram not found.</p>"#.to_string()),
        Some(e) => e,
    };

    let is_diagram = element
        .frontmatter
        .element_type
        .as_ref()
        .map(|t| format!("{:?}", t) == "Diagram")
        .unwrap_or(false);
    if !is_diagram {
        // GH #223 — a fault tree, attack tree, safety goal or argument is drawn
        // from the model itself: the derived diagram, laid out and embedded as
        // static SVG with every node linking to its element.
        let kinds = syscribe_model::vis::embedded_kinds_of(element, &store.elements, &store.resolver);
        if !kinds.is_empty() {
            return Html(safety_views(&store, element, &kinds));
        }
        return Html(
            r#"<p class="diagram-empty">No diagram for this element.</p>"#.to_string(),
        );
    }

    let kind = element.frontmatter.diagram_kind.as_deref().unwrap_or(DEFAULT_DIAGRAM_KIND);
    match kind {
        "Mermaid" => {
            let src = extract_fenced_block(&element.doc, "mermaid").unwrap_or_default();
            Html(format!(
                r#"<div class="diagram-mermaid-wrapper"><pre class="mermaid">{}</pre></div>"#,
                html_escape(&src)
            ))
        }
        _ => {
            // SVG / BDD / IBD / StateMachine — not served over this HTML
            // route: every non-Mermaid `diagram_kind` is a Diagram IR
            // (`syscribe_model::vis`) that the sprotty editor fetches from
            // `/api/diagrams/model/{*qname}` and lays out in the browser
            // (`REQ-TRS-VIS-001`); there is no server-side SVG renderer any
            // more (`REQ-TRS-VIS-013`). A direct hit here (e.g. a stale
            // bookmark) gets a plain fallback rather than a panic.
            Html(
                r#"<p class="diagram-empty">This diagram type isn't served here — open it as a diagram tab.</p>"#
                    .to_string(),
            )
        }
    }
}


#[derive(Template)]
#[template(path = "requirements.html")]
pub struct RequirementsTemplate {
    pub focus: String,
    pub depth: u8,
    pub config: String,
}

#[derive(serde::Deserialize, Default)]
pub struct RequirementsQuery {
    pub focus: Option<String>,
    pub depth: Option<String>,
    pub config: Option<String>,
}

/// `GET /requirements[?focus=&depth=&config=]` — the Requirements Explorer (GH #269). The query only
/// seeds the page's initial state (HTML-escaped by the template); the graph itself comes from
/// `/api/req-graph`. A depth that is not an integer is 1, one above 6 is 6.
pub async fn requirements_page(Query(q): Query<RequirementsQuery>) -> Html<String> {
    let depth = q.depth.as_deref().and_then(|d| d.trim().parse::<i64>().ok()).map_or(1, |d| d.clamp(1, 6)) as u8;
    Html(
        RequirementsTemplate { focus: q.focus.unwrap_or_default(), depth, config: q.config.unwrap_or_default() }
            .render()
            .unwrap_or_default(),
    )
}

#[derive(Template)]
#[template(path = "heat.html")]
pub struct HeatTemplate {
    pub css: &'static str,
    pub body: String,
}

/// The recurrence/expiry rows of one element's detail panel, as of the local date.
fn due_rows(store: &crate::state::ModelStore, e: &syscribe_model::element::RawElement) -> Vec<(String, String, String, String)> {
    use syscribe_model::recurrence;
    let ctx = recurrence::AgendaContext {
        user_types: &store.config.user_types,
        due: &store.config.due,
        results: store.config.results.as_ref(),
        users: &store.config.users,
        as_of: recurrence::local_today(),
        within: None,
    };
    recurrence::element_agenda(e, &store.elements, &ctx)
        .into_iter()
        .map(|i| (i.what(), i.next_due.map(|d| d.to_string()).unwrap_or_else(|| "—".into()), i.state.name().to_string(), i.last_done_text()))
        .collect()
}

#[derive(Template)]
#[template(path = "due.html")]
pub struct DueTemplate {
    pub as_of: String,
    pub within: String,
    pub rows: Vec<DueRow>,
    pub counts: String,
    pub error: String,
}

pub struct DueRow {
    pub state: String,
    pub due: String,
    pub days: String,
    pub qualified_name: String,
    pub id: String,
    pub name: String,
    pub element_type: String,
    pub what: String,
    pub last: String,
    pub draft: bool,
}

#[derive(serde::Deserialize, Default)]
pub struct DueQuery {
    #[serde(rename = "asOf")]
    pub as_of: Option<String>,
    pub within: Option<String>,
}

/// `GET /due?asOf=YYYY-MM-DD` — the Agenda page (ADR-SYS-RECUR-001 D7): what recurs or expires, as of the
/// picked date (default today), sorted by due date — the same list as `syscribe due`.
pub async fn due_page(State(state): State<SharedState>, axum::extract::Query(q): axum::extract::Query<DueQuery>) -> Html<String> {
    use syscribe_model::recurrence;
    let store = state.read().await;
    let mut error = String::new();
    let as_of = match q.as_of.as_deref().filter(|s| !s.is_empty()).map(recurrence::parse_as_of) {
        Some(Ok(d)) => d,
        Some(Err(m)) => {
            error = format!("asOf {m}; showing today");
            recurrence::local_today()
        }
        None => recurrence::local_today(),
    };
    let within = match q.within.as_deref().filter(|s| !s.is_empty()).map(recurrence::Period::parse) {
        Some(Ok(p)) => Some(p),
        Some(Err(m)) => {
            error = format!("within {m}");
            None
        }
        None => None,
    };
    let ctx = recurrence::AgendaContext {
        user_types: &store.config.user_types,
        due: &store.config.due,
        results: store.config.results.as_ref(),
        users: &store.config.users,
        as_of,
        within,
    };
    let items = recurrence::agenda(&store.elements, &ctx);
    let mut counts: Vec<String> = Vec::new();
    for st in recurrence::State::ALL {
        let n = items.iter().filter(|i| i.state == st).count();
        if n > 0 {
            counts.push(format!("{n} {}", st.name()));
        }
    }
    let rows = items
        .iter()
        .map(|i| DueRow {
            state: i.state.name().to_string(),
            due: i.next_due.map(|d| d.to_string()).unwrap_or_else(|| "—".into()),
            days: i.days_text(),
            qualified_name: i.qualified_name.clone(),
            id: i.id.clone(),
            name: i.name.clone(),
            element_type: i.element_type.clone(),
            what: i.what(),
            last: i.last_done_text(),
            draft: i.draft,
        })
        .collect();
    let tmpl = DueTemplate {
        as_of: as_of.to_string(),
        within: within.unwrap_or(store.config.due.within).iso(),
        rows,
        counts: counts.join(", "),
        error,
    };
    Html(tmpl.render().unwrap_or_default())
}

/// `GET /heat` - FMEA, HARA and TARA heat tables (GH #223), server-rendered from
/// `syscribe_model::heat`.
pub async fn heat_page(State(state): State<SharedState>) -> Html<String> {
    use syscribe_model::heat;
    let store = state.read().await;
    let cfg = syscribe_model::cyber_config::CyberConfig::load(&store.model_root);
    let body: String = [
        heat::hara_grid(&store.elements),
        heat::fmea_grid(&store.elements, None),
        heat::tara_grid(&store.elements, &cfg),
    ]
    .iter()
    .map(|g| g.to_html_fragment())
    .collect();
    Html(HeatTemplate { css: heat::HEAT_CSS, body }.render().unwrap_or_default())
}
