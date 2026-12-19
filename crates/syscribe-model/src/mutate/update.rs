//! Update-fields application: merge arbitrary frontmatter field edits (and an
//! optional body replacement) into an already-read `.md` file's content.
//!
//! Promoted from `crates/syscribe/src/mcp/mod.rs::apply_update` so both the
//! MCP `update_element` tool and `syscribe-server`'s `PUT /api/elements/{*qname}`
//! route share one implementation instead of each carrying its own copy.
//! Pure string-in/string-out — callers own the file I/O and (for guarded
//! writes) the candidate-copy staging.
//!
//! Format preservation (GH #405, REQ-TRS-MCP-049): only the top-level blocks of
//! the keys named in `fields` are rewritten; comments, blank lines, quoting, key
//! order, the other keys' blocks and the body keep their bytes. When the
//! frontmatter cannot be split into top-level blocks safely the whole mapping is
//! re-serialised instead, as before (see [`apply_preserving`] for the cases).

use serde_json::Value;
use serde_yaml::{Mapping, Value as Yaml};

use crate::frontmatter::{patch_frontmatter, split_frontmatter, PatchFrontmatterError};

/// Convert a `serde_json::Value` to a `serde_yaml::Value` for frontmatter writes.
fn json_to_yaml(v: &Value) -> Yaml {
    serde_yaml::to_value(v).unwrap_or(Yaml::Null)
}

/// Merge `fields` into `content`'s YAML frontmatter mapping — an explicit JSON
/// `null` value removes the key, any other value is inserted/overwritten —
/// and optionally replace the Markdown body with `doc`.
///
/// Only the blocks of the top-level keys named in `fields` change: a changed
/// key's block (key line plus its indented continuation lines) is replaced by
/// the serialised new value, a removed key's block is deleted (comment lines
/// above it stay), and an added key is appended at the end of the frontmatter.
/// Every other byte — comments, blank lines, quoting, key order, untouched keys,
/// and the body when `doc` is `None` — is kept. Frontmatter that cannot be split
/// safely falls back to re-serialising the whole mapping; either way the result
/// parses to the same mapping.
pub fn apply_update_fields(
    content: &str,
    fields: Option<&Value>,
    doc: Option<&str>,
) -> Result<String, PatchFrontmatterError> {
    if let Some(out) = apply_preserving(content, fields, doc) {
        return Ok(out);
    }
    patch_frontmatter(content, doc, |map| merge_fields(map, fields))
}

/// Merge `fields` into a parsed frontmatter mapping: a JSON `null` removes the
/// key, any other value is inserted (an existing key keeps its position).
fn merge_fields(map: &mut Mapping, fields: Option<&Value>) {
    if let Some(Value::Object(o)) = fields {
        for (k, v) in o {
            let key = Yaml::String(k.clone());
            if v.is_null() {
                map.remove(&key);
            } else {
                map.insert(key, json_to_yaml(v));
            }
        }
    }
}

/// One top-level key's block: lines `start..end` of the frontmatter, from the
/// key line to its last content line. Blank and comment lines after the last
/// content line belong to the gap before the next key, not to the block.
struct Block {
    key: String,
    start: usize,
    end: usize,
}

/// The format-preserving update, or `None` when the frontmatter cannot be split
/// into top-level blocks safely and the caller must re-serialise the whole
/// mapping. `None` for: no frontmatter (or an opening line other than `---`), a
/// carriage return anywhere in the frontmatter, YAML that does not parse or is
/// not a mapping, a column-0 line that is not a plain `key:` (a flow-style or
/// sequence document, a complex `?` key, a quoted, anchored or tagged key, a
/// `<<` merge key, a directive or document marker), a block that does not parse
/// on its own to exactly its key and value (an alias whose anchor lives in
/// another block), and any result that would not parse to the mapping the whole
/// re-serialisation produces.
fn apply_preserving(content: &str, fields: Option<&Value>, doc: Option<&str>) -> Option<String> {
    let text = content.trim_start_matches('\u{FEFF}');
    if !text.starts_with("---\n") {
        return None;
    }
    let (Some(fm), body) = split_frontmatter(content) else { return None };
    if fm.contains('\r') {
        return None;
    }
    let Ok(Yaml::Mapping(orig)) = serde_yaml::from_str::<Yaml>(fm) else { return None };
    let mut expected = orig.clone();
    merge_fields(&mut expected, fields);

    let lines: Vec<&str> = fm.split_inclusive('\n').collect();
    let blocks = split_blocks(&lines)?;
    if blocks.len() != orig.len() {
        return None;
    }
    for b in &blocks {
        let block_text: String = lines[b.start..b.end].concat();
        let Ok(Yaml::Mapping(m)) = serde_yaml::from_str::<Yaml>(&block_text) else { return None };
        let key = Yaml::String(b.key.clone());
        if m.len() != 1 || m.get(&key).is_none() || m.get(&key) != orig.get(&key) {
            return None;
        }
    }

    let empty = serde_json::Map::new();
    let fields = match fields {
        Some(Value::Object(o)) => o,
        _ => &empty,
    };

    // Rebuild the frontmatter line by line, swapping only the named blocks.
    let mut new_fm = String::with_capacity(fm.len() + 64);
    let mut i = 0;
    let mut bi = 0;
    while i < lines.len() {
        if bi < blocks.len() && blocks[bi].start == i {
            let b = &blocks[bi];
            bi += 1;
            let old: String = lines[b.start..b.end].concat();
            match fields.get(&b.key) {
                None => new_fm.push_str(&old),
                Some(v) if v.is_null() => {}
                Some(v) => {
                    let new_val = json_to_yaml(v);
                    if orig.get(Yaml::String(b.key.clone())) == Some(&new_val) {
                        new_fm.push_str(&old);
                    } else {
                        new_fm.push_str(&render_block(&b.key, &new_val, &lines[b.start..b.end])?);
                    }
                }
            }
            i = b.end;
        } else {
            new_fm.push_str(lines[i]);
            i += 1;
        }
    }
    // Added keys, appended in the order `fields` gives them.
    for (k, v) in fields {
        if v.is_null() || orig.contains_key(Yaml::String(k.clone())) {
            continue;
        }
        let value = json_to_yaml(v);
        if !new_fm.is_empty() && !new_fm.ends_with('\n') {
            new_fm.push('\n');
        }
        // GH #596: a nested value is indented the way the file indents a value of the same kind (its
        // `  - item` lists), so the added block does not stand out from the ones around it.
        let template = blocks.iter().map(|b| &lines[b.start..b.end]).find(|old| {
            old.len() > 1 && same_kind(orig.get(Yaml::String(plain_key(old[0].trim_end_matches('\n')).unwrap_or_default())), &value)
        });
        match template {
            Some(old) => new_fm.push_str(&render_block(k, &value, old)?),
            None => {
                let mut one = Mapping::new();
                one.insert(Yaml::String(k.clone()), value);
                new_fm.push_str(&serde_yaml::to_string(&Yaml::Mapping(one)).ok()?);
            }
        }
    }

    // The frontmatter region ends without a newline unless the file had a blank
    // line before the closing `---`. Restore that, so a deleted, replaced or added
    // final block leaves no stray blank line; keep the newline only when dropping
    // it would change a value (a final `|` block scalar's line break).
    if !fm.ends_with('\n') && new_fm.ends_with('\n') {
        let trimmed = &new_fm[..new_fm.len() - 1];
        if let Some(out) = reassemble(content, fm, body, trimmed, doc, &expected) {
            return Some(out);
        }
    }
    reassemble(content, fm, body, &new_fm, doc, &expected)
}

/// Put `new_fm` in place of the frontmatter region `fm` of `content`: every
/// byte outside the region is kept, and `doc` replaces only the body. `None`
/// unless the result splits back to `new_fm` and that parses to `expected`,
/// the mapping the whole re-serialisation would write.
fn reassemble(content: &str, fm: &str, body: &str, new_fm: &str, doc: Option<&str>, expected: &Mapping) -> Option<String> {
    let base = content.as_ptr() as usize;
    let fm_start = fm.as_ptr() as usize - base;
    let fm_end = fm_start + fm.len();
    let body_start = body.as_ptr() as usize - base;
    let mut out = String::with_capacity(content.len() + 64);
    out.push_str(&content[..fm_start]);
    out.push_str(new_fm);
    match doc {
        Some(d) => {
            let between = &content[fm_end..body_start];
            out.push_str(between);
            if !between.ends_with('\n') {
                out.push_str("\n\n");
            }
            out.push_str(d);
        }
        None => out.push_str(&content[fm_end..]),
    }
    let (re_fm, _) = split_frontmatter(&out);
    if re_fm != Some(new_fm) {
        return None;
    }
    let reparsed: Yaml = if new_fm.trim().is_empty() {
        Yaml::Mapping(Mapping::new())
    } else {
        serde_yaml::from_str(new_fm).ok()?
    };
    (reparsed == Yaml::Mapping(expected.clone())).then_some(out)
}

/// Whether `a` (an existing top-level value) and `b` are both non-empty sequences or both non-empty mappings: an
/// existing block of the same kind is the indentation template for an added one.
fn same_kind(a: Option<&Yaml>, b: &Yaml) -> bool {
    match (a, b) {
        (Some(Yaml::Sequence(x)), Yaml::Sequence(y)) => !x.is_empty() && !y.is_empty(),
        (Some(Yaml::Mapping(x)), Yaml::Mapping(y)) => !x.is_empty() && !y.is_empty(),
        _ => false,
    }
}

/// Split the frontmatter lines into top-level key blocks, or `None` when a
/// column-0 line is not a plain `key:` / a continuation `-` item of one.
fn split_blocks(lines: &[&str]) -> Option<Vec<Block>> {
    let mut blocks: Vec<Block> = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim_end_matches('\n');
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue; // blank or comment: belongs to whichever block extends past it
        }
        let first = line.as_bytes()[0];
        if first == b' ' || first == b'\t' || line == "-" || line.starts_with("- ") {
            // An indented line, or a compact `- item` of the key above.
            blocks.last_mut()?.end = i + 1;
            continue;
        }
        blocks.push(Block { key: plain_key(line)?, start: i, end: i + 1 });
    }
    Some(blocks)
}

/// The key of a column-0 `key: value` line written as a plain scalar, or
/// `None` for anything else (quoted, complex, anchored, tagged, merge keys,
/// directives, document markers, flow collections, a line without `: `).
fn plain_key(line: &str) -> Option<String> {
    let first = line.chars().next()?;
    if !(first.is_alphanumeric() || first == '_') {
        return None;
    }
    let bytes = line.as_bytes();
    let colon = (0..bytes.len()).find(|&j| {
        bytes[j] == b':' && matches!(bytes.get(j + 1), None | Some(b' ') | Some(b'\t'))
    })?;
    let key = line[..colon].trim_end();
    if key.contains(" #") || key.contains("\t#") {
        return None;
    }
    Some(key.to_string())
}

/// Serialise `key: value` as the replacement for the block `old` (its lines).
/// A nested value keeps the continuation indentation the old block used; a
/// one-line value replacing a one-line block keeps that line's inline comment.
fn render_block(key: &str, value: &Yaml, old: &[&str]) -> Option<String> {
    let mut one = Mapping::new();
    one.insert(Yaml::String(key.to_string()), value.clone());
    let s = serde_yaml::to_string(&Yaml::Mapping(one)).ok()?;
    let new_lines: Vec<&str> = s.split_inclusive('\n').collect();

    if new_lines.len() == 1 && old.len() == 1 {
        if let Some(comment) = inline_comment(old[0].trim_end_matches('\n')) {
            return Some(format!("{}{}\n", s.trim_end_matches('\n'), comment));
        }
        return Some(s);
    }
    let indent_of = |l: &str| l.len() - l.trim_start_matches(' ').len();
    let content_line = |l: &str| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with('#')
    };
    let old_indent = old.iter().skip(1).find(|l| content_line(l)).map(|l| indent_of(l));
    let new_indent = new_lines.iter().skip(1).find(|l| content_line(l)).map(|l| indent_of(l));
    match (old_indent, new_indent) {
        (Some(o), Some(n)) if o > n => {
            let pad = " ".repeat(o - n);
            let mut out = String::with_capacity(s.len() + new_lines.len() * pad.len());
            for (j, l) in new_lines.iter().enumerate() {
                if j > 0 && l.trim() != "" {
                    out.push_str(&pad);
                }
                out.push_str(l);
            }
            Some(out)
        }
        _ => Some(s),
    }
}

/// The trailing inline comment of a one-line `key: value  # comment`, with the
/// whitespace before it, or `None`. A `#` counts only when the text before it
/// parses to the same value as the whole line (so a `#` inside quotes or a URL
/// fragment is never taken for a comment).
fn inline_comment(line: &str) -> Option<&str> {
    let whole: Yaml = serde_yaml::from_str(line).ok()?;
    let bytes = line.as_bytes();
    for j in 1..bytes.len() {
        if bytes[j] != b'#' || !matches!(bytes[j - 1], b' ' | b'\t') {
            continue;
        }
        let head = line[..j].trim_end();
        if serde_yaml::from_str::<Yaml>(head).ok().as_ref() == Some(&whole) {
            return Some(&line[head.len()..]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_fields_and_null_removes_key() {
        let content = "---\ntype: PartDef\nname: Widget\nstatus: draft\n---\n\nDoc body.\n";
        let fields = serde_json::json!({"name": "NewName", "status": null, "isAbstract": true});
        let out = apply_update_fields(content, Some(&fields), None).unwrap();
        assert!(out.contains("name: NewName"));
        assert!(!out.contains("status:"));
        assert!(out.contains("isAbstract: true"));
        assert!(out.contains("Doc body."));
    }

    #[test]
    fn replaces_body_when_doc_given() {
        let content = "---\ntype: PartDef\nname: Widget\n---\n\nOld body.\n";
        let out = apply_update_fields(content, None, Some("New body.\n")).unwrap();
        assert!(out.contains("New body."));
        assert!(!out.contains("Old body."));
    }

    #[test]
    fn no_fields_and_no_doc_is_a_no_op_round_trip() {
        let content = "---\ntype: PartDef\nname: Widget\n---\n\nOld body.\n";
        let out = apply_update_fields(content, None, None).unwrap();
        assert!(out.contains("name: Widget"));
        assert!(out.contains("Old body."));
    }

    // ── REQ-TRS-MCP-049 / TC-TRS-MCP-050: format-preserving updates (GH #405) ──

    /// Today's whole re-serialisation, the fallback and the reference the
    /// format-preserving path must parse equal to.
    fn reserialised(content: &str, fields: Option<&Value>, doc: Option<&str>) -> String {
        patch_frontmatter(content, doc, |map| merge_fields(map, fields)).unwrap()
    }

    fn fm_value(content: &str) -> serde_yaml::Value {
        let (fm, _) = crate::frontmatter::split_frontmatter(content);
        serde_yaml::from_str(fm.unwrap_or("")).unwrap()
    }

    const COMMENTED: &str = concat!(
            "---\n",
            "# Engine controller\n",
            "type: PartDef   # SysML part def\n",
            "name: 'Engine Controller'\n",
            "\n",
            "# lifecycle\n",
            "status: draft  # pending review\n",
            "tags:\n",
            "  - \"engine\"\n",
            "  - ecu\n",
            "---\n",
            "\n",
            "Body text.\n",
        );

    #[test]
    fn preserve_comments_kept() {
        let fields = serde_json::json!({"status": "approved"});
        let out = apply_update_fields(COMMENTED, Some(&fields), None).unwrap();
        assert_eq!(out, COMMENTED.replace("status: draft  # pending review", "status: approved  # pending review"));
    }

    #[test]
    fn preserve_quoting_kept() {
        let content = "---\ntype: PartDef\nname: 'Single'\nalias: \"Double\"\nstatus: draft\n---\nBody\n";
        let fields = serde_json::json!({"status": "review"});
        let out = apply_update_fields(content, Some(&fields), None).unwrap();
        assert_eq!(out, "---\ntype: PartDef\nname: 'Single'\nalias: \"Double\"\nstatus: review\n---\nBody\n");
    }

    #[test]
    fn preserve_nested_list_replaced() {
        let content = concat!(
            "---\n",
            "type: PartDef\n",
            "# the features\n",
            "features:\n",
            "  - name: mass   # kg\n",
            "    type: ScalarValues::Real\n",
            "\n",
            "  # second\n",
            "  - name: power\n",
            "    unit: W\n",
            "\n",
            "# trailing note\n",
            "status: draft\n",
            "---\n",
            "Body\n",
        );
        let fields = serde_json::json!({"features": [{"name": "torque", "unit": "Nm"}]});
        let out = apply_update_fields(content, Some(&fields), None).unwrap();
        assert_eq!(
            out,
            concat!(
            "---\n",
            "type: PartDef\n",
            "# the features\n",
            "features:\n",
            "  - name: torque\n",
            "    unit: Nm\n",
            "\n",
            "# trailing note\n",
            "status: draft\n",
            "---\n",
            "Body\n",
        )
        );
        assert_eq!(fm_value(&out), fm_value(&reserialised(content, Some(&fields), None)));
    }

    #[test]
    fn preserve_key_removed() {
        let fields = serde_json::json!({"status": null});
        let out = apply_update_fields(COMMENTED, Some(&fields), None).unwrap();
        // The comment line above the removed key is kept.
        assert_eq!(out, COMMENTED.replace("status: draft  # pending review\n", ""));
        // Removing the last key leaves no stray blank line before the closing `---`.
        let content = "---\ntype: PartDef # t\nstatus: draft\n---\nBody\n";
        let out = apply_update_fields(content, Some(&fields), None).unwrap();
        assert_eq!(out, "---\ntype: PartDef # t\n---\nBody\n");
    }

    #[test]
    fn preserve_key_added() {
        let fields = serde_json::json!({"isAbstract": true});
        let out = apply_update_fields(COMMENTED, Some(&fields), None).unwrap();
        assert_eq!(out, COMMENTED.replace("  - ecu\n---", "  - ecu\nisAbstract: true\n---"));
    }

    /// GH #596: an added list is indented like the file's lists; a file with compact lists gets compact ones.
    #[test]
    fn preserve_key_added_follows_the_list_indentation() {
        let content = "---\nname: \"A: b\"\nachieves:\n  - REQ-X-001\n---\n\nBody.\n";
        let fields = serde_json::json!({"questions": [{"id": "Q1", "text": "Which: one?"}]});
        let out = apply_update_fields(content, Some(&fields), None).unwrap();
        assert_eq!(out, "---\nname: \"A: b\"\nachieves:\n  - REQ-X-001\nquestions:\n  - id: Q1\n    text: 'Which: one?'\n---\n\nBody.\n");
        let compact = "---\nname: x\nachieves:\n- REQ-X-001\n---\n";
        let out = apply_update_fields(compact, Some(&serde_json::json!({"tags": ["a"]})), None).unwrap();
        assert_eq!(out, "---\nname: x\nachieves:\n- REQ-X-001\ntags:\n- a\n---\n");
        // No list to follow: serde_yaml's own layout.
        let out = apply_update_fields("---\nname: x\n---\n", Some(&serde_json::json!({"tags": ["a"]})), None).unwrap();
        assert_eq!(out, "---\nname: x\ntags:\n- a\n---\n");
    }

    #[test]
    fn preserve_body_untouched() {
        let content = "---\ntype: PartDef # t\nname: W\n---\n\n\n  Indented body.\n\n---\nnot frontmatter: x\n";
        let fields = serde_json::json!({"name": "X"});
        let out = apply_update_fields(content, Some(&fields), None).unwrap();
        assert_eq!(out, content.replace("name: W", "name: X"));
        // `doc` replaces only the body; the frontmatter text is untouched.
        let out = apply_update_fields(content, None, Some("New body.\n")).unwrap();
        assert_eq!(out, "---\ntype: PartDef # t\nname: W\n---\n\n\nNew body.\n");
    }

    #[test]
    fn preserve_unchanged_value_is_not_rewritten() {
        let content = "---\ntype: PartDef\ntags: [a, b]   # flow\n---\nBody\n";
        let fields = serde_json::json!({"tags": ["a", "b"]});
        assert_eq!(apply_update_fields(content, Some(&fields), None).unwrap(), content);
    }

    #[test]
    fn preserve_nested_map_block_replaced() {
        let content = "---\ntype: Diagram\nlayout:\n    A: {x: 1, y: 2}\n    # pinned\n    B:\n        x: 3\n        y: 4\nname: D\n---\n";
        let fields = serde_json::json!({"layout": {"A": {"x": 5, "y": 6}}});
        let out = apply_update_fields(content, Some(&fields), None).unwrap();
        assert_eq!(out, "---\ntype: Diagram\nlayout:\n    A:\n      x: 5\n      y: 6\nname: D\n---\n");
    }

    /// Inputs the format-preserving path cannot split safely: the output is
    /// exactly today's whole re-serialisation.
    #[test]
    fn fallback_unsafe_frontmatter_reserialises() {
        let cases = [
            "---\n{type: PartDef, name: W}\n---\nBody\n",                       // flow map at the top
            "---\ntype: PartDef\nbase: &b {x: 1}\nother: *b\n---\nBody\n",      // anchor / alias across blocks
            "---\ntype: PartDef\n<<: {x: 1}\n---\nBody\n",                      // merge key
            "---\n? type\n: PartDef\n---\nBody\n",                              // complex key
            "---\n\"type\": PartDef\nname: W\n---\nBody\n",                     // quoted key
            "---\r\ntype: PartDef\r\nname: W\r\n---\r\nBody\r\n",               // CRLF
            "---\n- a\n- b\n---\nBody\n",                                       // sequence document
            "---\ntype: PartDef\nnote: |\n  line\n---\nBody\n",                  // final block scalar: appending changes its value
            "---\nnot: [valid\n---\nBody\n",                                    // does not parse
            "no frontmatter\n",                                                 // no frontmatter
        ];
        let fields = serde_json::json!({"name": "New", "status": "draft"});
        for c in cases {
            let out = apply_update_fields(c, Some(&fields), None).unwrap();
            assert_eq!(out, reserialised(c, Some(&fields), None), "input: {c:?}");
        }
    }

    /// The written frontmatter parses to the same mapping as today's whole
    /// re-serialisation, across a range of inputs and edits.
    #[test]
    fn fallback_equivalence_with_reserialisation() {
        let inputs = [
            COMMENTED,
            "---\ntype: PartDef\nname: W\n---\n\nBody\n",
            "---\ntype: PartDef\nfeatures:\n- name: a\n  type: Real\n- name: b\nstatus: draft\n---\n",
            "---\ntype: PartDef\ndoc: |\n  multi\n  # not a comment\n\n  line\nname: W\n---\nB\n",
            "---\ntype: PartDef\nname: >-\n  folded\n  text\nx: 1 # one\n---\nB\n",
            "---\ntype: PartDef\nurl: http://example.com/a#b\nk: 'it''s # here'\n---\nB\n",
            "---\ntype: PartDef\nflow: [a,\n  b, c]\nmap: {a: 1,\n  b: 2}\n---\nB\n",
            "---\ntype: PartDef\nanchored: &a [1, 2]\nname: W\n---\nB\n",
            "---\ntype: PartDef\nempty:\nnull_v: ~\nname: W\n---\nB\n",
            "---\ntype: PartDef\n# only comments after\n\n---\nB\n",
            "---\ntype: PartDef\nname: W\n\n---\nB\n",
            "---\n{type: PartDef}\n---\nB\n",
            "---\ntype: PartDef\ntagged: !foo bar\nname: W\n---\nB\n",
            "---\ntype: PartDef\nk: v\n---",
            "---\ntype: PartDef\nnote: |\n  ---\n  inside\nname: W\n---\nB\n",
        ];
        let edits = [
            serde_json::json!({"name": "New name: with colon"}),
            serde_json::json!({"name": null, "status": "approved"}),
            serde_json::json!({"features": [{"name": "m", "unit": "kg"}], "doc": "x\ny\n"}),
            serde_json::json!({"type": "Part", "anchored": null, "x": {"a": [1, 2]}}),
            serde_json::json!({"k": "true", "url": 12, "flow": null, "map": {"z": null}}),
            serde_json::json!({"empty": "", "null_v": "#hash", "tagged": [true]}),
            serde_json::json!({}),
        ];
        let mut preserved = 0;
        for input in inputs {
            for e in &edits {
                let out = apply_update_fields(input, Some(e), None).unwrap();
                preserved += usize::from(apply_preserving(input, Some(e), None).is_some());
                let reference = reserialised(input, Some(e), None);
                // The mapping the whole re-serialisation serialises.
                let merged = match serde_yaml::from_str::<serde_yaml::Value>(crate::frontmatter::split_frontmatter(input).0.unwrap()) {
                    Ok(serde_yaml::Value::Mapping(mut m)) => {
                        merge_fields(&mut m, Some(e));
                        serde_yaml::Value::Mapping(m)
                    }
                    _ => fm_value(&reference),
                };
                assert_eq!(fm_value(&out), merged, "input {input:?} edit {e}");
                // Re-reading the re-serialised file gives the same mapping, except
                // where the re-serialisation itself loses the line break of a final
                // `|` block scalar (its closing `---` eats it); there the
                // format-preserving output is the faithful one.
                if fm_value(&reference) == merged {
                    assert_eq!(fm_value(&out), fm_value(&reference), "input {input:?} edit {e}");
                }
                // Keys the edit does not name keep their original text.
                if !e.as_object().unwrap().contains_key("type") && out != reference {
                    assert!(out.contains("type: PartDef"), "input {input:?} edit {e}: {out}");
                }
            }
        }
        // Only the flow-map document falls back; every other case is preserved.
        assert_eq!(preserved, (inputs.len() - 1) * edits.len());
    }
}
