//! The document structure requests (GH #385): `textDocument/documentSymbol` (the outline),
//! `textDocument/foldingRange`, and the symbol kind of each element type, shared with
//! `workspace/symbol` and the hierarchy items. Everything here reads the document as the editor holds
//! it, so ranges match the text on screen; nothing is written.

use tower_lsp::lsp_types::*;

use syscribe_model::element::ElementType;

// ── text helpers ─────────────────────────────────────────────────────────────

/// The length of `s` in UTF-16 code units (LSP's `character` unit).
pub(super) fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// The UTF-16 column of byte offset `byte` in `line`.
pub(super) fn utf16_col(line: &str, byte: usize) -> u32 {
    utf16_len(&line[..byte.min(line.len())])
}

/// The closing `---` line of the frontmatter, when the document opens with one.
pub(super) fn frontmatter_end(lines: &[&str]) -> Option<usize> {
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return None;
    }
    lines.iter().enumerate().skip(1).find(|(_, l)| l.trim_end() == "---").map(|(i, _)| i)
}

fn line_range(lines: &[&str], start: usize, end: usize) -> Range {
    let end = end.min(lines.len().saturating_sub(1)).max(start);
    let end_len = lines.get(end).map(|l| utf16_len(l)).unwrap_or(0);
    Range::new(Position::new(start as u32, 0), Position::new(end as u32, end_len))
}

/// The range of `needle` within line `i`, else the whole line.
fn span_on(lines: &[&str], i: usize, needle: &str) -> Range {
    let line = lines.get(i).copied().unwrap_or("");
    match (!needle.is_empty()).then(|| line.find(needle)).flatten() {
        Some(b) => Range::new(Position::new(i as u32, utf16_col(line, b)), Position::new(i as u32, utf16_col(line, b + needle.len()))),
        None => line_range(lines, i, i),
    }
}

// ── the frontmatter as an indentation tree ────────────────────────────────────

/// One mapping key or sequence entry of the frontmatter, located by line. A light, line-based
/// reading of the YAML (block style, as Syscribe files are written): enough to locate keys and
/// entries for the outline, the document links and the hierarchy's `fromRanges`, never to read values
/// the parser reads.
#[derive(Debug, Clone)]
pub(super) struct YNode {
    /// The key, for a mapping entry; `None` for a sequence entry.
    pub key: Option<String>,
    /// The inline value as written (quotes and a trailing comment removed).
    pub value: String,
    /// 0-based document line of the key or the `-`.
    pub line: usize,
    /// Last document line belonging to the node (its children and block-scalar lines included).
    pub end: usize,
    pub children: Vec<usize>,
}

/// The frontmatter tree: `nodes[roots[i]]` are the top-level keys.
#[derive(Debug, Default)]
pub(super) struct YTree {
    pub nodes: Vec<YNode>,
    pub roots: Vec<usize>,
}

impl YTree {
    /// The top-level node for `key`.
    pub fn top(&self, key: &str) -> Option<&YNode> {
        self.roots.iter().map(|&i| &self.nodes[i]).find(|n| n.key.as_deref() == Some(key))
    }

    /// The child of `n` keyed `key` (for a sequence entry: its own keys).
    pub fn child<'a>(&'a self, n: &YNode, key: &str) -> Option<&'a YNode> {
        n.children.iter().map(|&i| &self.nodes[i]).find(|c| c.key.as_deref() == Some(key))
    }

    /// Every node, depth first, with its ancestors' keys (outermost first).
    pub fn walk(&self) -> Vec<(Vec<&str>, &YNode)> {
        let mut out = Vec::new();
        fn go<'a>(t: &'a YTree, i: usize, path: &mut Vec<&'a str>, out: &mut Vec<(Vec<&'a str>, &'a YNode)>) {
            let n = &t.nodes[i];
            out.push((path.clone(), n));
            if let Some(k) = n.key.as_deref() {
                path.push(k);
            }
            for &c in &n.children {
                go(t, c, path, out);
            }
            if n.key.is_some() {
                path.pop();
            }
        }
        for &r in &self.roots {
            go(self, r, &mut Vec::new(), &mut out);
        }
        out
    }
}

/// `key: rest` at the start of `s`: the key and what follows the colon. Keys are plain identifiers
/// (or quoted), as in Syscribe frontmatter.
fn split_key(s: &str) -> Option<(String, &str)> {
    let (k, rest) = if let Some(q) = s.strip_prefix('"') {
        let close = q.find('"')?;
        (q[..close].to_string(), q[close + 1..].strip_prefix(':')?)
    } else {
        // The key ends at the first `:` followed by a space or the end of the line, before any space
        // (a `::` qualified name as a key keeps its colons).
        let mut at = None;
        for (i, c) in s.char_indices() {
            if c == ':' && s[i + 1..].chars().next().is_none_or(|n| n == ' ' || n == '\t') {
                at = Some(i);
                break;
            }
            if c == ' ' || c == '\t' || c == '[' || c == '{' || c == '"' || c == '\'' {
                break;
            }
        }
        let at = at?;
        (s[..at].to_string(), &s[at + 1..])
    };
    if k.is_empty() {
        return None;
    }
    Some((k, rest))
}

/// An inline value without quotes and trailing comment.
fn clean_value(v: &str) -> String {
    let v = v.trim();
    if let Some(q) = v.strip_prefix('"') {
        return q.rsplit_once('"').map(|(a, _)| a).unwrap_or(q).to_string();
    }
    if let Some(q) = v.strip_prefix('\'') {
        return q.rsplit_once('\'').map(|(a, _)| a).unwrap_or(q).to_string();
    }
    match v.find(" #") {
        Some(i) => v[..i].trim_end().to_string(),
        None => v.to_string(),
    }
}

/// Read the frontmatter of `lines` (between line 0 and `end`) as an indentation tree.
pub(super) fn ytree(lines: &[&str], end: usize) -> YTree {
    let mut t = YTree::default();
    // (indent, is a sequence entry, node index)
    let mut stack: Vec<(usize, bool, usize)> = Vec::new();
    // A block scalar (`key: |`) swallows the lines indented deeper than its key.
    let mut block: Option<usize> = None;
    let add = |t: &mut YTree, stack: &mut Vec<(usize, bool, usize)>, key: Option<String>, value: String, line: usize, indent: usize| -> usize {
        let item = key.is_none();
        while let Some(&(ind, top_item, _)) = stack.last() {
            // A compact sequence (`key:` then `- x` at the same indent) is the key's child.
            let child_of_key = ind == indent && !top_item && item;
            if ind > indent || (ind == indent && !child_of_key) {
                stack.pop();
            } else {
                break;
            }
        }
        let idx = t.nodes.len();
        t.nodes.push(YNode { key, value, line, end: line, children: Vec::new() });
        match stack.last() {
            Some(&(_, _, p)) => t.nodes[p].children.push(idx),
            None => t.roots.push(idx),
        }
        stack.push((indent, item, idx));
        idx
    };
    for (i, raw) in lines.iter().enumerate().take(end).skip(1) {
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        let s = raw.trim();
        if let Some(b) = block {
            if s.is_empty() || indent > b {
                for &(_, _, n) in &stack {
                    t.nodes[n].end = i;
                }
                continue;
            }
            block = None;
        }
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        let mut cur_indent = indent;
        let mut rest = s;
        // Sequence markers, possibly several on one line (`- - x`).
        while rest == "-" || rest.starts_with("- ") {
            let after = rest[1..].trim_start();
            let consumed = rest.len() - after.len();
            let value = if after.is_empty() || split_key(after).is_some() { String::new() } else { clean_value(after) };
            add(&mut t, &mut stack, None, value, i, cur_indent);
            cur_indent += consumed;
            rest = after;
        }
        if let Some((k, v)) = split_key(rest) {
            let v = v.trim();
            if v.starts_with('|') || v.starts_with('>') {
                block = Some(cur_indent);
            }
            add(&mut t, &mut stack, Some(k), clean_value(v), i, cur_indent);
        }
        for &(_, _, n) in &stack {
            t.nodes[n].end = i;
        }
    }
    t
}

// ── symbol kinds ──────────────────────────────────────────────────────────────

/// The symbol kind of an element type (REQ-TRS-LSP-047), for `workspace/symbol`, the outline's root
/// and the hierarchy items.
pub(super) fn kind_for(et: Option<&ElementType>) -> SymbolKind {
    use ElementType as T;
    let Some(et) = et else { return SymbolKind::OBJECT };
    match et {
        T::Package | T::LibraryPackage => SymbolKind::PACKAGE,
        T::Namespace | T::FeatureModel => SymbolKind::NAMESPACE,
        T::Requirement | T::RequirementDef | T::SafetyGoal | T::CybersecurityGoal => SymbolKind::INTERFACE,
        T::TestCase => SymbolKind::METHOD,
        T::TestPlan => SymbolKind::MODULE,
        T::ADR | T::Document => SymbolKind::STRING,
        T::PlanningItem | T::ReviewRecord => SymbolKind::EVENT,
        T::FeatureDef => SymbolKind::BOOLEAN,
        T::Configuration => SymbolKind::STRUCT,
        T::Baseline => SymbolKind::CONSTANT,
        T::StateDef => SymbolKind::ENUM,
        T::State => SymbolKind::ENUM_MEMBER,
        T::ActionDef | T::Action | T::CalculationDef | T::Calculation => SymbolKind::FUNCTION,
        T::AttributeDef | T::Attribute => SymbolKind::PROPERTY,
        T::Diagram | T::View | T::ViewDef => SymbolKind::FILE,
        other if other.name().ends_with("Def") => SymbolKind::CLASS,
        _ => SymbolKind::OBJECT,
    }
}

/// The element type a `type:` value names, if any.
pub(super) fn parse_type(s: &str) -> Option<ElementType> {
    let et: ElementType = serde_yaml::from_str(s).ok()?;
    (et != ElementType::Unknown).then_some(et)
}

/// The label of an element shown as a symbol: an id-identified type's stable id, else its name,
/// else the last segment of its qualified name.
pub(super) fn label(et: Option<&ElementType>, id: Option<&str>, name: Option<&str>, qname: &str) -> String {
    if let (Some(id), true) = (id, et.is_some_and(|t| t.is_id_identified())) {
        return id.to_string();
    }
    if let Some(n) = name.filter(|n| !n.is_empty()) {
        return n.to_string();
    }
    if let Some(id) = id {
        return id.to_string();
    }
    qname.rsplit("::").next().unwrap_or(qname).to_string()
}

// ── documentSymbol (REQ-TRS-LSP-045) ──────────────────────────────────────────

#[allow(deprecated)]
fn sym(name: String, detail: Option<String>, kind: SymbolKind, range: Range, selection: Range, children: Vec<DocumentSymbol>) -> DocumentSymbol {
    DocumentSymbol {
        name: if name.trim().is_empty() { "(unnamed)".to_string() } else { name },
        detail: detail.filter(|d| !d.is_empty()),
        kind,
        tags: None,
        deprecated: None,
        range,
        selection_range: selection,
        children: if children.is_empty() { None } else { Some(children) },
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

/// The states of a `subStates:` node, nested, with their transitions.
fn state_symbols(t: &YTree, lines: &[&str], sub: &YNode) -> Vec<DocumentSymbol> {
    let mut out = Vec::new();
    for &i in &sub.children {
        let entry = &t.nodes[i];
        if entry.key.is_some() {
            continue;
        }
        let name = t.child(entry, "name").map(|n| n.value.clone()).unwrap_or_default();
        let sel = t.child(entry, "name").map(|n| span_on(lines, n.line, &n.value)).unwrap_or_else(|| line_range(lines, entry.line, entry.line));
        let mut children: Vec<(usize, DocumentSymbol)> = Vec::new();
        if let Some(s) = t.child(entry, "subStates") {
            children.extend(state_symbols(t, lines, s).into_iter().map(|d| (d.range.start.line as usize, d)));
        }
        if let Some(tr) = t.child(entry, "transitions") {
            children.extend(transition_symbols(t, lines, tr).into_iter().map(|d| (d.range.start.line as usize, d)));
        }
        children.sort_by_key(|(l, _)| *l);
        let detail = ["isInitial", "isFinal"].iter().filter(|k| t.child(entry, k).is_some_and(|n| n.value == "true")).map(|k| k.trim_start_matches("is").to_lowercase()).collect::<Vec<_>>().join(", ");
        out.push(sym(name, Some(detail), SymbolKind::ENUM_MEMBER, line_range(lines, entry.line, entry.end), sel, children.into_iter().map(|(_, d)| d).collect()));
    }
    out
}

fn transition_symbols(t: &YTree, lines: &[&str], tr: &YNode) -> Vec<DocumentSymbol> {
    tr.children
        .iter()
        .map(|&i| &t.nodes[i])
        .filter(|e| e.key.is_none())
        .map(|e| {
            let target = t.child(e, "target").or_else(|| t.child(e, "to")).map(|n| n.value.clone()).unwrap_or_default();
            let source = t.child(e, "source").or_else(|| t.child(e, "from")).map(|n| n.value.clone());
            let name = match &source {
                Some(s) => format!("{s} → {target}"),
                None => format!("→ {target}"),
            };
            let detail = ["accept", "trigger", "guard"]
                .iter()
                .filter_map(|k| t.child(e, k).filter(|n| !n.value.is_empty()).map(|n| format!("{k}: {}", truncate(&n.value, 60))))
                .collect::<Vec<_>>()
                .join(" · ");
            sym(name, Some(detail), SymbolKind::EVENT, line_range(lines, e.line, e.end), line_range(lines, e.line, e.line), Vec::new())
        })
        .collect()
}

/// The frontmatter's top-level keys as `Field` symbols, the states of a state machine nested in
/// its `subStates:` field.
fn field_symbols(t: &YTree, lines: &[&str], state_machine: bool) -> Vec<DocumentSymbol> {
    t.roots
        .iter()
        .map(|&i| &t.nodes[i])
        .map(|n| {
            let key = n.key.clone().unwrap_or_default();
            let detail = if !n.value.is_empty() {
                truncate(&n.value, 80)
            } else {
                let entries = n.children.iter().filter(|&&c| t.nodes[c].key.is_none()).count();
                match entries {
                    0 => String::new(),
                    1 => "1 entry".to_string(),
                    k => format!("{k} entries"),
                }
            };
            let children = match key.as_str() {
                "subStates" if state_machine => state_symbols(t, lines, n),
                "transitions" if state_machine => transition_symbols(t, lines, n),
                _ => Vec::new(),
            };
            sym(key.clone(), Some(detail), SymbolKind::FIELD, line_range(lines, n.line, n.end), span_on(lines, n.line, &key), children)
        })
        .collect()
}

/// A body node under construction: its nesting level (headings 1–6, then Feature 10, Rule 11,
/// Background/Scenario 12), its symbol, and its children.
struct Open {
    level: usize,
    start: usize,
    name: String,
    detail: Option<String>,
    kind: SymbolKind,
    selection: Range,
    children: Vec<DocumentSymbol>,
}

/// The fenced blocks of the body: `(first line, last line, is a scenario block)`, document lines.
pub(super) fn fences(lines: &[&str], from: usize) -> Vec<(usize, usize, bool)> {
    let mut out = Vec::new();
    let mut open: Option<(usize, char, usize, bool)> = None;
    for (i, line) in lines.iter().enumerate().skip(from) {
        let indent = line.len() - line.trim_start().len();
        let t = line.trim_start();
        let fence = if indent < 4 && t.starts_with("```") {
            Some(('`', t.chars().take_while(|c| *c == '`').count()))
        } else if indent < 4 && t.starts_with("~~~") {
            Some(('~', t.chars().take_while(|c| *c == '~').count()))
        } else {
            None
        };
        match (open, fence) {
            (Some((s, c, n, sc)), Some((fc, fnn))) if fc == c && fnn >= n && t[fnn..].trim().is_empty() => {
                out.push((s, i, sc));
                open = None;
            }
            (None, Some((fc, fnn))) => {
                let info = t[fnn..].trim().split(|c: char| c.is_whitespace() || c == '{').next().unwrap_or("").to_ascii_lowercase();
                open = Some((i, fc, fnn, matches!(info.as_str(), "gherkin" | "feature" | "cucumber")));
            }
            _ => {}
        }
    }
    if let Some((s, _, _, sc)) = open {
        out.push((s, lines.len().saturating_sub(1), sc));
    }
    out
}

/// A Gherkin keyword line: `(level, kind, title)`.
fn gherkin(line: &str) -> Option<(usize, SymbolKind, String)> {
    let t = line.trim();
    for (kw, level, kind) in [
        ("Feature:", 10, SymbolKind::MODULE),
        ("Rule:", 11, SymbolKind::NAMESPACE),
        ("Background:", 12, SymbolKind::METHOD),
        ("Scenario Outline:", 12, SymbolKind::METHOD),
        ("Scenario:", 12, SymbolKind::METHOD),
    ] {
        if let Some(rest) = t.strip_prefix(kw) {
            let title = rest.trim();
            let name = if kw == "Background:" && title.is_empty() { "Background".to_string() } else { title.to_string() };
            return Some((level, kind, name));
        }
    }
    None
}

/// The body's headings and Gherkin structure.
fn body_symbols(lines: &[&str], from: usize) -> Vec<DocumentSymbol> {
    let fs = fences(lines, from);
    let in_code = |i: usize| fs.iter().any(|&(s, e, sc)| i >= s && i <= e && (!sc || i == s || i == e));
    let mut top: Vec<DocumentSymbol> = Vec::new();
    let mut stack: Vec<Open> = Vec::new();
    fn close(stack: &mut Vec<Open>, top: &mut Vec<DocumentSymbol>, lines: &[&str], end: usize) {
        if let Some(o) = stack.pop() {
            let s = sym(o.name, o.detail, o.kind, line_range(lines, o.start, end.max(o.start)), o.selection, o.children);
            match stack.last_mut() {
                Some(p) => p.children.push(s),
                None => top.push(s),
            }
        }
    }
    for (i, line) in lines.iter().enumerate().skip(from) {
        // The closing fence of a scenario block ends its Gherkin nodes.
        if let Some(&(_, e, true)) = fs.iter().find(|&&(_, e, sc)| sc && e == i) {
            while stack.last().is_some_and(|o| o.level >= 10) {
                close(&mut stack, &mut top, lines, e);
            }
            continue;
        }
        if in_code(i) {
            continue;
        }
        let in_scenario = fs.iter().any(|&(s, e, sc)| sc && i > s && i < e);
        let node = if let (Some(h), false) = (line.strip_prefix('#'), in_scenario) {
            let hashes = 1 + h.chars().take_while(|c| *c == '#').count();
            let rest = &line[hashes..];
            (hashes <= 6 && (rest.is_empty() || rest.starts_with(' '))).then(|| {
                let title = rest.trim().trim_end_matches('#').trim().to_string();
                (hashes, SymbolKind::STRING, title)
            })
        } else {
            gherkin(line)
        };
        let Some((level, kind, name)) = node else { continue };
        while stack.last().is_some_and(|o| o.level >= level) {
            close(&mut stack, &mut top, lines, i.saturating_sub(1));
        }
        let selection = span_on(lines, i, &name);
        stack.push(Open { level, start: i, name, detail: None, kind, selection, children: Vec::new() });
    }
    let last = lines.len().saturating_sub(1);
    while !stack.is_empty() {
        close(&mut stack, &mut top, lines, last);
    }
    top
}

/// The outline of a document (REQ-TRS-LSP-045): the element, its fields (a state machine's states
/// nested), then the body's headings and Gherkin structure. `qname` is the saved model's qualified
/// name for the file, when it has one (the fallback label).
pub(super) fn document_symbols(text: &str, qname: Option<&str>, stem: &str) -> Vec<DocumentSymbol> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let Some(fm_end) = frontmatter_end(&lines) else {
        return body_symbols(&lines, 0);
    };
    let t = ytree(&lines, fm_end);
    let value = |k: &str| t.top(k).map(|n| n.value.clone()).filter(|v| !v.is_empty());
    let et = value("type").and_then(|v| parse_type(&v));
    let (id, name) = (value("id"), value("name"));
    let root_name = label(et.as_ref(), id.as_deref(), name.as_deref(), qname.unwrap_or(stem));
    let type_text = value("type").unwrap_or_else(|| "?".to_string());
    let detail = match name.as_deref().filter(|n| *n != root_name) {
        Some(n) => format!("{type_text} · {n}"),
        None => type_text,
    };
    let selection = t
        .top("id")
        .filter(|_| id.as_deref() == Some(root_name.as_str()))
        .or_else(|| t.top("name"))
        .or_else(|| t.top("id"))
        .map(|n| span_on(&lines, n.line, &n.value))
        .unwrap_or_else(|| line_range(&lines, 0, 0));
    let state_machine = matches!(et, Some(ElementType::StateDef) | Some(ElementType::State));
    let mut children = field_symbols(&t, &lines, state_machine);
    children.extend(body_symbols(&lines, fm_end + 1));
    vec![sym(root_name, Some(detail), kind_for(et.as_ref()), line_range(&lines, 0, lines.len() - 1), selection, children)]
}

// ── foldingRange (REQ-TRS-LSP-046) ────────────────────────────────────────────

/// The frontmatter and each fenced block, as `region` folding ranges.
pub(super) fn folding_ranges(text: &str) -> Vec<FoldingRange> {
    let lines: Vec<&str> = text.lines().collect();
    let region = |s: usize, e: usize| FoldingRange {
        start_line: s as u32,
        start_character: None,
        end_line: e as u32,
        end_character: None,
        kind: Some(FoldingRangeKind::Region),
        collapsed_text: None,
    };
    let mut out = Vec::new();
    let from = match frontmatter_end(&lines) {
        Some(e) => {
            out.push(region(0, e));
            e + 1
        }
        None => 0,
    };
    out.extend(fences(&lines, from).into_iter().filter(|(s, e, _)| e > s).map(|(s, e, _)| region(s, e)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_nests_compact_and_indented_sequences() {
        let text = "---\ntype: StateDef\nsubStates:\n- name: A\n  transitions:\n    - target: B\n- name: B\nreason: |\n  line one\n  line two\nverifies: [X]\n---\n";
        let lines: Vec<&str> = text.lines().collect();
        let t = ytree(&lines, frontmatter_end(&lines).unwrap());
        let keys: Vec<_> = t.roots.iter().map(|&i| t.nodes[i].key.clone().unwrap()).collect();
        assert_eq!(keys, ["type", "subStates", "reason", "verifies"]);
        let sub = t.top("subStates").unwrap();
        assert_eq!(sub.children.len(), 2);
        let a = &t.nodes[sub.children[0]];
        assert_eq!(t.child(a, "name").unwrap().value, "A");
        let tr = t.child(a, "transitions").unwrap();
        assert_eq!(t.child(&t.nodes[tr.children[0]], "target").unwrap().value, "B");
        assert_eq!(t.top("reason").unwrap().end, 9, "the block scalar's lines belong to it");
    }

    #[test]
    fn kinds_follow_the_element_type() {
        assert_eq!(kind_for(Some(&ElementType::Requirement)), SymbolKind::INTERFACE);
        assert_eq!(kind_for(Some(&ElementType::PortDef)), SymbolKind::CLASS);
        assert_eq!(kind_for(Some(&ElementType::Part)), SymbolKind::OBJECT);
        assert_eq!(kind_for(None), SymbolKind::OBJECT);
    }

    #[test]
    fn an_unterminated_fence_folds_to_the_end() {
        let f = folding_ranges("---\ntype: X\n---\n\n```text\na\nb\n");
        assert_eq!(f.iter().map(|r| (r.start_line, r.end_line)).collect::<Vec<_>>(), [(0, 2), (4, 6)]);
    }
}
