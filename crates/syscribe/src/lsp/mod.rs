//! `syscribe lsp` — a Language Server Protocol server over stdio.
//!
//! v1 (`ADR-SYS-LSP-001`): diagnostics, go-to-definition, find-references, hover,
//! workspace/symbol — every capability maps onto structure `syscribe-model` already
//! computes. v2 (`ADR-SYS-LSP-002`): field-aware/enum completion, plus a
//! `WorkspaceEdit`-based rename scoped to stable ids (the server never writes to
//! disk for a rename). v3 (`ADR-SYS-LSP-003`): display-only `codeLens` counts, plus
//! `codeAction` quick-fixes for exactly `E310` and `W090` (the latter executed
//! server-side via `workspace/executeCommand`, since it's a real disk-write side
//! effect, not a client-applicable edit). No custom (non-LSP) methods anywhere.
//!
//! The store is disk-backed and reloads in full on save and on watched-file events
//! (REQ-TRS-LSP-007). The open documents' text is kept: `completion` and the key `hover` read it
//! (GH #381), and diagnostics are computed with the documents that differ from their file laid
//! over the store (GH #382, `overlay`): after a debounce, a document-local pass for the edited
//! document, then a whole-model pass for it and for every open document whose findings changed.
//! The store itself stays the saved state, which `definition`/`references`/`prepareRename`/
//! `rename`/`codeLens`/`codeAction` read. `validateOnType: false` turns the overlay off.
//!
//! The setting `syscribe.configuration` (GH #383, `variant`) selects a product: an initialization
//! option, and live through `workspace/didChangeConfiguration`. With one selected, the whole-model
//! pass publishes the findings of the projected model (`validate --config`), over the same overlay,
//! and a document not part of the projection gets an informational hint tagged `Unnecessary`
//! instead of its findings; hover and the activation lens say whether an element is active in it.
//! With none selected every answer is the one given without the setting.
//!
//! Trace navigation (GH #385, `trace`/`links`/`outline`): the type hierarchy walks `derivedFrom:` and
//! the call hierarchy `satisfies:`/`verifies:`, over the saved store like `definition`/`references`
//! (a selected configuration hides inactive elements); `documentLink`, `documentSymbol` and
//! `foldingRange` read the editor's text, so their ranges match what is on screen, and resolve link
//! targets over the saved store.

mod actions;
mod completion;
mod explain;
mod fields;
mod fixes;
mod keys;
mod links;
mod outline;
mod overlay;
mod ple_actions;
mod ple_completion;
mod ple_hover;
mod preview;
mod ple_tokens;
mod rename;
mod reqhover;
mod reqlint;
mod store;
mod sysml;
mod trace;
mod variant;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use tokio::sync::RwLock;
use tower_lsp::jsonrpc::{Error as LspError, Result as LspResult};
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

use syscribe_model::config::PeerElement;
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::validator::{validate_with_config, Finding};

use crate::query::type_label;
use store::LspStore;

struct Backend {
    client: Client,
    store: Arc<RwLock<LspStore>>,
    open_docs: Arc<RwLock<HashSet<Url>>>,
    /// The text of each open document as the editor holds it (full sync), for completion and key hover.
    buffers: Arc<RwLock<std::collections::HashMap<Url, String>>>,
    /// The client asked for `syscribe/modelChanged` (`capabilities.experimental.syscribe.modelChanged`).
    wants_model_changed: Arc<AtomicBool>,
    /// The state last told to the client; `None` until the first reload takes the baseline.
    notified: Arc<tokio::sync::Mutex<Option<syscribe_model::model_delta::Snapshot>>>,
    notify_pending: Arc<AtomicBool>,
    sequence: Arc<AtomicU64>,
    /// Incremented by every successful reload; the `health` answer is kept per generation.
    generation: Arc<AtomicU64>,
    health_cache: Arc<std::sync::Mutex<Option<(u64, serde_json::Value)>>>,
    /// Diagnostics publishing, with the unsaved-buffer overlay (GH #382).
    live: Live,
    /// The projection of the saved model onto the selected configuration, per generation (GH #383).
    view_cache: Arc<std::sync::Mutex<Option<(u64, String, Option<Arc<variant::View>>)>>>,
    /// The client supports `workspace/codeLens/refresh`.
    lens_refresh: Arc<AtomicBool>,
    /// The client answers `workspace/configuration`.
    pull_config: Arc<AtomicBool>,
    /// What the client lets a code action do (GH #384): create and rename files, show a disabled action.
    caps: Arc<std::sync::RwLock<fixes::Caps>>,
    /// The client supports `window/workDoneProgress/create` (GH #383 follow-up).
    progress: Arc<AtomicBool>,
    progress_seq: Arc<AtomicU64>,
    /// The requirement quick fixes last computed (GH #384), per model state, configuration and document.
    fix_cache: Arc<std::sync::Mutex<Option<(FixKey, Vec<CodeActionOrCommand>)>>>,
    /// The coverage the requirement hover reads (GH #386), per generation and configuration.
    cov_cache: Arc<std::sync::Mutex<Option<(u64, Option<String>, Arc<reqhover::Coverage>)>>>,
}

/// What the requirement quick fixes of a document depend on.
type FixKey = (u64, u64, Option<String>, String, fixes::Caps);

/// What diagnostics publishing shares with its debounced tasks (GH #382).
#[derive(Clone)]
struct Live {
    client: Client,
    store: Arc<RwLock<LspStore>>,
    open_docs: Arc<RwLock<HashSet<Url>>>,
    buffers: Arc<RwLock<std::collections::HashMap<Url, String>>>,
    /// The version of each open document, from the last `didOpen`/`didChange`.
    versions: Arc<RwLock<std::collections::HashMap<Url, i32>>>,
    /// The diagnostics last published per document. Its lock is held while publishing, so a
    /// pass checks it is still current and publishes without another pass in between.
    published: Arc<tokio::sync::Mutex<std::collections::HashMap<Url, Vec<Diagnostic>>>>,
    /// Bumped by every edit, save, close and reload; a pass started under an older value publishes nothing.
    edit_seq: Arc<AtomicU64>,
    /// `validateOnType` (initialization option, default on).
    validate_on_type: Arc<AtomicBool>,
    /// `validateDebounceMs` (initialization option, default 300).
    debounce_ms: Arc<AtomicU64>,
    /// `syscribe.configuration` (GH #383): the selected Configuration, `None` for the whole model.
    configuration: Arc<std::sync::RwLock<Option<String>>>,
    /// The last whole-model pass published a projection (a configuration is selected and resolves).
    projecting: Arc<AtomicBool>,
    /// The rule reference page diagnostics link their code to (GH #386, `docsBaseUrl`); `None`: no link.
    docs: Arc<std::sync::RwLock<Option<String>>>,
}

/// Parameters of the `syscribe/propagate` request.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PropagateParams {
    from: Option<String>,
    select: Option<std::collections::BTreeMap<String, bool>>,
    stage: Option<String>,
}

/// Parameters of the `syscribe/explainFeature` request.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExplainParams {
    feature: String,
    from: Option<String>,
    select: Option<std::collections::BTreeMap<String, bool>>,
}

/// Parameters of the `syscribe/children` request.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChildrenParams {
    of: Option<String>,
    view: Option<String>,
    offset: Option<usize>,
    limit: Option<usize>,
}

/// Parameters of the `syscribe/changeImpact` request.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImpactParams {
    element: String,
    set: Option<serde_json::Value>,
    parameter: Option<ImpactParameter>,
}

#[derive(serde::Deserialize)]
struct ImpactParameter {
    name: String,
    set: serde_json::Value,
}

/// Parameters of the `syscribe/timeline` request.
#[derive(serde::Deserialize)]
struct TimelineParams {
    configuration: String,
}

/// The notification a front end listens to (GH #415): what a reload changed.
enum ModelChanged {}
impl tower_lsp::lsp_types::notification::Notification for ModelChanged {
    type Params = serde_json::Value;
    const METHOD: &'static str = "syscribe/modelChanged";
}

/// Quiet time before a burst of reloads is reported as one notification.
fn notify_debounce() -> std::time::Duration {
    let ms = std::env::var("SYSCRIBE_LSP_NOTIFY_DEBOUNCE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    std::time::Duration::from_millis(ms)
}

// ── URI / position helpers ───────────────────────────────────────────────────

fn path_to_uri(path: &str) -> Option<Url> {
    Url::from_file_path(Path::new(path)).ok()
}

fn zero_range() -> Range {
    Range::new(Position::new(0, 0), Position::new(0, 0))
}

/// Best-effort diagnostic range (REQ-TRS-LSP-002): the extent of the file's YAML
/// frontmatter block. `Finding` carries only a file path, not a field/line location.
fn frontmatter_range(path: &Path) -> Range {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Range::new(Position::new(0, 0), Position::new(1, 0));
    };
    frontmatter_range_in(&text)
}

/// [`frontmatter_range`] of a document's text (an unsaved buffer's, GH #382).
fn frontmatter_range_in(text: &str) -> Range {
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, "---")) => {}
        _ => return Range::new(Position::new(0, 0), Position::new(1, 0)),
    }
    for (i, line) in lines {
        if line == "---" {
            return Range::new(Position::new(0, 0), Position::new((i + 1) as u32, 0));
        }
    }
    Range::new(Position::new(0, 0), Position::new(1, 0))
}

/// `elem`'s own line within its `file_path`, refined past `zero_range()` for a
/// `FeatureDef` synthesized from a `FeatureModel` sheet's flat `featureTree:`
/// (REQ-TRS-FM-005 corner-case review): every other element type — and a
/// synthesized `FeatureDef` whose entry can't be located textually — still
/// resolves to `zero_range()`, exactly as before. Without this, go-to-
/// definition/references/workspace-symbol on any of a sheet's N features all
/// land on line 0, indistinguishable from each other in a sheet with more
/// than a couple of entries.
///
/// Recomputes the entry's dotted `featureTree:` name from `elem.qualified_name`
/// (the inverse of `walker::explode_feature_model_trees`'s own construction —
/// no extra state needs to survive the explode pass) and does a best-effort
/// textual search for `- name: <dotted>` inside the sheet's `featureTree:`
/// block, the same "best effort, never a hard error" posture `frontmatter_range`
/// already uses for diagnostics.
fn definition_range(store: &LspStore, elem: &RawElement) -> Range {
    // An element read from SysML v2 text (GH #645): its declaration in that file.
    if sysml::is_sysml(&elem.file_path) {
        return sysml::element_range(store, elem).unwrap_or_else(zero_range);
    }
    (|| {
        if elem.frontmatter.element_type != Some(ElementType::FeatureDef) {
            return None;
        }
        let sheet = store.elements.iter().find(|e| {
            e.file_path == elem.file_path && e.frontmatter.element_type == Some(ElementType::FeatureModel)
        })?;
        let rest = if sheet.qualified_name.is_empty() {
            elem.qualified_name.as_str()
        } else {
            elem.qualified_name.strip_prefix(&sheet.qualified_name)?.strip_prefix("::")?
        };
        let dotted = rest.replace("::", ".");
        let text = std::fs::read_to_string(&elem.file_path).ok()?;
        let mut in_tree = false;
        for (i, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if !in_tree {
                if trimmed.starts_with("featureTree:") {
                    in_tree = true;
                }
                continue;
            }
            // A subsequent top-level (column-0) key ends the featureTree: block.
            if !line.starts_with(' ') && !line.starts_with('-') && line.contains(':') {
                return None;
            }
            let after_dash = trimmed.strip_prefix('-').map(str::trim_start).unwrap_or(trimmed);
            let quoted = [format!("\"{dotted}\""), format!("'{dotted}'")];
            let matches = after_dash
                .strip_prefix("name:")
                .map(str::trim_start)
                .map(|v| v == dotted || quoted.iter().any(|q| v == q))
                .unwrap_or(false);
            if matches {
                return Some(Range::new(Position::new(i as u32, 0), Position::new(i as u32, 0)));
            }
        }
        None
    })()
    .unwrap_or_else(zero_range)
}

/// The diagnostic of a finding (GH #386): severity by code class, the link to the code's rule
/// (`docs`, the rule reference page; `None` for none), the other elements it involves, and for a
/// deprecated-key finding the `Deprecated` tag on the first such key. `text` is the document's
/// unsaved text, else the file is read.
fn finding_to_diagnostic(f: &Finding, text: Option<&str>, docs: Option<&str>, related: Vec<DiagnosticRelatedInformation>) -> Diagnostic {
    let disk;
    let text = match text {
        Some(t) => Some(t),
        None => {
            disk = std::fs::read_to_string(&f.file).ok();
            disk.as_deref()
        }
    };
    let deprecated = explain::deprecated_keys(f.code);
    let key = if deprecated.is_empty() { None } else { text.and_then(|t| explain::key_range(t, deprecated)) };
    let range = key.unwrap_or_else(|| match text {
        // A `.sysml` file has no frontmatter (GH #645): the finding sits on what its message names.
        Some(t) if sysml::is_sysml(&f.file) => sysml::finding_range(t, &f.message),
        Some(t) => frontmatter_range_in(t),
        None => Range::new(Position::new(0, 0), Position::new(1, 0)),
    });
    Diagnostic {
        range,
        severity: Some(explain::severity(f)),
        code: Some(NumberOrString::String(f.code.to_string())),
        code_description: docs.and_then(|d| explain::href(d, f.code)).map(|href| CodeDescription { href }),
        source: Some("syscribe".to_string()),
        message: f.message.clone(),
        related_information: (!related.is_empty()).then_some(related),
        tags: key.map(|_| vec![DiagnosticTag::DEPRECATED]),
        data: None,
    }
}

/// True when `p` lies in `r` (end exclusive).
fn range_holds(r: &Range, p: Position) -> bool {
    (r.start.line, r.start.character) <= (p.line, p.character) && (p.line, p.character) < (r.end.line, r.end.character)
}

/// The markdown of a hover's contents.
fn hover_value(c: &HoverContents) -> String {
    let marked = |m: &MarkedString| match m {
        MarkedString::String(s) => s.clone(),
        MarkedString::LanguageString(l) => format!("```{}\n{}\n```", l.language, l.value),
    };
    match c {
        HoverContents::Markup(m) => m.value.clone(),
        HoverContents::Scalar(m) => marked(m),
        HoverContents::Array(a) => a.iter().map(marked).collect::<Vec<_>>().join("\n\n"),
    }
}

/// True for characters that make up an id/qname token (`is_tok` in the informal
/// sense used throughout this module — alphanumerics, `_`, `:` for `::`-qnames, `-`
/// for stable ids).
fn is_tok_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == ':' || c == '-'
}

/// Extract the identifier-like token at `character` in `line` (byte/char index —
/// model ids and qnames are ASCII, so LSP's UTF-16 `character` and a char count
/// coincide for the content this targets), along with its `[start, end)` char range.
fn token_at_with_range(line: &str, character: usize) -> Option<(String, usize, usize)> {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut start = character.min(chars.len());
    if start == chars.len() || !is_tok_char(chars[start]) {
        if start > 0 && is_tok_char(chars[start - 1]) {
            start -= 1;
        } else {
            return None;
        }
    }
    let mut s = start;
    while s > 0 && is_tok_char(chars[s - 1]) {
        s -= 1;
    }
    let mut e = start;
    while e < chars.len() && is_tok_char(chars[e]) {
        e += 1;
    }
    // Trim stray leading/trailing colons (a bare YAML key's trailing `:`, e.g.
    // `supertype:`) from the token but keep the reported range untrimmed — the
    // caller (prepareRename) wants the exact on-screen span.
    let raw: String = chars[s..e].iter().collect();
    let tok = raw.trim_matches(':');
    if tok.is_empty() {
        None
    } else if tok.len() == raw.len() {
        Some((tok.to_string(), s, e))
    } else {
        let lead_trim = raw.len() - raw.trim_start_matches(':').len();
        Some((tok.to_string(), s + lead_trim, s + lead_trim + tok.len()))
    }
}

fn token_at(line: &str, character: usize) -> Option<String> {
    token_at_with_range(line, character).map(|(t, _, _)| t)
}

fn resolve_token_element<'a>(store: &'a LspStore, path: &Path, position: Position) -> Option<&'a RawElement> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().nth(position.line as usize)?;
    let token = token_at(line, position.character as usize)?;
    if sysml::is_sysml(&path.to_string_lossy()) {
        return sysml::resolve(store, path, &token);
    }
    store.resolver.resolve_ref(&store.elements, &token)
}

/// The peer element the token at `position` names, when it resolves only in a
/// `[repos]` peer (ADR-SYS-REPO-001, REQ-TRS-REPO-008). `None` without `[repos]`.
fn resolve_token_peer<'a>(store: &'a LspStore, path: &Path, position: Position) -> Option<PeerElement<'a>> {
    if !store.config.has_repos() {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().nth(position.line as usize)?;
    let token = token_at(line, position.character as usize)?;
    syscribe_model::peer_view::peer_lookup(&store.elements, &store.resolver, &store.config, &token)
}

/// A `file://` URI for a peer element's file, canonicalised so a peer root reached
/// through `..` segments yields the file's real path.
fn peer_uri(pe: &PeerElement<'_>) -> Option<Url> {
    let p = Path::new(&pe.elem.file_path);
    let p = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    Url::from_file_path(p).ok()
}

/// Hover text for a peer element: as for a local one, tagged with its repo and
/// marked read-only.
fn peer_hover_markdown(store: &LspStore, pe: &PeerElement<'_>) -> String {
    let shown = store.config.peer_display_name(pe);
    let elem = pe.elem;
    let name = elem.frontmatter.name.clone().unwrap_or_else(|| shown.clone());
    let type_str = syscribe_model::peer_view::type_name(pe);
    let mut md = format!("**{name}** {}  \n`{type_str}`\n\nqname: `{shown}`", syscribe_model::peer_view::tag(pe));
    if shown != elem.qualified_name {
        md.push_str(&format!("\n\npeer qname: `{}`", elem.qualified_name));
    }
    if let Some(id) = &elem.frontmatter.id {
        md.push_str(&format!("\n\nid: `{id}`"));
    }
    if let Some(status) = &elem.frontmatter.status {
        md.push_str(&format!("\n\nstatus: `{status}`"));
    }
    md.push_str(&format!("\n\n_Read-only: element of repo `{}`._", pe.repo.alias));
    md
}

/// Generic reverse-reference check (REQ-TRS-LSP-004): does `elem`'s frontmatter
/// contain `target`'s id or qname anywhere (scalar, sequence entry, or map key —
/// covers `traceBaselines:` keys)? Field-name-agnostic, so it needs no per-field-kind
/// enumeration of the many cross-reference field kinds (`supertype`, `derivedFrom`,
/// `verifies`, `satisfies`, allocation `from`/`to`, …), at the cost of a small false-
/// positive risk if free text happens to equal an id/qname exactly.
fn element_references(elem: &RawElement, target: &RawElement) -> bool {
    let mut needles: Vec<&str> = vec![target.qualified_name.as_str()];
    if let Some(id) = target.frontmatter.id.as_deref() {
        needles.push(id);
    }
    let Ok(val) = serde_yaml::to_value(&elem.frontmatter) else {
        return false;
    };
    value_contains_any(&val, &needles)
}

fn value_contains_any(v: &serde_yaml::Value, needles: &[&str]) -> bool {
    match v {
        serde_yaml::Value::String(s) => needles.contains(&s.as_str()),
        serde_yaml::Value::Sequence(seq) => seq.iter().any(|x| value_contains_any(x, needles)),
        serde_yaml::Value::Mapping(m) => m.iter().any(|(k, v)| {
            matches!(k, serde_yaml::Value::String(ks) if needles.contains(&ks.as_str())) || value_contains_any(v, needles)
        }),
        _ => false,
    }
}

/// A workspace symbol's name (REQ-TRS-LSP-047): `<id> <label>` for an id-identified type whose label
/// differs from its id, so an editor filtering by name keeps a match on the id; else the name, else
/// the qualified name, as before.
fn workspace_symbol_name(elem: &RawElement) -> String {
    let fm = &elem.frontmatter;
    let name = fm.name.clone().unwrap_or_else(|| elem.qualified_name.clone());
    match (&fm.id, fm.element_type.as_ref().is_some_and(|t| t.is_id_identified())) {
        (Some(id), true) if *id != name => format!("{id} {name}"),
        _ => name,
    }
}

fn hover_markdown(elem: &RawElement) -> String {
    let type_str = elem.frontmatter.element_type.as_ref().map(type_label).unwrap_or("?");
    let name = elem.frontmatter.name.clone().unwrap_or_else(|| elem.qualified_name.clone());
    let mut md = format!("**{name}**  \n`{type_str}`\n\nqname: `{}`", elem.qualified_name);
    if let Some(id) = &elem.frontmatter.id {
        md.push_str(&format!("\n\nid: `{id}`"));
    }
    if let Some(status) = &elem.frontmatter.status {
        md.push_str(&format!("\n\nstatus: `{status}`"));
    }
    md
}

impl Live {
    /// Start a new generation: every pass started before publishes nothing.
    fn bump(&self) -> u64 {
        self.edit_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn current(&self, seq: u64) -> bool {
        self.edit_seq.load(Ordering::SeqCst) == seq
    }

    /// The overlay: the open buffers that differ from their file, when `validateOnType` is on.
    async fn dirty(&self, root: &Path) -> Vec<(PathBuf, String)> {
        if !self.validate_on_type.load(Ordering::Relaxed) {
            return Vec::new();
        }
        overlay::dirty(root, &*self.buffers.read().await)
    }

    async fn publish(&self, published: &mut std::collections::HashMap<Url, Vec<Diagnostic>>, uri: Url, diags: Vec<Diagnostic>) {
        let version = self.versions.read().await.get(&uri).copied();
        published.insert(uri.clone(), diags.clone());
        self.client.publish_diagnostics(uri, diags, version).await;
    }

    /// After an edit of `uri`: wait for the debounce, then the document-local pass and the
    /// whole-model pass, unless a newer edit, save, close or reload came first.
    fn schedule(&self, uri: Url) {
        let seq = self.bump();
        let live = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(live.debounce_ms.load(Ordering::Relaxed))).await;
            if !live.current(seq) {
                return;
            }
            live.local_pass(&uri, seq).await;
            live.model_pass(Some(uri), seq).await;
        });
    }

    /// The document-local pass (REQ-TRS-LSP-023): the findings `uri`'s text decides on its own,
    /// published with the whole-model findings last published for it, which the next pass replaces.
    async fn local_pass(&self, uri: &Url, seq: u64) {
        let Some(text) = self.buffers.read().await.get(uri).cloned() else { return };
        let local = {
            let store = self.store.read().await;
            let Some(path) = overlay::model_path(&store.model_root, uri) else { return };
            overlay::local_findings(&store, &path, &text)
        };
        let mut published = self.published.lock().await;
        if !self.current(seq) {
            return;
        }
        let mut local = local;
        if self.selected().is_some() && self.projecting.load(Ordering::SeqCst) {
            // A document outside the projection shows the hint alone; the whole-model pass decides again.
            if published.get(uri).is_some_and(|p| p.iter().any(variant::is_inactive_hint)) {
                return;
            }
            local.retain(|f| !syscribe_model::projection::LENS_SUPPRESS.contains(&f.code));
        }
        let docs = self.docs();
        let mut diags: Vec<Diagnostic> = local.iter().map(|f| finding_to_diagnostic(f, Some(&text), docs.as_deref(), Vec::new())).collect();
        if let Some(prev) = published.get(uri) {
            diags.extend(prev.iter().filter(|d| !matches!(&d.code, Some(NumberOrString::String(c)) if overlay::is_local(c))).cloned());
        }
        self.publish(&mut published, uri.clone(), diags).await;
    }

    /// The rule reference page diagnostics link to (`docsBaseUrl`), if any.
    fn docs(&self) -> Option<String> {
        self.docs.read().map(|d| d.clone()).unwrap_or(None)
    }

    /// The selected configuration (`syscribe.configuration`), if any.
    fn selected(&self) -> Option<String> {
        self.configuration.read().map(|c| c.clone()).unwrap_or(None)
    }

    /// The whole-model pass (REQ-TRS-LSP-022): validate the model with the overlay, publish for
    /// `first` (always), then for every other open document whose diagnostics changed. With a
    /// configuration selected (REQ-TRS-LSP-026), the findings are those of the projected model and a
    /// document outside the projection gets the inactive hint alone.
    async fn model_pass(&self, first: Option<Url>, seq: u64) {
        let store = self.store.clone().read_owned().await;
        let dirty = self.dirty(&store.model_root).await;
        let root = store.model_root.clone();
        let texts: std::collections::HashMap<String, String> = dirty.iter().map(|(p, t)| (p.to_string_lossy().to_string(), t.clone())).collect();
        let selected = self.selected();
        let open_keys: Vec<String> = self.open_docs.read().await.iter().chain(first.iter()).filter_map(|u| overlay::file_key(&root, u)).collect();
        let keys: Vec<String> = match &selected {
            Some(_) => open_keys.clone(),
            None => Vec::new(),
        };
        let docs_for_lint = self.docs();
        let pass = tokio::task::spawn_blocking(move || {
            let elements = overlay::elements(&store, &dirty);
            let unsaved: std::collections::HashMap<String, String> = dirty.iter().map(|(p, t)| (p.to_string_lossy().to_string(), t.clone())).collect();
            let pass = match selected {
                None => variant::Pass::Whole { findings: store.revalidator().findings(&store.elements, &store.config, &dirty).as_ref().clone() },
                Some(arg) => variant::pass(&store, &elements, &dirty, &arg, &keys),
            };
            // The other elements each finding involves (GH #386), over the model just validated.
            let label = match &pass {
                variant::Pass::Projected { label, .. } => Some(label.clone()),
                variant::Pass::Whole { .. } => None,
            };
            // The requirement lint on the word (GH #586), for the open documents.
            let mut lint: std::collections::HashMap<String, Vec<Diagnostic>> = std::collections::HashMap::new();
            if store.config.req_lint.present {
                for k in &open_keys {
                    let text = unsaved.get(k).cloned().or_else(|| std::fs::read_to_string(k).ok());
                    if let Some(d) = text.and_then(|t| reqlint::diagnostics(&store, &elements, k, &t, docs_for_lint.as_deref())) {
                        lint.insert(k.clone(), d);
                    }
                }
            }
            let related = explain::Related::new(&store, &elements, label, unsaved);
            let annotate = |fs: Vec<Finding>| -> Vec<(Finding, Vec<DiagnosticRelatedInformation>)> {
                fs.into_iter().map(|f| {
                    let r = related.of(&f);
                    (f, r)
                }).collect()
            };
            match pass {
                variant::Pass::Whole { findings } => (true, annotate(findings), Default::default(), Default::default(), lint),
                variant::Pass::Projected { findings, inactive, other, .. } => {
                    let other: std::collections::HashMap<String, Vec<(Finding, Vec<DiagnosticRelatedInformation>)>> = other.into_iter().map(|(k, v)| (k, annotate(v))).collect();
                    (false, annotate(findings), inactive, other, lint)
                }
            }
        });
        let Ok((whole, findings, inactive, other, lint)) = pass.await else { return };
        self.projecting.store(!whole, Ordering::SeqCst);
        let label = self.selected().unwrap_or_default();
        let docs = self.docs();
        let inactive: std::collections::HashMap<String, String> = inactive;
        let other: std::collections::HashMap<String, Vec<(Finding, Vec<DiagnosticRelatedInformation>)>> = other;
        let mut by_file: std::collections::HashMap<String, Vec<(Finding, Vec<DiagnosticRelatedInformation>)>> = std::collections::HashMap::new();
        for f in findings {
            by_file.entry(f.0.file.clone()).or_default().push(f);
        }
        let diags_for = |uri: &Url| -> Vec<Diagnostic> {
            let Some(key) = overlay::file_key(&root, uri) else { return Vec::new() };
            let text = texts.get(&key).map(String::as_str);
            if let Some(message) = inactive.get(&key) {
                let disk = if text.is_none() { std::fs::read_to_string(&key).ok() } else { None };
                return vec![variant::inactive_diagnostic(message, text.or(disk.as_deref()), &label)];
            }
            let fs = other.get(&key).or_else(|| by_file.get(&key));
            let linted = lint.get(&key);
            let mut out: Vec<Diagnostic> = fs
                .map(|fs| {
                    fs.iter()
                        .filter(|(f, _)| linted.is_none() || !(reqlint::is_lint_code(f.code) || f.code == "W119" && !f.file.ends_with(".syscribe.toml")))
                        .map(|(f, r)| finding_to_diagnostic(f, text, docs.as_deref(), r.clone()))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(l) = linted {
                out.extend(l.iter().cloned());
            }
            out
        };
        let open: Vec<Url> = self.open_docs.read().await.iter().cloned().collect();
        let mut published = self.published.lock().await;
        if !self.current(seq) {
            return;
        }
        if let Some(uri) = &first {
            let diags = diags_for(uri);
            self.publish(&mut published, uri.clone(), diags).await;
        }
        for uri in open {
            if Some(&uri) == first.as_ref() {
                continue;
            }
            let diags = diags_for(&uri);
            if first.is_none() || published.get(&uri) != Some(&diags) {
                self.publish(&mut published, uri, diags).await;
            }
        }
    }
}

impl Backend {
    /// The editor's text of `uri` when it is open, else the file on disk.
    async fn document_text(&self, uri: &Url, path: &Path) -> Option<String> {
        if let Some(t) = self.buffers.read().await.get(uri) {
            return Some(t.clone());
        }
        std::fs::read_to_string(path).ok()
    }

    /// The projection of the saved model onto the selected configuration (GH #383), kept until the
    /// next reload or change of the setting. `None` with no configuration selected, or one that
    /// does not project (unresolved, or a model with no feature model).
    fn view(&self, store: &LspStore) -> Option<Arc<variant::View>> {
        let arg = self.live.selected()?;
        let gen = self.generation.load(Ordering::SeqCst);
        let mut cache = self.view_cache.lock().ok()?;
        if let Some((g, a, v)) = cache.as_ref() {
            if *g == gen && *a == arg {
                return v.clone();
            }
        }
        let v = match variant::resolve(&store.elements, &arg) {
            variant::Lens::Projected { label, sel } => Some(Arc::new(variant::View::new(&store.elements, label, &sel))),
            _ => None,
        };
        *cache = Some((gen, arg, v.clone()));
        v
    }

    /// Select a configuration (`None`: the whole model) and republish every open document's
    /// diagnostics (REQ-TRS-LSP-025). The same value again changes nothing.
    async fn set_configuration(&self, value: Option<String>) {
        {
            let Ok(mut c) = self.live.configuration.write() else { return };
            if *c == value {
                return;
            }
            *c = value.clone();
        }
        if let Ok(mut cache) = self.view_cache.lock() {
            *cache = None;
        }
        // Standard work-done progress while the switch recomputes (GH #383 follow-up), when the client
        // can show it.
        let token = self.begin_progress(match &value {
            Some(c) => format!("switching to {c}"),
            None => "switching to the whole model".to_string(),
        })
        .await;
        self.warn_if_unresolved().await;
        self.publish_for_all_open().await;
        if let Some(token) = token {
            self.client
                .send_notification::<notification::Progress>(ProgressParams {
                    token,
                    value: ProgressParamsValue::WorkDone(WorkDoneProgress::End(WorkDoneProgressEnd { message: Some("diagnostics updated".to_string()) })),
                })
                .await;
        }
        if self.lens_refresh.load(Ordering::Relaxed) {
            let client = self.client.clone();
            tokio::spawn(async move {
                let _ = client.code_lens_refresh().await;
            });
        }
    }

    /// Create a work-done progress token and report its begin, when the client supports
    /// `window/workDoneProgress/create`; `None` otherwise (nothing is sent).
    async fn begin_progress(&self, message: String) -> Option<NumberOrString> {
        if !self.progress.load(Ordering::Relaxed) {
            return None;
        }
        let token = NumberOrString::String(format!("syscribe/configuration/{}", self.progress_seq.fetch_add(1, Ordering::SeqCst) + 1));
        self.client.send_request::<request::WorkDoneProgressCreate>(WorkDoneProgressCreateParams { token: token.clone() }).await.ok()?;
        self.client
            .send_notification::<notification::Progress>(ProgressParams {
                token: token.clone(),
                value: ProgressParamsValue::WorkDone(WorkDoneProgress::Begin(WorkDoneProgressBegin {
                    title: "Syscribe configuration".to_string(),
                    cancellable: Some(false),
                    message: Some(message),
                    percentage: None,
                })),
            })
            .await;
        Some(token)
    }

    /// A selected configuration that names nothing is reported once; the whole model is shown.
    async fn warn_if_unresolved(&self) {
        let Some(arg) = self.live.selected() else { return };
        let message = {
            let store = self.store.read().await;
            match variant::resolve(&store.elements, &arg) {
                variant::Lens::Unresolved(m) => Some(m),
                _ => None,
            }
        };
        if let Some(m) = message {
            let m = m.replacen("--config", "syscribe.configuration", 1);
            self.client.show_message(MessageType::WARNING, format!("{m}; diagnostics are those of the whole model")).await;
        }
    }

    async fn publish_for_uri(&self, uri: &Url) {
        self.live.model_pass(Some(uri.clone()), self.live.bump()).await;
    }

    async fn publish_for_all_open(&self) {
        self.live.model_pass(None, self.live.bump()).await;
    }

    async fn reload(&self) {
        let wants = self.wants_model_changed.load(Ordering::Relaxed);
        let mut store = self.store.write().await;
        // The first reload takes the baseline from the state the client has been shown.
        if wants {
            let mut baseline = self.notified.lock().await;
            if baseline.is_none() {
                let findings = validate_with_config(&store.elements, &store.config).findings;
                *baseline = Some(syscribe_model::model_delta::snapshot(&store.elements, &findings));
            }
        }
        if let Err(e) = store.reload() {
            drop(store);
            self.client.log_message(MessageType::ERROR, format!("model reload failed, keeping prior state: {e}")).await;
            return;
        }
        drop(store);
        self.generation.fetch_add(1, Ordering::SeqCst);
        if wants {
            self.schedule_model_changed();
        }
    }

    /// `syscribe/propagate` (GH #416): read-only; the same payload as `syscribe propagate --json`.
    async fn propagate(&self, params: PropagateParams) -> LspResult<serde_json::Value> {
        let store = self.store.read().await;
        let req = crate::propagate::Request { from: params.from, select: params.select.unwrap_or_default(), stage: params.stage };
        crate::propagate::compute(&store.elements, &req).map_err(|(_, m)| LspError::invalid_params(m))
    }

    /// `syscribe/explainFeature` (GH #417): read-only; the same payload as `syscribe explain-feature --json`.
    async fn explain_feature(&self, params: ExplainParams) -> LspResult<serde_json::Value> {
        let store = self.store.read().await;
        let req = crate::propagate::Request { from: params.from, select: params.select.unwrap_or_default(), stage: None };
        crate::explainfeature::compute(&store.elements, &params.feature, &req).map_err(|(_, m)| LspError::invalid_params(m))
    }

    /// `syscribe/children` (GH #425): read-only; the same payload as `syscribe children --json`.
    async fn children(&self, params: ChildrenParams) -> LspResult<serde_json::Value> {
        let store = self.store.read().await;
        let findings = validate_with_config(&store.elements, &store.config).findings;
        let req = crate::children::Request { of: params.of, view: params.view, offset: params.offset.unwrap_or(0), limit: params.limit };
        crate::children::compute(&store.elements, &findings, &req).map_err(|(_, m)| LspError::invalid_params(m))
    }

    /// `syscribe/changeImpact` (GH #423): evaluated on a candidate copy, nothing is written.
    async fn change_impact(&self, params: ImpactParams) -> LspResult<serde_json::Value> {
        let store = self.store.read().await;
        let req = crate::changeimpact::Request { element: params.element, set: params.set, parameter: params.parameter.map(|p| (p.name, p.set)) };
        crate::changeimpact::compute(&store.model_root, &store.elements, &store.config, &req).map_err(|(_, m)| LspError::invalid_params(m))
    }

    /// `syscribe/timeline` (GH #418): read-only; the same payload as `syscribe timeline --json`.
    async fn timeline(&self, params: TimelineParams) -> LspResult<serde_json::Value> {
        let store = self.store.read().await;
        crate::timeline::compute(&store.elements, &params.configuration).map_err(|(_, m)| LspError::invalid_params(m))
    }

    /// `syscribe/preview` (GH #426): read-only; plans a bind or scaffold, returns the report, a WorkspaceEdit and its undo.
    async fn preview(&self, params: serde_json::Value) -> LspResult<serde_json::Value> {
        let store = self.store.read().await;
        preview::plan(&store, &params).map(|p| preview::preview_json(&p)).map_err(LspError::invalid_params)
    }

    /// `syscribe/health` (GH #428): read-only; the same payload as `syscribe health --json`.
    async fn health(&self, _params: serde_json::Value) -> LspResult<serde_json::Value> {
        let store = self.store.read().await;
        let gen = self.generation.load(Ordering::SeqCst);
        Ok(crate::health::cached(&self.health_cache, gen, || crate::health::compute(&store.elements, &store.config, store.config.results.as_ref())))
    }

    /// The hover of the element or key at `position` (the answer before GH #386, with the requirement
    /// context of `REQ-TRS-LSP-051` added).
    async fn element_hover(&self, uri: &Url, path: &Path, position: Position) -> Option<Hover> {
        let text = self.document_text(uri, path).await;
        let store = self.store.read().await;
        let view = self.view(&store);
        // Variability context first (the `appliesWhen:` key, a `parameterBindings:` key); else the token's element.
        if let Some(h) = ple_hover::hover(&store, path, position, view.as_deref()) {
            return Some(h);
        }
        // A frontmatter key: the field's documentation (GH #381, REQ-TRS-LSP-019).
        if let Some(text) = &text {
            if let Some(h) = keys::hover(&store, path, text, position) {
                return Some(h);
            }
        }
        let Some(elem) = resolve_token_element(&store, path, position) else {
            return resolve_token_peer(&store, path, position).map(|pe| Hover {
                contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: peer_hover_markdown(&store, &pe) }),
                range: None,
            });
        };
        let mut value = hover_markdown(elem);
        if syscribe_model::resolver::Resolver::is_native_requirement(elem) {
            let cov = self.coverage(&store, view.as_deref());
            value.push_str(&reqhover::section(&store, &cov, store.trace(), view.as_deref(), elem));
        }
        if let Some(view) = &view {
            value.push_str(&format!("\n\n{}", variant::hover_section(view, &store.elements, elem)));
        }
        Some(Hover { contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value }), range: None })
    }

    /// The coverage the requirement hover reads (GH #386), kept until the next reload or change of the
    /// configuration. Built on first use, off the async workers.
    fn coverage(&self, store: &LspStore, view: Option<&variant::View>) -> Arc<reqhover::Coverage> {
        let gen = self.generation.load(Ordering::SeqCst);
        let label = view.map(|v| v.label.clone());
        if let Ok(cache) = self.cov_cache.lock() {
            if let Some((g, l, c)) = cache.as_ref() {
                if *g == gen && *l == label {
                    return c.clone();
                }
            }
        }
        let cov = Arc::new(tokio::task::block_in_place(|| reqhover::Coverage::build(store, view)));
        if let Ok(mut cache) = self.cov_cache.lock() {
            *cache = Some((gen, label, cov.clone()));
        }
        cov
    }

    /// The explanation of the codes of the diagnostics published for `uri` whose range holds `position`
    /// (GH #386, REQ-TRS-LSP-050): one section per code, with the quick fixes offered for it.
    async fn diagnostic_hover(&self, uri: &Url, path: &Path, position: Position) -> Option<String> {
        let codes: Vec<String> = {
            let published = self.live.published.lock().await;
            let mut codes: Vec<String> = Vec::new();
            for d in published.get(uri)?.iter().filter(|d| range_holds(&d.range, position)) {
                if let Some(NumberOrString::String(c)) = &d.code {
                    if !codes.contains(c) {
                        codes.push(c.clone());
                    }
                }
            }
            codes
        };
        if codes.is_empty() {
            return None;
        }
        // The quick fixes on offer, exactly as `textDocument/codeAction` lists them for the position.
        let at = Range::new(position, position);
        let mut actions = {
            let store = self.store.read().await;
            actions::actions_for(&store, path, &at)
        };
        actions.extend(self.requirement_fixes(uri).await);
        let docs = self.live.docs();
        let sections: Vec<String> = codes.iter().filter_map(|c| explain::section(c, docs.as_deref(), &explain::fixes_for(&actions, c))).collect();
        (!sections.is_empty()).then(|| sections.join("\n\n---\n\n"))
    }

    /// The requirement quick fixes and refactor of GH #384 for the document `uri`, cached per model
    /// state, configuration and document. Empty for a document that is not a model file.
    async fn requirement_fixes(&self, uri: &Url) -> Vec<CodeActionOrCommand> {
        let store = self.store.clone().read_owned().await;
        let Some(model_path) = overlay::model_path(&store.model_root, uri) else { return Vec::new() };
        let caps = self.caps.read().map(|c| *c).unwrap_or_default();
        let key: FixKey = (self.generation.load(Ordering::SeqCst), self.live.edit_seq.load(Ordering::SeqCst), self.live.selected(), model_path.display().to_string(), caps);
        let cached = self.fix_cache.lock().ok().and_then(|c| c.as_ref().filter(|(k, _)| *k == key).map(|(_, v)| v.clone()));
        if let Some(v) = cached {
            return v;
        }
        let dirty = self.live.dirty(&store.model_root).await;
        let view = self.view(&store);
        let fixes = tokio::task::spawn_blocking(move || fixes::actions(&store, &dirty, &model_path, view.as_deref().map(|v| &v.sel), caps)).await.unwrap_or_default();
        if let Ok(mut c) = self.fix_cache.lock() {
            *c = Some((key, fixes.clone()));
        }
        fixes
    }

    /// Report what changed since the last notification, once the burst of reloads has gone quiet. A burst that
    /// ends where it began (an edit and its undo) reports nothing.
    fn schedule_model_changed(&self) {
        if self.notify_pending.swap(true, Ordering::SeqCst) {
            return; // a pending task will read the latest state
        }
        let (client, store, notified, pending, sequence) = (self.client.clone(), self.store.clone(), self.notified.clone(), self.notify_pending.clone(), self.sequence.clone());
        tokio::spawn(async move {
            tokio::time::sleep(notify_debounce()).await;
            pending.store(false, Ordering::SeqCst);
            let new = {
                let s = store.read().await;
                let findings = validate_with_config(&s.elements, &s.config).findings;
                syscribe_model::model_delta::snapshot(&s.elements, &findings)
            };
            let mut baseline = notified.lock().await;
            let Some(old) = baseline.as_ref() else { return };
            let d = syscribe_model::model_delta::delta(old, &new);
            *baseline = Some(new);
            drop(baseline);
            if !d.is_empty() {
                client.send_notification::<ModelChanged>(d.to_json(sequence.fetch_add(1, Ordering::SeqCst) + 1)).await;
            }
        });
    }
}

/// The namespaced custom requests this server answers (ADR-SYS-LSP-004), advertised by `capabilities`.
pub const CUSTOM_REQUESTS: &[&str] = &["syscribe/propagate", "syscribe/explainFeature", "syscribe/children", "syscribe/changeImpact", "syscribe/timeline", "syscribe/health", "syscribe/preview"];

/// The custom notifications this server sends to a client that opted in.
pub const CUSTOM_NOTIFICATIONS: &[&str] = &["syscribe/modelChanged"];

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> LspResult<InitializeResult> {
        let opted_in = params
            .capabilities
            .experimental
            .as_ref()
            .and_then(|e| e.get("syscribe"))
            .and_then(|s| s.get("modelChanged"))
            .and_then(|v| v.as_bool())
            == Some(true);
        self.wants_model_changed.store(opted_in, Ordering::Relaxed);
        let (on, debounce) = overlay::settings(params.initialization_options.as_ref());
        self.live.validate_on_type.store(on, Ordering::Relaxed);
        self.live.debounce_ms.store(debounce.as_millis() as u64, Ordering::Relaxed);
        // The rule reference diagnostics link to (GH #386): the published site unless `docsBaseUrl` says otherwise.
        if let Ok(mut d) = self.live.docs.write() {
            *d = explain::docs_setting(params.initialization_options.as_ref());
        }
        // The selected configuration (GH #383); unlike the two above, it also changes live.
        if let Some(Some(c)) = variant::setting(params.initialization_options.as_ref()) {
            if let Ok(mut cur) = self.live.configuration.write() {
                *cur = Some(c);
            }
        }
        let workspace = params.capabilities.workspace.as_ref();
        let ops = workspace.and_then(|w| w.workspace_edit.as_ref()).and_then(|e| e.resource_operations.clone()).unwrap_or_default();
        let code_action = params.capabilities.text_document.as_ref().and_then(|t| t.code_action.as_ref());
        let disabled = code_action.and_then(|c| c.disabled_support) == Some(true);
        // Lazy verification (ADR-SYS-LSP-005): only a client that resolves an action's `edit`.
        let resolve = code_action.and_then(|c| c.resolve_support.as_ref()).is_some_and(|r| r.properties.iter().any(|p| p == "edit"));
        if let Ok(mut c) = self.caps.write() {
            *c = fixes::Caps { create: ops.contains(&ResourceOperationKind::Create), rename: ops.contains(&ResourceOperationKind::Rename), disabled, resolve };
        }
        self.progress.store(params.capabilities.window.as_ref().and_then(|w| w.work_done_progress) == Some(true), Ordering::Relaxed);
        self.lens_refresh.store(workspace.and_then(|w| w.code_lens.as_ref()).and_then(|c| c.refresh_support) == Some(true), Ordering::Relaxed);
        self.pull_config.store(workspace.and_then(|w| w.configuration) == Some(true), Ordering::Relaxed);
        Ok(InitializeResult {
            server_info: Some(ServerInfo {
                name: "syscribe-lsp".to_string(),
                version: Some(syscribe_model::build_info::FULL_VERSION.to_string()),
            }),
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                workspace_symbol_provider: Some(OneOf::Left(true)),
                completion_provider: Some(CompletionOptions::default()),
                rename_provider: Some(OneOf::Right(RenameOptions {
                    prepare_provider: Some(true),
                    work_done_progress_options: Default::default(),
                })),
                code_lens_provider: Some(CodeLensOptions { resolve_provider: None }),
                code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
                    code_action_kinds: Some(vec![CodeActionKind::QUICKFIX, CodeActionKind::REFACTOR_EXTRACT]),
                    resolve_provider: Some(true),
                    work_done_progress_options: Default::default(),
                })),
                execute_command_provider: Some(ExecuteCommandOptions {
                    commands: vec!["syscribe.suspectAccept".to_string(), "syscribe.apply".to_string(), "syscribe.validateAllConfigurations".to_string()],
                    work_done_progress_options: Default::default(),
                }),
                // Trace navigation (GH #385).
                // `typeHierarchyProvider` is added by `AdvertiseTypeHierarchy`: lsp-types 0.94 has no field for it.
                call_hierarchy_provider: Some(CallHierarchyServerCapability::Simple(true)),
                document_link_provider: Some(DocumentLinkOptions { resolve_provider: Some(false), work_done_progress_options: Default::default() }),
                document_symbol_provider: Some(OneOf::Left(true)),
                folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
                semantic_tokens_provider: Some(SemanticTokensServerCapabilities::SemanticTokensOptions(SemanticTokensOptions {
                    work_done_progress_options: Default::default(),
                    legend: ple_tokens::legend(),
                    range: None,
                    full: Some(SemanticTokensFullOptions::Bool(true)),
                })),
                // The same document as `syscribe capabilities --json` (GH #414).
                experimental: Some(serde_json::json!({ "syscribe": crate::contract::capabilities(&crate::mcp::tool_names()) })),
                ..ServerCapabilities::default()
            },
            ..Default::default()
        })
    }

    async fn initialized(&self, _params: InitializedParams) {
        self.warn_if_unresolved().await;
    }

    async fn did_change_configuration(&self, params: DidChangeConfigurationParams) {
        // `syscribe.configuration` changes live (GH #383); `validateOnType` and
        // `validateDebounceMs` are read once, at initialize.
        let value = match variant::setting(Some(&params.settings)) {
            Some(v) => v,
            None if self.pull_config.load(Ordering::Relaxed) => {
                let item = ConfigurationItem { scope_uri: None, section: Some("syscribe".to_string()) };
                match self.client.configuration(vec![item]).await {
                    Ok(values) => match values.first().map(|v| variant::setting(Some(&serde_json::json!({ "syscribe": v })))) {
                        Some(Some(v)) => v,
                        _ => return,
                    },
                    Err(_) => return,
                }
            }
            None => return,
        };
        self.set_configuration(value).await;
    }

    async fn shutdown(&self) -> LspResult<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        self.open_docs.write().await.insert(uri.clone());
        self.live.versions.write().await.insert(uri.clone(), params.text_document.version);
        self.buffers.write().await.insert(uri.clone(), params.text_document.text);
        self.publish_for_uri(&uri).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        // The sync is full, so the last change is the whole text. Completion and key hover read
        // it (GH #381); with `validateOnType` the edit is validated after the debounce (GH #382).
        let uri = params.text_document.uri;
        let Some(change) = params.content_changes.into_iter().last() else { return };
        if change.range.is_some() {
            return;
        }
        self.live.versions.write().await.insert(uri.clone(), params.text_document.version);
        self.buffers.write().await.insert(uri.clone(), change.text);
        if self.live.validate_on_type.load(Ordering::Relaxed) {
            let root = self.store.read().await.model_root.clone();
            if overlay::model_path(&root, &uri).is_some() {
                self.live.schedule(uri);
            }
        }
    }

    async fn did_save(&self, params: DidSaveTextDocumentParams) {
        // The disk wins (REQ-TRS-LSP-024): the saved file replaces the buffer, whatever it held.
        let uri = params.text_document.uri;
        if let Ok(path) = uri.to_file_path() {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Some(b) = self.buffers.write().await.get_mut(&uri) {
                    *b = text;
                }
            }
        }
        self.live.bump();
        self.reload().await;
        self.publish_for_all_open().await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        // The overlay of a closed document is dropped (REQ-TRS-LSP-024): its diagnostics are
        // cleared, and the documents its unsaved text affected go back to the disk state.
        let uri = params.text_document.uri;
        let root = self.store.read().await.model_root.clone();
        let was_dirty = {
            let buffers = self.buffers.read().await;
            match (buffers.get(&uri), overlay::model_path(&root, &uri)) {
                (Some(text), Some(p)) => std::fs::read_to_string(p).ok().as_deref() != Some(text.as_str()),
                _ => false,
            }
        };
        self.open_docs.write().await.remove(&uri);
        self.buffers.write().await.remove(&uri);
        self.live.versions.write().await.remove(&uri);
        self.live.bump();
        {
            let mut published = self.live.published.lock().await;
            published.remove(&uri);
            self.client.publish_diagnostics(uri, vec![], None).await;
        }
        if was_dirty && self.live.validate_on_type.load(Ordering::Relaxed) {
            self.live.model_pass(None, self.live.bump()).await;
        }
    }

    async fn did_change_watched_files(&self, _params: DidChangeWatchedFilesParams) {
        self.reload().await;
        self.publish_for_all_open().await;
    }

    async fn hover(&self, params: HoverParams) -> LspResult<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let mut base = self.element_hover(&uri, &path, position).await;
        // A glossary term in a requirement statement: its definition (GH #586).
        if base.is_none() {
            if let Some(text) = self.document_text(&uri, &path).await {
                let store = self.store.clone().read_owned().await;
                let dirty = self.live.dirty(&store.model_root).await;
                let elements = overlay::elements(&store, &dirty);
                if let Some(v) = reqlint::term_hover(&store, &elements, &path, &text, position) {
                    base = Some(Hover { contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: v }), range: None });
                }
            }
        }
        // On a published diagnostic's range: the explanation of its code (GH #386).
        let explained = self.diagnostic_hover(&uri, &path, position).await;
        Ok(match (base, explained) {
            (None, None) => None,
            (None, Some(e)) => Some(Hover { contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: e }), range: None }),
            (Some(b), None) => Some(b),
            (Some(b), Some(e)) => {
                let value = format!("{}\n\n---\n\n{e}", hover_value(&b.contents));
                Some(Hover { contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value }), range: b.range })
            }
        })
    }

    async fn goto_definition(&self, params: GotoDefinitionParams) -> LspResult<Option<GotoDefinitionResponse>> {
        let uri = params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let store = self.store.read().await;
        let Some(elem) = resolve_token_element(&store, &path, position) else {
            // A cross-repo reference (REQ-TRS-REPO-008): the peer element's own file.
            return Ok(resolve_token_peer(&store, &path, position)
                .and_then(|pe| peer_uri(&pe))
                .map(|uri| GotoDefinitionResponse::Scalar(Location { uri, range: zero_range() })));
        };
        let Some(target_uri) = path_to_uri(&elem.file_path) else { return Ok(None) };
        let range = definition_range(&store, elem);
        Ok(Some(GotoDefinitionResponse::Scalar(Location { uri: target_uri, range })))
    }

    async fn references(&self, params: ReferenceParams) -> LspResult<Option<Vec<Location>>> {
        let uri = params.text_document_position.text_document.uri;
        let position = params.text_document_position.position;
        let include_declaration = params.context.include_declaration;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let store = self.store.read().await;
        let Some(target) = resolve_token_element(&store, &path, position) else {
            // A cross-repo reference (REQ-TRS-REPO-011): every local element naming the same
            // peer element, however it names it (mount path, peer qname, stable id); the
            // declaration is the peer element's own file.
            let Some(pe) = resolve_token_peer(&store, &path, position) else { return Ok(None) };
            let mut locations: Vec<Location> = Vec::new();
            for (elem, _) in syscribe_model::peer_view::local_referrers(&store.elements, &store.resolver, &store.config, &pe) {
                if let Some(uri) = path_to_uri(&elem.file_path) {
                    let loc = Location { uri, range: definition_range(&store, elem) };
                    if !locations.contains(&loc) {
                        locations.push(loc);
                    }
                }
            }
            if include_declaration {
                if let Some(uri) = peer_uri(&pe) {
                    locations.push(Location { uri, range: frontmatter_range(Path::new(&pe.elem.file_path)) });
                }
            }
            return Ok(Some(locations));
        };

        let mut locations: Vec<Location> = store
            .elements
            .iter()
            .filter(|elem| elem.qualified_name != target.qualified_name && element_references(elem, target))
            .filter_map(|elem| path_to_uri(&elem.file_path).map(|uri| Location { uri, range: definition_range(&store, elem) }))
            .collect();
        if include_declaration {
            if let Some(uri) = path_to_uri(&target.file_path) {
                locations.push(Location { uri, range: definition_range(&store, target) });
            }
        }
        Ok(Some(locations))
    }

    async fn symbol(&self, params: WorkspaceSymbolParams) -> LspResult<Option<Vec<SymbolInformation>>> {
        let query = params.query.to_lowercase();
        let store = self.store.read().await;
        #[allow(deprecated)]
        let results: Vec<SymbolInformation> = store
            .elements
            .iter()
            .filter(|elem| {
                if query.is_empty() {
                    return true;
                }
                let name = elem.frontmatter.name.as_deref().unwrap_or_default();
                let id = elem.frontmatter.id.as_deref().unwrap_or_default();
                let haystack = format!("{name} {id} {}", elem.qualified_name).to_lowercase();
                haystack.contains(&query)
            })
            .take(200)
            .filter_map(|elem| {
                path_to_uri(&elem.file_path).map(|uri| SymbolInformation {
                    name: workspace_symbol_name(elem),
                    kind: outline::kind_for(elem.frontmatter.element_type.as_ref()),
                    tags: None,
                    deprecated: None,
                    location: Location { uri, range: definition_range(&store, elem) },
                    // The package (REQ-TRS-LSP-047): the qualified name without its last segment.
                    container_name: elem.qualified_name.rsplit_once("::").map(|(p, _)| p.to_string()),
                })
            })
            .collect();
        // The peer elements of a `[repos]` composition (REQ-TRS-REPO-011), after the local
        // ones and within the same cap: labelled `[repo <alias>]`, contained in their display
        // name, located at their own peer file. Nothing is added without `[repos]`.
        let room = 200usize.saturating_sub(results.len());
        #[allow(deprecated)]
        let peers: Vec<SymbolInformation> = syscribe_model::peer_view::all_peer_elements(&store.config)
            .filter(|pe| {
                if query.is_empty() {
                    return true;
                }
                let name = pe.elem.frontmatter.name.as_deref().unwrap_or_default();
                let id = pe.elem.frontmatter.id.as_deref().unwrap_or_default();
                let haystack = format!("{name} {id} {} {}", pe.elem.qualified_name, store.config.peer_display_name(pe)).to_lowercase();
                haystack.contains(&query)
            })
            .take(room)
            .filter_map(|pe| {
                let shown = store.config.peer_display_name(&pe);
                peer_uri(&pe).map(|uri| SymbolInformation {
                    name: format!("{} {}", pe.elem.frontmatter.name.clone().unwrap_or_else(|| shown.clone()), syscribe_model::peer_view::tag(&pe)),
                    kind: SymbolKind::OBJECT,
                    tags: None,
                    deprecated: None,
                    location: Location { uri, range: frontmatter_range(Path::new(&pe.elem.file_path)) },
                    container_name: Some(shown),
                })
            })
            .collect();
        let mut results = results;
        results.extend(peers);
        Ok(Some(results))
    }

    async fn prepare_type_hierarchy(&self, params: TypeHierarchyPrepareParams) -> LspResult<Option<Vec<TypeHierarchyItem>>> {
        let uri = params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let text = self.document_text(&uri, &path).await;
        let store = self.store.read().await;
        Ok(trace::prepare(&store, &path, text.as_deref(), position).and_then(|e| trace::type_item(&store, e, None)).map(|i| vec![i]))
    }

    async fn supertypes(&self, params: TypeHierarchySupertypesParams) -> LspResult<Option<Vec<TypeHierarchyItem>>> {
        let store = self.store.read().await;
        let Some(of) = trace::item_element(&store, params.item.data.as_ref()) else { return Ok(Some(Vec::new())) };
        let view = self.view(&store);
        Ok(Some(trace::type_neighbours(&store, store.trace(), view.as_deref(), of, true)))
    }

    async fn subtypes(&self, params: TypeHierarchySubtypesParams) -> LspResult<Option<Vec<TypeHierarchyItem>>> {
        let store = self.store.read().await;
        let Some(of) = trace::item_element(&store, params.item.data.as_ref()) else { return Ok(Some(Vec::new())) };
        let view = self.view(&store);
        Ok(Some(trace::type_neighbours(&store, store.trace(), view.as_deref(), of, false)))
    }

    async fn prepare_call_hierarchy(&self, params: CallHierarchyPrepareParams) -> LspResult<Option<Vec<CallHierarchyItem>>> {
        let uri = params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let text = self.document_text(&uri, &path).await;
        let store = self.store.read().await;
        Ok(trace::prepare(&store, &path, text.as_deref(), position).and_then(|e| trace::call_item(&store, e, None)).map(|i| vec![i]))
    }

    async fn incoming_calls(&self, params: CallHierarchyIncomingCallsParams) -> LspResult<Option<Vec<CallHierarchyIncomingCall>>> {
        let store = self.store.read().await;
        let Some(of) = trace::item_element(&store, params.item.data.as_ref()) else { return Ok(Some(Vec::new())) };
        let view = self.view(&store);
        Ok(Some(trace::incoming_calls(&store, store.trace(), view.as_deref(), of)))
    }

    async fn outgoing_calls(&self, params: CallHierarchyOutgoingCallsParams) -> LspResult<Option<Vec<CallHierarchyOutgoingCall>>> {
        let store = self.store.read().await;
        let Some(of) = trace::item_element(&store, params.item.data.as_ref()) else { return Ok(Some(Vec::new())) };
        let view = self.view(&store);
        Ok(Some(trace::outgoing_calls(&store, store.trace(), view.as_deref(), of)))
    }

    async fn document_link(&self, params: DocumentLinkParams) -> LspResult<Option<Vec<DocumentLink>>> {
        let uri = params.text_document.uri;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let Some(text) = self.document_text(&uri, &path).await else { return Ok(None) };
        let store = self.store.read().await;
        Ok(Some(links::document_links(&store, &path, &text)))
    }

    async fn document_symbol(&self, params: DocumentSymbolParams) -> LspResult<Option<DocumentSymbolResponse>> {
        let uri = params.text_document.uri;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let Some(text) = self.document_text(&uri, &path).await else { return Ok(None) };
        let qname = {
            let store = self.store.read().await;
            let p = path.to_string_lossy();
            store.elements.iter().find(|e| e.file_path == p).map(|e| e.qualified_name.clone())
        };
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        Ok(Some(DocumentSymbolResponse::Nested(outline::document_symbols(&text, qname.as_deref(), &stem))))
    }

    async fn folding_range(&self, params: FoldingRangeParams) -> LspResult<Option<Vec<FoldingRange>>> {
        let uri = params.text_document.uri;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let Some(text) = self.document_text(&uri, &path).await else { return Ok(None) };
        Ok(Some(outline::folding_ranges(&text)))
    }

    async fn completion(&self, params: CompletionParams) -> LspResult<Option<CompletionResponse>> {
        let uri = params.text_document_position.text_document.uri;
        let position = params.text_document_position.position;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        let Some(text) = self.document_text(&uri, &path).await else { return Ok(None) };
        let store = self.store.read().await;
        if sysml::is_sysml(&path.to_string_lossy()) {
            return Ok(sysml::completion(&store, &text, position));
        }
        Ok(completion::candidates(&store, &path, &text, position))
    }

    async fn prepare_rename(&self, params: TextDocumentPositionParams) -> LspResult<Option<PrepareRenameResponse>> {
        let Ok(path) = params.text_document.uri.to_file_path() else { return Ok(None) };
        if sysml::is_sysml(&path.to_string_lossy()) {
            return Err(LspError::invalid_params(sysml::NO_RENAME));
        }
        let store = self.store.read().await;
        rename::prepare(&store, &path, params.position).map(Some).map_err(LspError::invalid_params)
    }

    async fn rename(&self, params: RenameParams) -> LspResult<Option<WorkspaceEdit>> {
        let uri = params.text_document_position.text_document.uri;
        let position = params.text_document_position.position;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        if sysml::is_sysml(&path.to_string_lossy()) {
            return Err(LspError::invalid_params(sysml::NO_RENAME));
        }
        let store = self.store.read().await;
        rename::compute(&store, &path, position, &params.new_name).map(Some).map_err(LspError::invalid_params)
    }

    async fn semantic_tokens_full(&self, params: SemanticTokensParams) -> LspResult<Option<SemanticTokensResult>> {
        let Ok(path) = params.text_document.uri.to_file_path() else { return Ok(None) };
        let store = self.store.read().await;
        Ok(Some(SemanticTokensResult::Tokens(SemanticTokens { result_id: None, data: ple_tokens::tokens(&store, &path) })))
    }

    async fn code_lens(&self, params: CodeLensParams) -> LspResult<Option<Vec<CodeLens>>> {
        let Ok(path) = params.text_document.uri.to_file_path() else { return Ok(None) };
        let store = self.store.read().await;
        let view = self.view(&store);
        Ok(Some(actions::lenses_for(&store, &path, view.as_deref())))
    }

    async fn code_action(&self, params: CodeActionParams) -> LspResult<Option<CodeActionResponse>> {
        let uri = params.text_document.uri;
        let Ok(path) = uri.to_file_path() else { return Ok(None) };
        // `context.only` narrows the kinds asked for (a "source" request on save asks for none of these).
        let only = params.context.only;
        let wants = |k: &CodeActionKind| only.as_ref().is_none_or(|o| o.iter().any(|w| k.as_str() == w.as_str() || k.as_str().starts_with(&format!("{}.", w.as_str()))));
        let mut out = if wants(&CodeActionKind::QUICKFIX) {
            let store = self.store.read().await;
            actions::actions_for(&store, &path, &params.range)
        } else {
            Vec::new()
        };
        if !wants(&CodeActionKind::QUICKFIX) && !wants(&CodeActionKind::REFACTOR_EXTRACT) {
            return Ok(Some(out));
        }
        let Some(text) = self.document_text(&uri, &path).await else { return Ok(Some(out)) };
        // The requirement lint's fixes sit on the word in the body (GH #586).
        if wants(&CodeActionKind::QUICKFIX) {
            let store = self.store.clone().read_owned().await;
            if store.config.req_lint.present {
                let caps = self.caps.read().map(|c| *c).unwrap_or_default();
                let dirty = self.live.dirty(&store.model_root).await;
                let elements = overlay::elements(&store, &dirty);
                out.extend(reqlint::actions(&store, &elements, &path, &text, &params.range, caps));
            }
        }
        // The requirement quick fixes (GH #384) apply to the frontmatter, where every diagnostic is.
        let fm = frontmatter_range_in(&text);
        if !(params.range.start.line <= fm.end.line && fm.start.line <= params.range.end.line) {
            return Ok(Some(out));
        }
        let fixes = self.requirement_fixes(&uri).await;
        out.extend(fixes.into_iter().filter(|a| match a {
            CodeActionOrCommand::CodeAction(a) => a.kind.as_ref().is_none_or(&wants),
            CodeActionOrCommand::Command(_) => true,
        }));
        Ok(Some(out))
    }

    /// The edit of a requirement quick fix listed unverified (ADR-SYS-LSP-005): checked in memory now,
    /// over the model as diagnostics see it. A fix that fails its check comes back with no edit,
    /// `disabled` with the reason for a client that shows disabled actions; any other client gets the
    /// reason as a `window/showMessage` warning.
    async fn code_action_resolve(&self, params: CodeAction) -> LspResult<CodeAction> {
        // Only a candidate of ours (an element file of the model, checked in `fixes::resolve`).
        if fixes::resolve_path(&params).is_none() {
            return Ok(params);
        }
        let store = self.store.clone().read_owned().await;
        let caps = self.caps.read().map(|c| *c).unwrap_or_default();
        let dirty = self.live.dirty(&store.model_root).await;
        let view = self.view(&store);
        let fallback = params.clone();
        let (action, failed) = tokio::task::spawn_blocking(move || fixes::resolve(&store, &dirty, view.as_deref().map(|v| &v.sel), caps, params))
            .await
            .unwrap_or((fallback, None));
        if let (Some(reason), false) = (&failed, caps.disabled) {
            self.client.show_message(MessageType::WARNING, format!("{}: not applied. {reason}", action.title)).await;
        }
        Ok(action)
    }

    async fn execute_command(&self, params: ExecuteCommandParams) -> LspResult<Option<serde_json::Value>> {
        // `syscribe.validateAllConfigurations` (GH #383): `validate --all-configs` over the model as
        // diagnostics see it (the overlay of unsaved buffers included). Read-only.
        if params.command == "syscribe.validateAllConfigurations" {
            let store = self.store.clone().read_owned().await;
            let dirty = self.live.dirty(&store.model_root).await;
            let out = tokio::task::spawn_blocking(move || {
                let elements = overlay::elements(&store, &dirty);
                let (rows, worst) = crate::query::validate_all_configs_rows(&elements, &store.config, &Default::default(), None, None);
                serde_json::json!({
                    "configurations": rows.iter().map(crate::query::AllConfigsRow::to_json).collect::<Vec<_>>(),
                    "result": crate::query::all_configs_result_word(worst),
                    "summary": crate::query::all_configs_summary_line(&rows, worst),
                })
            })
            .await
            .map_err(|_| LspError::internal_error())?;
            return Ok(Some(out));
        }
        // `syscribe.apply` (GH #426): commit a previewed bind or scaffold, only if it adds no error.
        if params.command == "syscribe.apply" {
            let arg = params.arguments.first().cloned().unwrap_or(serde_json::Value::Null);
            let mut store = self.store.write().await;
            let planned = preview::plan(&store, &arg).map_err(LspError::invalid_params)?;
            if let Err(e) = preview::commit(&planned) {
                return Err(LspError::invalid_params(format!("{e}\n{}", planned.report["newErrors"])));
            }
            if let Err(e) = store.reload() {
                self.client.log_message(MessageType::ERROR, format!("model reload failed, keeping prior state: {e}")).await;
            }
            drop(store);
            self.generation.fetch_add(1, Ordering::SeqCst);
            self.publish_for_all_open().await;
            let mut out = preview::preview_json(&planned);
            out["report"]["written"] = serde_json::json!(true);
            out["written"] = serde_json::json!(true);
            out.as_object_mut().map(|o| o.remove("edit"));
            return Ok(Some(out));
        }
        if params.command != "syscribe.suspectAccept" {
            return Err(LspError::method_not_found());
        }
        let source = params.arguments.first().and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let target = params.arguments.get(1).and_then(|v| v.as_str()).unwrap_or_default().to_string();

        let mut store = self.store.write().await;
        let result = actions::execute_suspect_accept(&store, &source, &target);
        match result {
            Ok(()) => {
                if let Err(e) = store.reload() {
                    self.client.log_message(MessageType::ERROR, format!("model reload failed, keeping prior state: {e}")).await;
                }
                drop(store);
                self.generation.fetch_add(1, Ordering::SeqCst);
                self.publish_for_all_open().await;
                Ok(Some(serde_json::json!({"accepted": true})))
            }
            Err(e) => Err(LspError::invalid_params(e)),
        }
    }
}

/// Adds `capabilities.typeHierarchyProvider: true` to the `initialize` result (GH #385). The type
/// hierarchy requests are answered by `LanguageServer::prepare_type_hierarchy`/`supertypes`/
/// `subtypes`, but lsp-types 0.94 (pinned by tower-lsp 0.20) has no `ServerCapabilities` field to
/// advertise them, so the response is patched on its way out. Every other message passes unchanged.
struct AdvertiseTypeHierarchy<S>(S);

type BoxFuture<T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send>>;

impl<S> tower_service::Service<tower_lsp::jsonrpc::Request> for AdvertiseTypeHierarchy<S>
where
    S: tower_service::Service<tower_lsp::jsonrpc::Request, Response = Option<tower_lsp::jsonrpc::Response>>,
    S::Future: Send + 'static,
    S::Error: 'static,
{
    type Response = Option<tower_lsp::jsonrpc::Response>;
    type Error = S::Error;
    type Future = BoxFuture<Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        self.0.poll_ready(cx)
    }

    fn call(&mut self, req: tower_lsp::jsonrpc::Request) -> Self::Future {
        let initialize = req.method() == "initialize";
        let fut = self.0.call(req);
        Box::pin(async move {
            let resp = fut.await?;
            if !initialize {
                return Ok(resp);
            }
            Ok(resp.map(|r| {
                let (id, body) = r.into_parts();
                let body = body.map(|mut v| {
                    if let Some(caps) = v.get_mut("capabilities").and_then(|c| c.as_object_mut()) {
                        caps.insert("typeHierarchyProvider".to_string(), serde_json::Value::Bool(true));
                    }
                    v
                });
                tower_lsp::jsonrpc::Response::from_parts(id, body)
            }))
        })
    }
}

/// Start the `syscribe lsp` server: load the model once, then serve LSP requests
/// over stdio until the client sends `exit` and closes stdin.
pub fn cmd_lsp(model_root: &Path) -> anyhow::Result<()> {
    let model_root: PathBuf = model_root.to_path_buf();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async move {
        let store = LspStore::load(&model_root)?;
        let stdin = tokio::io::stdin();
        let stdout = tokio::io::stdout();
        let store = Arc::new(RwLock::new(store));
        let open_docs = Arc::new(RwLock::new(HashSet::new()));
        let buffers = Arc::new(RwLock::new(std::collections::HashMap::new()));
        let (service, socket) = LspService::build(move |client| Backend {
            live: Live {
                client: client.clone(),
                store: store.clone(),
                open_docs: open_docs.clone(),
                buffers: buffers.clone(),
                versions: Arc::new(RwLock::new(std::collections::HashMap::new())),
                published: Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
                edit_seq: Arc::new(AtomicU64::new(0)),
                validate_on_type: Arc::new(AtomicBool::new(true)),
                debounce_ms: Arc::new(AtomicU64::new(300)),
                configuration: Arc::new(std::sync::RwLock::new(None)),
                projecting: Arc::new(AtomicBool::new(false)),
                docs: Arc::new(std::sync::RwLock::new(explain::rules_page(explain::DEFAULT_DOCS_BASE))),
            },
            view_cache: Arc::new(std::sync::Mutex::new(None)),
            lens_refresh: Arc::new(AtomicBool::new(false)),
            pull_config: Arc::new(AtomicBool::new(false)),
            caps: Arc::new(std::sync::RwLock::new(fixes::Caps::default())),
            progress: Arc::new(AtomicBool::new(false)),
            progress_seq: Arc::new(AtomicU64::new(0)),
            fix_cache: Arc::new(std::sync::Mutex::new(None)),
            cov_cache: Arc::new(std::sync::Mutex::new(None)),
            client,
            store,
            open_docs,
            buffers,
            wants_model_changed: Arc::new(AtomicBool::new(false)),
            notified: Arc::new(tokio::sync::Mutex::new(None)),
            notify_pending: Arc::new(AtomicBool::new(false)),
            sequence: Arc::new(AtomicU64::new(0)),
            generation: Arc::new(AtomicU64::new(0)),
            health_cache: Arc::new(std::sync::Mutex::new(None)),
        })
        .custom_method("syscribe/propagate", Backend::propagate)
        .custom_method("syscribe/explainFeature", Backend::explain_feature)
        .custom_method("syscribe/children", Backend::children)
        .custom_method("syscribe/changeImpact", Backend::change_impact)
        .custom_method("syscribe/timeline", Backend::timeline)
        .custom_method("syscribe/health", Backend::health)
        .custom_method("syscribe/preview", Backend::preview)
        .finish();
        Server::new(stdin, stdout, socket).serve(AdvertiseTypeHierarchy(service)).await;
        Ok::<(), anyhow::Error>(())
    })
}
