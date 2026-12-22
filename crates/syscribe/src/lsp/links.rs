//! `textDocument/documentLink` (GH #385, REQ-TRS-LSP-044): every stable id, qualified name and item
//! citation in the Markdown body and in the free-text frontmatter fields that resolves becomes a
//! link. The element part resolves as `check-ref` resolves it (`req_items::resolve_elem`: stable id
//! or exact qualified name, never a display name); citations are read by the `W092` scanner
//! (`req_items::scan_citations`) and link to the cited item's line; code fences are skipped as the
//! value-reference rule skips them (`value_refs::fenced_ranges`, Gherkin blocks scanned). Ranges are
//! those of the editor's text; targets resolve over the saved model. Nothing is written.

use std::path::Path;

use tower_lsp::lsp_types::*;

use syscribe_model::element::RawElement;
use syscribe_model::req_items::{self, Part};

use super::outline::{frontmatter_end, utf16_col, ytree};
use super::store::LspStore;

/// The free-text frontmatter fields whose values are scanned (at any depth).
pub(super) const PROSE_FIELDS: &[&str] =
    &["name", "description", "rationale", "reason", "note", "notes", "text", "answer", "recommended", "summary", "comment", "justification", "doc"];

fn is_run_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == ':' || c == '-'
}

/// A stable id: `[A-Z][A-Z0-9]*` and one or more `-` segments.
fn is_stable_id(s: &str) -> bool {
    let mut parts = s.split('-');
    let Some(head) = parts.next() else { return false };
    let mut first = head.chars();
    if !first.next().is_some_and(|c| c.is_ascii_uppercase()) || !first.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return false;
    }
    let rest: Vec<&str> = parts.collect();
    !rest.is_empty() && rest.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
}

/// A qualified name: two or more `::`-joined segments, each starting with a letter or `_`.
fn is_qname(s: &str) -> bool {
    let segs: Vec<&str> = s.split("::").collect();
    segs.len() >= 2
        && segs.iter().all(|g| {
            let mut cs = g.chars();
            cs.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && cs.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        })
}

/// The byte spans of the id- and qname-shaped tokens of `line` from byte `from`.
pub(super) fn token_spans(line: &str, from: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let b = line.as_bytes();
    let mut i = from;
    while i < b.len() {
        if !is_run_char(b[i] as char) {
            i += 1;
            continue;
        }
        let s = i;
        while i < b.len() && is_run_char(b[i] as char) {
            i += 1;
        }
        let run = &line[s..i];
        let lead = run.len() - run.trim_start_matches([':', '-']).len();
        let tok = run.trim_matches([':', '-']);
        if !tok.is_empty() && (is_stable_id(tok) || is_qname(tok)) {
            out.push((s + lead, s + lead + tok.len()));
        }
    }
    out
}

/// The 1-based line of `part`'s item in `target`'s file, read from the file itself so it matches what
/// the editor opens.
fn item_line(target: &RawElement, part: &Part) -> Option<usize> {
    let text = std::fs::read_to_string(&target.file_path).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let body_from = frontmatter_end(&lines).map(|e| e + 1).unwrap_or(0);
    let body = lines[body_from.min(lines.len())..].join("\n");
    let (items, _) = req_items::parse_items(&body);
    let it = match part {
        Part::Anchor(s) => items.iter().find(|i| i.anchor.as_deref() == Some(s.as_str())),
        Part::Number(n) => items.iter().find(|i| i.number == *n),
        Part::Question(_) | Part::Criterion(_) => None,
    }?;
    Some(body_from + it.line + 1)
}

fn target_uri(path: &str, line: Option<usize>) -> Option<Url> {
    let mut u = super::path_to_uri(path)?;
    if let Some(l) = line {
        u.set_fragment(Some(&format!("L{l}")));
    }
    Some(u)
}

fn tooltip(e: &RawElement) -> String {
    let fm = &e.frontmatter;
    let who = fm.id.clone().unwrap_or_else(|| e.qualified_name.clone());
    let ty = fm.element_type.as_ref().map(crate::query::type_label).unwrap_or("?");
    match fm.name.as_deref().filter(|n| *n != who) {
        Some(n) => format!("{who} — {ty}: {n}"),
        None => format!("{who} — {ty}"),
    }
}

fn link(line_no: usize, line: &str, s: usize, e: usize, target: Url, tip: String) -> DocumentLink {
    DocumentLink {
        range: Range::new(Position::new(line_no as u32, utf16_col(line, s)), Position::new(line_no as u32, utf16_col(line, e))),
        target: Some(target),
        tooltip: Some(tip),
        data: None,
    }
}

/// The links of one line, scanned from byte `from`.
fn scan_line(store: &LspStore, line_no: usize, line: &str, from: usize, out: &mut Vec<DocumentLink>) {
    let mut taken: Vec<(usize, usize)> = Vec::new();
    // Item citations first: linked as a whole to the item's line.
    let mut cursor = from;
    for c in req_items::scan_citations(&line[from..]) {
        let Some(at) = line[cursor..].find(&c.raw).map(|b| b + cursor) else { continue };
        cursor = at + c.raw.len();
        let Some(t) = req_items::resolve_elem(&store.elements, &store.resolver, &c.elem) else { continue };
        if !req_items::applies(t, &c.part) || req_items::lookup(t, &c.part).is_err() {
            continue;
        }
        let Some(uri) = target_uri(&t.file_path, item_line(t, &c.part)) else { continue };
        out.push(link(line_no, line, at, at + c.raw.len(), uri, format!("{} {}", tooltip(t), c.part.suffix())));
        taken.push((at, at + c.raw.len()));
    }
    for (s, e) in token_spans(line, from) {
        if taken.iter().any(|&(a, b)| s < b && a < e) {
            continue;
        }
        let tok = &line[s..e];
        if let Some(t) = req_items::resolve_elem(&store.elements, &store.resolver, tok) {
            let def = super::definition_range(store, t).start.line as usize;
            if let Some(uri) = target_uri(&t.file_path, (def > 0).then_some(def + 1)) {
                out.push(link(line_no, line, s, e, uri, tooltip(t)));
            }
        } else if store.config.has_repos() {
            if let Some(pe) = syscribe_model::peer_view::peer_lookup(&store.elements, &store.resolver, &store.config, tok) {
                if let Some(uri) = super::peer_uri(&pe) {
                    out.push(link(line_no, line, s, e, uri, format!("{} [repo {}]", store.config.peer_display_name(&pe), pe.repo.alias)));
                }
            }
        }
    }
}

/// The document links of `text` (the editor's text of `_path`).
pub(super) fn document_links(store: &LspStore, _path: &Path, text: &str) -> Vec<DocumentLink> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let body_from = match frontmatter_end(&lines) {
        Some(end) => {
            let t = ytree(&lines, end);
            for (_, n) in t.walk() {
                let Some(k) = n.key.as_deref() else { continue };
                if !PROSE_FIELDS.contains(&k) {
                    continue;
                }
                for i in n.line..=n.end {
                    let line = lines[i];
                    // On the key's own line, only the value after `key:`.
                    let from = if i == n.line { line.find(&format!("{k}:")).map(|b| b + k.len() + 1).unwrap_or(0) } else { 0 };
                    scan_line(store, i, line, from, &mut out);
                }
            }
            end + 1
        }
        None => 0,
    };
    // The body, outside fenced code (a Gherkin block's content is scanned).
    let mut offsets = Vec::with_capacity(lines.len());
    let mut body = String::new();
    for l in lines.iter().skip(body_from) {
        offsets.push(body.len());
        body.push_str(l);
        body.push('\n');
    }
    let fenced = syscribe_model::value_refs::fenced_ranges(&body);
    for (k, line) in lines.iter().enumerate().skip(body_from) {
        let at = offsets[k - body_from];
        if fenced.iter().any(|&(a, b)| at >= a && at < b) {
            continue;
        }
        scan_line(store, k, line, 0, &mut out);
    }
    out.sort_by_key(|l| (l.range.start.line, l.range.start.character));
    out.dedup_by(|a, b| a.range == b.range);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_ids_and_qualified_names_only() {
        let line = "See REQ-A-001, `Pkg::Part`, Engine and x-y, http://h::/ and ::Bad::.";
        let toks: Vec<&str> = token_spans(line, 0).into_iter().map(|(s, e)| &line[s..e]).collect();
        assert_eq!(toks, ["REQ-A-001", "Pkg::Part"]);
    }

    #[test]
    fn stable_ids_need_a_segment() {
        assert!(is_stable_id("REQ-001"));
        assert!(is_stable_id("FEAT-ABS"));
        assert!(!is_stable_id("REQ"));
        assert!(!is_stable_id("Req-001"));
        assert!(!is_stable_id("REQ--1"));
    }
}
