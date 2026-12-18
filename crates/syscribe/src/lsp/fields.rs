//! The frontmatter field catalogue behind key completion, skeletons, key hover and value hints
//! (GH #381, `REQ-TRS-LSP-021`).
//!
//! Nothing here is a hand-kept list of fields. The catalogue is parsed once, on first use, from
//! the sources `syscribe` already ships:
//!
//! - the frontmatter tables of `prompts/spec/fields.md` (`syscribe spec fields`): field names, the
//!   types a row applies to (its "Applies to" cell, or the type named in the section heading),
//!   value type, description, entry keys (`{a, b?: x|y}`) and enumerated values (`` `a` · `b` ``);
//! - its "Enumerated values" table: a one-line meaning per value;
//! - the type table behind `help <Type>` and MCP `describe_type` (`crate::mcp::type_field_specs`):
//!   requiredness and enums of the core types;
//! - the validator's status vocabularies (`syscribe_model::hints::status_vocabulary`);
//! - the validation catalogue (`syscribe spec validation`): the codes whose row names a field;
//! - `syscribe_model::feature_keys::KEYS`: the keys of a `features:` entry.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use serde_json::Value;
use syscribe_model::element::ElementType;
use syscribe_model::resolver::STABLE_ID_KINDS;

/// Which element types a field row applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applies {
    /// Every element type.
    All,
    /// These element types (canonical type names).
    Types(BTreeSet<String>),
    /// Not a top-level field of an element: a key of an entry (`features:` entry, a parameter, a
    /// diagram shape) or of a special file (an imported base file).
    Entry,
    /// The row names no type (the "Additional fields" rows citing a spec section): documented on
    /// hover, never offered as a key.
    Unknown,
}

/// A key of a list entry or mapping value, from a `{a, b?: x|y}` group of the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryKey {
    pub name: String,
    pub optional: bool,
    pub values: Vec<String>,
}

/// One row of the field reference that names the field.
#[derive(Debug, Clone)]
pub struct Row {
    pub section: String,
    pub applies_text: String,
    pub applies: Applies,
    /// The value type (`list`, `string`, `map`, …); empty when the table has no Type column.
    pub ty: String,
    pub description: String,
    pub required: bool,
    pub removed: bool,
    pub entry_keys: Vec<EntryKey>,
    /// Enumerated values listed in the row, with the parenthetical meaning when every value has one.
    pub values: Vec<(String, Option<String>)>,
}

/// A value of an enumerated field, with its one-line meaning when the reference gives one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumValue {
    pub value: String,
    pub meaning: Option<String>,
}

/// The field as it applies to one element type.
#[derive(Debug, Clone)]
pub struct FieldInfo<'a> {
    pub name: &'a str,
    pub row: &'a Row,
    pub required: bool,
    pub values: Vec<EnumValue>,
    pub entry_keys: Vec<EntryKey>,
}

struct Meaning {
    applies: Applies,
    value: String,
    meaning: String,
}

pub struct Catalogue {
    rows: BTreeMap<String, Vec<Row>>,
    meanings: HashMap<String, Vec<Meaning>>,
    codes: HashMap<String, Vec<(String, String)>>,
}

/// The catalogue, built on first use.
pub fn catalogue() -> &'static Catalogue {
    static CAT: OnceLock<Catalogue> = OnceLock::new();
    CAT.get_or_init(|| {
        let fields = crate::spec::SECTIONS.iter().find(|(n, _)| *n == "fields").map(|(_, t)| *t).unwrap_or("");
        let validation = crate::spec::SECTIONS.iter().find(|(n, _)| *n == "validation").map(|(_, t)| *t).unwrap_or("");
        build(fields, validation)
    })
}

// ── Type vocabulary ──────────────────────────────────────────────────────────────────────────

/// Every type name a row may name: the element types plus the pseudo-types (`Overlay`).
fn known_types() -> &'static Vec<&'static str> {
    static K: OnceLock<Vec<&'static str>> = OnceLock::new();
    K.get_or_init(|| {
        let mut v = crate::mcp::known_type_names();
        v.extend(crate::typehelp::PSEUDO_TYPES.iter().copied());
        v
    })
}

fn is_stable(t: &str) -> bool {
    STABLE_ID_KINDS.iter().any(|(ty, _, _)| *ty == t)
}

fn set(it: impl IntoIterator<Item = impl Into<String>>) -> BTreeSet<String> {
    it.into_iter().map(Into::into).collect()
}

fn defs() -> BTreeSet<String> {
    set(known_types().iter().filter(|t| t.ends_with("Def") && **t != "FeatureDef").copied())
}

fn usages() -> BTreeSet<String> {
    set(known_types().iter().filter(|t| syscribe_model::feature_keys::is_usage_kind(t) && !is_stable(t)).copied())
}

fn case_types() -> BTreeSet<String> {
    set(known_types().iter().filter(|t| t.trim_end_matches("Def").ends_with("Case") && !is_stable(t)).copied())
}

fn architecture() -> BTreeSet<String> {
    set(["PartDef", "Part", "InterfaceDef", "Interface", "PortDef", "Port", "ConnectionDef", "Connection", "ActionDef", "Action", "StateDef", "State"])
}

/// The types a category word of an "Applies to" cell stands for.
fn category(word: &str) -> Option<BTreeSet<String>> {
    Some(match word {
        "Def" | "OccurrenceDef" => defs(),
        "Usage" | "Occurrence" | "Occurrence usage" => usages(),
        "structural elements" => set(["PartDef", "Part"]),
        "architecture elements" | "Any architecture element" => architecture(),
        "Req" => set(["Requirement", "RequirementDef"]),
        "TC" => set(["TestCase"]),
        "Case" => set(case_types().into_iter().filter(|t| !t.ends_with("Def"))),
        "CaseDef" => set(case_types().into_iter().filter(|t| t.ends_with("Def"))),
        "case types" => case_types(),
        "Viewpoint" => set(["ViewpointDef"]),
        "CalcDef" => set(["CalculationDef"]),
        "ConnDef" => set(["ConnectionDef"]),
        "IntfDef" => set(["InterfaceDef"]),
        "Gate" => set(["FaultTreeGate"]),
        "Event" => set(["FaultTreeEvent"]),
        "Package" => set(["Package", "LibraryPackage", "Namespace"]),
        _ => return None,
    })
}

/// Words that make a part of an "Applies to" cell a key of an entry, not of an element.
const ENTRY_WORDS: &[&str] = &["entry", "row", "parameter", "feature", "shape", "Base file", "usage ("];

/// Parse an "Applies to" cell.
pub fn parse_applies(cell: &str) -> Applies {
    let c = cell.replace(['`', '*'], "");
    let c = c.trim();
    let lc = c.to_ascii_lowercase();
    if c.is_empty() || c == "—" || lc.starts_with("spec ") {
        return Applies::Unknown;
    }
    if let Some(s) = category(c) {
        return Applies::Types(s);
    }
    let first = lc.split(|ch: char| !ch.is_ascii_alphabetic()).next().unwrap_or("");
    if first == "all" || (first == "any" && !lc.contains("architecture")) {
        return Applies::All;
    }
    let mut types = BTreeSet::new();
    if lc.contains("id-identified") {
        types.extend(STABLE_ID_KINDS.iter().map(|(t, _, _)| t.to_string()));
    }
    let mut entry = false;
    for part in c.split(['/', ',', ';', '+', '(', ')']).flat_map(|p| p.split(" or ")) {
        let part = part.trim();
        if part.is_empty() || part.starts_with("id-identified") {
            continue;
        }
        if let Some(s) = category(part) {
            types.extend(s);
            continue;
        }
        if ENTRY_WORDS.iter().any(|w| part.contains(w)) {
            entry = true;
            continue;
        }
        let words: Vec<&str> = part.split_whitespace().map(|w| w.trim_matches(|ch: char| !ch.is_ascii_alphanumeric())).collect();
        if let Some(t) = words.iter().find_map(|w| known_types().iter().find(|t| **t == *w)) {
            if let Some(s) = category(t) {
                types.extend(s);
            } else {
                types.insert(t.to_string());
            }
        } else if let Some(s) = words.iter().find_map(|w| category(w)) {
            types.extend(s);
        }
    }
    if !types.is_empty() {
        Applies::Types(types)
    } else if entry {
        Applies::Entry
    } else {
        Applies::Unknown
    }
}

impl Applies {
    pub fn covers(&self, ty: &str) -> bool {
        match self {
            Applies::All => true,
            Applies::Types(s) => s.contains(ty),
            Applies::Entry | Applies::Unknown => false,
        }
    }
}

// ── Table parsing ─────────────────────────────────────────────────────────────────────────────

/// Split a Markdown table row on unescaped `|`; `\|` becomes `|` in the cell.
fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|');
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut out = vec![String::new()];
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                out.last_mut().unwrap().push('|');
            }
            '|' => out.push(String::new()),
            _ => out.last_mut().unwrap().push(ch),
        }
    }
    out.into_iter().map(|c| c.trim().to_string()).collect()
}

/// The backticked spans of `s`.
fn spans(s: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut rest = 0;
    while let Some(a) = s[rest..].find('`') {
        let start = rest + a + 1;
        let Some(b) = s[start..].find('`') else { break };
        out.push((start - 1, start + b + 1, &s[start..start + b]));
        rest = start + b + 1;
    }
    out
}

fn is_ident(s: &str) -> bool {
    let mut ch = s.chars();
    ch.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && ch.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A value word of an enumeration: letters, digits, `_`, `-`, `.`.
fn is_value(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// The first run of two or more backticked values joined by `·` or `|`, each optionally followed by
/// a parenthetical meaning (kept only when every value of the run has one).
fn parse_values(cell: &str) -> Vec<(String, Option<String>)> {
    let sp = spans(cell);
    let mut i = 0;
    while i < sp.len() {
        let mut run: Vec<(String, Option<String>)> = Vec::new();
        let mut j = i;
        loop {
            let (_, end, v) = sp[j];
            if !is_value(v) {
                break;
            }
            let mut after = &cell[end..];
            let mut meaning = None;
            let trimmed = after.trim_start();
            if let Some(p) = trimmed.strip_prefix('(') {
                if let Some(close) = p.find(')') {
                    meaning = Some(p[..close].trim().to_string());
                    after = &p[close + 1..];
                }
            }
            run.push((v.to_string(), meaning));
            let next = after.trim_start();
            let joined = next.starts_with('·') || next.starts_with('|');
            if !joined || j + 1 >= sp.len() {
                break;
            }
            // The next span must follow the separator directly.
            let sep_end = cell.len() - next.len() + next.chars().next().map(char::len_utf8).unwrap_or(0);
            if cell[sep_end..sp[j + 1].0].trim().is_empty() {
                j += 1;
            } else {
                break;
            }
        }
        if run.len() >= 2 {
            if run.iter().any(|(_, m)| m.is_none() || m.as_deref().is_some_and(|m| m.contains('`'))) {
                run.iter_mut().for_each(|(_, m)| *m = None);
            }
            return run;
        }
        i = j + 1;
    }
    Vec::new()
}

/// The keys of every `{…}` group of `cell` (not `{{…}}`, nor a group after `→`/`->`/`<key>:`,
/// which describes the values of a map rather than one entry).
fn parse_entry_keys(cell: &str) -> Vec<EntryKey> {
    let mut out: Vec<EntryKey> = Vec::new();
    let b = cell.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'{' || b.get(i + 1) == Some(&b'{') || (i > 0 && b[i - 1] == b'{') {
            i += 1;
            continue;
        }
        let before = cell[..i].trim_end_matches([' ', '`']);
        let skip = before.ends_with('→') || before.ends_with("->") || before.ends_with(">:");
        // The matching close brace.
        let mut depth = 0;
        let mut end = None;
        for (k, ch) in cell[i..].char_indices() {
            match ch {
                '{' | '[' | '(' => depth += 1,
                '}' | ']' | ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i + k);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        if skip {
            // The field is a map keyed by data (`<target>: {…}`): its own entries have no fixed keys.
            return Vec::new();
        }
        {
            for piece in split_top(&cell[i + 1..end]) {
                let (k, v) = match piece.split_once(':') {
                    Some((k, v)) => (k.trim(), Some(v.trim())),
                    None => (piece.trim(), None),
                };
                let optional = k.ends_with('?');
                let k = k.trim_end_matches('?');
                if !is_ident(k) || out.iter().any(|e| e.name == k) {
                    continue;
                }
                let values: Vec<String> = v
                    .map(|v| v.split('|').map(|x| x.trim().trim_matches('`').to_string()).collect::<Vec<_>>())
                    .filter(|vs| vs.len() >= 2 && vs.iter().all(|x| is_value(x)))
                    .unwrap_or_default();
                out.push(EntryKey { name: k.to_string(), optional, values });
            }
        }
        i = end + 1;
    }
    out
}

/// Split on `,` outside brackets.
fn split_top(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (k, ch) in s.char_indices() {
        match ch {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[start..k]);
                start = k + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn starts_required(s: &str) -> bool {
    let s = s.trim_start().to_ascii_lowercase();
    s.starts_with("**required")
}

/// The field names of a field cell: each backticked identifier.
fn field_names(cell: &str) -> Vec<String> {
    spans(cell).into_iter().map(|(_, _, s)| s).filter(|s| is_ident(s)).map(String::from).collect()
}

/// Build the catalogue from the field reference and the validation catalogue texts.
pub fn build(fields_md: &str, validation_md: &str) -> Catalogue {
    let mut rows: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    let mut meanings: HashMap<String, Vec<Meaning>> = HashMap::new();
    let mut section = String::new();
    let mut header: Option<Vec<String>> = None;
    let mut prev_table = false;
    for line in fields_md.lines() {
        if line.starts_with("## `.syscribe.toml`") {
            break;
        }
        if let Some(h) = line.strip_prefix("## ") {
            section = h.trim().to_string();
            header = None;
        }
        if !line.trim_start().starts_with('|') {
            prev_table = false;
            continue;
        }
        let c = cells(line);
        if !prev_table {
            prev_table = true;
            header = Some(c);
            continue;
        }
        if c.iter().all(|x| x.chars().all(|ch| matches!(ch, '-' | ':' | ' '))) {
            continue; // the separator row
        }
        let Some(h) = &header else { continue };
        let col = |name: &str| h.iter().position(|x| x.eq_ignore_ascii_case(name)).and_then(|i| c.get(i)).map(String::as_str);
        let names = field_names(c.first().map(String::as_str).unwrap_or(""));
        if names.is_empty() {
            continue;
        }
        // The "Enumerated values" table: one meaning per value.
        if let (Some(v), Some(m)) = (col("Value"), col("Meaning")) {
            let applies = parse_applies(col("Applies to").unwrap_or("All"));
            for n in &names {
                meanings.entry(n.clone()).or_default().push(Meaning {
                    applies: applies.clone(),
                    value: v.trim_matches('`').to_string(),
                    meaning: m.to_string(),
                });
            }
            continue;
        }
        let applies_text = col("Applies to").map(String::from).unwrap_or_else(|| section.clone());
        let applies = match col("Applies to") {
            Some(a) => parse_applies(a),
            // A table with no "Applies to" column applies to the type its heading names.
            None => {
                let words: Vec<&str> = section.split(|ch: char| !ch.is_ascii_alphanumeric()).collect();
                let ts: BTreeSet<String> = words.iter().filter(|w| known_types().contains(w)).map(|w| w.to_string()).collect();
                if ts.is_empty() {
                    Applies::Unknown
                } else {
                    Applies::Types(ts)
                }
            }
        };
        let ty_cell = col("Type").unwrap_or("").to_string();
        let default = col("Default").unwrap_or("");
        // The description: the Notes column (or an unnamed last column); else a cell past the
        // header's columns; else the text after "absent — " in the Default column.
        let description = col("Notes")
            .or_else(|| h.iter().position(|x| x.is_empty()).and_then(|i| c.get(i)).map(String::as_str))
            .map(String::from)
            .or_else(|| (c.len() > h.len()).then(|| c.last().cloned().unwrap_or_default()))
            .or_else(|| default.split_once(" — ").map(|(_, d)| d.to_string()))
            .unwrap_or_default();
        let required = starts_required(default) || starts_required(&description) || starts_required(&ty_cell);
        let removed = description.contains("**REMOVED");
        let entry_keys = { let mut k = parse_entry_keys(&description); for e in parse_entry_keys(&ty_cell) { if !k.iter().any(|x| x.name == e.name) { k.push(e); } } k };
        let mut values = parse_values(&ty_cell);
        if values.is_empty() {
            values = parse_values(&description);
        }
        // Several names in one cell (`date` / `approver`): a positional type when the Type cell
        // has as many ` / `-separated parts.
        let tys: Vec<&str> = ty_cell.split(" / ").collect();
        for (k, n) in names.iter().enumerate() {
            let ty = if names.len() > 1 && tys.len() == names.len() { tys[k].to_string() } else { ty_cell.clone() };
            rows.entry(n.clone()).or_default().push(Row {
                section: section.clone(),
                applies_text: applies_text.clone(),
                applies: applies.clone(),
                ty,
                description: description.clone(),
                required,
                removed,
                entry_keys: if names.len() > 1 { Vec::new() } else { entry_keys.clone() },
                values: if names.len() > 1 { Vec::new() } else { values.clone() },
            });
        }
    }

    // The validation codes whose row names a field (`field`, `field:` or `field: value`).
    let mut codes: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for line in validation_md.lines() {
        let l = line.trim();
        if !l.starts_with('|') {
            continue;
        }
        let c = cells(l);
        let Some(code) = c.first().map(|x| x.trim_matches('`')) else { continue };
        let is_code = code.len() >= 4 && matches!(code.as_bytes()[0], b'E' | b'W' | b'I') && code[1..].bytes().all(|b| b.is_ascii_digit());
        if !is_code {
            continue;
        }
        let desc = c.last().cloned().unwrap_or_default();
        let first = desc.split(". ").next().unwrap_or(&desc).to_string();
        let mut seen = BTreeSet::new();
        for (_, _, s) in spans(l) {
            let name = s.split([':', ' ', '.', '[']).next().unwrap_or("");
            if rows.contains_key(name) && seen.insert(name.to_string()) {
                codes.entry(name.to_string()).or_default().push((code.to_string(), first.clone()));
            }
        }
    }
    for v in codes.values_mut() {
        // Errors first, then warnings, then the rest; by code within each.
        v.sort_by_key(|(c, _)| (match c.as_bytes()[0] { b'E' => 0, b'W' => 1, _ => 2 }, c.clone()));
        v.dedup_by(|a, b| a.0 == b.0);
    }
    Catalogue { rows, meanings, codes }
}

// ── Queries ─────────────────────────────────────────────────────────────────────────────────

/// The `help <Type>` / `describe_type` spec of `field` for `ty`: `(required, enum)`.
fn core_spec(ty: &str, field: &str) -> Option<(bool, Vec<String>)> {
    crate::mcp::type_field_specs(ty).into_iter().find(|f| f["name"].as_str() == Some(field)).map(|f| {
        let required = f["required"].as_bool().unwrap_or(false);
        let en = f["enum"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        (required, en)
    })
}

fn element_type(ty: &str) -> Option<ElementType> {
    serde_json::from_value::<ElementType>(Value::String(ty.to_string())).ok()
}

impl Catalogue {
    /// Every field name the catalogue knows.
    #[cfg(test)]
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.rows.keys().map(String::as_str)
    }

    #[cfg(test)]
    pub fn rows(&self, name: &str) -> &[Row] {
        self.rows.get(name).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The governing validation codes of `field`: `(code, first sentence)`, errors first.
    pub fn codes(&self, field: &str) -> &[(String, String)] {
        self.codes.get(field).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The row of `name` that applies to `ty`, else (for hover) the first row.
    fn row_for(&self, ty: &str, name: &str, any: bool) -> Option<&Row> {
        let rows = self.rows.get(name)?;
        rows.iter().find(|r| r.applies.covers(ty) && !r.removed).or_else(|| if any { rows.first() } else { None })
    }

    /// The one-line meaning of `value` of `field` on `ty`.
    fn meaning(&self, ty: &str, field: &str, value: &str) -> Option<String> {
        let ms = self.meanings.get(field)?;
        ms.iter().find(|m| m.value == value && m.applies.covers(ty)).or_else(|| ms.iter().find(|m| m.value == value)).map(|m| m.meaning.clone())
    }

    /// The enumerated values of `field` on `ty`, each with its meaning.
    pub fn values(&self, ty: &str, field: &str) -> Vec<EnumValue> {
        let row = self.row_for(ty, field, true);
        // The `help <Type>` / `describe_type` enum first (REQ-TRS-LSP-009), then the validator's status
        // vocabulary for the types that table does not cover, then the reference itself.
        let mut vals: Vec<String> = core_spec(ty, field).map(|(_, en)| en).unwrap_or_default();
        if vals.is_empty() && field == "status" {
            if let Some(v) = element_type(ty).and_then(|et| syscribe_model::hints::status_vocabulary(&et)) {
                vals = v.iter().map(|s| s.to_string()).collect();
            }
        }
        if vals.is_empty() {
            if let Some(r) = row {
                vals = r.values.iter().map(|(v, _)| v.clone()).collect();
            }
        }
        if vals.is_empty() {
            if let Some(ms) = self.meanings.get(field) {
                let applicable: Vec<&Meaning> = ms.iter().filter(|m| m.applies.covers(ty)).collect();
                let pick = if applicable.is_empty() { ms.iter().collect() } else { applicable };
                for m in pick {
                    if !vals.contains(&m.value) {
                        vals.push(m.value.clone());
                    }
                }
            }
        }
        vals.into_iter()
            .map(|v| {
                let meaning = self
                    .meaning(ty, field, &v)
                    .or_else(|| row.and_then(|r| r.values.iter().find(|(x, _)| *x == v).and_then(|(_, m)| m.clone())));
                EnumValue { value: v, meaning }
            })
            .collect()
    }

    /// The keys of an entry of `field` on `ty` (a `features:` entry of a non-`Configuration`
    /// element uses the validator's own key list).
    pub fn entry_keys(&self, ty: &str, field: &str) -> Vec<EntryKey> {
        if field == "features" {
            if ty == "Configuration" {
                return Vec::new();
            }
            return syscribe_model::feature_keys::KEYS
                .iter()
                .filter(|k| is_ident(k) && !k.ends_with('_'))
                .map(|k| EntryKey { name: k.to_string(), optional: *k != "name", values: Vec::new() })
                .collect();
        }
        self.row_for(ty, field, true).map(|r| r.entry_keys.clone()).unwrap_or_default()
    }

    fn info<'a>(&'a self, ty: &str, name: &'a str, row: &'a Row) -> FieldInfo<'a> {
        let (core_req, _) = core_spec(ty, name).unwrap_or((false, Vec::new()));
        FieldInfo { name, row, required: core_req || row.required, values: self.values(ty, name), entry_keys: self.entry_keys(ty, name) }
    }

    /// The top-level fields that apply to `ty`, required first, then by name.
    pub fn fields_for(&self, ty: &str) -> Vec<FieldInfo<'_>> {
        let mut out: Vec<FieldInfo<'_>> = self
            .rows
            .iter()
            .filter_map(|(name, _)| self.row_for(ty, name, false).map(|r| self.info(ty, name, r)))
            .collect();
        // A field `help <Type>` lists is valid on the type even if no row names the type.
        for f in crate::mcp::type_field_specs(ty) {
            let Some(n) = f["name"].as_str() else { continue };
            if !out.iter().any(|i| i.name == n) {
                if let Some((name, rows)) = self.rows.get_key_value(n) {
                    if let Some(r) = rows.first() {
                        out.push(self.info(ty, name, r));
                    }
                }
            }
        }
        out.sort_by(|a, b| b.required.cmp(&a.required).then(a.name.cmp(b.name)));
        out
    }

    /// The field `name` as it applies to `ty` (any row when none applies), for hover.
    pub fn field(&self, ty: &str, name: &str) -> Option<FieldInfo<'_>> {
        let (key, _) = self.rows.get_key_value(name)?;
        let row = self.row_for(ty, name, true)?;
        Some(self.info(ty, key, row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields_md() -> &'static str {
        crate::spec::SECTIONS.iter().find(|(n, _)| *n == "fields").unwrap().1
    }

    /// TC-TRS-LSP-021: every field row of `fields.md` has a catalogue entry.
    #[test]
    fn every_field_of_the_reference_is_catalogued() {
        let cat = catalogue();
        let mut missing = Vec::new();
        let mut header = true;
        for line in fields_md().lines() {
            if line.starts_with("## `.syscribe.toml`") {
                break;
            }
            if !line.starts_with('|') {
                header = true;
                continue;
            }
            if std::mem::replace(&mut header, false) {
                continue;
            }
            let first = cells(line).into_iter().next().unwrap_or_default();
            for (_, _, s) in spans(&first) {
                if is_ident(s) && cat.rows(s).is_empty() && cat.meanings.get(s).is_none() {
                    missing.push(s.to_string());
                }
            }
        }
        assert!(missing.is_empty(), "fields of `syscribe spec fields` with no catalogue entry: {missing:?}");
        assert!(cat.names().count() > 300, "{}", cat.names().count());
    }

    /// TC-TRS-LSP-021: every "Applies to" cell names a known type, a category, an entry, or a spec section.
    #[test]
    fn every_applies_to_cell_is_understood() {
        let cat = catalogue();
        let unparsed: Vec<String> = cat
            .rows
            .iter()
            .flat_map(|(n, rs)| rs.iter().map(move |r| (n, r)))
            .filter(|(_, r)| r.applies == Applies::Unknown && !r.applies_text.trim_start_matches('`').starts_with("spec ") && r.applies_text != "—")
            .map(|(n, r)| format!("{n}: {}", r.applies_text))
            .collect();
        assert!(unparsed.is_empty(), "Applies-to cells naming no known type or category: {unparsed:#?}");
    }

    /// TC-TRS-LSP-021: every field `help <Type>` lists is catalogued.
    #[test]
    fn every_field_help_lists_is_catalogued() {
        let cat = catalogue();
        let mut missing = Vec::new();
        for ty in known_types().iter() {
            for f in crate::mcp::type_field_specs(ty) {
                let n = f["name"].as_str().unwrap_or("");
                if cat.rows(n).is_empty() {
                    missing.push(format!("{ty}.{n}"));
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn a_requirement_gets_requirement_fields_and_a_partdef_partdef_fields() {
        let cat = catalogue();
        let req: Vec<&str> = cat.fields_for("Requirement").iter().map(|f| f.name).collect();
        let part: Vec<&str> = cat.fields_for("PartDef").iter().map(|f| f.name).collect();
        for f in ["reqDomain", "verificationMethod", "derivedFrom", "breakdownAdr", "silLevel", "asilLevel"] {
            assert!(req.contains(&f) && !part.contains(&f), "{f}");
        }
        for f in ["supertype", "isDeploymentPackage", "ram", "connections"] {
            assert!(part.contains(&f) && !req.contains(&f), "{f}");
        }
        assert!(!req.contains(&"title"), "a removed field is never offered");
        assert_eq!(&req[..3], &["id", "name", "status"], "required first");
    }

    #[test]
    fn entry_keys_and_values_come_from_the_rows() {
        let cat = catalogue();
        let q = cat.entry_keys("Requirement", "quantities");
        assert_eq!(q.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["kind", "value", "unit"]);
        assert_eq!(q[0].values, ["ftti", "latency", "wcet", "reaction"]);
        let t = cat.entry_keys("StateDef", "transitions");
        assert!(t.iter().any(|k| k.name == "target" && !k.optional), "{t:?}");
        let tl = cat.values("TestCase", "testLevel");
        assert_eq!(tl.iter().map(|v| v.value.as_str()).collect::<Vec<_>>(), ["L1", "L2", "L3", "L4", "L5"]);
        assert!(tl.iter().all(|v| v.meaning.is_some()), "{tl:?}");
        let vm = cat.values("Requirement", "verificationMethod");
        assert_eq!(vm.len(), 4);
        let asil = cat.values("Requirement", "asilLevel");
        assert_eq!(asil.iter().map(|v| v.value.as_str()).collect::<Vec<_>>(), ["QM", "A", "B", "C", "D"]);
        let rk = cat.values("Requirement", "requirementKind");
        assert!(rk.iter().any(|v| v.value == "deliverable") && rk.iter().all(|v| v.meaning.is_none()), "{rk:?}");
    }

    #[test]
    fn codes_name_the_field() {
        let cat = catalogue();
        assert!(cat.codes("breakdownAdr").iter().any(|(c, _)| c == "E310"));
        assert!(cat.codes("silLevel").iter().any(|(c, _)| c == "E009"));
    }

    #[test]
    fn applies_cells_parse() {
        assert_eq!(parse_applies("All"), Applies::All);
        assert_eq!(parse_applies("spec §2.4"), Applies::Unknown);
        assert_eq!(parse_applies("FeatureDef parameter"), Applies::Entry);
        assert!(parse_applies("PartDef/Part/etc.").covers("Part"));
        assert!(parse_applies("id-identified types + `FeatureDef`").covers("FeatureDef"));
        assert!(parse_applies("id-identified types + `FeatureDef`").covers("Requirement"));
        assert!(!parse_applies("Usage").covers("Requirement"));
        assert!(parse_applies("Usage").covers("Part"));
        assert!(parse_applies("FaultTree/Gate/Event").covers("FaultTreeGate"));
        assert!(parse_applies("Package `_index.md`").covers("Package"));
        assert!(parse_applies("`type: Overlay` file").covers("Overlay"));
    }
}
