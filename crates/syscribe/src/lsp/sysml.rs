//! The `.sysml`/`.kerml` files of a SysML v2 submodel in the editor (GH #645, REQ-TRS-LSP-054): where a
//! finding, a definition and a reference point to in the text, and completion of requirement ids after
//! `satisfy`/`verify`.
//!
//! Syscribe reads these files through `sysml-v2-parser` and keeps no position per element, so a position is
//! found in the text: a parse error carries its own line and column, any other finding is placed on the first
//! name its message quotes, and an element on its declaration (each segment of its qualified name searched in
//! turn, after the one before it). A finding that quotes nothing found in the file sits on its first line.
//! The model is the saved one: diagnostics of a `.sysml` file follow a save, not every keystroke.

use std::path::Path;

use tower_lsp::lsp_types::*;

use syscribe_model::element::{ElementType, RawElement};

use super::store::LspStore;

/// Whether `path` is SysML v2 or KerML text.
pub(super) fn is_sysml(path: &str) -> bool {
    Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| e == "sysml" || e == "kerml")
}

/// Rename is not offered in SysML text: syscribe never rewrites a `.sysml` file.
pub(super) const NO_RENAME: &str = "rename is not offered in a .sysml file: syscribe reads SysML v2 text and never rewrites it; rename the declaration and its uses in the text";

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The words a declared name follows (`part def X`, `out port p`, `state s`, ...).
const DECLARING: &[&str] = &[
    "def", "part", "port", "item", "attribute", "state", "action", "requirement", "connection", "interface", "package", "enum", "constraint",
    "calc", "view", "viewpoint", "concern", "allocation", "flow", "occurrence", "metadata", "rendering", "case", "verification", "analysis",
    "ref", "in", "out", "inout", "variant", "exhibit", "perform", "transition", "succession", "binding", "end", "actor", "individual", "event",
    "message", "alias", "stakeholder", "objective", "subject",
];

/// Byte offsets of the comments of `text` (`// ...` and `/* ... */`), as half-open ranges. `doc /* */` bodies
/// are comments here too: a name inside one declares nothing.
fn comments(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i + 1 < b.len() {
        match (b[i], b[i + 1]) {
            (b'/', b'/') => {
                let end = text[i..].find('\n').map_or(text.len(), |n| i + n);
                out.push((i, end));
                i = end;
            }
            (b'/', b'*') => {
                let end = text[i + 2..].find("*/").map_or(text.len(), |n| i + 2 + n + 2);
                out.push((i, end));
                i = end;
            }
            (b'\'', _) | (b'"', _) => {
                // A quoted name or a string: skip to its closing quote on the same line.
                let q = b[i];
                let mut j = i + 1;
                while j < b.len() && b[j] != q && b[j] != b'\n' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// Every occurrence of `name` in `text` at or after `from` that stands alone (not part of a longer word), as
/// (start, end, declared): `declared` when the word before it is a declaring keyword. A name that is not a basic
/// name is looked for in single quotes.
fn occurrences(text: &str, name: &str, from: usize, skip: &[(usize, usize)]) -> Vec<(usize, usize, bool)> {
    let basic = !name.is_empty() && name.chars().all(is_word);
    let needle = if basic { name.to_string() } else { format!("'{name}'") };
    let mut out = Vec::new();
    let mut at = from;
    while let Some(i) = text.get(at..).and_then(|t| t.find(&needle)) {
        let (s, e) = (at + i, at + i + needle.len());
        at = e;
        let before = text[..s].chars().next_back();
        let after = text[e..].chars().next();
        if basic && (before.is_some_and(|c| is_word(c) || c == '\'') || after.is_some_and(|c| is_word(c) || c == '\'')) {
            continue;
        }
        if skip.iter().any(|(a, b)| s >= *a && s < *b) {
            continue;
        }
        let prev: String = text[..s].trim_end().chars().rev().take_while(|c| is_word(*c)).collect::<Vec<_>>().into_iter().rev().collect();
        out.push((s, e, DECLARING.contains(&prev.as_str())));
    }
    out
}

fn range_of(text: &str, start: usize, end: usize) -> Range {
    let pos = |o: usize| {
        let line = text[..o].matches('\n').count() as u32;
        let col = text[..o].rsplit('\n').next().unwrap_or("").encode_utf16().count() as u32;
        Position::new(line, col)
    };
    Range::new(pos(start), pos(end))
}

/// Where the element named by `segments` (outermost first) is declared in `text`: each segment is searched after
/// the one before it, a declaration (`part def X`) before a mere mention, and a segment the text does not hold
/// (a package that is a directory) is passed over. `None` unless the last segment is found.
pub(super) fn declaration(text: &str, segments: &[&str]) -> Option<Range> {
    let skip = comments(text);
    let (mut from, mut last) = (0, None);
    for (i, seg) in segments.iter().enumerate() {
        let occ = occurrences(text, seg, from, &skip);
        let hit = occ.iter().find(|o| o.2).or_else(|| occ.first()).copied();
        match hit {
            Some((s, e, _)) => {
                from = e;
                last = (i + 1 == segments.len()).then_some((s, e));
            }
            None => last = None,
        }
    }
    last.map(|(s, e)| range_of(text, s, e))
}

/// The segments of `elem`'s qualified name below the submodel package that holds it.
fn segments_below_submodel<'a>(store: &LspStore, elem: &'a RawElement) -> Vec<&'a str> {
    let root = store
        .elements
        .iter()
        .filter(|e| e.frontmatter.sysml_submodel == Some(true) && elem.qualified_name.starts_with(&format!("{}::", e.qualified_name)))
        .map(|e| e.qualified_name.len() + 2)
        .max()
        .unwrap_or(0);
    elem.qualified_name[root..].split("::").collect()
}

/// Where `elem`, read from a `.sysml` file, is declared in it.
pub(super) fn element_range(store: &LspStore, elem: &RawElement) -> Option<Range> {
    let text = std::fs::read_to_string(&elem.file_path).ok()?;
    declaration(&text, &segments_below_submodel(store, elem))
}

/// Where a finding on a `.sysml` file points: the line and column a parse error names, else the first name its
/// message quotes that the text holds (a qualified name by its declaration), else the first line.
pub(super) fn finding_range(text: &str, message: &str) -> Range {
    if let Some(r) = parse_error_position(text, message) {
        return r;
    }
    let skip = comments(text);
    let mut quoted = message.split('\'').skip(1).step_by(2);
    let found = quoted.find_map(|q| {
        if q.is_empty() || q.ends_with(".sysml") || q.ends_with(".kerml") {
            return None;
        }
        if q.contains("::") {
            let segs: Vec<&str> = q.split("::").collect();
            // The leading segments may be packages above the file; the declaration is looked for from each start.
            return (0..segs.len()).find_map(|i| declaration(text, &segs[i..]));
        }
        // An id inside quotes (`satisfy 'REQ-X';`) is the one place a quoted name is not skipped.
        let quoted_id = format!("'{q}'");
        if let Some(i) = text.find(&quoted_id) {
            return Some(range_of(text, i + 1, i + 1 + q.len()));
        }
        let occ = occurrences(text, q, 0, &skip);
        occ.iter().find(|o| o.2).or_else(|| occ.first()).map(|(s, e, _)| range_of(text, *s, *e))
    });
    found.unwrap_or_else(|| Range::new(Position::new(0, 0), Position::new(0, text.lines().next().map_or(0, |l| l.encode_utf16().count() as u32))))
}

/// `... at line L, column C: ...` of a `W541` parse error (both 1-based), to the end of that line.
fn parse_error_position(text: &str, message: &str) -> Option<Range> {
    let rest = &message[message.find(" at line ")? + " at line ".len()..];
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).collect::<String>();
    let line: u32 = digits(rest).parse().ok()?;
    let col: u32 = rest.find(", column ").and_then(|i| digits(&rest[i + ", column ".len()..]).parse().ok()).unwrap_or(1);
    let l = line.checked_sub(1)?;
    let len = text.lines().nth(l as usize).map_or(0, |s| s.encode_utf16().count() as u32);
    let c = col.saturating_sub(1).min(len);
    Some(Range::new(Position::new(l, c), Position::new(l, len.max(c))))
}

/// The element a name at `position` of a `.sysml` file means: a stable id or a qualified name as anywhere, and a
/// relative name looked up from the submodel package outward, as ingestion resolves it.
pub(super) fn resolve<'a>(store: &'a LspStore, path: &Path, token: &str) -> Option<&'a RawElement> {
    let file = path.to_string_lossy();
    let scope = store.elements.iter().find(|e| e.file_path == file).map(|e| e.qualified_name.as_str());
    match scope {
        Some(from) => store.resolver.resolve_scoped_ref(&store.elements, from, token),
        None => store.resolver.resolve_ref(&store.elements, token),
    }
}

/// Completion inside `satisfy ...` / `verify ...` of a `.sysml` file: the requirements of the model by stable id,
/// quoted as SysML needs them. `None` anywhere else.
pub(super) fn completion(store: &LspStore, text: &str, position: Position) -> Option<CompletionResponse> {
    let line = text.lines().nth(position.line as usize)?;
    let mut col = 0usize;
    let mut cut = line.len();
    for (i, c) in line.char_indices() {
        if col >= position.character as usize {
            cut = i;
            break;
        }
        col += c.len_utf16();
    }
    let prefix = &line[..cut];
    let kw = ["satisfy", "verify"].into_iter().filter_map(|k| prefix.rfind(k).map(|i| (i, k))).max()?;
    if prefix[..kw.0].chars().next_back().is_some_and(is_word) {
        return None;
    }
    let mut rest = prefix[kw.0 + kw.1.len()..].trim_start();
    if rest.len() == prefix[kw.0 + kw.1.len()..].len() && !rest.is_empty() {
        return None; // `satisfyX`
    }
    if let Some(r) = rest.strip_prefix("requirement") {
        rest = r.trim_start();
    }
    let (quoted, typed) = match rest.strip_prefix('\'') {
        Some(t) => (true, t),
        None => (false, rest),
    };
    if !typed.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    let start = Position::new(position.line, position.character - typed.encode_utf16().count() as u32 - u32::from(quoted));
    let closes = line[cut..].starts_with('\'');
    let end = Position::new(position.line, position.character + u32::from(quoted && closes));
    let items: Vec<CompletionItem> = store
        .elements
        .iter()
        .filter(|e| e.frontmatter.element_type == Some(ElementType::Requirement))
        .filter_map(|e| {
            let id = e.frontmatter.id.clone()?;
            Some(CompletionItem {
                label: id.clone(),
                detail: e.frontmatter.name.clone(),
                kind: Some(CompletionItemKind::REFERENCE),
                filter_text: Some(format!("'{id}'")),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit { range: Range::new(start, end), new_text: format!("'{id}'") })),
                ..Default::default()
            })
        })
        .collect();
    Some(CompletionResponse::Array(items))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "// part def Ghost;\npart def Sensor { out port out1; }\npart def Sys {\n    doc /* uses Sensor and s */\n    part s : Sensor;\n    satisfy 'REQ-GD-009';\n}\n";

    #[test]
    fn a_declaration_is_found_by_its_path() {
        let r = declaration(TEXT, &["Sensor"]).unwrap();
        assert_eq!((r.start.line, r.start.character, r.end.character), (1, 9, 15));
        // Nested: `s` inside `Sys`, not the `s` of a comment or of another word.
        let r = declaration(TEXT, &["Sys", "s"]).unwrap();
        assert_eq!((r.start.line, r.start.character), (4, 9));
        // A directory package above the file is passed over; a name only in a comment is not a declaration.
        assert_eq!(declaration(TEXT, &["Pkg", "Sensor", "out1"]).unwrap().start.line, 1);
        assert!(declaration(TEXT, &["Ghost"]).is_none());
        assert!(declaration(TEXT, &["Sys", "nope"]).is_none());
    }

    #[test]
    fn a_finding_sits_on_what_it_names() {
        let r = finding_range(TEXT, "unresolved satisfies reference 'REQ-GD-009'");
        assert_eq!((r.start.line, r.start.character, r.end.character), (5, 13, 23));
        assert_eq!(finding_range(TEXT, "'S::Sys' has no active TestCase").start.line, 2);
        let r = finding_range(TEXT, "SysML v2/KerML parse error in 'a/b.sysml' at line 3, column 5: expected ';'");
        assert_eq!((r.start.line, r.start.character), (2, 4));
        assert_eq!(finding_range(TEXT, "PartDef/Part has an empty documentation body").start, Position::new(0, 0));
    }
}
