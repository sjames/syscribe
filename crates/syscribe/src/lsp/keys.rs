//! Frontmatter keys in the editor (GH #381): key completion (`REQ-TRS-LSP-017`), element skeletons
//! (`REQ-TRS-LSP-018`), hover on a key (`REQ-TRS-LSP-019`) and enumerated-value hints
//! (`REQ-TRS-LSP-020`), all from the field catalogue of [`super::fields`].
//!
//! Every function here reads the document text it is given (the editor's buffer when the document
//! is open), never the model files, so a key typed but not yet saved is completed.

use std::path::Path;

use tower_lsp::lsp_types::*;

use syscribe_model::element::RawElement;
use syscribe_model::resolver::STABLE_ID_KINDS;

use super::fields::{catalogue, EntryKey, EnumValue, FieldInfo};
use super::store::LspStore;

// ── Document shape ────────────────────────────────────────────────────────────────────────

/// The frontmatter of `lines`: the index of the opening `---` and of the closing one (the end
/// of the document while it is still being typed).
fn frontmatter(lines: &[&str]) -> Option<(usize, usize)> {
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return None;
    }
    let close = lines.iter().enumerate().skip(1).find(|(_, l)| l.trim_end() == "---").map(|(i, _)| i).unwrap_or(lines.len());
    Some((0, close))
}

fn in_frontmatter(lines: &[&str], line: usize) -> bool {
    frontmatter(lines).is_some_and(|(open, close)| line > open && (line < close || close == lines.len()))
}

/// The key of a `key: …` line, its column, and the column of its colon.
fn line_key(line: &str) -> Option<(&str, usize, usize)> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let (lead, rest) = match rest.strip_prefix("- ") {
        Some(r) => (indent + 2, r.trim_start()),
        None => (indent, rest),
    };
    let lead = lead + (line[lead..].len() - line[lead..].trim_start().len());
    let end = rest.find(':')?;
    let key = &rest[..end];
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let after = &rest[end + 1..];
    if !(after.is_empty() || after.starts_with(' ')) {
        return None;
    }
    Some((key, lead, lead + end))
}

/// The top-level key whose block holds `line` (the nearest column-0 key at or above it).
fn top_key<'a>(lines: &[&'a str], line: usize) -> Option<(&'a str, usize)> {
    let (open, _) = frontmatter(lines)?;
    for i in (open + 1..=line.min(lines.len().saturating_sub(1))).rev() {
        let l = lines[i];
        if l.is_empty() || l.starts_with(char::is_whitespace) || l.starts_with('#') || l.starts_with("- ") || l.trim_end() == "-" {
            continue;
        }
        return line_key(l).map(|(k, _, _)| (k, i));
    }
    None
}

/// The element type the document declares in its `type:`, canonically spelled.
pub(super) fn doc_type(lines: &[&str]) -> Option<&'static str> {
    let (open, close) = frontmatter(lines)?;
    let v = lines[open + 1..close].iter().find_map(|l| l.strip_prefix("type:"))?;
    crate::typehelp::resolve_type(v.trim().trim_matches(|c| c == '"' || c == '\''))
}

/// The type of the document: its own `type:`, else the model's element for the file.
fn enclosing_type(store: &LspStore, path: &Path, lines: &[&str]) -> Option<&'static str> {
    doc_type(lines).or_else(|| {
        let p = path.to_string_lossy();
        let e = store.elements.iter().find(|e| e.file_path == p)?;
        crate::typehelp::resolve_type(crate::query::type_label(e.frontmatter.element_type.as_ref()?))
    })
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Where a key is being typed: the enclosing top-level field (`None` at column 0) and the
/// `[start, end)` columns of the partial key under the cursor.
struct KeyPos<'a> {
    field: Option<&'a str>,
    line: usize,
    start: usize,
    end: usize,
}

fn key_position<'a>(lines: &[&'a str], line: usize, col: usize) -> Option<KeyPos<'a>> {
    if !in_frontmatter(lines, line) {
        return None;
    }
    let text = lines.get(line).copied().unwrap_or("");
    if text.contains(':') || text.trim_start().starts_with('#') || !text.is_ascii() {
        return None;
    }
    let col = col.min(text.len());
    let indent = text.len() - text.trim_start().len();
    let rest = &text[indent..];
    let (dash, word_start) = if let Some(r) = rest.strip_prefix("- ") {
        (true, text.len() - r.trim_start().len())
    } else if rest == "-" {
        (true, text.len())
    } else {
        (false, indent)
    };
    if col < word_start || !text[word_start..col].chars().all(is_word) {
        return None;
    }
    let end = col + text[col..].chars().take_while(|c| is_word(*c)).count();
    if !text[end..].trim().is_empty() {
        return None;
    }
    if indent == 0 && !dash {
        return Some(KeyPos { field: None, line, start: word_start, end });
    }
    let (field, _) = top_key(lines, line)?;
    Some(KeyPos { field: Some(field), line, start: word_start, end })
}

/// The top-level keys the frontmatter already sets.
fn present_keys<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    let Some((open, close)) = frontmatter(lines) else { return Vec::new() };
    lines[open + 1..close].iter().filter(|l| !l.starts_with(char::is_whitespace) && !l.starts_with('-')).filter_map(|l| line_key(l).map(|(k, _, _)| k)).collect()
}

/// The keys already set in the list entry (or mapping) holding `line`, at the cursor's indentation.
fn sibling_keys<'a>(lines: &[&'a str], line: usize, top: usize) -> Vec<&'a str> {
    let indent_of = |l: &str| l.len() - l.trim_start().len();
    let text = lines.get(line).copied().unwrap_or("");
    let mut out = Vec::new();
    if text.trim_start().starts_with('-') {
        return out; // a new entry
    }
    let indent = indent_of(text);
    for l in lines[top + 1..line.min(lines.len())].iter().rev() {
        let li = indent_of(l);
        if l.trim_start().starts_with("- ") && li + 2 <= indent {
            if li + 2 == indent {
                if let Some((k, _, _)) = line_key(l) {
                    out.push(k);
                }
            }
            break;
        }
        if li < indent {
            break;
        }
        if li == indent {
            if let Some((k, _, _)) = line_key(l) {
                out.push(k);
            }
        }
    }
    for l in lines.iter().skip(line + 1) {
        let li = indent_of(l);
        if li < indent || (l.trim_start().starts_with("- ") && li + 2 <= indent) || l.trim_end() == "---" {
            break;
        }
        if li == indent {
            if let Some((k, _, _)) = line_key(l) {
                out.push(k);
            }
        }
    }
    out
}

// ── Item construction ─────────────────────────────────────────────────────────────────────

fn md(s: String) -> Documentation {
    Documentation::MarkupContent(MarkupContent { kind: MarkupKind::Markdown, value: s })
}

fn escape_choice(v: &str) -> String {
    v.chars().flat_map(|c| if matches!(c, '$' | '}' | '\\' | ',' | '|') { vec!['\\', c] } else { vec![c] }).collect()
}

fn choice(values: &[String]) -> String {
    format!("${{1|{}|}}", values.iter().map(|v| escape_choice(v)).collect::<Vec<_>>().join(","))
}

fn is_list(ty: &str) -> bool {
    let t = ty.trim().to_ascii_lowercase();
    t.starts_with("list") && !t.contains(" or ")
}

fn is_map(ty: &str) -> bool {
    ty.trim().to_ascii_lowercase().starts_with("map")
}

fn is_bool(ty: &str) -> bool {
    ty.trim().eq_ignore_ascii_case("bool")
}

/// The snippet a top-level field inserts.
fn field_snippet(f: &FieldInfo<'_>) -> String {
    let n = f.name;
    let values: Vec<String> = f.values.iter().map(|v| v.value.clone()).collect();
    let scaffold = |keys: &[EntryKey], lead: &str, cont: &str| {
        let mut ks: Vec<&EntryKey> = keys.iter().filter(|k| !k.optional).collect();
        if ks.is_empty() {
            ks = keys.iter().take(1).collect();
        }
        ks.iter()
            .enumerate()
            .map(|(i, k)| {
                let v = if k.values.is_empty() { format!("${}", i + 1) } else { choice(&k.values).replacen("${1|", &format!("${{{}|", i + 1), 1) };
                format!("{}{}: {}", if i == 0 { lead } else { cont }, k.name, v)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    if is_list(&f.row.ty) {
        if f.entry_keys.is_empty() {
            format!("{n}:\n  - $0")
        } else {
            format!("{n}:\n{}", scaffold(&f.entry_keys, "  - ", "    "))
        }
    } else if is_map(&f.row.ty) && !f.entry_keys.is_empty() {
        format!("{n}:\n{}", scaffold(&f.entry_keys, "  ", "  "))
    } else if !values.is_empty() {
        format!("{n}: {}", choice(&values))
    } else if is_bool(&f.row.ty) {
        format!("{n}: ${{1|true,false|}}")
    } else {
        format!("{n}: $0")
    }
}

fn values_md(values: &[EnumValue]) -> String {
    values
        .iter()
        .map(|v| match &v.meaning {
            Some(m) => format!("- `{}` — {}", v.value, m),
            None => format!("- `{}`", v.value),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn entry_keys_md(keys: &[EntryKey]) -> String {
    keys.iter()
        .map(|k| {
            let mut s = format!("`{}{}`", k.name, if k.optional { "?" } else { "" });
            if !k.values.is_empty() {
                s.push_str(&format!(" ({})", k.values.join(" \\| ")));
            }
            s
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// How many governing codes a hover lists before pointing at the rest.
const MAX_CODES: usize = 8;

/// The documentation of a field on `ty`: description, values, entry keys, codes.
fn field_md(ty: &str, f: &FieldInfo<'_>, with_codes: bool) -> String {
    let cat = catalogue();
    let applies = f.row.applies.covers(ty);
    let mut s = String::new();
    let kind = if f.row.ty.is_empty() { String::new() } else { format!(" · {}", f.row.ty) };
    let req = if !applies {
        format!("not a field of {ty} (applies to {})", f.row.applies_text)
    } else if f.required {
        format!("**required** for {ty}")
    } else {
        format!("optional for {ty}")
    };
    s.push_str(&format!("**`{}`**{kind} · {req}", f.name));
    if !f.row.description.is_empty() {
        s.push_str(&format!("\n\n{}", f.row.description));
    }
    if !f.values.is_empty() {
        s.push_str(&format!("\n\n**Values**\n\n{}", values_md(&f.values)));
    }
    if !f.entry_keys.is_empty() {
        s.push_str(&format!("\n\n**Entry keys:** {}", entry_keys_md(&f.entry_keys)));
    }
    if with_codes {
        let codes = cat.codes(f.name);
        if !codes.is_empty() {
            s.push_str("\n\n**Validation**\n");
            for (c, d) in codes.iter().take(MAX_CODES) {
                s.push_str(&format!("\n- `{c}` {d}"));
            }
            if codes.len() > MAX_CODES {
                s.push_str(&format!("\n- … and {} more (`syscribe help --search {}`)", codes.len() - MAX_CODES, f.name));
            }
        }
    }
    s.push_str(&format!("\n\n_`syscribe spec fields` — {}_", f.row.section));
    s
}

fn key_items(pos: &KeyPos<'_>, ty: &str, lines: &[&str]) -> Option<Vec<CompletionItem>> {
    let cat = catalogue();
    let range = Range::new(Position::new(pos.line as u32, pos.start as u32), Position::new(pos.line as u32, pos.end as u32));
    let edit = |text: String| Some(CompletionTextEdit::Edit(TextEdit { range, new_text: text }));
    match pos.field {
        None => {
            let present = present_keys(lines);
            let items = cat
                .fields_for(ty)
                .into_iter()
                .filter(|f| !present.contains(&f.name))
                .map(|f| CompletionItem {
                    label: f.name.to_string(),
                    kind: Some(CompletionItemKind::FIELD),
                    detail: Some(format!("{}{}", if f.row.ty.is_empty() { "field" } else { f.row.ty.as_str() }, if f.required { " · required" } else { "" })),
                    documentation: Some(md(field_md(ty, &f, false))),
                    sort_text: Some(format!("{}_{}", if f.required { 0 } else { 1 }, f.name)),
                    filter_text: Some(f.name.to_string()),
                    insert_text_format: Some(InsertTextFormat::SNIPPET),
                    insert_text: Some(field_snippet(&f)),
                    text_edit: edit(field_snippet(&f)),
                    ..Default::default()
                })
                .collect();
            Some(items)
        }
        Some(field) => {
            let keys = cat.entry_keys(ty, field);
            if keys.is_empty() {
                return None;
            }
            let (_, top) = top_key(lines, pos.line)?;
            let present = sibling_keys(lines, pos.line, top);
            let items = keys
                .iter()
                .enumerate()
                .filter(|(_, k)| !present.contains(&k.name.as_str()))
                .map(|(i, k)| {
                    let snippet = if k.values.is_empty() { format!("{}: $0", k.name) } else { format!("{}: {}", k.name, choice(&k.values)) };
                    let mut doc = format!("Key of a `{field}:` entry{}.", if k.optional { "" } else { " (required)" });
                    if !k.values.is_empty() {
                        doc.push_str(&format!("\n\nValues: {}", k.values.iter().map(|v| format!("`{v}`")).collect::<Vec<_>>().join(", ")));
                    }
                    CompletionItem {
                        label: k.name.clone(),
                        kind: Some(CompletionItemKind::FIELD),
                        detail: Some(format!("{field}: entry key{}", if k.optional { "" } else { " · required" })),
                        documentation: Some(md(doc)),
                        sort_text: Some(format!("{}_{i:03}", if k.optional { 1 } else { 0 })),
                        filter_text: Some(k.name.clone()),
                        insert_text_format: Some(InsertTextFormat::SNIPPET),
                        insert_text: Some(snippet.clone()),
                        text_edit: edit(snippet),
                        ..Default::default()
                    }
                })
                .collect();
            Some(items)
        }
    }
}

// ── Value hints ──────────────────────────────────────────────────────────────────────────

fn value_items(field: &str, values: Vec<EnumValue>) -> Vec<CompletionItem> {
    values
        .into_iter()
        .enumerate()
        .map(|(i, v)| CompletionItem {
            label: v.value.clone(),
            kind: Some(CompletionItemKind::ENUM_MEMBER),
            detail: Some(v.meaning.clone().unwrap_or_else(|| format!("a value of `{field}`"))),
            documentation: v.meaning.map(|m| md(format!("`{field}: {}` — {m}", v.value))),
            sort_text: Some(format!("{i:03}")),
            ..Default::default()
        })
        .collect()
}

/// Enumerated values for the value of the key on `line` (a top-level field, or a key of an entry).
fn value_position(lines: &[&str], line: usize, col: usize, ty: &str) -> Option<Vec<CompletionItem>> {
    if !in_frontmatter(lines, line) {
        return None;
    }
    let text = lines.get(line)?;
    let (key, lead, colon) = line_key(text)?;
    if col <= colon {
        return None;
    }
    let cat = catalogue();
    if lead == 0 {
        let values = cat.values(ty, key);
        return (!values.is_empty()).then(|| value_items(key, values));
    }
    let (field, _) = top_key(lines, line)?;
    let k = cat.entry_keys(ty, field).into_iter().find(|k| k.name == key)?;
    (!k.values.is_empty()).then(|| value_items(key, k.values.into_iter().map(|v| EnumValue { value: v, meaning: None }).collect()))
}

// ── Skeletons ─────────────────────────────────────────────────────────────────────────────

/// What a document holds, for skeletons: nothing, or a `type:` line and nothing else.
enum Shape<'a> {
    Empty,
    TypeOnly(&'a str),
}

fn shape<'a>(lines: &[&'a str]) -> Option<Shape<'a>> {
    let content: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && *l != "---").collect();
    match content.as_slice() {
        [] => Some(Shape::Empty),
        [one] => one.strip_prefix("type:").map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'')).map(|v| if v.is_empty() { Shape::Empty } else { Shape::TypeOnly(v) }),
        _ => None,
    }
}

pub(super) fn is_basic_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && s.chars().all(is_word)
}

/// What choosing a new id needs, read once per request: every id in use or live-reserved, and
/// for each type the id prefixes (`REQ-FX`) its elements use in the new file's directory.
pub(super) struct IdContext {
    taken: std::collections::HashSet<String>,
    /// The highest number in use after each prefix (`REQ-FX` → 3), as `next-id` counts it.
    highest: std::collections::HashMap<String, u32>,
    areas: std::collections::HashMap<&'static str, std::collections::BTreeMap<String, usize>>,
    stem: String,
}

impl IdContext {
    pub(super) fn new(store: &LspStore, path: &Path) -> Self {
        Self::over(&store.elements, &store.model_root, path)
    }

    /// As [`IdContext::new`], over `elements` (the saved model with unsaved buffers laid over it).
    pub(super) fn over(elements: &[RawElement], model_root: &Path, path: &Path) -> Self {
        let mut taken = syscribe_model::reserved_ids::taken_ids(elements);
        let loc = syscribe_model::reserved_ids::locate(model_root);
        let (ttl, _) = syscribe_model::reserved_ids::ttl_config(model_root);
        let now = syscribe_model::reserved_ids::now_epoch();
        // Read only: the reservation store is neither pruned nor created here.
        taken.extend(syscribe_model::reserved_ids::read(&loc).unwrap_or_default().into_iter().filter(|r| !r.is_expired(ttl, now)).map(|r| r.id));
        let dir = path.parent().map(|d| d.canonicalize().unwrap_or_else(|_| d.to_path_buf()));
        let mut areas: std::collections::HashMap<&'static str, std::collections::BTreeMap<String, usize>> = Default::default();
        for e in elements {
            if Path::new(&e.file_path).parent() != dir.as_deref() {
                continue;
            }
            let (Some(et), Some(id)) = (e.frontmatter.element_type.as_ref(), &e.frontmatter.id) else { continue };
            let ty = crate::query::type_label(et);
            let Some((_, prefix, numeric)) = STABLE_ID_KINDS.iter().find(|(t, _, _)| *t == ty) else { continue };
            let area = match id.rsplit_once('-') {
                Some((a, n)) if *numeric && n.bytes().all(|b| b.is_ascii_digit()) => a.to_string(),
                _ => prefix.to_string(),
            };
            *areas.entry(ty).or_default().entry(area).or_default() += 1;
        }
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // One pass instead of one `next_number` scan per type (a skeleton list names every type).
        let mut highest: std::collections::HashMap<String, u32> = Default::default();
        for id in &taken {
            if let Some((area, n)) = id.rsplit_once('-') {
                if let Ok(n) = n.parse::<u32>() {
                    let h = highest.entry(area.to_string()).or_default();
                    *h = (*h).max(n);
                }
            }
        }
        Self { taken: taken.into_iter().collect(), highest, areas, stem }
    }

    /// The id a new `ty` element gets: the file stem when it is a valid, unused id of the type;
    /// else the next free id (`next-id` logic) for the prefix most used by `ty` elements in the
    /// same directory, or the type's own prefix.
    fn new_id(&self, ty: &str, prefix: &str) -> String {
        let stem = &self.stem;
        if stem.starts_with(&format!("{prefix}-")) && syscribe_model::resolver::is_stable_id(stem) && !self.taken.contains(stem) {
            return stem.clone();
        }
        let area = self.area_of(ty).unwrap_or_else(|| prefix.to_string());
        self.next_in(&area)
    }

    /// The next free id after `area` (`REQ-FX` → `REQ-FX-004`), as `next-id <area>` computes it: after
    /// every id in use and every live reservation. Nothing is reserved.
    pub(super) fn next_in(&self, area: &str) -> String {
        let n = self.highest.get(area.trim_end_matches('-')).copied().unwrap_or(0) + 1;
        syscribe_model::reserved_ids::format_id(area, n)
    }

    /// True when `id` is in use or live-reserved.
    pub(super) fn is_taken(&self, id: &str) -> bool {
        self.taken.contains(id)
    }

    /// The id prefix (`REQ-FX`) most used by `ty` elements in the directory this context was made for.
    pub(super) fn area_of(&self, ty: &str) -> Option<String> {
        self.areas.get(ty).and_then(|c| c.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(a, _)| a.clone()))
    }
}

/// The skeleton of `ty` for the file `path`, as a snippet: `syscribe template <ty>` with its
/// placeholder id replaced by an unused one (or its `name:` by the file stem), and every other
/// placeholder reference left in the frontmatter (a `-PREFIX-` id such as a TestCase's
/// `verifies:` target) made a tab stop for the author to fill.
pub(super) fn skeleton(ids: &IdContext, ty: &str, path: &Path) -> Option<String> {
    let template = crate::query::template_str(ty)?;
    let mut text = template.to_string();
    let lines: Vec<&str> = template.lines().collect();
    let (_, close) = frontmatter(&lines)?;
    let id_line = lines[..close].iter().find_map(|l| l.strip_prefix("id:")).map(|v| v.trim().to_string());
    let kind = STABLE_ID_KINDS.iter().find(|(t, _, _)| *t == ty);
    if let (Some(ph), Some((_, prefix, _))) = (&id_line, kind) {
        let id = ids.new_id(ty, prefix);
        text = text.replace(ph.as_str(), &id);
    } else if let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| is_basic_name(s) && s != "_index") {
        if let Some(old) = lines[..close].iter().find(|l| l.starts_with("name:")) {
            text = text.replacen(old, &format!("name: {stem}"), 1);
        }
    }
    Some(tab_stops(&text, ty))
}

/// Split `value` (the text after `key:`) into the value and a trailing ` # comment`.
fn split_comment(value: &str) -> (&str, &str) {
    match value.find(" #") {
        Some(p) => (&value[..p], &value[p..]),
        None => (value, ""),
    }
}

/// Escape `text` as a snippet and make each placeholder reference left in the frontmatter a tab
/// stop. An example value of a reference field (`typedBy: SomePackage::SomePartDef`, the keys of
/// a Configuration's `features:`, a Zone's `members:` items) becomes an empty tab stop, so a
/// skeleton inserted and left unfilled names nothing that does not exist. A `-PREFIX-` placeholder
/// id in a reference field (`fromZone: ZN-PREFIX-001`, GH #383) is an empty stop too, except a
/// `TestCase`'s `verifies:` target, which keeps its text as the stop's placeholder (a test case
/// must name what it verifies); a `-PREFIX-` placeholder anywhere else keeps its text as well.
/// Commented lines are kept as they are.
fn tab_stops(text: &str, ty: &str) -> String {
    let escape = |l: &str| l.replace('\\', "\\\\").replace('$', "\\$").replace('}', "\\}");
    let lines: Vec<&str> = text.lines().collect();
    let close = frontmatter(&lines).map(|(_, c)| c).unwrap_or(0);
    let mut n = 0;
    let mut out: Vec<String> = Vec::new();
    // A `-PREFIX-` placeholder in this reference field keeps its text as a placeholder.
    let keeps_placeholder = |key: &str| ty == "TestCase" && key == "verifies";
    // The reference field whose indented entries follow: whether its one empty stop is out, and
    // whether its `-PREFIX-` placeholders stay.
    let mut ref_block: Option<(bool, bool)> = None;
    for (i, l) in lines.iter().enumerate() {
        let in_fm = i > 0 && i < close;
        let comment = l.trim_start().starts_with('#');
        if in_fm && !comment && !l.starts_with(char::is_whitespace) {
            ref_block = None;
            if let Some((key, value)) = l.split_once(':') {
                let key = key.trim();
                let (v, rest) = split_comment(value);
                if super::completion::is_reference_field(key, ty) && !(v.contains("PREFIX") && keeps_placeholder(key)) {
                    if v.trim().is_empty() {
                        ref_block = Some((false, keeps_placeholder(key)));
                    } else {
                        n += 1;
                        let stop = if v.trim_start().starts_with('[') { format!("[${{{n}}}]") } else { format!("${{{n}}}") };
                        let pad = &v[v.trim_end().len()..];
                        out.push(format!("{key}: {stop}{pad}{}", escape(rest)));
                        continue;
                    }
                }
            }
        } else if in_fm && !comment {
            if let Some((done, keep)) = ref_block {
                // An indented example entry of a reference field: one empty stop for the whole block.
                if !(keep && l.contains("PREFIX")) {
                    if !done {
                        n += 1;
                        let indent = &l[..l.len() - l.trim_start().len()];
                        let stop = if l.trim_start().starts_with("- ") { format!("{indent}- ${{{n}}}") } else { format!("{indent}${{{n}}}") };
                        out.push(stop);
                        ref_block = Some((true, keep));
                    }
                    continue;
                }
            }
        }
        let mut e = escape(l);
        if in_fm && !comment {
            let tok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':');
            let mut from = 0;
            while let Some(p) = e[from..].find("PREFIX") {
                let p = from + p;
                let s = e[..p].rfind(|c: char| !tok(c)).map(|x| x + 1).unwrap_or(0);
                let t = p + e[p..].find(|c: char| !tok(c)).unwrap_or(e.len() - p);
                n += 1;
                let stop = format!("${{{n}:{}}}", &e[s..t]);
                e.replace_range(s..t, &stop);
                from = s + stop.len();
            }
        }
        out.push(e);
    }
    let mut s = out.join("\n");
    if text.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// A skeleton snippet as plain text, every tab stop left empty (GH #384): what a file created by a
/// quick fix holds. A frontmatter line that held only an emptied stop (`typedBy: ${1}`, a `- ${2}`
/// entry) is dropped, and so is a key left with no value and no entries, so the text names no
/// element and keeps no `-PREFIX-` placeholder reference.
pub(super) fn plain(snippet: &str) -> String {
    let lines: Vec<&str> = snippet.lines().collect();
    let close = frontmatter(&lines).map(|(_, c)| c).unwrap_or(0);
    let mut out: Vec<(String, bool)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let mut text = String::new();
        let mut had_stop = false;
        let cs: Vec<char> = l.chars().collect();
        let mut j = 0;
        while j < cs.len() {
            match cs[j] {
                '\\' if j + 1 < cs.len() => {
                    text.push(cs[j + 1]);
                    j += 2;
                }
                '$' if cs.get(j + 1) == Some(&'{') => {
                    // `${n}` or `${n:placeholder}`: emptied.
                    had_stop = true;
                    let mut k = j + 2;
                    while k < cs.len() && cs[k] != '}' {
                        k += if cs[k] == '\\' { 2 } else { 1 };
                    }
                    j = k + 1;
                }
                c => {
                    text.push(c);
                    j += 1;
                }
            }
        }
        let in_fm = i > 0 && i < close;
        let t = text.split(" #").next().unwrap_or("").trim();
        if in_fm && had_stop && (t == "-" || t.ends_with(':') || t.ends_with(": []") || t.is_empty()) {
            continue;
        }
        out.push((text, in_fm));
    }
    // A top-level key whose entries were all dropped is left with no value: drop it too.
    let mut kept: Vec<String> = Vec::new();
    for (k, (line, in_fm)) in out.iter().enumerate() {
        let core = line.split(" #").next().unwrap_or("").trim_end();
        let bare_key = *in_fm && !line.starts_with(char::is_whitespace) && !line.trim_start().starts_with('#') && core.ends_with(':');
        if bare_key {
            let next = out.get(k + 1).map(|(l, _)| l.as_str()).unwrap_or("");
            if !next.starts_with(char::is_whitespace) || next.trim().is_empty() {
                continue;
            }
        }
        kept.push(line.clone());
    }
    let mut s = kept.join("\n");
    if snippet.ends_with('\n') {
        s.push('\n');
    }
    s
}

fn skeleton_items(store: &LspStore, path: &Path, lines: &[&str], position: Position) -> Vec<CompletionItem> {
    let Some(shape) = shape(lines) else { return Vec::new() };
    let types: Vec<&str> = match shape {
        Shape::Empty => crate::mcp::known_type_names().into_iter().chain(crate::typehelp::PSEUDO_TYPES.iter().copied()).filter(|t| *t != "Overlay").collect(),
        Shape::TypeOnly(v) => match crate::typehelp::resolve_type(v) {
            Some(t) => vec![t],
            None => crate::mcp::known_type_names().into_iter().filter(|t| t.to_ascii_lowercase().starts_with(&v.to_ascii_lowercase())).collect(),
        },
    };
    let line = position.line as usize;
    let cur = lines.get(line).copied().unwrap_or("");
    let cur_len = cur.encode_utf16().count() as u32;
    let last = lines.len().saturating_sub(1);
    let end = Position::new(last as u32, lines.get(last).map(|l| l.encode_utf16().count()).unwrap_or(0) as u32);
    let mut extra = Vec::new();
    if line > 0 && line <= lines.len() {
        extra.push(TextEdit { range: Range::new(Position::new(0, 0), Position::new(line as u32, 0)), new_text: String::new() });
    }
    // Everything after the cursor line, including its line break.
    if line < last {
        extra.push(TextEdit { range: Range::new(Position::new(line as u32, cur_len), end), new_text: String::new() });
    }
    let prefix: String = cur.chars().take(position.character as usize).collect();
    let ids = IdContext::new(store, path);
    types
        .into_iter()
        .filter_map(|t| {
            let text = skeleton(&ids, t, path)?;
            let label = format!("{t} (skeleton)");
            let new_text = if line < last { text.trim_end_matches('\n').to_string() } else { text.clone() };
            Some(CompletionItem {
                label: label.clone(),
                kind: Some(CompletionItemKind::SNIPPET),
                detail: Some(format!("a new {t}: `syscribe template {t}`")),
                documentation: Some(md(format!("```markdown\n{}\n```", text.lines().take(14).collect::<Vec<_>>().join("\n")))),
                sort_text: Some(format!("0_{t}")),
                filter_text: Some(if prefix.contains("type:") { format!("{prefix} {label}") } else { label.clone() }),
                insert_text_format: Some(InsertTextFormat::SNIPPET),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range: Range::new(Position::new(line as u32, 0), Position::new(line as u32, cur_len)),
                    new_text,
                })),
                additional_text_edits: (!extra.is_empty()).then(|| extra.clone()),
                ..Default::default()
            })
        })
        .collect()
}

// ── Entry points ──────────────────────────────────────────────────────────────────────────

/// What this module offers at a position.
pub(super) struct Answer {
    /// Whole-element skeletons, put first whatever else is offered.
    pub skeletons: Vec<CompletionItem>,
    /// Key candidates at a key position, and whether they take precedence over the product-line
    /// completion (always at column 0 and in a `features:` entry of a non-`Configuration`; inside
    /// other entries the product-line contexts such as `requires:`/`parameterBindings:` win).
    pub keys: Option<(Vec<CompletionItem>, bool)>,
    /// Enumerated values at a value position.
    pub values: Option<Vec<CompletionItem>>,
}

pub(super) fn completion(store: &LspStore, path: &Path, text: &str, position: Position) -> Answer {
    let lines: Vec<&str> = text.lines().collect();
    let skeletons = skeleton_items(store, path, &lines, position);
    let (line, col) = (position.line as usize, position.character as usize);
    let Some(ty) = enclosing_type(store, path, &lines) else { return Answer { skeletons, keys: None, values: None } };
    let keys = key_position(&lines, line, col).and_then(|pos| {
        // A Configuration's `features:` keys are feature names (the product-line completion).
        if pos.field == Some("features") && ty == "Configuration" {
            return None;
        }
        let first = pos.field.is_none() || pos.field == Some("features");
        key_items(&pos, ty, &lines).map(|items| (items, first))
    });
    let values = if keys.is_none() { value_position(&lines, line, col, ty) } else { None };
    Answer { skeletons, keys, values }
}

/// Hover on a frontmatter key: the field (or entry key) documentation.
pub(super) fn hover(store: &LspStore, path: &Path, text: &str, position: Position) -> Option<Hover> {
    let lines: Vec<&str> = text.lines().collect();
    let (line, col) = (position.line as usize, position.character as usize);
    if !in_frontmatter(&lines, line) {
        return None;
    }
    let l = lines.get(line)?;
    let (key, lead, colon) = line_key(l)?;
    if col < lead || col > colon {
        return None;
    }
    let ty = enclosing_type(store, path, &lines).unwrap_or("");
    let cat = catalogue();
    let range = Some(Range::new(Position::new(line as u32, lead as u32), Position::new(line as u32, colon as u32)));
    if lead == 0 {
        let f = cat.field(ty, key)?;
        return Some(Hover { contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: field_md(ty, &f, true) }), range });
    }
    let (field, _) = top_key(&lines, line)?;
    let k = cat.entry_keys(ty, field).into_iter().find(|k| k.name == key)?;
    let mut s = format!("**`{key}`** · key of a `{field}:` entry · {}", if k.optional { "optional" } else { "**required**" });
    if !k.values.is_empty() {
        s.push_str(&format!("\n\n**Values**\n\n{}", k.values.iter().map(|v| format!("- `{v}`")).collect::<Vec<_>>().join("\n")));
    }
    if let Some(f) = cat.field(ty, field) {
        if !f.row.description.is_empty() {
            s.push_str(&format!("\n\n`{field}`: {}", f.row.description));
        }
    }
    Some(Hover { contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: s }), range })
}
