//! Requirement quality lint (GH #586, `ADR-SYS-REQLINT-001`): deterministic ISO/IEC/IEEE 29148
//! and EARS checks of the statements of native `Requirement`s, quietened by the project glossary
//! (`crate::glossary`).
//!
//! **What is read.** The normative text of a native Requirement (the body before its first
//! heading, the text `W001` reads), split into sentences per top-level item, per list bullet, at a
//! blank line, and at a terminator (`.`, `!`, `?`) followed by a capital, a backtick or `**`; a
//! semicolon does not end a sentence. An **obligation sentence** contains `shall`, `must` or
//! `should`. Before matching, fenced and inline code, value references `{{…}}`, quoted strings,
//! link targets, URLs, HTML comments, `{#slug}` anchors and stable ids are blanked out (offsets are
//! kept, so a finding still points at its word). Matching is case-insensitive on word boundaries
//! (a hyphen joining two words breaks a match); `**shall**` counts as `shall`.
//!
//! **Rules** ([`RULES`]): `W110` vague term, `W111` escape or open-ended clause, `W112`
//! placeholder (anywhere in the normative text), `W113` `must`/`should` as the modal, `W114` more
//! than one `shall` in a sentence (opt-in), `W115` a bound with no unit (narrow form), `W116` an
//! undefined acronym (opt-in), `W117` a word a `Term` lists under `avoid:` (or a deprecated term
//! with a successor), `W118` a sentence whose EARS class differs from the declared
//! `earsPattern:`. A `W110`, `W111`, `W115` or `W116` match inside a glossary term is not reported.
//! `W119` is a malformed `[reqLint]` entry or `lintWaivers:` entry, or a stale waiver; `E132` a
//! malformed `earsPattern:`.
//!
//! **Where it runs.** `validate` raises the enabled rules as warnings only with `[reqLint]
//! validate = true`, and only for statuses past `draft` (owner decision 9); imported requirements
//! only with `imported = true` (owner decision 8). `syscribe req-lint` runs on every status.
//! `E132` and `W119` are raised by `validate` whenever the field or table is used.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use regex::Regex;

use crate::config::ValidateConfig;
use crate::element::{ElementType, RawElement};
use crate::glossary::{on_boundary, Glossary, Span};
use crate::resolver::Resolver;
use crate::validator::{Finding, Severity};

/// The rule codes, in order.
pub const RULES: &[&str] = &["W110", "W111", "W112", "W113", "W114", "W115", "W116", "W117", "W118"];

/// The rules that are off unless `[reqLint] enable` (or `req-lint --enable`) names them.
pub const OPT_IN: &[&str] = &["W114", "W116"];

/// The statuses `validate` lints (owner decision 4: `draft` is suppressed, like `W300`).
pub const VALIDATE_STATUSES: &[&str] = &["review", "approved", "implemented", "verified"];

/// The EARS classes (`earsPattern:` values).
pub const EARS_PATTERNS: &[&str] = &["ubiquitous", "event", "state", "unwanted", "optional", "complex"];

/// A one-line title of each rule.
pub fn rule_title(code: &str) -> &'static str {
    match code {
        "W110" => "vague term",
        "W111" => "escape or open-ended clause",
        "W112" => "placeholder",
        "W113" => "non-binding modal",
        "W114" => "not singular",
        "W115" => "bound without a unit",
        "W116" => "undefined acronym",
        "W117" => "non-preferred term",
        "W118" => "EARS pattern mismatch",
        "W119" => "lint configuration or waiver problem",
        _ => "",
    }
}

/// The vague list (`W110`), as regex alternatives. Measured and left out (ADR D1): "several",
/// "simple", "normal(ly)", "some".
const VAGUE: &[&str] = &[
    r"adequate(?:ly)?",
    r"appropriate(?:ly)?",
    r"acceptable",
    r"clear(?:ly)?",
    r"easy",
    r"easily",
    r"efficient(?:ly)?",
    r"fast",
    r"flexible",
    r"intuitive(?:ly)?",
    r"meaningful",
    r"minimal",
    r"quickly",
    r"reasonabl[ey]",
    r"relevant",
    r"robust(?:ly)?",
    r"seamless(?:ly)?",
    r"significant(?:ly)?",
    r"sufficient(?:ly)?",
    r"suitable",
    r"timely",
    r"typical(?:ly)?",
    r"user[- ]friendly",
    r"various",
    r"best",
    r"better",
    r"optimal(?:ly)?",
    r"optimi[sz](?:e|es|ed|ing)",
    r"maximi[sz](?:e|es|ed|ing)",
    r"minimi[sz](?:e|es|ed|ing)",
    r"state[- ]of[- ]the[- ]art",
];

/// Escape and open-ended clauses (`W111`), as written.
const ESCAPE: &[&str] = &[
    "if possible",
    "where possible",
    "as appropriate",
    "as applicable",
    "where applicable",
    "if necessary",
    "as required",
    "as needed",
    "if needed",
    "where meaningful",
    "to the extent possible",
    "etc.",
    "and so on",
    "including but not limited to",
    "and/or",
];

/// Words after a bound's number that mean no unit follows (`W115`).
const FUNCTION_WORDS: &[&str] = &[
    "and", "or", "of", "in", "on", "the", "a", "an", "for", "to", "at", "by", "from", "with", "after", "before", "when", "if", "then",
    "than", "is", "are", "shall", "must", "should", "while", "unless", "until", "as", "that", "which", "over", "under", "across",
    "during", "between", "into",
];

// ── configuration ────────────────────────────────────────────────────────────────────────────

/// The `[reqLint]` table of `.syscribe.toml` (`ADR-SYS-REQLINT-001` D2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReqLintConfig {
    /// The table is present.
    pub present: bool,
    /// `validate = true`: the enabled rules run in `validate` (non-draft).
    pub validate: bool,
    /// `enable`: opt-in rules switched on.
    pub enable: BTreeSet<String>,
    /// `disable`: rule → reason.
    pub disable: BTreeMap<String, String>,
    pub extra_vague_words: Vec<String>,
    pub extra_escape_phrases: Vec<String>,
    /// `imported = true`: `validate` also lints requirements imported through an overlay.
    pub imported: bool,
    /// `human_waivers = true`: an agent may not write a `lintWaivers:` entry (owner decision 5).
    pub human_waivers: bool,
    /// Malformed entries (`W119` against `.syscribe.toml`; the entry is ignored).
    pub problems: Vec<String>,
}

impl ReqLintConfig {
    /// Load `[reqLint]` from `<model_root>/.syscribe.toml`.
    pub fn load(model_root: &Path) -> Self {
        let text = std::fs::read_to_string(model_root.join(".syscribe.toml")).ok();
        Self::from_toml(text.as_deref().unwrap_or(""))
    }

    /// Parse `[reqLint]` from the text of a `.syscribe.toml`.
    pub fn from_toml(text: &str) -> Self {
        let mut cfg = ReqLintConfig::default();
        let Ok(root) = toml::from_str::<toml::Value>(text) else { return cfg };
        let Some(tbl) = root.get("reqLint").or_else(|| root.get("req_lint")) else { return cfg };
        cfg.present = true;
        let Some(tbl) = tbl.as_table() else {
            cfg.problems.push("[reqLint] must be a table".into());
            return cfg;
        };
        let rule = |c: &str| RULES.contains(&c);
        let strings = |v: &toml::Value| -> Option<Vec<String>> {
            let a = v.as_array()?;
            a.iter().map(|x| x.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)).collect()
        };
        for (k, v) in tbl {
            match k.as_str() {
                "validate" => match v.as_bool() {
                    Some(b) => cfg.validate = b,
                    None => cfg.problems.push(format!("[reqLint] validate must be true or false, got {v}; the lint stays out of validate")),
                },
                "imported" => match v.as_bool() {
                    Some(b) => cfg.imported = b,
                    None => cfg.problems.push(format!("[reqLint] imported must be true or false, got {v}")),
                },
                "human_waivers" | "humanWaivers" => match v.as_bool() {
                    Some(b) => cfg.human_waivers = b,
                    None => cfg.problems.push(format!("[reqLint] {k} must be true or false, got {v}")),
                },
                "enable" => match strings(v) {
                    Some(list) => {
                        for c in list {
                            if rule(&c) {
                                cfg.enable.insert(c);
                            } else {
                                cfg.problems.push(format!("[reqLint] enable: '{c}' is not a lint rule (W110–W118); ignored"));
                            }
                        }
                    }
                    None => cfg.problems.push(format!("[reqLint] enable must be a list of codes, got {v}")),
                },
                "disable" => match v.as_table() {
                    Some(t) => {
                        for (c, why) in t {
                            match why.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                                Some(_) if !rule(c) => cfg.problems.push(format!("[reqLint] disable: '{c}' is not a lint rule (W110–W118); ignored")),
                                Some(r) => {
                                    cfg.disable.insert(c.clone(), r.to_string());
                                }
                                None => cfg.problems.push(format!("[reqLint] disable: {c} needs a reason (`{c} = \"why\"`); ignored")),
                            }
                        }
                    }
                    None => cfg.problems.push(format!(
                        "[reqLint] disable must map each code to a reason (`disable = {{ W115 = \"why\" }}`), got {v}; ignored"
                    )),
                },
                "extra_vague_words" | "extraVagueWords" => match strings(v) {
                    Some(l) => cfg.extra_vague_words = l,
                    None => cfg.problems.push(format!("[reqLint] {k} must be a list of non-empty strings, got {v}")),
                },
                "extra_escape_phrases" | "extraEscapePhrases" => match strings(v) {
                    Some(l) => cfg.extra_escape_phrases = l,
                    None => cfg.problems.push(format!("[reqLint] {k} must be a list of non-empty strings, got {v}")),
                },
                other => cfg.problems.push(format!(
                    "[reqLint] unknown key '{other}' (expected validate, enable, disable, extra_vague_words, extra_escape_phrases, imported, human_waivers)"
                )),
            }
        }
        cfg
    }

    /// The rules this configuration runs: the default rules, plus `enable`, minus `disable`.
    pub fn enabled(&self) -> BTreeSet<String> {
        RULES
            .iter()
            .filter(|c| !OPT_IN.contains(c) || self.enable.contains(**c))
            .filter(|c| !self.disable.contains_key(**c))
            .map(|c| c.to_string())
            .collect()
    }
}

// ── text ─────────────────────────────────────────────────────────────────────────────────────

/// The normative text of a body: up to its first `#`/`##` heading (the text `W001` reads).
pub fn normative_text(doc: &str) -> &str {
    if doc.starts_with("# ") || doc.starts_with("## ") {
        return "";
    }
    doc.find("\n## ").or_else(|| doc.find("\n# ")).map(|pos| &doc[..pos]).unwrap_or(doc)
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("req_lint regex")
}

macro_rules! lazy_re {
    ($name:ident, $pat:expr) => {
        fn $name() -> &'static Regex {
            static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
            R.get_or_init(|| re($pat))
        }
    };
}

lazy_re!(braces_re, r"\{\{[^}]*\}\}");
lazy_re!(comment_re, r"(?s)<!--.*?-->");
lazy_re!(link_target_re, r"\]\([^)\s]*\)");
lazy_re!(url_re, r"https?://\S+");
lazy_re!(anchor_re, r"\{#[^}\s]*\}");
lazy_re!(quote_re, "\"[^\"\\n]*\"|\u{201C}[^\u{201D}\\n]*\u{201D}");
lazy_re!(id_re, r"\b[A-Z][A-Z0-9]{1,11}(?:-[A-Z0-9]{1,12})+");
lazy_re!(modal_re, r"(?i)\b(?:shall|must|should)\b");
lazy_re!(shall_re, r"(?i)\bshall\b");
lazy_re!(weak_modal_re, r"(?i)\b(?:must|should)\b");
lazy_re!(placeholder_re, r"\b(?:TBD|TBC|TBS|TBR)\b|(?i:\bto be (?:determined|defined|decided|confirmed)\b)");
lazy_re!(acronym_re, r"\b[A-Z][A-Z0-9]*[A-Z][A-Z0-9]*s?\b");
lazy_re!(
    bound_re,
    r"(?i)(?:\b(at least|at most|no more than|no less than|not more than|not less than|more than|less than|fewer than|greater than|within|below|above|up to|exceeds|exceeding|exceed|between)\s+(?:an?\s+|the\s+)?|(≤|≥|<=|>=|<|>)\s*)([0-9][0-9.,_']*)"
);

/// `text` with the parts the lint never reads blanked out (same byte length, newlines kept).
pub fn mask(text: &str) -> String {
    let mut ranges: Vec<(usize, usize)> = crate::value_refs::code_ranges(text);
    for r in [braces_re(), comment_re(), link_target_re(), url_re(), anchor_re(), quote_re()] {
        ranges.extend(r.find_iter(text).map(|m| (m.start(), m.end())));
    }
    for m in id_re().find_iter(text) {
        if crate::resolver::is_stable_id(m.as_str()) && on_boundary(text, m.start(), m.end()) {
            ranges.push((m.start(), m.end()));
        }
    }
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if c != '\n' && ranges.iter().any(|&(a, b)| i >= a && i < b) {
            for _ in 0..c.len_utf8() {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn list_marker_len(line: &str) -> Option<usize> {
    let t = line.trim_start();
    let indent = line.len() - t.len();
    for m in ["- ", "* ", "+ "] {
        if t.starts_with(m) {
            return Some(indent + 2);
        }
    }
    let digits = t.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 && digits < 10 {
        let rest = &t[digits..];
        if (rest.starts_with(". ") || rest.starts_with(") ")) || rest == "." || rest == ")" {
            return Some(indent + digits + 1);
        }
    }
    None
}

/// The sentences of `text`: `[start, end)` byte ranges, trimmed.
pub fn sentences(text: &str) -> Vec<(usize, usize)> {
    // 1. Segments: list items, table rows and paragraphs; fenced code is not text.
    let mut segs: Vec<(usize, usize)> = Vec::new();
    let mut cur: Option<(usize, usize)> = None;
    let mut pos = 0;
    let mut fence: Option<String> = None;
    for line in text.split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let t = body.trim_start();
        if let Some(f) = &fence {
            if t.starts_with(f.as_str()) {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            if let Some(c) = cur.take() {
                segs.push(c);
            }
            fence = Some(t[..3].to_string());
            continue;
        }
        if t.is_empty() {
            if let Some(c) = cur.take() {
                segs.push(c);
            }
            continue;
        }
        let new_seg = list_marker_len(body).is_some() || t.starts_with('|') || t.starts_with('#');
        let end = start + body.len();
        match (&mut cur, new_seg) {
            (Some(c), false) => c.1 = end,
            (c, _) => {
                if let Some(prev) = c.take() {
                    segs.push(prev);
                }
                let skip = list_marker_len(body).unwrap_or(body.len() - t.len());
                *c = Some((start + skip, end));
            }
        }
    }
    if let Some(c) = cur.take() {
        segs.push(c);
    }
    // 2. Split each segment at a terminator followed by a capital, a backtick or `**`.
    let mut out = Vec::new();
    for (a, b) in segs {
        let s = &text[a..b];
        let mut from = 0;
        let cs: Vec<(usize, char)> = s.char_indices().collect();
        for (k, &(i, c)) in cs.iter().enumerate() {
            if !matches!(c, '.' | '!' | '?') {
                continue;
            }
            // Skip `**` closing a bold run right after the terminator.
            let mut j = k + 1;
            while j < cs.len() && cs[j].1 == '*' {
                j += 1;
            }
            if j >= cs.len() || !cs[j].1.is_whitespace() {
                continue;
            }
            while j < cs.len() && cs[j].1.is_whitespace() {
                j += 1;
            }
            let Some(&(ni, nc)) = cs.get(j) else { continue };
            let starts = nc.is_uppercase() || nc == '`' || s[ni..].starts_with("**") || nc == '[' && s[ni..].chars().nth(1).is_some_and(char::is_uppercase);
            if starts {
                let close = i + c.len_utf8();
                let close = if s[close..].starts_with("**") { close + 2 } else { close };
                out.push((a + from, a + close));
                from = ni;
            }
        }
        out.push((a + from, b));
    }
    out.into_iter()
        .map(|(a, b)| {
            let s = &text[a..b];
            let lead = s.len() - s.trim_start().len();
            let trail = s.len() - s.trim_end().len();
            (a + lead, b - trail)
        })
        .filter(|(a, b)| b > a)
        .collect()
}

/// The EARS class of an obligation sentence (`ADR-SYS-REQLINT-001` D4), or `None` (unclassified).
pub fn classify(sentence: &str) -> Option<&'static str> {
    let clean: String = anchor_re().replace_all(&sentence.replace("**", ""), "").into_owned();
    let t = clean.trim_start_matches(|c: char| c.is_whitespace() || c == '-' || c == '*');
    let m = modal_re().find(t)?;
    let prefix = &t[..m.start()];
    let lower = prefix.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let first = *words.first()?;
    const KEYS: &[&str] = &["while", "when", "if", "where"];
    let comma = prefix.contains(',');
    if KEYS.contains(&first) {
        let n = words.iter().filter(|w| KEYS.contains(w)).count();
        if n >= 2 && comma {
            return Some("complex");
        }
        return match first {
            "while" if comma => Some("state"),
            "when" if comma => Some("event"),
            "if" if words.contains(&"then") => Some("unwanted"),
            "where" if comma => Some("optional"),
            _ => None,
        };
    }
    const LEADS: &[&str] = &[
        "on", "after", "before", "above", "below", "during", "upon", "for", "in", "at", "under", "within", "once", "until", "unless", "as", "to",
        "by", "with", "without", "from", "except", "should", "must", "shall", "only", "since", "because", "given",
    ];
    const DETS: &[&str] = &["the", "a", "an", "each", "every", "all", "any", "no", "this", "these", "its", "their"];
    let capital = prefix.trim_start().chars().next().is_some_and(|c| c.is_uppercase() || c == '`');
    if !comma && (DETS.contains(&first) || capital && !LEADS.contains(&first)) {
        return Some("ubiquitous");
    }
    None
}

// ── waivers ──────────────────────────────────────────────────────────────────────────────────

/// One `lintWaivers:` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waiver {
    pub code: String,
    pub reason: String,
    pub matched: Option<String>,
    pub item: Option<String>,
    pub by: Option<String>,
}

const WAIVER_KEYS: &[&str] = &["code", "reason", "match", "item", "by"];

/// The well-formed waivers of `e` and the problems with the rest (`W119` messages).
pub fn waivers(e: &RawElement) -> (Vec<Waiver>, Vec<String>) {
    let Some(v) = e.frontmatter.lint_waivers.as_ref() else { return (Vec::new(), Vec::new()) };
    parse_waivers(v)
}

fn parse_waivers(v: &serde_yaml::Value) -> (Vec<Waiver>, Vec<String>) {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    let serde_yaml::Value::Sequence(list) = v else {
        if !v.is_null() {
            problems.push("`lintWaivers:` must be a list of `{code, reason, match?, item?, by?}` entries".to_string());
        }
        return (out, problems);
    };
    for (n, entry) in list.iter().enumerate() {
        let n = n + 1;
        let serde_yaml::Value::Mapping(m) = entry else {
            problems.push(format!("`lintWaivers:` entry {n} is not a mapping"));
            continue;
        };
        let get = |k: &str| match m.get(k) {
            Some(serde_yaml::Value::String(s)) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
            Some(serde_yaml::Value::Number(x)) => Some(x.to_string()),
            _ => None,
        };
        if let Some(k) = m.keys().filter_map(|k| k.as_str()).find(|k| !WAIVER_KEYS.contains(k)) {
            problems.push(format!("`lintWaivers:` entry {n} has unknown key `{k}` (expected {})", WAIVER_KEYS.join(", ")));
            continue;
        }
        let Some(code) = get("code") else {
            problems.push(format!("`lintWaivers:` entry {n} has no `code`"));
            continue;
        };
        if !RULES.contains(&code.as_str()) {
            problems.push(format!("`lintWaivers:` entry {n} waives {code}, which is not a lint rule (W110–W118)"));
            continue;
        }
        let Some(reason) = get("reason") else {
            problems.push(format!("`lintWaivers:` entry {n} ({code}) has no `reason` — a waiver records why"));
            continue;
        };
        out.push(Waiver { code, reason, matched: get("match"), item: get("item"), by: get("by") });
    }
    (out, problems)
}

impl Waiver {
    fn covers(&self, h: &Hit) -> bool {
        self.code == h.code
            && self.matched.as_deref().is_none_or(|m| h.matched.to_lowercase().contains(&m.to_lowercase()))
            && self.item.as_deref().is_none_or(|i| h.item.as_deref() == Some(i) || h.item_number.map(|n| n.to_string()).as_deref() == Some(i))
    }
}

/// The waivers in a file's text, keyed by element: for the `human_waivers` guard.
fn waivers_in_content(content: &str) -> Vec<Waiver> {
    let (fm, _) = crate::frontmatter::split_frontmatter(content);
    let Some(f) = fm.and_then(|f| crate::frontmatter::parse_frontmatter(f).ok()) else { return Vec::new() };
    f.lint_waivers.as_ref().map(|v| parse_waivers_lenient(v)).unwrap_or_default()
}

/// Every entry that names a code, well formed or not (a guard must see a malformed one too).
fn parse_waivers_lenient(v: &serde_yaml::Value) -> Vec<Waiver> {
    let serde_yaml::Value::Sequence(list) = v else { return Vec::new() };
    list.iter()
        .filter_map(|e| {
            let m = e.as_mapping()?;
            let get = |k: &str| m.get(k).and_then(|x| x.as_str()).map(String::from);
            Some(Waiver { code: get("code").unwrap_or_default(), reason: get("reason").unwrap_or_default(), matched: get("match"), item: get("item"), by: get("by") })
        })
        .collect()
}

fn human_waiver_refusal(w: &Waiver) -> String {
    format!(
        "[reqLint] human_waivers = true: a lint waiver ({} {}) is written by a person, not by an agent; a person can run `set <REQ> lintWaiver.add code={} reason=… --by <name> --as-human`, or edit the file directly.",
        w.code,
        w.matched.as_deref().map(|m| format!("'{m}'")).unwrap_or_default(),
        w.code
    )
}

/// The `human_waivers` guard on one file's text before (`None`: a new file) and after an agent's
/// write: a waiver entry that is new or changed is refused. Removing one is allowed.
pub fn check_waiver_content(old: Option<&str>, new: &str) -> Result<(), String> {
    let before = old.map(waivers_in_content).unwrap_or_default();
    for w in waivers_in_content(new) {
        if !before.contains(&w) {
            return Err(human_waiver_refusal(&w));
        }
    }
    Ok(())
}

/// The waivers of every element, by qualified name (for the MCP guard).
pub fn collect_waivers(elements: &[RawElement]) -> HashMap<String, Vec<Waiver>> {
    elements
        .iter()
        .filter_map(|e| e.frontmatter.lint_waivers.as_ref().map(|v| (e.qualified_name.clone(), parse_waivers_lenient(v))))
        .collect()
}

/// [`check_waiver_content`] over two collected models.
pub fn check_waiver_change(before: &HashMap<String, Vec<Waiver>>, after: &HashMap<String, Vec<Waiver>>) -> Result<(), String> {
    // In qualified-name order, so the refusal names the same waiver on every run (GH #636).
    let mut qs: Vec<&String> = after.keys().collect();
    qs.sort();
    for q in qs {
        let ws = &after[q];
        let old = before.get(q);
        for w in ws {
            if !old.is_some_and(|o| o.contains(w)) {
                return Err(human_waiver_refusal(w));
            }
        }
    }
    Ok(())
}

// ── the lint ─────────────────────────────────────────────────────────────────────────────────

/// One finding of the lint, located in the element's body.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub code: &'static str,
    /// Byte offsets of the matched text in the element's `doc`.
    pub start: usize,
    pub end: usize,
    pub matched: String,
    /// The sentence the match lies in, on one line.
    pub sentence: String,
    pub message: String,
    /// The item it lies in: anchor slug, else number.
    pub item: Option<String>,
    pub item_number: Option<usize>,
    pub waived: bool,
    pub waiver_reason: Option<String>,
    /// The EARS class of its sentence (obligation sentences only).
    pub ears: Option<&'static str>,
    pub obligation: bool,
}

/// One obligation sentence and its EARS class.
#[derive(Debug, Clone, PartialEq)]
pub struct Sentence {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub ears: Option<&'static str>,
}

/// The lint of one requirement.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub hits: Vec<Hit>,
    pub sentences: Vec<Sentence>,
    /// Problems with `lintWaivers:` (malformed, and stale ones), `W119` messages.
    pub waiver_problems: Vec<String>,
}

/// Whether the lint reads `e`: a native `Requirement` (any configured id prefix).
pub fn is_target(e: &RawElement) -> bool {
    Resolver::is_native_requirement(e)
}

/// The lint, configured.
pub struct Lint<'a> {
    pub glossary: &'a Glossary,
    pub enabled: BTreeSet<String>,
    units: HashMap<String, String>,
    vague: Regex,
    escape: Regex,
}

fn alternation(items: impl IntoIterator<Item = String>) -> Regex {
    let mut v: Vec<String> = items.into_iter().collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.len()));
    re(&format!("(?i)(?:{})", v.join("|")))
}

fn literal(s: &str) -> String {
    s.split_whitespace().map(regex::escape).collect::<Vec<_>>().join(r"\s+")
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl<'a> Lint<'a> {
    pub fn new(glossary: &'a Glossary, cfg: &ReqLintConfig, enabled: BTreeSet<String>, units: HashMap<String, String>) -> Self {
        let vague = alternation(VAGUE.iter().map(|s| s.to_string()).chain(cfg.extra_vague_words.iter().map(|w| literal(w))));
        let escape = alternation(ESCAPE.iter().chain(cfg.extra_escape_phrases.iter().map(String::as_str).collect::<Vec<_>>().iter()).map(|w| literal(w)));
        Lint { glossary, enabled, units, vague, escape }
    }

    fn on(&self, code: &str) -> bool {
        self.enabled.contains(code)
    }

    /// Lint one requirement (no status filter; waivers applied, waived hits kept and marked).
    pub fn element(&self, e: &RawElement) -> Report {
        let doc = e.doc.as_str();
        let norm = normative_text(doc);
        let masked = mask(norm);
        let terms: Vec<Span> = self.glossary.mark(&masked);
        let in_term = |a: usize, b: usize| terms.iter().any(|s| a >= s.start && b <= s.end);
        let (items, _) = crate::req_items::parse_items(doc);
        let item_at = |off: usize| -> (Option<String>, Option<usize>) {
            let line = doc[..off].matches('\n').count();
            let it = items.iter().rev().find(|it| it.line <= line && line < it.line + it.text.lines().count().max(1));
            match it {
                Some(it) => (Some(it.anchor.clone().unwrap_or_else(|| it.number.to_string())), Some(it.number)),
                None => (None, None),
            }
        };
        let mut report = Report::default();
        let sents = sentences(norm);
        let mut raw: Vec<(&'static str, usize, usize, String, usize)> = Vec::new(); // code, start, end, message, sentence index
        let mut seen_acronyms: HashSet<String> = HashSet::new();
        // The items of a list introduced by an obligation ending in `:` ("The server shall:") are
        // obligations of that sentence; they are read as such, but classified (EARS) with it.
        let mut carry = false;
        for (si, &(a, b)) in sents.iter().enumerate() {
            let ms = &masked[a..b];
            let line_start = norm[..a].rfind('\n').map(|i| i + 1).unwrap_or(0);
            let line = &norm[line_start..norm[a..].find('\n').map(|i| a + i).unwrap_or(norm.len())];
            let in_list = list_marker_len(line).is_some();
            if !in_list {
                carry = false;
            }
            let own = modal_re().is_match(ms);
            let obligation = own || carry;
            if own {
                report.sentences.push(Sentence { start: a, end: b, text: one_line(&norm[a..b]), ears: classify(&norm[a..b]) });
                if ms.trim_end().ends_with(':') {
                    carry = true;
                }
            }
            // W112 reads every sentence.
            if self.on("W112") {
                for m in placeholder_re().find_iter(ms) {
                    raw.push(("W112", a + m.start(), a + m.end(), format!("placeholder '{}': complete the statement before it is reviewed", m.as_str()), si));
                }
            }
            if !obligation {
                continue;
            }
            let mut escapes: Vec<(usize, usize)> = Vec::new();
            if self.on("W111") || self.on("W110") {
                for m in self.escape.find_iter(ms) {
                    let (s, t) = (a + m.start(), a + m.end());
                    if !on_boundary(&masked, s, t) {
                        continue;
                    }
                    escapes.push((s, t));
                    if self.on("W111") && !in_term(s, t) {
                        let w = m.as_str();
                        let msg = if ["etc.", "and so on", "including but not limited to", "and/or"].iter().any(|x| x.eq_ignore_ascii_case(&one_line(w))) {
                            format!("open-ended '{}': list every case, or state the rule that decides", one_line(w))
                        } else {
                            format!("escape clause '{}': state the condition under which it applies, or remove it", one_line(w))
                        };
                        raw.push(("W111", s, t, msg, si));
                    }
                }
            }
            if self.on("W110") {
                for m in self.vague.find_iter(ms) {
                    let (s, t) = (a + m.start(), a + m.end());
                    if !on_boundary(&masked, s, t) || in_term(s, t) || escapes.iter().any(|&(x, y)| s >= x && t <= y) {
                        continue;
                    }
                    let w = m.as_str();
                    if w.eq_ignore_ascii_case("clear") {
                        let prev = masked[..s].split(|c: char| !c.is_alphanumeric()).rev().find(|x| !x.is_empty()).unwrap_or("").to_lowercase();
                        if ["to", "and", "or", "shall", "not"].contains(&prev.as_str()) {
                            continue;
                        }
                    }
                    raw.push(("W110", s, t, format!("vague term '{}': state the observable property, or define it as a Term", one_line(w)), si));
                }
            }
            if self.on("W113") {
                for m in weak_modal_re().find_iter(ms) {
                    let (s, t) = (a + m.start(), a + m.end());
                    // "Should the link fail, …" is an inverted condition, not a modal.
                    if m.start() == ms.len() - ms.trim_start_matches(|c: char| c.is_whitespace() || c == '*').len() && m.as_str() == "Should" {
                        continue;
                    }
                    raw.push(("W113", s, t, format!("'{}' states an obligation: use 'shall' (29148 §5.2.4 keeps 'should' for goals)", m.as_str().to_lowercase()), si));
                }
            }
            if self.on("W114") {
                let shalls: Vec<regex::Match> = shall_re().find_iter(ms).collect();
                let mut counted: Vec<&regex::Match> = Vec::new();
                for (k, m) in shalls.iter().enumerate() {
                    if k > 0 {
                        let between = ms[shalls[k - 1].end()..m.start()].to_lowercase();
                        let consequence = ["otherwise", "else", "when absent", "if not"].iter().any(|x| {
                            between.match_indices(x).any(|(i, _)| on_boundary(&between, i, i + x.len()))
                        });
                        if consequence {
                            continue;
                        }
                    }
                    counted.push(m);
                }
                if counted.len() >= 2 {
                    let m = counted[1];
                    raw.push(("W114", a + m.start(), a + m.end(), format!("{} obligations in one sentence: write one 'shall' per statement", counted.len()), si));
                }
            }
            if self.on("W115") {
                for c in bound_re().captures_iter(ms) {
                    let num = c.get(3).expect("number group");
                    let phrase = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str()).unwrap_or("");
                    let whole = c.get(0).expect("match");
                    let (s, t) = (a + whole.start(), a + num.end());
                    let text = num.as_str().trim_end_matches(['.', ',', '\'', '_']);
                    let after_num = num.start() + text.len();
                    if let Some(hit) = self.bound_without_unit(ms, after_num, text, phrase) {
                        if in_term(s, t) {
                            continue;
                        }
                        let shown = one_line(&ms[whole.start()..after_num]);
                        let _ = hit;
                        raw.push(("W115", s, a + after_num, format!("bound '{shown}' has no unit: write the unit, or a value reference `{{{{Elem.attr}}}}`"), si));
                    }
                }
            }
            if self.on("W116") {
                for m in acronym_re().find_iter(ms) {
                    let (s, t) = (a + m.start(), a + m.end());
                    let tok = m.as_str().trim_end_matches('s');
                    if tok.chars().filter(|c| c.is_ascii_uppercase()).count() < 2 || !on_boundary(&masked, s, t) || in_term(s, t) {
                        continue;
                    }
                    // A unit symbol after a number (`10 MW`); standing alone a token is read as an acronym
                    // (`PV` is not petavolt).
                    let after_number = masked[..s].trim_end().chars().next_back().is_some_and(|c| c.is_ascii_digit());
                    if self.glossary.defines(tok) || after_number && crate::units::unit_known(tok, &self.units) || expanded(doc, tok) {
                        continue;
                    }
                    if seen_acronyms.insert(tok.to_string()) {
                        raw.push(("W116", s, a + m.start() + tok.len(), format!("undefined acronym '{tok}': expand it once as 'Long Form ({tok})', or define it as a Term (`glossary candidates`)"), si));
                    }
                }
            }
            if self.on("W117") {
                for sp in self.glossary.avoided(ms) {
                    let t = &self.glossary.terms[sp.term];
                    let w = one_line(&ms[sp.start..sp.end]);
                    raw.push(("W117", a + sp.start, a + sp.end, format!("'{w}' is listed under avoid: of {}: use '{}'", t.id, t.name), si));
                }
                for sp in self.glossary.mark(ms) {
                    let t = &self.glossary.terms[sp.term];
                    if t.status != "deprecated" {
                        continue;
                    }
                    if let Some(next) = self.glossary.successor(t) {
                        let w = one_line(&ms[sp.start..sp.end]);
                        raw.push(("W117", a + sp.start, a + sp.end, format!("'{w}' is the deprecated term {}: use '{}' ({})", t.id, next.name, next.id), si));
                    }
                }
            }
        }
        // W118: the declared earsPattern.
        if self.on("W118") {
            if let Some(want) = e.frontmatter.ears_pattern.as_ref().and_then(|v| v.as_str()).filter(|p| EARS_PATTERNS.contains(p)) {
                for (si, s) in report.sentences.iter().enumerate() {
                    if s.ears != Some(want) {
                        let got = s.ears.unwrap_or("unclassified");
                        let first = norm[s.start..s.end].split_whitespace().next().unwrap_or("");
                        let si_all = sents.iter().position(|x| x.0 == s.start).unwrap_or(si);
                        raw.push(("W118", s.start, s.start + first.len(), format!("earsPattern: {want}, but this obligation sentence is {got}"), si_all));
                    }
                }
            }
        }
        // Assemble, apply waivers.
        let (ws, mut problems) = waivers(e);
        let mut used = vec![false; ws.len()];
        raw.sort_by_key(|r| (r.1, r.0));
        for (code, start, end, message, si) in raw {
            let (a, b) = sents[si];
            let (item, item_number) = item_at(start);
            let mut h = Hit {
                code,
                start,
                end,
                matched: one_line(&doc[start..end]),
                sentence: one_line(&norm[a..b]),
                message,
                item,
                item_number,
                waived: false,
                waiver_reason: None,
                ears: report.sentences.iter().find(|s| s.start == a).and_then(|s| s.ears),
                obligation: report.sentences.iter().any(|s| s.start == a),
            };
            if let Some(k) = ws.iter().position(|w| w.covers(&h)) {
                used[k] = true;
                h.waived = true;
                h.waiver_reason = Some(ws[k].reason.clone());
            }
            report.hits.push(h);
        }
        for (k, w) in ws.iter().enumerate() {
            if !used[k] && self.on(&w.code) {
                let scope = match (&w.matched, &w.item) {
                    (Some(m), Some(i)) => format!(" for '{m}' in item {i}"),
                    (Some(m), None) => format!(" for '{m}'"),
                    (None, Some(i)) => format!(" in item {i}"),
                    _ => String::new(),
                };
                problems.push(format!("the `lintWaivers:` entry for {}{scope} waives nothing (stale) — remove it", w.code));
            }
        }
        report.waiver_problems = problems;
        report
    }

    /// `Some(())` when the bound's number at `after_num` of `s` is followed by no unit (`W115`).
    fn bound_without_unit(&self, s: &str, after_num: usize, num: &str, phrase: &str) -> Option<()> {
        let digits: String = num.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        let v: f64 = digits.parse().ok()?;
        if crate::value_refs::is_noise(v) {
            return None;
        }
        let mut rest = &s[after_num..];
        // A unit (or anything) glued to the number: `10ms`, `4KiB`, `3x`.
        if rest.chars().next().is_some_and(|c| c.is_alphabetic() || c == '%' || c == '°' || c == 'µ') {
            return None;
        }
        // A range: `10–20 ms`, `10 to 20 ms`, `between 10 and 20 ms`.
        static RANGE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let range = RANGE.get_or_init(|| re(r"^\s*(?:[–—-]|to\b|and\b)\s*[0-9][0-9.,_']*"));
        if let Some(m) = range.find(rest) {
            if phrase.eq_ignore_ascii_case("between") || !m.as_str().trim_start().starts_with("and") {
                rest = &rest[m.end()..];
                if rest.chars().next().is_some_and(|c| c.is_alphabetic() || c == '%' || c == '°') {
                    return None;
                }
            }
        }
        let t = rest.trim_start();
        let Some(c) = t.chars().next() else { return Some(()) };
        if matches!(c, '.' | ',' | ';' | ':' | ')' | ']' | '!' | '?') {
            return Some(());
        }
        if matches!(c, '%' | '°' | '/' | 'µ' | '×' | '€' | '$') {
            return None;
        }
        let word: String = t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if word.is_empty() {
            return None;
        }
        if FUNCTION_WORDS.contains(&word.to_lowercase().as_str()) && !crate::units::unit_known(&word, &self.units) {
            return Some(());
        }
        None
    }
}

/// Whether `acr` is expanded in `doc` as `Long Form (ACR)` or `ACR (Long Form)`.
fn expanded(doc: &str, acr: &str) -> bool {
    doc.contains(&format!("({acr})")) || doc.contains(&format!("({acr}s)")) || doc.contains(&format!("{acr} ("))
}

// ── locations ────────────────────────────────────────────────────────────────────────────────

/// The number of lines before the body in a file's text, when the body is `doc` (else 0).
pub fn body_line_offset(file_text: &str, doc: &str) -> usize {
    if file_text.ends_with(doc) {
        file_text[..file_text.len() - doc.len()].matches('\n').count()
    } else {
        0
    }
}

/// 1-based `(line, column)` in the file of byte offset `off` of `doc` (column in characters).
pub fn position(doc: &str, off: usize, body_offset: usize) -> (usize, usize) {
    let before = &doc[..off.min(doc.len())];
    let line = before.matches('\n').count();
    let col = before.rsplit('\n').next().unwrap_or("").chars().count();
    (body_offset + line + 1, col + 1)
}

/// The file a requirement lives in, relative to `model_root` when it is under it.
pub fn rel_file(model_root: Option<&Path>, file: &str) -> String {
    model_root
        .and_then(|r| Path::new(file).strip_prefix(r).ok())
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| file.to_string())
}

// ── validate ─────────────────────────────────────────────────────────────────────────────────

fn finding(code: &'static str, file: &str, message: String, severity: Severity) -> Finding {
    Finding { code, file: file.to_string(), message, severity }
}

/// The lint's findings in `validate`: `E132` always; `W119` whenever `[reqLint]` or
/// `lintWaivers:` is used; `W110`–`W118` as warnings with `[reqLint] validate = true`, for native
/// Requirements past `draft` (imported ones only with `imported = true`), waivers applied.
pub fn validate_findings(elements: &[RawElement], config: &ValidateConfig) -> Vec<Finding> {
    let cfg = &config.req_lint;
    let mut out = Vec::new();
    let cfg_file = config
        .model_root
        .as_ref()
        .map(|r| r.join(".syscribe.toml").display().to_string())
        .unwrap_or_else(|| ".syscribe.toml".to_string());
    for p in &cfg.problems {
        out.push(finding("W119", &cfg_file, p.clone(), Severity::Warning));
    }
    let targets: Vec<&RawElement> = elements.iter().filter(|e| is_target(e)).collect();
    // E132: earsPattern malformed.
    for e in &targets {
        if let Some(v) = e.frontmatter.ears_pattern.as_ref() {
            if !v.as_str().is_some_and(|s| EARS_PATTERNS.contains(&s)) {
                let shown = serde_yaml::to_string(v).unwrap_or_default();
                out.push(finding(
                    "E132",
                    &e.file_path,
                    format!("{}: `earsPattern: {}` is not one of {}", label(e), shown.trim(), EARS_PATTERNS.join(", ")),
                    Severity::Error,
                ));
            }
        }
    }
    let with_waivers = targets.iter().any(|e| e.frontmatter.lint_waivers.is_some());
    if !cfg.validate && !with_waivers {
        return out;
    }
    let glossary = Glossary::build(elements, Some(config));
    let lint = Lint::new(&glossary, cfg, cfg.enabled(), config.units.clone());
    for e in targets {
        let linted = cfg.validate
            && e.frontmatter.status.as_deref().is_some_and(|s| VALIDATE_STATUSES.contains(&s))
            && (e.imported.is_none() || cfg.imported);
        if !linted && e.frontmatter.lint_waivers.is_none() {
            continue;
        }
        let report = lint.element(e);
        for p in &report.waiver_problems {
            out.push(finding("W119", &e.file_path, format!("{}: {p}", label(e)), Severity::Warning));
        }
        if !linted {
            continue;
        }
        let hits: Vec<&Hit> = report.hits.iter().filter(|h| !h.waived).collect();
        if hits.is_empty() {
            continue;
        }
        let offset = std::fs::read_to_string(&e.file_path).map(|t| body_line_offset(&t, &e.doc)).unwrap_or(0);
        for h in hits {
            let (line, _) = position(&e.doc, h.start, offset);
            out.push(finding(h.code, &e.file_path, format!("{} line {line}: {} — \"{}\"", label(e), h.message, excerpt(&h.sentence, 100)), Severity::Warning));
        }
    }
    out
}

fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// `s` cut to `n` characters with an ellipsis.
pub fn excerpt(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

/// Whether `elem` may carry `earsPattern:`/`lintWaivers:` (a `Requirement`).
pub fn hosts(t: Option<&ElementType>) -> bool {
    matches!(t, Some(ElementType::Requirement))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(body: &str) -> RawElement {
        let text = format!("---\ntype: Requirement\nid: REQ-T-001\nname: t\nstatus: approved\n---\n{body}");
        let (fm, b) = crate::frontmatter::split_frontmatter(&text);
        RawElement {
            qualified_name: "REQ-T-001".into(),
            file_path: "REQ-T-001.md".into(),
            frontmatter: crate::frontmatter::parse_frontmatter(fm.unwrap()).unwrap(),
            doc: b.to_string(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: Vec::new(),
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    fn codes(body: &str, enable: &[&str]) -> Vec<(String, String)> {
        let g = Glossary::default();
        let mut cfg = ReqLintConfig::default();
        cfg.enable = enable.iter().map(|s| s.to_string()).collect();
        let lint = Lint::new(&g, &cfg, cfg.enabled(), HashMap::new());
        lint.element(&req(body)).hits.into_iter().map(|h| (h.code.to_string(), h.matched)).collect()
    }

    #[test]
    fn sentences_split_at_terminators_bullets_and_items() {
        let t = "The A shall x. The B shall y; the C shall z.\n\n- one shall\n- two `x`. **Three** shall\n1. item shall";
        let s: Vec<&str> = sentences(t).into_iter().map(|(a, b)| &t[a..b]).collect();
        assert_eq!(s, ["The A shall x.", "The B shall y; the C shall z.", "one shall", "two `x`.", "**Three** shall", "item shall"]);
    }

    #[test]
    fn vague_escape_placeholder_and_modal() {
        let c = codes("The display shall give clear status if possible. The pump must stop. The limit is TBD.", &[]);
        assert_eq!(
            c,
            vec![
                ("W110".into(), "clear".into()),
                ("W111".into(), "if possible".into()),
                ("W113".into(), "must".into()),
                ("W112".into(), "TBD".into())
            ]
        );
        // Quoted, coded and verb uses are not reported.
        assert!(codes("The tool shall print \"fast\" and `robust` and shall clear the flag.", &[]).is_empty());
    }

    #[test]
    fn singular_and_bounds() {
        assert_eq!(codes("The unit shall stop and shall log it.", &["W114"]), vec![("W114".into(), "shall".into())]);
        assert!(codes("The unit shall use X; otherwise it shall use Y.", &["W114"]).is_empty());
        assert_eq!(codes("The queue shall hold at most 100.", &[]), vec![("W115".into(), "at most 100".into())]);
        assert_eq!(codes("The queue shall hold at most 100 of the entries.", &[]), vec![("W115".into(), "at most 100".into())]);
        assert!(codes("The loop shall settle within 100 ms and hold at most 100 entries, at least 1.", &[]).is_empty());
        assert!(codes("The voltage shall stay between 100 and 200 V.", &[]).is_empty());
        assert!(codes("The voltage shall stay below 10 %.", &[]).is_empty());
    }

    #[test]
    fn acronyms() {
        assert_eq!(codes("The MPPT loop shall track the PV string.", &["W116"]), vec![("W116".into(), "MPPT".into()), ("W116".into(), "PV".into())]);
        assert_eq!(codes("Maximum power point tracking (MPPT) shall track. The MPPT shall run.", &["W116"]), vec![]);
        assert!(codes("The REQ-T-002 limit shall be 5 V and 2 MW.", &["W116"]).is_empty());
    }

    #[test]
    fn ears() {
        assert_eq!(classify("When the grid fails, the inverter shall trip."), Some("event"));
        assert_eq!(classify("While charging, the pack shall balance."), Some("state"));
        assert_eq!(classify("If the link drops, then the node shall retry."), Some("unwanted"));
        assert_eq!(classify("Where the option is fitted, the unit shall log."), Some("optional"));
        assert_eq!(classify("While armed, when a fault occurs, the unit shall trip."), Some("complex"));
        assert_eq!(classify("The inverter **shall** trip."), Some("ubiquitous"));
        assert_eq!(classify("On a loss of grid the inverter shall trip."), None);
    }

    #[test]
    fn config_parses_and_reports() {
        let c = ReqLintConfig::from_toml("[reqLint]\nvalidate = true\nenable = [\"W114\", \"W999\"]\ndisable = [\"W115\"]\n");
        assert!(c.present && c.validate);
        assert!(c.enabled().contains("W114") && c.enabled().contains("W115"));
        assert_eq!(c.problems.len(), 2, "{:?}", c.problems);
        let c = ReqLintConfig::from_toml("[reqLint]\ndisable = { W115 = \"bounds are value references\" }\n");
        assert!(!c.enabled().contains("W115"));
    }

    #[test]
    fn waivers_apply_and_go_stale() {
        let mut e = req("The display shall give clear status.");
        e.frontmatter.lint_waivers = Some(serde_yaml::from_str("[{code: W110, match: clear, reason: defined by the HMI spec}, {code: W111, reason: x}]").unwrap());
        let g = Glossary::default();
        let cfg = ReqLintConfig::default();
        let r = Lint::new(&g, &cfg, cfg.enabled(), HashMap::new()).element(&e);
        assert!(r.hits[0].waived);
        assert_eq!(r.waiver_problems.len(), 1, "{:?}", r.waiver_problems);
    }

    #[test]
    fn human_waiver_guard() {
        let old = "---\ntype: Requirement\nid: REQ-T-001\n---\nx";
        let new = "---\ntype: Requirement\nid: REQ-T-001\nlintWaivers:\n  - {code: W110, reason: r}\n---\nx";
        assert!(check_waiver_content(Some(old), new).is_err());
        assert!(check_waiver_content(Some(new), old).is_ok(), "removing a waiver is allowed");
        assert!(check_waiver_content(Some(new), new).is_ok());
    }
}
