//! PlantUML writer (`REQ-TRS-VIS-009`, `REQ-TRS-PUML-*`).
//!
//! A pure function of the Diagram IR ([`crate::vis::DiagramGraph`]): the
//! `Diagram` element's `shapes:`/`edges:`/`layout:` frontmatter is never read
//! here — [`crate::vis::build_graph`] is the one manifest parser, and each
//! `render_*` below walks the graph it produced. The output for the demo
//! model's `pumlMode: companion` diagrams is snapshot-tested
//! (`tests/vis_plantuml_snapshot.rs`) so a change to the IR or to this writer
//! is visible as a diff.

use std::collections::HashSet;

use crate::config::PlantumlConfig;
use crate::element::RawElement;
use crate::resolver::Resolver;
use crate::vis::{self, DiagramGraph, DiagramKind, Edge, EdgeKind, Node, NodeKind};

// ── Shared helpers ────────────────────────────────────────────────────────────

fn short_name(qname: &str) -> String {
    qname.rsplit("::").next().unwrap_or(qname).to_string()
}

/// Replace hyphens with underscores so the string is a valid PlantUML identifier.
fn sanitize_id(s: &str) -> String {
    s.replace('-', "_")
}

/// An edge's role label when it carries no explicit `label:`: the short name
/// of the element it refers to, else its id without the conventional `e-`
/// prefix.
fn edge_label(key: &str, eref: Option<&str>) -> String {
    eref.map(short_name)
        .unwrap_or_else(|| key_label(key))
}

/// An edge id without its conventional `e-` prefix (`e-propulsion` → `propulsion`).
fn key_label(key: &str) -> String {
    key.strip_prefix("e-").unwrap_or(key).to_string()
}

/// The `<<stereotype>>` text of a class-diagram node: the IR's stereotype
/// (the resolved element's type, or the type an element-type-named `kind:`
/// implied), else `part` for a plain `block`, else the role name itself.
fn class_stereotype(node: &Node) -> String {
    match node.stereotype.as_deref() {
        Some(s) => s.to_string(),
        None if node.kind == NodeKind::Block => "part".to_string(),
        None => node.kind.as_str().to_string(),
    }
}

// ── Public API ────────────────────────────────────────────────────────────────

/// Generate a PlantUML `.puml` source string from a `Diagram` element.
/// Returns `None` when the element is not a `Diagram` or its `diagramKind`
/// has no PlantUML mapping (`Mermaid`, `PlantUML`, `Custom`/absent).
pub fn render_plantuml(
    element: &RawElement,
    elements: &[RawElement],
    cfg: Option<&PlantumlConfig>,
) -> Option<String> {
    render_plantuml_with(element, elements, cfg, &Default::default())
}

/// [`render_plantuml`] under the project's `[cyber]` configuration (the
/// `ThreatGraph` risk tones).
pub fn render_plantuml_with(
    element: &RawElement,
    elements: &[RawElement],
    cfg: Option<&PlantumlConfig>,
    cyber: &crate::cyber_config::CyberConfig,
) -> Option<String> {
    let resolver = Resolver::new(elements);
    let (graph, _issues) = vis::build_graph_with(element, elements, &resolver, cyber)?;
    render_graph(element, graph, cfg)
}

/// [`render_plantuml`] under the project's `.syscribe.toml` at `model_root`: `[cyber]` and `[diagram]` (GH #335).
pub fn render_plantuml_in(element: &RawElement, elements: &[RawElement], cfg: Option<&PlantumlConfig>, model_root: &std::path::Path) -> Option<String> {
    let resolver = Resolver::new(elements);
    let (graph, _issues) = vis::build_graph_in(element, elements, &resolver, model_root)?;
    render_graph(element, graph, cfg)
}

/// PlantUML of an already-built graph of `element` (a variant view, GH #338); `None` for a kind with no mapping.
pub fn render_plantuml_graph(element: &RawElement, graph: vis::DiagramGraph, cfg: Option<&PlantumlConfig>) -> Option<String> {
    render_graph(element, graph, cfg)
}

fn render_graph(element: &RawElement, graph: vis::DiagramGraph, cfg: Option<&PlantumlConfig>) -> Option<String> {

    // @startuml identifier / PlantUML output filename stem — must not contain
    // spaces so PlantUML names the .svg predictably.  Derive from the file stem.
    let file_stem: String = std::path::Path::new(&element.file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&graph.name)
        .replace(' ', "_");

    match graph.kind {
        DiagramKind::Bdd => Some(render_bdd(&graph, &file_stem, cfg)),
        DiagramKind::Ibd => Some(render_ibd(&graph, &file_stem, cfg)),
        DiagramKind::StateMachine => Some(render_state_machine(&graph, &file_stem, cfg)),
        DiagramKind::Sequence => Some(render_sequence(&graph, &file_stem, cfg)),
        DiagramKind::Requirement => Some(render_requirement(&graph, &file_stem, cfg)),
        DiagramKind::FeatureModel => Some(render_feature_model(&graph, &file_stem, cfg)),
        DiagramKind::Allocation | DiagramKind::UseCase | DiagramKind::Action => {
            Some(render_generic(&graph, &file_stem, cfg))
        }
        DiagramKind::FaultTree | DiagramKind::AttackTree | DiagramKind::SafetyCase => {
            Some(render_safety(&graph, &file_stem, cfg))
        }
        DiagramKind::Traceability | DiagramKind::ZoneConduit | DiagramKind::ThreatGraph => {
            Some(render_analysis(&graph, &file_stem, cfg))
        }
        DiagramKind::Deployment => Some(render_deployment(&graph, &file_stem, cfg)),
        DiagramKind::Component => Some(render_component(&graph, &file_stem, cfg)),
        DiagramKind::Class => Some(render_class_diagram(&graph, &file_stem, cfg)),
        DiagramKind::Custom => None,
    }
}

/// Return `[[<base_url>/<qref_as_path>.md]]` when `base_url` is configured, else `""`.
/// Absent or empty `base_url` suppresses links (REQ-TRS-PUML-055).
/// `qref_as_path` replaces every `::` with `/` so the URL resolves to the
/// element's file on GitHub or any static hosting.
fn element_url(qref: &str, cfg: Option<&PlantumlConfig>) -> String {
    let base = match cfg {
        None => return String::new(),
        Some(c) => match c.base_url.as_deref() {
            None | Some("") => return String::new(),
            Some(b) => b,
        },
    };
    let path = qref.replace("::", "/");
    format!("[[{}/{}.md]]", base, path)
}

/// Emit the style preamble: `!include`, `!theme`, or built-in SysML skinparams.
fn style_preamble(cfg: Option<&PlantumlConfig>) -> String {
    if let Some(c) = cfg {
        if let Some(ref sf) = c.style_file {
            return format!("!include {}\n", sf.display());
        }
        if let Some(ref theme) = c.theme {
            return format!("!theme {}\n", theme);
        }
    }
    // Built-in SysML professional defaults — kept in sync with .plantuml/sysml.iuml
    SYSML_SKINPARAM.to_string()
}

static SYSML_SKINPARAM: &str = r#"
skinparam defaultFontName "Helvetica Neue, Helvetica, Arial, sans-serif"
skinparam defaultFontSize 11
skinparam backgroundColor WHITE
skinparam shadowing false
skinparam roundCorner 4
skinparam ArrowColor #1F497D
skinparam ArrowThickness 1.5
skinparam ArrowFontSize 10
skinparam ArrowFontColor #2C3E50
skinparam note {
  BackgroundColor #FFFDE7
  BorderColor #F9A825
  FontSize 10
  BorderThickness 1
}
skinparam class {
  BackgroundColor #D4E6F1
  BorderColor #1A4A7A
  BorderThickness 1.5
  HeaderBackgroundColor #1A4A7A
  FontColor #FFFFFF
  FontSize 11
  FontStyle bold
  AttributeFontColor #1C2833
  AttributeFontSize 10
  ArrowColor #1F497D
  ArrowThickness 1.5
  StereotypeFontColor #A8C8E8
  StereotypeFontSize 9
  BackgroundColor<<requirement>> #FDEDEC
  BorderColor<<requirement>> #C0392B
  HeaderBackgroundColor<<requirement>> #C0392B
  FontColor<<requirement>> #FFFFFF
  StereotypeFontColor<<requirement>> #F5B7B1
  BackgroundColor<<requirement def>> #FDEDEC
  BorderColor<<requirement def>> #C0392B
  HeaderBackgroundColor<<requirement def>> #922B21
  FontColor<<requirement def>> #FFFFFF
  BackgroundColor<<test case>> #E9F7EF
  BorderColor<<test case>> #1E8449
  HeaderBackgroundColor<<test case>> #1E8449
  FontColor<<test case>> #FFFFFF
  StereotypeFontColor<<test case>> #A9DFBF
  BackgroundColor<<test case def>> #E9F7EF
  BorderColor<<test case def>> #196F3D
  HeaderBackgroundColor<<test case def>> #196F3D
  FontColor<<test case def>> #FFFFFF
  BackgroundColor<<part>> #D4E6F1
  BorderColor<<part>> #1A4A7A
  HeaderBackgroundColor<<part>> #1A4A7A
  FontColor<<part>> #FFFFFF
  StereotypeFontColor<<part>> #A8C8E8
  BackgroundColor<<part def>> #D4E6F1
  BorderColor<<part def>> #154360
  HeaderBackgroundColor<<part def>> #154360
  FontColor<<part def>> #FFFFFF
  BackgroundColor<<action>> #FEF9E7
  BorderColor<<action>> #B7950B
  HeaderBackgroundColor<<action>> #B7950B
  FontColor<<action>> #FFFFFF
  BackgroundColor<<action def>> #FEF9E7
  BorderColor<<action def>> #9A7D0A
  HeaderBackgroundColor<<action def>> #9A7D0A
  FontColor<<action def>> #FFFFFF
  BackgroundColor<<interface>> #E8F8F5
  BorderColor<<interface>> #148F77
  HeaderBackgroundColor<<interface>> #0E6655
  FontColor<<interface>> #FFFFFF
  BackgroundColor<<interface def>> #E8F8F5
  BorderColor<<interface def>> #0E6655
  HeaderBackgroundColor<<interface def>> #0B5345
  FontColor<<interface def>> #FFFFFF
  BackgroundColor<<allocation>> #F4ECF7
  BorderColor<<allocation>> #7D3C98
  HeaderBackgroundColor<<allocation>> #7D3C98
  FontColor<<allocation>> #FFFFFF
}
skinparam component {
  BackgroundColor #D4E6F1
  BorderColor #1A4A7A
  BorderThickness 1.5
  FontColor #1C2833
  FontSize 11
  FontStyle bold
  ArrowColor #1F497D
  ArrowThickness 1.5
  StereotypeFontColor #4A7A9B
  StereotypeFontSize 9
}
skinparam rectangle {
  BackgroundColor #AED6F1
  BorderColor #1A4A7A
  BorderThickness 2
  FontColor #1A4A7A
  FontSize 12
  FontStyle bold
}
skinparam state {
  BackgroundColor #E8D5F5
  BorderColor #5B2C8E
  BorderThickness 1.5
  FontColor #2C1654
  FontSize 11
  FontStyle bold
  ArrowColor #5B2C8E
  ArrowThickness 1.5
  StartColor #2C1654
  EndColor #2C1654
}
skinparam participant {
  BackgroundColor #D4E6F1
  BorderColor #1A4A7A
  BorderThickness 1.5
  FontColor #1C2833
  FontSize 11
  FontStyle bold
}
skinparam actor {
  BackgroundColor #D4E6F1
  BorderColor #1A4A7A
}
skinparam sequence {
  ArrowColor #1F497D
  ArrowThickness 1.5
  LifeLineBorderColor #1A4A7A
  LifeLineBorderThickness 1
  LifeLineBackgroundColor #EBF5FB
  MessageAlignment left
  DividerBackgroundColor #AED6F1
  DividerBorderColor #1A4A7A
  GroupBackgroundColor #EBF5FB
  GroupBorderColor #1A4A7A
}
"#;

// ── BDD ───────────────────────────────────────────────────────────────────────

fn render_bdd(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let mut out = String::new();
    out.push_str(&format!("@startuml {}\n", id));
    out.push_str(&style_preamble(cfg));
    out.push_str("hide empty members\n\n");

    for node in &graph.nodes {
        let url = element_url(&node.element_ref, cfg);
        out.push_str(&format!(
            "class \"{}\" as {} <<{}>>{} {}\n",
            node.label,
            sanitize_id(&node.id),
            class_stereotype(node),
            if node.mark.as_ref().and_then(|m| m.status.as_deref()) == Some("external") { " <<external>>" } else { "" },
            url
        ));
    }

    out.push('\n');

    for e in &graph.edges {
        // For BDD edges the ref often points to the owning element rather than
        // the member, so the edge id (e.g. "e-propulsion" → "propulsion") is
        // the most reliable role label.
        let label = key_label(&e.id);
        let connector = match e.kind {
            EdgeKind::Composition => "*--",
            EdgeKind::Dependency => "..>",
            EdgeKind::Inheritance => "--|>",
            _ => "-->",
        };
        out.push_str(&format!(
            "{} {} {} : {}\n",
            sanitize_id(&e.source),
            connector,
            sanitize_id(&e.target),
            label
        ));
    }

    out.push_str("\n@enduml\n");
    out
}

// ── IBD ───────────────────────────────────────────────────────────────────────

/// A marked IBD node's stereotypes (` <<SIL 2>> <<optional>>`) and colours (` #fill;line:stroke;line.bold`, dashed
/// for an optional part), GH #336. PlantUML takes the stereotypes before the link and the colours after it, and the
/// line colour without `#`. Both empty for an unmarked node, so its output is unchanged.
fn ibd_mark(node: &Node) -> (String, String) {
    // an actor or a part of the test set-up (GH #337)
    let role = node.stereotype.as_deref().filter(|s| matches!(*s, "actor" | "environment"));
    let stereotypes: String = role.into_iter().map(str::to_string).chain(node.mark.iter().flat_map(|m| m.badges.iter().cloned())).map(|b| format!(" <<{b}>>")).collect();
    // outside the view's `include:` (GH #338): pale, whatever the mark
    if node.faded {
        return (stereotypes, format!(" #f7f7f7;line:{};text:{}", FADED_LINE.trim_start_matches('#'), FADED_LINE.trim_start_matches('#')));
    }
    let mark = node.mark.as_ref().filter(|m| !m.is_detail_only());
    if mark.is_none() && role.is_none() {
        return (String::new(), String::new());
    }
    let st = crate::vis::style::node_style(node);
    let mut colours = format!(" {};line:{}", st.fill, st.stroke.trim_start_matches('#'));
    if mark.is_some_and(|m| m.emphasis) {
        colours.push_str(";line.bold");
    } else if st.dashed {
        colours.push_str(";line.dashed");
    }
    (stereotypes, colours)
}

/// The line and text colour of what lies outside a view (GH #338).
const FADED_LINE: &str = "#bbbbbb";

fn render_ibd_container(
    node: &Node,
    graph: &DiagramGraph,
    container_ids: &HashSet<&str>,
    cfg: Option<&PlantumlConfig>,
    indent: usize,
    out: &mut String,
) {
    let pad = "  ".repeat(indent);
    let url = element_url(&node.element_ref, cfg);
    let (st, colours) = ibd_mark(node);
    out.push_str(&format!("{}rectangle \"{}\" as {}{st} {url}{colours} {{\n", pad, node.label, sanitize_id(&node.id)));
    for child in graph.children_of(&node.id) {
        if child.kind == NodeKind::Port {
            continue;
        }
        if container_ids.contains(child.id.as_str()) {
            render_ibd_container(child, graph, container_ids, cfg, indent + 1, out);
        } else {
            let curl = element_url(&child.element_ref, cfg);
            let (st, colours) = ibd_mark(child);
            out.push_str(&format!("{}  component \"{}\" as {}{st} {curl}{colours}\n", pad, child.label, sanitize_id(&child.id)));
        }
    }
    out.push_str(&format!("{}}}\n", pad));
}

fn render_ibd(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    // Resolve a node id through its parent to the block that owns it: a port
    // is drawn on its parent, so an edge between ports becomes an edge between
    // their blocks. A port with no `parent:` falls back to the block whose
    // element reference is the port reference's owner prefix.
    let resolve_to_block = |id: &str| -> String {
        let node = graph.node(id);
        if let Some(port) = node.filter(|n| n.kind == NodeKind::Port) {
            if let Some(parent) = port.parent.as_deref() {
                return parent.to_string();
            }
            if let Some(i) = port.element_ref.rfind("::") {
                let prefix = &port.element_ref[..i];
                if !prefix.is_empty() {
                    if let Some(owner) = graph.nodes.iter().find(|n| n.kind == NodeKind::Block && n.element_ref == prefix) {
                        return owner.id.clone();
                    }
                }
            }
        }
        id.to_string()
    };

    // Nodes that some other node names as `parent:` are containers. Detected
    // structurally so explicit `kind: boundary` is not required.
    let container_ids: HashSet<&str> = graph.nodes.iter().filter_map(|n| n.parent.as_deref()).collect();

    let mut out = String::new();
    out.push_str(&format!("@startuml {}\n", id));
    out.push_str(&style_preamble(cfg));
    // `layout.flow` (GH #338)
    if graph.flow_set {
        out.push_str(if graph.layout_hints.direction == vis::LayoutDirection::Down { "top to bottom direction\n" } else { "left to right direction\n" });
    }
    out.push('\n');

    // Top-level containers: have children and no parent themselves.
    for n in graph.roots() {
        if n.kind == NodeKind::Port || !container_ids.contains(n.id.as_str()) {
            continue;
        }
        render_ibd_container(n, graph, &container_ids, cfg, 0, &mut out);
    }

    // Standalone components: no parent, no children, not a port.
    for n in graph.roots() {
        if n.kind != NodeKind::Port && !container_ids.contains(n.id.as_str()) {
            let url = element_url(&n.element_ref, cfg);
            out.push_str(&format!("component \"{}\" as {} {}\n", n.label, sanitize_id(&n.id), url));
        }
    }

    out.push('\n');

    // Edges: resolve ports → parent block, skip self-connections
    for e in &graph.edges {
        let src = resolve_to_block(&e.source);
        let tgt = resolve_to_block(&e.target);
        if src == tgt {
            continue;
        }
        let connector = match (e.kind, crate::vis::style::flow_override(e, graph)) {
            // outside the view's `include:` (GH #338)
            (EdgeKind::Binding, _) if e.faded => format!("-[{FADED_LINE},dashed]->"),
            _ if e.faded => format!("-[{FADED_LINE}]->"),
            (EdgeKind::Binding, _) => "..>".to_string(),
            // the flow kind's stroke (GH #335); PlantUML takes an integer thickness and a `#` colour
            (_, Some(st)) => {
                let line = match st.dash.as_deref() {
                    Some(d) if crate::vis::style::is_dotted(d) => ",dotted",
                    Some(_) => ",dashed",
                    None => "",
                };
                let color = if st.stroke.starts_with('#') { st.stroke.clone() } else { format!("#{}", st.stroke) };
                format!("-[{color},thickness={}{line}]->", st.width.round().max(1.0) as i64)
            }
            _ => "-->".to_string(),
        };
        let stereo = e.flow.map(|f| format!(" <<{}>>", f.as_str())).unwrap_or_default();
        // the variant view's `[only X]` (GH #338) on an edge only one product has
        let only = e.label.as_deref().and_then(|l| l.rfind("[only ").map(|i| format!(" {}", &l[i..]))).unwrap_or_default();
        out.push_str(&format!("{} {} {} : {}{only}{stereo}\n", sanitize_id(&src), connector, sanitize_id(&tgt), e.kind.as_str()));
    }

    out.push_str("\n@enduml\n");
    out
}

// ── Allocation / UseCase / Action ─────────────────────────────────────────────

/// A nested-box rendering shared by the kinds without a bespoke PlantUML form:
/// actors as `actor`, use cases as `usecase`, control nodes as small
/// `rectangle`s, everything else as a (possibly nested) `rectangle`; every edge
/// is an arrow labelled by its label, else its kind keyword.
fn render_generic(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    fn decl(graph: &DiagramGraph, n: &vis::Node, depth: usize, cfg: Option<&PlantumlConfig>, out: &mut String) {
        let pad = "  ".repeat(depth);
        let nid = sanitize_id(&n.id);
        let url = element_url(&n.element_ref, cfg);
        let label = n.label.replace('"', "'");
        let kids: Vec<&vis::Node> = graph.children_of(&n.id).collect();
        match n.kind {
            NodeKind::Actor => out.push_str(&format!("{pad}actor \"{label}\" as {nid} {url}\n")),
            NodeKind::UseCase => out.push_str(&format!("{pad}usecase \"{label}\" as {nid} {url}\n")),
            NodeKind::Fork | NodeKind::Join => out.push_str(&format!("{pad}rectangle \"{label}\" as {nid} #1F497D\n")),
            NodeKind::Decision | NodeKind::Merge => out.push_str(&format!("{pad}diamond \"{label}\" as {nid}\n")),
            _ if kids.is_empty() || depth >= graph.nodes.len() => {
                out.push_str(&format!("{pad}rectangle \"{label}\" as {nid} {url}\n"))
            }
            _ => {
                out.push_str(&format!("{pad}rectangle \"{label}\" as {nid} {url}{{\n"));
                for k in kids {
                    decl(graph, k, depth + 1, cfg, out);
                }
                out.push_str(&format!("{pad}}}\n"));
            }
        }
    }
    let mut out = format!("@startuml {id}\n");
    out.push_str(&style_preamble(cfg));
    out.push('\n');
    for n in graph.roots() {
        decl(graph, n, 0, cfg, &mut out);
    }
    out.push('\n');
    for e in &graph.edges {
        let connector = match e.kind {
            EdgeKind::Allocation | EdgeKind::Dependency | EdgeKind::Include | EdgeKind::Extend | EdgeKind::Binding => "..>",
            _ => "-->",
        };
        let label = e.label.clone().unwrap_or_else(|| match e.kind {
            EdgeKind::Include => "<<include>>".to_string(),
            EdgeKind::Extend => "<<extend>>".to_string(),
            k => k.as_str().to_string(),
        });
        out.push_str(&format!("{} {} {} : {}\n", sanitize_id(&e.source), connector, sanitize_id(&e.target), label.replace('\n', " ")));
    }
    out.push_str("\n@enduml\n");
    out
}

// ── Deployment (GH #567) ──────────────────────────────────────────────────────

/// A deployment node is a PlantUML `node` stereotyped by its `deploymentKind`, nesting the nodes it contains and
/// the `component`s allocated to it; a component's mark (integrity level, `[replicated]`) and its compartment lines
/// (the parts it contains) follow its name, one per line.
fn render_deployment(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    fn text_lines(n: &vis::Node, graph: &DiagramGraph) -> String {
        let mut lines = vec![n.label.clone()];
        if let Some(m) = &n.mark {
            lines.extend(m.value.clone());
            if !m.badges.is_empty() {
                lines.push(m.badges.iter().map(|b| format!("[{b}]")).collect::<Vec<_>>().join(" "));
            }
        }
        for c in graph.children_of(&n.id).filter(|c| c.kind == NodeKind::Compartment) {
            lines.extend(c.lines.iter().cloned());
        }
        lines.iter().map(|l| l.replace('"', "'")).collect::<Vec<_>>().join("\\n")
    }
    fn decl(graph: &DiagramGraph, n: &vis::Node, depth: usize, cfg: Option<&PlantumlConfig>, out: &mut String) {
        if n.kind == NodeKind::Compartment {
            return;
        }
        let pad = "  ".repeat(depth);
        let nid = sanitize_id(&n.id);
        let url = element_url(&n.element_ref, cfg);
        let label = text_lines(n, graph);
        let kids: Vec<&vis::Node> = graph.children_of(&n.id).filter(|c| c.kind != NodeKind::Compartment).collect();
        let is_node = n.stereotype.as_deref().is_some_and(|s| crate::deployment::KINDS.contains(&s));
        if is_node {
            let st = n.stereotype.as_deref().unwrap_or_default();
            if kids.is_empty() || depth >= graph.nodes.len() {
                out.push_str(format!("{pad}node \"{label}\" <<{st}>> as {nid} {url}").trim_end());
                out.push('\n');
            } else {
                out.push_str(&format!("{pad}node \"{label}\" <<{st}>> as {nid} {url}{{\n"));
                for k in kids {
                    decl(graph, k, depth + 1, cfg, out);
                }
                out.push_str(&format!("{pad}}}\n"));
            }
        } else {
            out.push_str(format!("{pad}component \"{label}\" as {nid} {url}").trim_end());
            out.push('\n');
        }
    }
    let mut out = format!("@startuml {id}\n");
    out.push_str(&style_preamble(cfg));
    out.push('\n');
    for n in graph.roots() {
        decl(graph, n, 0, cfg, &mut out);
    }
    out.push_str("\n@enduml\n");
    out
}

// ── Component (GH #367) ───────────────────────────────────────────────────────

/// Components as `component`, nested in their boundary and frames as the IBD nests them; a provided interface as a
/// `()` interface joined to its component with `--`; a socket joined to a lollipop as `consumer --( lollipop`
/// labelled with the interface, and a socket nothing joins to a lollipop as `--(` to an invisible interface, so the
/// cup still shows. Every other edge joins the two blocks, as in the IBD.
fn render_component(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let role = |nid: &str| graph.node(nid).filter(|n| n.kind == NodeKind::Port).and_then(|n| n.stereotype.as_deref()).filter(|s| matches!(*s, "provided" | "required"));
    let owner = |nid: &str| -> String {
        match graph.node(nid) {
            Some(n) if n.kind == NodeKind::Port => n.parent.clone().unwrap_or_else(|| nid.to_string()),
            _ => nid.to_string(),
        }
    };
    let iface = |nid: &str| graph.node(nid).and_then(|n| n.lines.first().cloned()).unwrap_or_default();
    let container_ids: HashSet<&str> = graph.nodes.iter().filter(|n| n.kind != NodeKind::Port).filter_map(|n| n.parent.as_deref()).collect();

    let mut out = format!("@startuml {id}\n");
    out.push_str(&style_preamble(cfg));
    out.push('\n');
    for n in graph.roots().filter(|n| n.kind != NodeKind::Port) {
        if container_ids.contains(n.id.as_str()) {
            render_ibd_container(n, graph, &container_ids, cfg, 0, &mut out);
        } else {
            let url = element_url(&n.element_ref, cfg);
            out.push_str(format!("component \"{}\" as {} {url}", n.label, sanitize_id(&n.id)).trim_end());
            out.push('\n');
        }
    }
    out.push('\n');
    // the lollipops
    for p in graph.nodes.iter().filter(|n| role(&n.id) == Some("provided")) {
        out.push_str(&format!("() \"{}\" as {}\n", p.label.replace('"', "'"), sanitize_id(&p.id)));
        out.push_str(&format!("{} -- {}\n", sanitize_id(&owner(&p.id)), sanitize_id(&p.id)));
    }
    // the edges; a socket joined to a lollipop is an assembly
    let mut joined: HashSet<&str> = HashSet::new();
    for e in &graph.edges {
        let ends = [(e.source.as_str(), e.target.as_str()), (e.target.as_str(), e.source.as_str())];
        if let Some((l, s)) = ends.into_iter().find(|(a, b)| role(a) == Some("provided") && role(b) == Some("required")) {
            joined.insert(s);
            let label = e.label.clone().unwrap_or_else(|| iface(l));
            out.push_str(&format!("{} --( {} : {label}\n", sanitize_id(&owner(s)), sanitize_id(l)));
            continue;
        }
        let (src, tgt) = (owner(&e.source), owner(&e.target));
        if src == tgt {
            continue;
        }
        // a lollipop meets a plain port: the line ends on the ball
        let src = if role(&e.source) == Some("provided") { e.source.clone() } else { src };
        let tgt = if role(&e.target) == Some("provided") { e.target.clone() } else { tgt };
        let connector = if e.kind == EdgeKind::Binding { ".." } else { "--" };
        let label = e.label.clone().unwrap_or_else(|| e.kind.as_str().to_string());
        out.push_str(&format!("{} {connector} {} : {label}\n", sanitize_id(&src), sanitize_id(&tgt)));
    }
    // a socket no lollipop is joined to still shows its cup
    for s in graph.nodes.iter().filter(|n| role(&n.id) == Some("required") && !joined.contains(n.id.as_str())) {
        out.push_str(&format!("() \"{}\" as {} #transparent;line:transparent\n", s.label.replace('"', "'"), sanitize_id(&s.id)));
        out.push_str(&format!("{} --( {} : {}\n", sanitize_id(&owner(&s.id)), sanitize_id(&s.id), iface(&s.id)));
    }
    out.push_str("\n@enduml\n");
    out
}

// ── Class (GH #366) ───────────────────────────────────────────────────────────

/// Classes as `class` (`abstract class` when abstract) and enumerations as `enum` blocks; attribute lines as
/// `{field}` members and operation lines as `{method}` members, so PlantUML never reclassifies a line by its
/// parentheses; edges with the text at each end as cardinalities (`owner "1" *-- "0..*" Part : name`).
fn render_class_diagram(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let mut out = format!("@startuml {id}\n");
    out.push_str(&style_preamble(cfg));
    out.push_str("hide empty members\n\n");
    for n in graph.nodes.iter().filter(|n| n.kind == NodeKind::Block) {
        let is_enum = n.element_type.as_deref() == Some("EnumerationDef");
        let keyword = if is_enum {
            "enum"
        } else if n.is_abstract {
            "abstract class"
        } else {
            "class"
        };
        let external = if n.mark.as_ref().and_then(|m| m.status.as_deref()) == Some("external") { " <<external>>" } else { "" };
        let url = element_url(&n.element_ref, cfg);
        let head = format!("{keyword} \"{}\" as {} <<{}>>{external} {url}", n.label.replace('"', "'"), sanitize_id(&n.id), class_stereotype(n));
        let head = head.trim_end();
        let mut members: Vec<String> = Vec::new();
        for c in graph.children_of(&n.id).filter(|c| c.kind == NodeKind::Compartment) {
            let ops = c.id.ends_with("-operations");
            for l in &c.lines {
                members.push(if is_enum && !ops {
                    l.clone()
                } else if ops {
                    format!("{{method}} {l}")
                } else {
                    format!("{{field}} {l}")
                });
            }
        }
        if members.is_empty() {
            out.push_str(&format!("{head}\n"));
        } else {
            out.push_str(&format!("{head} {{\n"));
            for m in members {
                out.push_str(&format!("  {m}\n"));
            }
            out.push_str("}\n");
        }
    }
    out.push('\n');
    for e in &graph.edges {
        let (s, t) = (sanitize_id(&e.source), sanitize_id(&e.target));
        if e.kind == EdgeKind::Inheritance {
            out.push_str(&format!("{t} <|-- {s}\n"));
            continue;
        }
        let connector = match e.kind {
            EdgeKind::Composition => "*--",
            EdgeKind::Aggregation => "o--",
            _ => "--",
        };
        let ends = graph.edge_ends.get(&e.id);
        let end = |x: Option<&String>| x.map(|m| format!(" \"{m}\"")).unwrap_or_default();
        out.push_str(&format!("{s}{} {connector}{} {t}", end(ends.and_then(|x| x.source.as_ref())), end(ends.and_then(|x| x.target.as_ref()))));
        if let Some(l) = &e.label {
            out.push_str(&format!(" : {l}"));
        }
        out.push('\n');
    }
    out.push_str("\n@enduml\n");
    out
}

// ── StateMachine ──────────────────────────────────────────────────────────────

fn render_state_machine(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let initial_ids: HashSet<&str> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Initial)
        .map(|n| n.id.as_str())
        .collect();

    let mut out = String::new();
    out.push_str(&format!("@startuml {}\n", id));
    out.push_str(&style_preamble(cfg));
    out.push('\n');

    let final_ids: HashSet<&str> = graph
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Final)
        .map(|n| n.id.as_str())
        .collect();

    // A composite state (a derived machine's substate typed by a machine of
    // its own, REQ-TRS-VIS-018) declares its nested states inside `{ … }`;
    // entry/do/exit compartment lines become `id : line` descriptions.
    fn state_decl(graph: &DiagramGraph, n: &NodeRef, depth: usize, cfg: Option<&PlantumlConfig>, out: &mut String) {
        let indent = "  ".repeat(depth);
        let id = sanitize_id(&n.id);
        let url = element_url(&n.element_ref, cfg);
        let nested: Vec<&NodeRef> = graph.children_of(&n.id).filter(|c| c.kind == NodeKind::State).collect();
        if nested.is_empty() || depth >= graph.nodes.len() {
            out.push_str(&format!("{indent}state \"{}\" as {} {}\n", n.label, id, url));
        } else {
            out.push_str(&format!("{indent}state \"{}\" as {} {}{{\n", n.label, id, url));
            for c in nested {
                state_decl(graph, c, depth + 1, cfg, out);
            }
            out.push_str(&format!("{indent}}}\n"));
        }
        for c in graph.children_of(&n.id).filter(|c| c.kind == NodeKind::Compartment) {
            for line in &c.lines {
                out.push_str(&format!("{indent}{id} : {line}\n"));
            }
        }
    }
    type NodeRef = vis::Node;
    let is_root = |n: &NodeRef| n.parent.as_deref().map(|p| graph.node(p).is_none()).unwrap_or(true);
    for n in graph.nodes.iter().filter(|n| n.kind == NodeKind::State && is_root(n)) {
        state_decl(graph, n, 0, cfg, &mut out);
    }

    out.push('\n');

    for e in &graph.edges {
        // Prefer explicit label:; a derived edge without one is unlabelled,
        // a manifest edge falls back to the id stem.
        let label = e.label.clone().unwrap_or_else(|| if graph.derived { String::new() } else { key_label(&e.id) });
        let src = if initial_ids.contains(e.source.as_str()) { "[*]".to_string() } else { sanitize_id(&e.source) };
        let tgt = if final_ids.contains(e.target.as_str()) { "[*]".to_string() } else { sanitize_id(&e.target) };
        if label.is_empty() {
            out.push_str(&format!("{src} --> {tgt}\n"));
        } else {
            out.push_str(&format!("{src} --> {tgt} : {label}\n"));
        }
    }

    out.push_str("\n@enduml\n");
    out
}

// ── Sequence ──────────────────────────────────────────────────────────────────

fn render_sequence(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let mut out = String::new();
    out.push_str(&format!("@startuml {}\n", id));
    out.push_str(&style_preamble(cfg));
    out.push('\n');

    for n in &graph.nodes {
        let url = element_url(&n.element_ref, cfg);
        match n.kind {
            NodeKind::Actor => out.push_str(&format!("actor \"{}\" as {} {}\n", n.label, sanitize_id(&n.id), url)),
            NodeKind::Lifeline => out.push_str(&format!("participant \"{}\" as {} {}\n", n.label, sanitize_id(&n.id), url)),
            _ => {} // activation, fragment, operand — not declared (fragments are emitted with the messages, REQ-TRS-SEQ-004)
        }
    }

    out.push('\n');

    // REQ-TRS-SEQ-004: a derived diagram's fragments, in row order; a hand-listed one is its edges in order.
    for item in vis::derive::sequence::script(graph) {
        use vis::derive::sequence::ScriptItem;
        let line = match item {
            ScriptItem::Open { operator, guard } => format!("{operator} {guard}").trim_end().to_string(),
            ScriptItem::Divider { guard, .. } => if guard == "else" || guard.is_empty() { "else".to_string() } else { format!("else {guard}") },
            ScriptItem::End => "end".to_string(),
            ScriptItem::Message(i) => {
                let e = &graph.edges[i];
                let label = e.label.clone().unwrap_or_else(|| edge_label(&e.id, e.element_ref.as_deref()));
                let arrow = match e.kind {
                    EdgeKind::Return => "-->",
                    EdgeKind::AsyncMessage => "->>",
                    _ => "->",
                };
                format!("{} {} {} : {}", sanitize_id(&e.source), arrow, sanitize_id(&e.target), label)
            }
        };
        out.push_str(&line);
        out.push('\n');
    }

    out.push_str("\n@enduml\n");
    out
}

// ── Requirement diagram ───────────────────────────────────────────────────────

fn requirement_connector(e: &Edge) -> (&'static str, &'static str) {
    match e.kind {
        EdgeKind::Derive => ("..>", "derivedFrom"),
        EdgeKind::Verify => ("..>", "verifies"),
        EdgeKind::Allocation => ("..>", "allocated to"),
        EdgeKind::Satisfy => ("-->", "satisfies"),
        EdgeKind::Refine => ("..>", "refines"),
        EdgeKind::Containment => ("--", "contains"),
        other => ("-->", other.as_str()),
    }
}

/// The PlantUML text of a safety diagram built without a `Diagram` element
/// (`fault-tree render --format plantuml`).
pub fn render_safety_plantuml(graph: &DiagramGraph, id: &str) -> String {
    render_safety(graph, id, None)
}

/// PlantUML for the safety diagrams (GH #223): a fault tree, an attack tree or
/// a GSN argument. Each node is a symbol-shaped element filled in its mark's
/// tone, its text the name followed by the mark's status, value and badges;
/// gate inputs are plain lines (the easiest attack path a bold red one),
/// GSN `SupportedBy` a solid arrow and `InContextOf` a dashed one.
fn render_safety(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let mut out = format!("@startuml {id}\n");
    out.push_str(&style_preamble(cfg));
    out.push_str("skinparam linetype ortho\n\n");
    for n in &graph.nodes {
        let url = element_url(&n.element_ref, cfg);
        let mut text = n.label.replace('"', "'");
        let gate = match n.kind {
            NodeKind::GateAnd => Some("AND"),
            NodeKind::GateOr => Some("OR"),
            NodeKind::GateXor => Some("XOR"),
            NodeKind::GateNot => Some("NOT"),
            NodeKind::GateInhibit => Some("INHIBIT"),
            _ => None,
        };
        if let Some(g) = gate {
            text = format!("<b>{g}</b>\\n{text}");
        }
        let mut fill = String::new();
        if let Some(m) = &n.mark {
            for line in [m.detail.clone(), m.status.clone(), m.value.clone()].into_iter().flatten() {
                text.push_str(&format!("\\n{}", line.replace('"', "'")));
            }
            if !m.badges.is_empty() {
                text.push_str(&format!("\\n{}", m.badges.iter().map(|b| format!("[{b}]")).collect::<Vec<_>>().join(" ")));
            }
            if !m.is_detail_only() {
                fill = format!(" {}", vis::style::tone_colors(m.tone).0);
            }
        }
        let keyword = match n.kind {
            NodeKind::GateAnd | NodeKind::GateOr | NodeKind::GateXor | NodeKind::GateNot | NodeKind::GateInhibit | NodeKind::EventUndeveloped => "hexagon",
            NodeKind::EventBasic | NodeKind::Solution | NodeKind::Justification | NodeKind::Assumption => "usecase",
            NodeKind::Context => "card",
            _ => "rectangle",
        };
        out.push_str(&format!("{keyword} \"{text}\" as {}{fill} {url}\n", sanitize_id(&n.id)));
    }
    out.push('\n');
    for e in &graph.edges {
        let (connector, label) = match e.kind {
            EdgeKind::CriticalPath => ("-[bold,#B3261E]-", ""),
            EdgeKind::SupportedBy => ("-->", ""),
            EdgeKind::InContextOf => ("..>", " : in context of"),
            _ => ("--", ""),
        };
        out.push_str(&format!("{} {} {}{}\n", sanitize_id(&e.source), connector, sanitize_id(&e.target), label));
    }
    out.push_str("@enduml\n");
    out
}

/// The PlantUML text of an analysis graph (`Traceability`, `ZoneConduit`,
/// `ThreatGraph`) built without a `Diagram` element.
pub fn render_analysis_plantuml(graph: &DiagramGraph, id: &str) -> String {
    render_analysis(graph, id, None)
}

/// PlantUML for the analysis graphs (GH #223): each node a rectangle filled in
/// its mark's tone, its text the name followed by the mark's status, value and
/// badges; a zone a `rectangle { … }` holding its members; links labelled with
/// their role (a weak conduit a bold red dashed line).
fn render_analysis(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    fn decl(graph: &DiagramGraph, n: &vis::Node, depth: usize, cfg: Option<&PlantumlConfig>, out: &mut String) {
        let pad = "  ".repeat(depth);
        let url = element_url(&n.element_ref, cfg);
        let mut text = n.label.replace('"', "'");
        let mut fill = String::new();
        if let Some(m) = &n.mark {
            for line in [m.status.clone(), m.value.clone()].into_iter().flatten() {
                text.push_str(&format!("\\n{}", line.replace('"', "'")));
            }
            if !m.badges.is_empty() {
                text.push_str(&format!("\\n{}", m.badges.iter().map(|b| format!("[{b}]")).collect::<Vec<_>>().join(" ")));
            }
            fill = format!(" {}", vis::style::tone_colors(m.tone).0);
        }
        let kids: Vec<&vis::Node> = graph.children_of(&n.id).collect();
        let nid = sanitize_id(&n.id);
        if kids.is_empty() || depth >= graph.nodes.len() {
            out.push_str(&format!("{pad}rectangle \"{text}\" as {nid}{fill} {url}\n"));
        } else {
            out.push_str(&format!("{pad}rectangle \"{text}\" as {nid}{fill} {url}{{\n"));
            for k in kids {
                decl(graph, k, depth + 1, cfg, out);
            }
            out.push_str(&format!("{pad}}}\n"));
        }
    }
    let mut out = format!("@startuml {id}\n");
    out.push_str(&style_preamble(cfg));
    out.push('\n');
    for n in graph.roots() {
        decl(graph, n, 0, cfg, &mut out);
    }
    out.push('\n');
    for e in &graph.edges {
        let connector = match e.kind {
            EdgeKind::WeakConduit => "-[bold,dashed,#B3261E]-",
            EdgeKind::Conduit => "-[#7A3EA5]-",
            EdgeKind::Derive | EdgeKind::Verify | EdgeKind::Trace | EdgeKind::ProtectedBy | EdgeKind::ImplementedBy => "..>",
            _ => "-->",
        };
        let label = e.label.clone().unwrap_or_else(|| e.kind.as_str().to_string());
        out.push_str(&format!("{} {} {} : {}\n", sanitize_id(&e.source), connector, sanitize_id(&e.target), label.replace('\n', " ")));
    }
    out.push_str("@enduml\n");
    out
}

/// The PlantUML text of a feature diagram built without a `Diagram` element
/// (`/api/feature-model/export`).
pub fn render_feature_model_plantuml(graph: &DiagramGraph, id: &str) -> String {
    render_feature_model(graph, id, None)
}

/// A feature diagram (`REQ-TRS-FMED-001`): one rectangle per feature marked
/// `<<mandatory>>`, `<<optional>>` and, for a group, `<<xor>>` or `<<or>>`;
/// tree edges solid, `requires` a dashed arrow, `excludes` a dashed line.
fn render_feature_model(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let mut out = String::new();
    out.push_str(&format!("@startuml {}\n", id));
    out.push_str(&style_preamble(cfg));
    out.push_str("skinparam linetype ortho\n\n");
    for n in &graph.nodes {
        let mark = n.feature.as_ref();
        let mut stereo = String::new();
        if let Some(m) = mark {
            stereo.push_str(if m.mandatory { " <<mandatory>>" } else { " <<optional>>" });
            match m.group.as_str() {
                "alternative" => stereo.push_str(" <<xor>>"),
                "or" => stereo.push_str(" <<or>>"),
                _ => {}
            }
        }
        if n.is_abstract {
            stereo.push_str(" <<abstract>>");
        }
        out.push_str(&format!(
            "rectangle \"{}\" as {}{} {}\n",
            n.label.replace('"', "'"),
            sanitize_id(&n.id),
            stereo,
            element_url(&n.element_ref, cfg)
        ));
    }
    out.push('\n');
    for e in &graph.edges {
        let (connector, label) = match e.kind {
            EdgeKind::Requires => ("..>", " : requires"),
            EdgeKind::Excludes => ("..", " : excludes"),
            _ => ("--", ""),
        };
        out.push_str(&format!("{} {} {}{}\n", sanitize_id(&e.source), connector, sanitize_id(&e.target), label));
    }
    out.push_str("@enduml\n");
    out
}

fn render_requirement(graph: &DiagramGraph, id: &str, cfg: Option<&PlantumlConfig>) -> String {
    let mut out = String::new();
    out.push_str(&format!("@startuml {}\n", id));
    out.push_str(&style_preamble(cfg));
    out.push_str("hide empty members\n\n");

    // A derived requirement diagram (REQ-TRS-VIS-020) carries the stable id
    // and status as a `compartment` child of each requirement: those lines
    // become the class body, and the compartment is never a class of its own.
    for n in graph.nodes.iter().filter(|n| !matches!(n.kind, NodeKind::Compartment | NodeKind::Label)) {
        let url = element_url(&n.element_ref, cfg);
        let lines: Vec<&str> = graph
            .children_of(&n.id)
            .filter(|c| c.kind == NodeKind::Compartment)
            .flat_map(|c| c.lines.iter().map(String::as_str))
            .collect();
        if lines.is_empty() {
            out.push_str(&format!(
                "class \"{}\" as {} <<{}>> {}\n",
                n.label,
                sanitize_id(&n.id),
                class_stereotype(n),
                url
            ));
        } else {
            out.push_str(&format!(
                "class \"{}\" as {} <<{}>> {} {{\n",
                n.label,
                sanitize_id(&n.id),
                class_stereotype(n),
                url
            ));
            for l in lines {
                out.push_str(&format!("  {}\n", l.replace(['{', '}'], "")));
            }
            out.push_str("}\n");
        }
    }

    out.push('\n');

    for e in &graph.edges {
        let (connector, label) = requirement_connector(e);
        out.push_str(&format!(
            "{} {} {} : {}\n",
            sanitize_id(&e.source),
            connector,
            sanitize_id(&e.target),
            label
        ));
    }

    out.push_str("\n@enduml\n");
    out
}
