//! The requirement quality lint in the editor (GH #586, `ADR-SYS-REQLINT-001` D7): diagnostics on
//! the matched word, the `W113` "`must`/`should` → `shall`" quick fix, "Define '<word>' as a Term",
//! a disabled "Waive …" that says what it needs, and hover on a defined term.
//!
//! With a `[reqLint]` table, an open native Requirement gets the enabled rules on its buffer:
//! `Information` while it is `draft` (owner decision 4), `Warning` otherwise. The whole-model
//! findings of these codes (which sit on the frontmatter) are replaced by these. Because the
//! glossary is model-wide, the codes are not document-local (`overlay::LOCAL_CODES`). Like every
//! action of this server, the actions are edits the client applies; the server writes nothing.

use std::path::{Path, PathBuf};

use tower_lsp::lsp_types::*;

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::glossary::Glossary;
use syscribe_model::req_lint::{self, Lint, ReqLintConfig, RULES};

use super::fixes::Caps;
use super::outline::utf16_col;
use super::store::LspStore;

/// Whether `code` is one this module places on the word (and so replaces the whole-model finding).
pub(super) fn is_lint_code(code: &str) -> bool {
    RULES.contains(&code)
}

/// The LSP position of byte offset `off` of `text`.
fn pos(text: &str, off: usize) -> Position {
    let before = &text[..off.min(text.len())];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_text = &text[start..text[start..].find('\n').map(|i| start + i).unwrap_or(text.len())];
    Position::new(line as u32, utf16_col(line_text, off - start))
}

/// The lint of the Requirement whose file is `key`, over `elements` (the buffer laid over the
/// model); `None` without `[reqLint]` or when the file is not a native Requirement.
pub(super) struct Linted<'a> {
    pub elem: &'a RawElement,
    pub report: req_lint::Report,
    /// Byte offset of the body in the buffer text.
    pub body_at: usize,
}

pub(super) fn lint<'a>(store: &LspStore, elements: &'a [RawElement], key: &str, text: &str) -> Option<Linted<'a>> {
    if !store.config.req_lint.present {
        return None;
    }
    let elem = elements.iter().find(|e| e.file_path == key && req_lint::is_target(e))?;
    let cfg: &ReqLintConfig = &store.config.req_lint;
    let glossary = Glossary::build(elements, Some(&store.config));
    let lint = Lint::new(&glossary, cfg, cfg.enabled(), store.config.units.clone());
    let report = lint.element(elem);
    let body_at = if text.ends_with(&elem.doc) { text.len() - elem.doc.len() } else { return None };
    Some(Linted { elem, report, body_at })
}

/// The lint diagnostics of one open document (`None`: not linted here, keep the whole-model ones).
pub(super) fn diagnostics(store: &LspStore, elements: &[RawElement], key: &str, text: &str, docs: Option<&str>) -> Option<Vec<Diagnostic>> {
    let l = lint(store, elements, key, text)?;
    let draft = l.elem.frontmatter.status.as_deref().is_none_or(|s| s == "draft");
    let severity = if draft { DiagnosticSeverity::INFORMATION } else { DiagnosticSeverity::WARNING };
    let mut out = Vec::new();
    for h in l.report.hits.iter().filter(|h| !h.waived) {
        let range = Range::new(pos(text, l.body_at + h.start), pos(text, l.body_at + h.end));
        out.push(Diagnostic {
            range,
            severity: Some(severity),
            code: Some(NumberOrString::String(h.code.to_string())),
            code_description: docs.and_then(|d| super::explain::href(d, h.code)).map(|href| CodeDescription { href }),
            source: Some("syscribe".to_string()),
            message: h.message.clone(),
            related_information: None,
            tags: None,
            data: None,
        });
    }
    // W119 about the waivers: on the `lintWaivers:` key.
    if !l.report.waiver_problems.is_empty() {
        let line = text.lines().position(|x| x.starts_with("lintWaivers:")).unwrap_or(0) as u32;
        for p in &l.report.waiver_problems {
            out.push(Diagnostic {
                range: Range::new(Position::new(line, 0), Position::new(line, 12)),
                severity: Some(DiagnosticSeverity::WARNING),
                code: Some(NumberOrString::String("W119".to_string())),
                source: Some("syscribe".to_string()),
                message: p.clone(),
                ..Default::default()
            });
        }
    }
    Some(out)
}

fn overlaps(r: &Range, a: Position, b: Position) -> bool {
    (r.start.line, r.start.character) <= (b.line, b.character) && (a.line, a.character) <= (r.end.line, r.end.character)
}

/// The directory a new Term goes in: beside an existing Term, else `<model>/Glossary/`.
fn term_dir(store: &LspStore, elements: &[RawElement]) -> PathBuf {
    elements
        .iter()
        .find(|e| e.frontmatter.element_type == Some(ElementType::Term) && !e.file_path.ends_with("_index.md"))
        .filter(|e| elements.iter().filter(|x| x.file_path == e.file_path).count() == 1)
        .and_then(|e| Path::new(&e.file_path).parent().map(Path::to_path_buf))
        .unwrap_or_else(|| store.model_root.join("Glossary"))
}

fn uri(p: &Path) -> Option<Url> {
    Url::from_file_path(p).ok()
}

/// The quick fixes for the lint findings `range` touches.
pub(super) fn actions(store: &LspStore, elements: &[RawElement], path: &Path, text: &str, range: &Range, caps: Caps) -> Vec<CodeActionOrCommand> {
    let key = path.to_string_lossy().to_string();
    let Some(l) = lint(store, elements, &key, text) else { return Vec::new() };
    let id = l.elem.frontmatter.id.clone().unwrap_or_else(|| l.elem.qualified_name.clone());
    let mut out: Vec<CodeActionOrCommand> = Vec::new();
    let mut defined: Vec<String> = Vec::new();
    let Some(doc_uri) = uri(path) else { return out };
    for h in l.report.hits.iter().filter(|h| !h.waived) {
        let (a, b) = (pos(text, l.body_at + h.start), pos(text, l.body_at + h.end));
        if !overlaps(range, a, b) {
            continue;
        }
        if h.code == "W113" {
            let edit = TextEdit { range: Range::new(a, b), new_text: "shall".to_string() };
            out.push(CodeActionOrCommand::CodeAction(CodeAction {
                title: format!("Replace '{}' with 'shall'", h.matched),
                kind: Some(CodeActionKind::QUICKFIX),
                is_preferred: Some(true),
                edit: Some(WorkspaceEdit { changes: Some([(doc_uri.clone(), vec![edit])].into_iter().collect()), ..Default::default() }),
                ..Default::default()
            }));
        }
        if matches!(h.code, "W110" | "W116" | "W111") && caps.create && !defined.contains(&h.matched.to_lowercase()) {
            defined.push(h.matched.to_lowercase());
            let word = h.matched.clone();
            let term_id = syscribe_model::walker::derive_term_id(&word);
            let taken = elements.iter().any(|e| e.frontmatter.id.as_deref() == Some(term_id.as_str()));
            let file = term_dir(store, elements).join(format!("{term_id}.md"));
            if !taken && !file.exists() {
                let acronym = if h.code == "W116" { format!("acronym: {word}\n") } else { String::new() };
                let name = if h.code == "W116" { format!("\"{word} (long form)\"") } else { format!("\"{word}\"") };
                let skeleton = format!(
                    "---\ntype: Term\nid: {term_id}\nname: {name}\n{acronym}status: draft\n---\n\nWhat '{word}' means in this project, precisely enough that a reviewer can check {id} against it.\n"
                );
                if let Some(u) = uri(&file) {
                    let ops = vec![
                        DocumentChangeOperation::Op(ResourceOp::Create(CreateFile { uri: u.clone(), options: Some(CreateFileOptions { overwrite: Some(false), ignore_if_exists: Some(false) }), annotation_id: None })),
                        DocumentChangeOperation::Edit(TextDocumentEdit {
                            text_document: OptionalVersionedTextDocumentIdentifier { uri: u, version: None },
                            edits: vec![OneOf::Left(TextEdit { range: Range::new(Position::new(0, 0), Position::new(0, 0)), new_text: skeleton })],
                        }),
                    ];
                    out.push(CodeActionOrCommand::CodeAction(CodeAction {
                        title: format!("Define '{word}' as a Term ({term_id})"),
                        kind: Some(CodeActionKind::QUICKFIX),
                        edit: Some(WorkspaceEdit { document_changes: Some(DocumentChanges::Operations(ops)), ..Default::default() }),
                        ..Default::default()
                    }));
                }
            }
        }
        if caps.disabled {
            out.push(CodeActionOrCommand::CodeAction(CodeAction {
                title: format!("Waive {} '{}'", h.code, h.matched),
                kind: Some(CodeActionKind::QUICKFIX),
                disabled: Some(CodeActionDisabled {
                    reason: format!(
                        "A waiver needs your reason: add `lintWaivers: [{{code: {}, match: \"{}\", reason: \"…\"}}]`, or run `syscribe set {id} lintWaiver.add code={} match=\"{}\" reason=\"…\" --by <you>`",
                        h.code, h.matched, h.code, h.matched
                    ),
                }),
                ..Default::default()
            }));
        }
    }
    out
}

/// Hover on a glossary term in a Requirement's normative text: its definition.
pub(super) fn term_hover(store: &LspStore, elements: &[RawElement], path: &Path, text: &str, position: Position) -> Option<String> {
    let key = path.to_string_lossy().to_string();
    let elem = elements.iter().find(|e| e.file_path == key && req_lint::is_target(e))?;
    if !text.ends_with(&elem.doc) {
        return None;
    }
    let body_at = text.len() - elem.doc.len();
    let glossary = Glossary::build(elements, Some(&store.config));
    if glossary.is_empty() {
        return None;
    }
    let norm = req_lint::normative_text(&elem.doc);
    let masked = req_lint::mask(norm);
    for s in glossary.mark(&masked) {
        let (a, b) = (pos(text, body_at + s.start), pos(text, body_at + s.end));
        let r = Range::new(a, b);
        if (r.start.line, r.start.character) <= (position.line, position.character) && (position.line, position.character) <= (r.end.line, r.end.character) {
            let t = &glossary.terms[s.term];
            let mut v = format!("**{}**{} — `{}`", t.name, t.acronym.as_ref().map(|a| format!(" ({a})")).unwrap_or_default(), t.id);
            if t.status != "approved" {
                v.push_str(&format!(" *({})*", t.status));
            }
            if let Some(r) = &t.repo {
                v.push_str(&format!(" [repo {r}]"));
            }
            v.push_str(&format!("\n\n{}", t.definition.trim()));
            if !t.synonyms.is_empty() {
                v.push_str(&format!("\n\nSynonyms: {}", t.synonyms.join(", ")));
            }
            if !t.avoid.is_empty() {
                v.push_str(&format!("\n\nAvoid: {}", t.avoid.join(", ")));
            }
            return Some(v);
        }
    }
    None
}
