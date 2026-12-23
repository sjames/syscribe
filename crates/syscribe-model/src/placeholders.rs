//! Feature-parameter placeholders in element text (GH #264/#265, REQ-TRS-PHOLD-001).
//!
//! `{{Features::Path::Feature.param}}` (optionally `|unit`) in an element's Markdown body or
//! `name` is kept symbolic in the base model and replaced, in a projection that matches a stored
//! `Configuration`, by that configuration's binding, else the parameter's fixed `value:`, else its
//! `default:`. A placeholder that cannot be resolved is left as written.

use std::collections::HashMap;

use regex::Regex;

use crate::binding_time::BindingTime;
use crate::element::RawElement;
use crate::element::ElementType;
use crate::resolver::Resolver;

/// One `{{feature.param}}` occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placeholder {
    /// The text as written, braces included.
    pub raw: String,
    /// The feature reference (qualified name or `FEAT-*` id).
    pub feature: String,
    pub param: String,
    /// `|unit` suffix: append the parameter's unit.
    pub unit: bool,
}

fn re() -> &'static Regex {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{\{\s*([A-Za-z_][A-Za-z0-9_\-:]*)\.([A-Za-z_][A-Za-z0-9_]*)\s*(\|\s*unit)?\s*\}\}").unwrap())
}

/// What a run knows about the Configurations when an expression still holds a feature-parameter placeholder
/// (GH #611): set by the command that executes, read by the expression lexer's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecConfig {
    /// No `--config`: the model's Configurations (display ids, sorted), to suggest one.
    Unconfigured(Vec<String>),
    /// Run under a Configuration, which gives the parameter no value.
    Configured,
}

static EXEC_CONFIG: std::sync::RwLock<Option<ExecConfig>> = std::sync::RwLock::new(None);

/// Up to this many Configurations are listed in the message; more are pointed to (`list Configuration`).
const LISTED_CONFIGS: usize = 5;

/// Record, for the messages of this process, whether the run executes under a Configuration (GH #611). Without one,
/// the model's Configurations are remembered so a placeholder's message can name them.
pub fn set_exec_config(elements: &[RawElement], configured: bool) {
    let v = if configured {
        ExecConfig::Configured
    } else {
        let mut ids: Vec<String> = elements
            .iter()
            .filter(|e| e.frontmatter.element_type == Some(ElementType::Configuration))
            .map(|e| e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone()))
            .collect();
        ids.sort();
        ids.dedup();
        ExecConfig::Unconfigured(ids)
    };
    if let Ok(mut g) = EXEC_CONFIG.write() {
        *g = Some(v);
    }
}

/// The feature parameter (`Features::F.p`, or `FEAT-X.p`) of a placeholder that `s` starts with, if any.
pub fn feature_placeholder_prefix(s: &str) -> Option<String> {
    let c = re().captures(s)?;
    let m = c.get(0)?;
    (m.start() == 0 && (c[1].contains("::") || c[1].starts_with("FEAT-"))).then(|| format!("{}.{}", &c[1], &c[2]))
}

/// Why an expression that still holds the placeholder of `param` cannot run (GH #611): without `--config` it reads
/// "reads feature parameter <param>: run with --config <CONF>", naming the model's Configurations when there are at
/// most five, else pointing to `list Configuration`.
pub fn unbound_message(param: &str) -> String {
    match config_hint() {
        None => format!("reads feature parameter {param}, to which the Configuration gives no value"),
        Some(hint) => format!("reads feature parameter {param}: {hint}"),
    }
}

/// `run with --config <CONF>`, naming the model's Configurations as [`unbound_message`] does; `None` when the run
/// executes under a Configuration. Shared with a variant-dependent value reference (GH #601).
pub fn config_hint() -> Option<String> {
    let state = EXEC_CONFIG.read().ok().and_then(|g| g.clone());
    match state {
        Some(ExecConfig::Configured) => None,
        None => Some("run with --config <CONF>".to_string()),
        Some(ExecConfig::Unconfigured(ids)) => {
            let which = match ids.len() {
                0 => " (the model has no Configuration)".to_string(),
                n if n <= LISTED_CONFIGS => format!(" ({})", ids.join(", ")),
                n => format!(" ({n} Configurations: `syscribe list Configuration` lists them)"),
            };
            Some(format!("run with --config <CONF>{which}"))
        }
    }
}

/// Byte ranges of `text` that are Markdown code (fenced blocks and inline `` ` `` spans). A
/// placeholder inside code is literal, so documentation can show the syntax.
fn code_ranges(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut pos = 0;
    let mut fence: Option<(usize, char)> = None;
    for line in text.split_inclusive('\n') {
        let end = pos + line.len();
        let t = line.trim_start();
        let fence_char = if t.starts_with("```") {
            Some('`')
        } else if t.starts_with("~~~") {
            Some('~')
        } else {
            None
        };
        match (fence, fence_char) {
            (Some((s, c)), Some(fc)) if c == fc => {
                out.push((s, end));
                fence = None;
            }
            (None, Some(fc)) => fence = Some((pos, fc)),
            (None, None) => {
                // Inline spans on this line: a run of N backticks closes at the next run of N.
                let b = line.as_bytes();
                let mut i = 0;
                while i < b.len() {
                    if b[i] == b'`' {
                        let start = i;
                        while i < b.len() && b[i] == b'`' {
                            i += 1;
                        }
                        let n = i - start;
                        let mut j = i;
                        let mut close = None;
                        while j < b.len() {
                            if b[j] == b'`' {
                                let cs = j;
                                while j < b.len() && b[j] == b'`' {
                                    j += 1;
                                }
                                if j - cs == n {
                                    close = Some(j);
                                    break;
                                }
                            } else {
                                j += 1;
                            }
                        }
                        match close {
                            Some(c) => {
                                out.push((pos + start, pos + c));
                                i = c;
                            }
                            None => break,
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            _ => {}
        }
        pos = end;
    }
    if let Some((s, _)) = fence {
        out.push((s, text.len())); // an unterminated fence runs to the end
    }
    out
}

fn in_code(ranges: &[(usize, usize)], at: usize) -> bool {
    ranges.iter().any(|&(a, b)| at >= a && at < b)
}

/// `{{…}}` spans that look like a feature-parameter reference (a `::` path or a
/// `FEAT-` id, with a `.`) but do not parse as one, e.g. the dotted
/// `{{Features::Mppt.GlobalScan.scanPeriodS}}`. Such text would otherwise stay
/// in the document unexpanded and unreported (GH #325).
fn malformed(text: &str) -> Vec<String> {
    static LOOSE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let loose = LOOSE.get_or_init(|| Regex::new(r"\{\{\s*([A-Za-z_][A-Za-z0-9_\-:.]*)\s*(\|\s*unit)?\s*\}\}").unwrap());
    if !text.contains("{{") {
        return Vec::new();
    }
    let code = code_ranges(text);
    loose
        .captures_iter(text)
        .filter(|c| !in_code(&code, c.get(0).map(|m| m.start()).unwrap_or(0)))
        .filter(|c| (c[1].contains("::") || c[1].starts_with("FEAT-")) && c[1].contains('.'))
        .filter(|c| !re().is_match(&c[0]))
        .map(|c| c[0].to_string())
        .collect()
}

/// Every placeholder in `text` (outside code spans and fences), in order.
pub fn find(text: &str) -> Vec<Placeholder> {
    let code = code_ranges(text);
    re()
        .captures_iter(text)
        .filter(|c| !in_code(&code, c.get(0).map(|m| m.start()).unwrap_or(0)))
        // Only feature-shaped references count; `{{ user.name }}` template text is not ours.
        .filter(|c| c[1].contains("::") || c[1].starts_with("FEAT-"))
        .map(|c| Placeholder {
            raw: c[0].to_string(),
            feature: c[1].to_string(),
            param: c[2].to_string(),
            unit: c.get(3).is_some(),
        })
        .collect()
}

/// What a placeholder-capable typed field accepts (GH #268, REQ-TRS-PHOLDFIELD-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// A finite number ≥ 0.
    Rate,
    /// A number in 0..=1.
    Fraction,
    /// An integer 1..=4 (as E009 requires).
    Sil,
    /// `QM`, `A`..`D`.
    Asil,
    /// `CAL1`..`CAL4`.
    Cal,
}

/// The frontmatter keys (YAML spelling) that may hold a whole-value placeholder.
pub const FIELDS: &[(&str, FieldKind)] = &[
    ("failureRate", FieldKind::Rate),
    ("diagnosticCoverage", FieldKind::Fraction),
    ("latentDiagnosticCoverage", FieldKind::Fraction),
    ("silLevel", FieldKind::Sil),
    ("asilLevel", FieldKind::Asil),
    ("calLevel", FieldKind::Cal),
];

fn field_kind(key: &str) -> Option<FieldKind> {
    FIELDS.iter().find(|(k, _)| *k == key).map(|(_, k)| *k)
}

fn whole_re() -> &'static Regex {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*\{\{\s*([A-Za-z_][A-Za-z0-9_\-:]*)\.([A-Za-z_][A-Za-z0-9_]*)\s*\}\}\s*$").unwrap())
}

/// The placeholder `text` consists of, when it is exactly one (no `|unit`, nothing around it).
pub fn parse_whole(text: &str) -> Option<Placeholder> {
    let c = whole_re().captures(text)?;
    if !(c[1].contains("::") || c[1].starts_with("FEAT-")) {
        return None;
    }
    Some(Placeholder { raw: text.trim().to_string(), feature: c[1].to_string(), param: c[2].to_string(), unit: false })
}

/// Remove the whole-value placeholders of the placeholder-capable fields from frontmatter YAML text:
/// the top-level `key: "{{Feature.param}}"` line (double or single quoted, nothing after it but a
/// comment) of each capable key. Returns the remaining YAML — otherwise byte-identical, so every
/// other scalar keeps the text it was written with — and YAML key → placeholder text.
pub fn take_field_placeholders(yaml: &str) -> (String, std::collections::BTreeMap<String, String>) {
    let mut out = std::collections::BTreeMap::new();
    let mut kept = String::with_capacity(yaml.len());
    for line in yaml.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let taken = FIELDS.iter().find_map(|(key, _)| {
            let rest = body.strip_prefix(key)?.strip_prefix(':')?;
            let rest = rest.trim();
            let (quote, inner) = match rest.chars().next()? {
                q @ ('"' | '\'') => (q, &rest[1..]),
                _ => return None,
            };
            let end = inner.find(quote)?;
            let after = inner[end + 1..].trim();
            if !(after.is_empty() || after.starts_with('#')) {
                return None;
            }
            let value = &inner[..end];
            parse_whole(value).map(|_| ((*key).to_string(), value.trim().to_string()))
        });
        match taken {
            Some((k, v)) => {
                out.insert(k, v);
            }
            None => kept.push_str(line),
        }
    }
    (kept, out)
}

/// The parameter's own `range:` / `enumValues:` (they also bind a fixed `value:` or `default:`).
fn check_param(d: &Decl, value: &str) -> Result<(), String> {
    let v = value.trim();
    if let Some(r) = d.entry.get("range").and_then(|r| r.as_str()) {
        if let Some((lo, hi)) = r.split_once("..") {
            let hi = hi.trim();
            let hi = hi.strip_prefix('=').unwrap_or(hi).trim();
            if let (Ok(lo), Ok(hi)) = (lo.trim().parse::<f64>(), hi.parse::<f64>()) {
                match v.parse::<f64>() {
                    Ok(n) if n >= lo && n <= hi => {}
                    _ => return Err(format!("the parameter's range {r}")),
                }
            }
        }
    }
    if let Some(serde_yaml::Value::Sequence(vals)) = d.entry.get("enumValues") {
        let allowed: Vec<String> = vals.iter().filter_map(scalar).collect();
        if !allowed.is_empty() && !allowed.iter().any(|a| a == v) {
            return Err(format!("the parameter's enumValues {allowed:?}"));
        }
    }
    Ok(())
}

/// Check `value` against `kind`; the error says what the field accepts.
fn check_field(kind: FieldKind, value: &str) -> Result<(), String> {
    let v = value.trim();
    match kind {
        FieldKind::Rate => match v.parse::<f64>() {
            Ok(n) if n.is_finite() && n >= 0.0 => Ok(()),
            _ => Err("a finite number >= 0".to_string()),
        },
        FieldKind::Fraction => match v.parse::<f64>() {
            Ok(n) if (0.0..=1.0).contains(&n) => Ok(()),
            _ => Err("a number from 0 to 1".to_string()),
        },
        FieldKind::Sil => match v.parse::<u8>() {
            Ok(n) if (1..=4).contains(&n) => Ok(()),
            _ => Err("an integer from 1 to 4".to_string()),
        },
        FieldKind::Asil => {
            if ["QM", "A", "B", "C", "D"].contains(&v.to_ascii_uppercase().as_str()) {
                Ok(())
            } else {
                Err("one of QM, A, B, C, D".to_string())
            }
        }
        FieldKind::Cal => {
            if ["CAL1", "CAL2", "CAL3", "CAL4"].contains(&v.to_ascii_uppercase().as_str()) {
                Ok(())
            } else {
                Err("one of CAL1, CAL2, CAL3, CAL4".to_string())
            }
        }
    }
}

/// Store an already checked `value` in the typed field `key` of `fm`.
fn apply_field(fm: &mut crate::element::RawFrontmatter, key: &str, value: &str) {
    let v = value.trim();
    match key {
        "failureRate" => fm.failure_rate = v.parse().ok(),
        "diagnosticCoverage" => fm.diagnostic_coverage = v.parse().ok(),
        "latentDiagnosticCoverage" => fm.latent_diagnostic_coverage = v.parse().ok(),
        "silLevel" => fm.sil_level = v.parse().ok(),
        "asilLevel" => fm.asil_level = Some(v.to_ascii_uppercase()),
        "calLevel" => fm.cal_level = Some(v.to_ascii_uppercase()),
        _ => {}
    }
}

/// Replace placeholders in every string of a YAML value (a state machine's guards, assignments, durations, variable
/// initial values).
fn substitute_yaml(v: &mut serde_yaml::Value, f: &dyn Fn(&Placeholder) -> Option<String>) {
    match v {
        serde_yaml::Value::String(s) if s.contains("{{") => *s = substitute_text(s, f),
        serde_yaml::Value::Sequence(xs) => xs.iter_mut().for_each(|x| substitute_yaml(x, f)),
        serde_yaml::Value::Mapping(m) => m.iter_mut().for_each(|(_, x)| substitute_yaml(x, f)),
        _ => {}
    }
}

fn has_placeholder_yaml(v: &serde_yaml::Value) -> bool {
    match v {
        serde_yaml::Value::String(s) => s.contains("{{") && !find(s).is_empty(),
        serde_yaml::Value::Sequence(xs) => xs.iter().any(has_placeholder_yaml),
        serde_yaml::Value::Mapping(m) => m.iter().any(|(_, x)| has_placeholder_yaml(x)),
        _ => false,
    }
}

/// Substitute in the state-machine parts of an element, where a placeholder is read as an expression (GH #311).
fn substitute_machine(fm: &mut crate::element::RawFrontmatter, f: &dyn Fn(&Placeholder) -> Option<String>) {
    for list in [fm.sub_states.as_mut()].into_iter().flatten() {
        list.iter_mut().for_each(|v| substitute_yaml(v, f));
    }
    for list in [fm.transitions.as_mut()].into_iter().flatten() {
        list.iter_mut().for_each(|v| substitute_yaml(v, f));
    }
    for list in [fm.variables.as_mut()].into_iter().flatten() {
        list.iter_mut().for_each(|v| substitute_yaml(v, f));
    }
    if let Some(v) = fm.initial_effect.as_mut() {
        substitute_yaml(v, f);
    }
    if let Some(v) = fm.entry_action.as_mut() {
        substitute_yaml(v, f);
    }
    // an injectable fault's value follows the variant too (GH #313)
    if let Some(v) = fm.injection.as_mut() {
        substitute_yaml(v, f);
    }
}

fn machine_has_placeholder(e: &RawElement) -> bool {
    let fm = &e.frontmatter;
    [fm.sub_states.as_ref(), fm.transitions.as_ref(), fm.variables.as_ref()].into_iter().flatten().any(|l| l.iter().any(has_placeholder_yaml))
        || fm.initial_effect.as_ref().is_some_and(has_placeholder_yaml)
        || fm.entry_action.as_ref().is_some_and(has_placeholder_yaml)
        || fm.injection.as_ref().is_some_and(has_placeholder_yaml)
}

/// Whether `e` runs its scenarios: a TestCase with a `subject:` (GH #609). Only its executable step lines read
/// feature-parameter placeholders; every other gherkin block (one that documents the syntax) stays literal.
fn runs_steps(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::TestCase) && e.frontmatter.subject.is_some() && e.doc.contains("{{")
}

/// Every placeholder in a step line, without the code-span rule (a step line is inside a fence).
fn find_in_line(line: &str) -> Vec<Placeholder> {
    re().captures_iter(line)
        .filter(|c| c[1].contains("::") || c[1].starts_with("FEAT-"))
        .map(|c| Placeholder { raw: c[0].to_string(), feature: c[1].to_string(), param: c[2].to_string(), unit: c.get(3).is_some() })
        .collect()
}

/// The feature-parameter placeholders of the executable scenario steps of `e` (step lines and `Examples:` rows of
/// a TestCase with a `subject:`; never a title), with their 0-based body line (GH #609).
pub fn of_steps(e: &RawElement) -> Vec<(usize, Placeholder)> {
    if !runs_steps(e) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let _ = crate::value_refs::map_step_lines(&e.doc, |i, line| {
        if line.contains("{{") {
            out.extend(find_in_line(line).into_iter().map(|p| (i, p)));
        }
        None
    });
    out
}

/// Substitute the placeholders of the executable step lines of `e` with `f`, exactly as a machine's expressions are
/// (the value as written; `|unit` appends the declared unit); one `f` cannot resolve stays as written (GH #609).
fn substitute_steps(e: &mut RawElement, f: &dyn Fn(&Placeholder) -> Option<String>) {
    if !runs_steps(e) {
        return;
    }
    let done = crate::value_refs::map_step_lines(&e.doc, |_, line| {
        if !line.contains("{{") {
            return None;
        }
        Some(
            re().replace_all(line, |c: &regex::Captures| {
                if !(c[1].contains("::") || c[1].starts_with("FEAT-")) {
                    return c[0].to_string();
                }
                let ph = Placeholder { raw: c[0].to_string(), feature: c[1].to_string(), param: c[2].to_string(), unit: c.get(3).is_some() };
                f(&ph).unwrap_or(ph.raw)
            })
            .into_owned(),
        )
    });
    if let std::borrow::Cow::Owned(d) = done {
        e.doc = d;
    }
}

fn steps_have_placeholder(e: &RawElement) -> bool {
    !of_steps(e).is_empty()
}

fn texts(e: &RawElement) -> [&str; 2] {
    [e.doc.as_str(), e.frontmatter.name.as_deref().unwrap_or("")]
}

/// String tagged values of an element's `metadata:` applications that hold a `{{…}}` placeholder
/// (`REQ-TRS-META-015`). The reserved `type`/`name`/`about` keys are never tagged values.
fn metadata_placeholder_texts(e: &RawElement) -> Vec<&str> {
    let mut out = Vec::new();
    for entry in e.frontmatter.metadata.iter().flatten() {
        if let serde_yaml::Value::Mapping(m) = entry {
            for (k, v) in m {
                let reserved = matches!(k.as_str(), Some("type" | "apply" | "def" | "name" | "about"));
                if let (false, Some(t)) = (reserved, v.as_str()) {
                    if t.contains("{{") {
                        out.push(t);
                    }
                }
            }
        }
    }
    out
}

/// Substitute placeholders in the tagged values of `e`'s `metadata:` applications. A value that
/// reads as a number or Boolean once substituted is stored typed, so it is checked as one.
fn substitute_metadata(e: &mut RawElement, f: &dyn Fn(&Placeholder) -> Option<String>) {
    for entry in e.frontmatter.metadata.iter_mut().flatten() {
        let serde_yaml::Value::Mapping(m) = entry else { continue };
        for (k, v) in m.iter_mut() {
            if matches!(k.as_str(), Some("type" | "apply" | "def" | "name" | "about")) {
                continue;
            }
            let Some(t) = v.as_str().filter(|t| t.contains("{{")) else { continue };
            let done = substitute_text(t, &f);
            if done.contains("{{") {
                continue; // unresolved: left as written, reported by `findings`
            }
            *v = match (done.trim().parse::<i64>(), done.trim().parse::<f64>(), done.trim()) {
                (Ok(i), _, _) => serde_yaml::Value::from(i),
                (_, Ok(x), _) => serde_yaml::Value::from(x),
                (_, _, "true") => serde_yaml::Value::Bool(true),
                (_, _, "false") => serde_yaml::Value::Bool(false),
                _ => serde_yaml::Value::String(done),
            };
        }
    }
}

/// Whether any element's `metadata:` tagged value holds a `{{…}}` placeholder (`REQ-TRS-META-015`).
pub fn metadata_any(elements: &[RawElement]) -> bool {
    elements.iter().any(|e| metadata_placeholder_texts(e).iter().any(|t| !find(t).is_empty()))
}

/// Placeholders in an element's body and name, typed fields, tagged values and scenario steps — every use but the
/// bound attribute values ([`value_uses`]).
fn of_text(e: &RawElement) -> Vec<Placeholder> {
    let mut v: Vec<Placeholder> = texts(e).iter().copied().chain(metadata_placeholder_texts(e)).flat_map(|t| find(t)).collect();
    v.extend(e.frontmatter.placeholder_fields.values().filter_map(|raw| parse_whole(raw)));
    // GH #609: the executable scenario steps of a TestCase read feature parameters too
    v.extend(of_steps(e).into_iter().map(|(_, p)| p));
    v
}

/// The placeholders in the state-machine parts of `e` (its guards, effects, variables, entry action and injection),
/// where [`substitute_machine`] replaces them (GH #616: a realisation consumes what its machine reads).
pub fn of_machine(e: &RawElement) -> Vec<Placeholder> {
    fn walk(v: &serde_yaml::Value, out: &mut Vec<Placeholder>) {
        match v {
            serde_yaml::Value::String(s) if s.contains("{{") => out.extend(find(s)),
            serde_yaml::Value::Sequence(xs) => xs.iter().for_each(|x| walk(x, out)),
            serde_yaml::Value::Mapping(m) => m.iter().for_each(|(_, x)| walk(x, out)),
            _ => {}
        }
    }
    let fm = &e.frontmatter;
    let mut out = Vec::new();
    for list in [fm.sub_states.as_ref(), fm.transitions.as_ref(), fm.variables.as_ref()].into_iter().flatten() {
        list.iter().for_each(|v| walk(v, &mut out));
    }
    for v in [fm.initial_effect.as_ref(), fm.entry_action.as_ref(), fm.injection.as_ref()].into_iter().flatten() {
        walk(v, &mut out);
    }
    out
}

/// Every placeholder an element uses: [`of_text`] and the values bound to a parameter ([`value_uses`], GH #601).
pub fn of_element(e: &RawElement) -> Vec<Placeholder> {
    let mut v = of_text(e);
    v.extend(value_uses(e).into_iter().map(|u| u.ph));
    v
}

/// Whether any element uses a placeholder (cheap pre-check).
pub fn any(elements: &[RawElement]) -> bool {
    elements.iter().any(|e| !e.frontmatter.placeholder_fields.is_empty() || texts(e).iter().any(|t| t.contains("{{") && !find(t).is_empty()) || metadata_placeholder_texts(e).iter().any(|t| !find(t).is_empty()) || machine_has_placeholder(e) || steps_have_placeholder(e) || has_value_uses(e))
}

// ── values bound to a parameter (GH #601, REQ-TRS-VARVAL-004) ───────────────────────────────────────────────

/// A `value:`/`default:` that is a whole-value placeholder: of a `features:` entry (nested ones included), of an
/// `Attribute` (`value:`) or of an `AttributeDef` (`default:`).
#[derive(Debug, Clone)]
pub struct ValueUse {
    /// The entry's path (`limit`, `outer.inner`); `""` for the element's own `value:`/`default:`.
    pub path: String,
    /// `value` or `default`.
    pub key: &'static str,
    pub ph: Placeholder,
    /// The `unit:` written beside it.
    pub unit: Option<String>,
    /// The `appliesWhen:` of the entry and of every entry that holds it, outermost first.
    pub gates: Vec<serde_yaml::Value>,
}

impl ValueUse {
    /// How it is named in a message: ``features entry `limit` `` or `` `value` ``.
    pub fn describe(&self) -> String {
        if self.path.is_empty() {
            format!("`{}`", self.key)
        } else {
            format!("features entry `{}` ({})", self.path, self.key)
        }
    }
}

fn whole(v: &serde_yaml::Value) -> Option<Placeholder> {
    v.as_str().filter(|s| s.contains("{{")).and_then(parse_whole)
}

fn entry_uses(list: &[serde_yaml::Value], parent: &str, gates: &[serde_yaml::Value], out: &mut Vec<ValueUse>) {
    for (i, f) in list.iter().enumerate() {
        let Some(m) = f.as_mapping() else { continue };
        let seg = m.get("name").and_then(|n| n.as_str()).map(str::to_string).unwrap_or_else(|| format!("#{i}"));
        let path = if parent.is_empty() { seg } else { format!("{parent}.{seg}") };
        let mut g = gates.to_vec();
        g.extend(m.get("appliesWhen").filter(|a| !a.is_null()).cloned());
        for key in ["value", "default"] {
            if let Some(ph) = m.get(key).and_then(whole) {
                out.push(ValueUse { path: path.clone(), key, ph, unit: m.get("unit").and_then(scalar), gates: g.clone() });
            }
        }
        if let Some(serde_yaml::Value::Sequence(sub)) = m.get("features") {
            entry_uses(sub, &path, &g, out);
        }
    }
}

/// The values of `e` bound to a feature parameter.
pub fn value_uses(e: &RawElement) -> Vec<ValueUse> {
    let fm = &e.frontmatter;
    let mut out = Vec::new();
    if let Some(l) = fm.features.as_deref() {
        entry_uses(l, "", &[], &mut out);
    }
    let own = match fm.element_type {
        Some(ElementType::Attribute) => Some(("value", fm.value.as_ref())),
        Some(ElementType::AttributeDef) => Some(("default", fm.default.as_ref())),
        _ => None,
    };
    if let Some((key, Some(ph))) = own.map(|(k, v)| (k, v.and_then(whole))) {
        out.push(ValueUse { path: String::new(), key, ph, unit: fm.unit.clone(), gates: Vec::new() });
    }
    out
}

/// Whether any element has a value bound to a parameter (cheap pre-check).
pub fn values_any(elements: &[RawElement]) -> bool {
    elements.iter().any(has_value_uses)
}

/// Whether `e` has a value bound to a parameter (cheap pre-check).
fn has_value_uses(e: &RawElement) -> bool {
    fn nested(list: &[serde_yaml::Value]) -> bool {
        list.iter().any(|f| {
            ["value", "default"].iter().any(|k| f.get(*k).and_then(|v| v.as_str()).is_some_and(|s| s.contains("{{")))
                || matches!(f.get("features"), Some(serde_yaml::Value::Sequence(sub)) if nested(sub))
        })
    }
    let fm = &e.frontmatter;
    fm.features.as_deref().is_some_and(nested)
        || match fm.element_type {
            Some(ElementType::Attribute) => fm.value.as_ref().and_then(|v| v.as_str()).is_some_and(|s| s.contains("{{")),
            Some(ElementType::AttributeDef) => fm.default.as_ref().and_then(|v| v.as_str()).is_some_and(|s| s.contains("{{")),
            _ => false,
        }
}

/// A substituted value, typed as a tagged value is: an integer, a number, a Boolean, else the text.
fn typed(done: &str) -> serde_yaml::Value {
    match (done.trim().parse::<i64>(), done.trim().parse::<f64>(), done.trim()) {
        (Ok(i), _, _) => serde_yaml::Value::from(i),
        (_, Ok(x), _) => serde_yaml::Value::from(x),
        (_, _, "true") => serde_yaml::Value::Bool(true),
        (_, _, "false") => serde_yaml::Value::Bool(false),
        _ => serde_yaml::Value::String(done.to_string()),
    }
}

/// Substitute the bound values of `e` with `f`; an entry with no `unit:` takes the parameter's (`unit_of`). One
/// `f` cannot resolve stays as written.
fn substitute_values(e: &mut RawElement, f: &dyn Fn(&Placeholder) -> Option<String>, unit_of: &dyn Fn(&Placeholder) -> Option<String>) {
    substitute_value_uses(e, &|u: &ValueUse| f(&u.ph), unit_of);
}

/// As [`substitute_values`], deciding per use (its path and conditions, as [`value_uses`] gives them) — GH #625:
/// a value is substituted only in the Configurations that check it. Whether anything was substituted.
fn substitute_value_uses(e: &mut RawElement, f: &dyn Fn(&ValueUse) -> Option<String>, unit_of: &dyn Fn(&Placeholder) -> Option<String>) -> bool {
    fn walk(
        list: &mut [serde_yaml::Value],
        parent: &str,
        gates: &[serde_yaml::Value],
        f: &dyn Fn(&ValueUse) -> Option<String>,
        unit_of: &dyn Fn(&Placeholder) -> Option<String>,
    ) -> bool {
        let mut any = false;
        for (i, x) in list.iter_mut().enumerate() {
            let Some(m) = x.as_mapping_mut() else { continue };
            // path and conditions exactly as `entry_uses` gives them
            let seg = m.get("name").and_then(|n| n.as_str()).map(str::to_string).unwrap_or_else(|| format!("#{i}"));
            let path = if parent.is_empty() { seg } else { format!("{parent}.{seg}") };
            let mut g = gates.to_vec();
            g.extend(m.get("appliesWhen").filter(|a| !a.is_null()).cloned());
            for key in ["value", "default"] {
                let Some(ph) = m.get(key).and_then(whole) else { continue };
                let u = ValueUse { path: path.clone(), key, ph, unit: m.get("unit").and_then(scalar), gates: g.clone() };
                let Some(v) = f(&u) else { continue };
                any = true;
                m.insert(serde_yaml::Value::from(key), typed(&v));
                if m.get("unit").is_none() {
                    if let Some(unit) = unit_of(&u.ph) {
                        m.insert(serde_yaml::Value::from("unit"), serde_yaml::Value::from(unit));
                    }
                }
            }
            if let Some(serde_yaml::Value::Sequence(sub)) = m.get_mut("features") {
                any |= walk(sub, &path, &g, f, unit_of);
            }
        }
        any
    }
    if !has_value_uses(e) {
        return false;
    }
    let fm = &mut e.frontmatter;
    let mut any = false;
    if let Some(l) = fm.features.as_mut() {
        any |= walk(l, "", &[], f, unit_of);
    }
    let attribute = fm.element_type == Some(ElementType::Attribute);
    let attribute_def = fm.element_type == Some(ElementType::AttributeDef);
    let own_unit = fm.unit.clone();
    let (key, slot) = if attribute {
        ("value", fm.value.as_mut())
    } else if attribute_def {
        ("default", fm.default.as_mut())
    } else {
        ("", None)
    };
    if let Some(slot) = slot {
        if let Some(ph) = whole(slot) {
            let u = ValueUse { path: String::new(), key, ph, unit: own_unit, gates: Vec::new() };
            if let Some(v) = f(&u) {
                any = true;
                *slot = typed(&v);
                if u.unit.is_none() {
                    fm.unit = unit_of(&u.ph);
                }
            }
        }
    }
    any
}

/// The addresses of the values of `view` substituted for a placeholder of `orig` (the same element before
/// [`substitute_value_uses`]), each with the placeholder as written.
fn substituted_slots(orig: &RawElement, view: &RawElement, out: &mut HashMap<usize, String>) {
    fn walk(orig: &[serde_yaml::Value], view: &[serde_yaml::Value], out: &mut HashMap<usize, String>) {
        for (o, v) in orig.iter().zip(view) {
            let (Some(om), Some(vm)) = (o.as_mapping(), v.as_mapping()) else { continue };
            for key in ["value", "default"] {
                if let (Some(ph), Some(now)) = (om.get(key).and_then(whole), vm.get(key)) {
                    if whole(now).is_none() {
                        out.insert(now as *const serde_yaml::Value as usize, ph.raw.clone());
                    }
                }
            }
            if let (Some(serde_yaml::Value::Sequence(a)), Some(serde_yaml::Value::Sequence(b))) = (om.get("features"), vm.get("features")) {
                walk(a, b, out);
            }
        }
    }
    let (o, v) = (&orig.frontmatter, &view.frontmatter);
    if let (Some(a), Some(b)) = (o.features.as_deref(), v.features.as_deref()) {
        walk(a, b, out);
    }
    for (a, b) in [(o.value.as_ref(), v.value.as_ref()), (o.default.as_ref(), v.default.as_ref())] {
        if let (Some(ph), Some(now)) = (a.and_then(whole), b) {
            if whole(now).is_none() {
                out.insert(now as *const serde_yaml::Value as usize, ph.raw.clone());
            }
        }
    }
}

/// Units compared as written, `SI::` ignored.
fn same_unit(a: &str, b: &str) -> bool {
    let n = |u: &str| u.trim().strip_prefix("SI::").unwrap_or(u.trim()).to_string();
    n(a) == n(b)
}

/// A staged Configuration's stage and the features it leaves undecided there.
struct StageView {
    stage: BindingTime,
    undecided: std::collections::HashSet<String>,
}

/// The binding window a parameter declares (`bindingTime:`/`latestBindingTime:`), if any.
fn window_of_decl(d: &Decl) -> Option<crate::binding_time::BindingWindow> {
    let s = |k: &str| d.entry.get(k).and_then(|v| v.as_str());
    crate::binding_time::BindingWindow::read(s("bindingTime"), s("latestBindingTime")).0
}

/// The binding window of parameter `feature.param` (GH #612: readers print it beside a bound value).
pub fn param_window(elements: &[RawElement], resolver: &Resolver, feature: &str, param: &str) -> Option<crate::binding_time::BindingWindow> {
    decl(elements, resolver, feature, param).ok().as_ref().and_then(window_of_decl)
}

/// A parameter declared on a `FeatureDef`.
struct Decl<'a> {
    feature_qname: String,
    entry: &'a serde_yaml::Mapping,
}

fn decl<'a>(elements: &'a [RawElement], resolver: &Resolver, feature: &str, param: &str) -> Result<Decl<'a>, String> {
    let Some(fd) = resolver.resolve_ref(elements, feature).filter(|f| f.frontmatter.element_type == Some(ElementType::FeatureDef)) else {
        return Err(format!(
            "'{feature}' does not resolve to a FeatureDef ({}){}",
            crate::variability::FORMS_PLACEHOLDER,
            crate::variability::closest_feature(feature, elements)
                .map(|q| format!("; did you mean '{{{{{q}.{param}}}}}'?"))
                .unwrap_or_default()
        ));
    };
    for p in fd.frontmatter.parameters.iter().flatten() {
        if let serde_yaml::Value::Mapping(m) = p {
            if m.get("name").and_then(|v| v.as_str()) == Some(param) {
                return Ok(Decl { feature_qname: fd.qualified_name.clone(), entry: m });
            }
        }
    }
    let names = fd.frontmatter.parameters.iter().flatten().filter_map(|p| p.get("name").and_then(|v| v.as_str()));
    let hint = crate::variability::closest_name(param, names).map(|n| format!("; did you mean '{n}'?")).unwrap_or_default();
    Err(format!("feature '{}' declares no parameter '{param}'{hint}", fd.qualified_name))
}

fn scalar(v: &serde_yaml::Value) -> Option<String> {
    match v {
        serde_yaml::Value::String(s) => Some(s.clone()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        serde_yaml::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The configuration's own binding for `feature_qname.param` (keys may name the feature by id).
fn binding(elements: &[RawElement], resolver: &Resolver, cfg: &RawElement, feature_qname: &str, param: &str) -> Option<String> {
    let serde_yaml::Value::Mapping(m) = cfg.frontmatter.effective_parameter_bindings()? else { return None };
    for (k, v) in m {
        let Some(k) = k.as_str() else { continue };
        let Some((feat, p)) = k.rsplit_once('.') else { continue };
        if p != param {
            continue;
        }
        let q = resolver.resolve_ref(elements, feat).map(|f| f.qualified_name.as_str()).unwrap_or(feat);
        if q == feature_qname {
            return scalar(v);
        }
    }
    None
}

fn unit_of(d: &Decl) -> Option<String> {
    d.entry.get("unit").and_then(scalar)
}

/// The value of one placeholder for `cfg` (a stored Configuration): its binding, else the
/// fixed `value:`, else the `default:`. `None` when none is available.
fn value_for(elements: &[RawElement], resolver: &Resolver, cfg: Option<&RawElement>, ph: &Placeholder) -> Option<String> {
    let d = decl(elements, resolver, &ph.feature, &ph.param).ok()?;
    let v = cfg
        .and_then(|c| binding(elements, resolver, c, &d.feature_qname, &ph.param))
        .or_else(|| d.entry.get("value").and_then(scalar))
        // GH #490: a `derivedFrom:` expression is computed from the effective values it reads.
        .or_else(|| crate::derived::expression(d.entry).and_then(|e| crate::derived::text(elements, resolver, cfg, &d.feature_qname, &ph.param, e).ok()))
        .or_else(|| d.entry.get("default").and_then(scalar))?;
    Some(match (ph.unit, unit_of(&d)) {
        (true, Some(u)) => format!("{v} {u}"),
        _ => v,
    })
}

fn substitute_text(text: &str, f: &dyn Fn(&Placeholder) -> Option<String>) -> String {
    let code = code_ranges(text);
    re()
        .replace_all(text, |c: &regex::Captures| {
            if in_code(&code, c.get(0).map(|m| m.start()).unwrap_or(0)) {
                return c[0].to_string();
            }
            if !(c[1].contains("::") || c[1].starts_with("FEAT-")) {
                return c[0].to_string();
            }
            let ph = Placeholder { raw: c[0].to_string(), feature: c[1].to_string(), param: c[2].to_string(), unit: c.get(3).is_some() };
            f(&ph).unwrap_or_else(|| ph.raw.clone())
        })
        .into_owned()
}

/// The stored Configuration whose (canonical) selection equals `sel`, if any.
pub fn matching_config<'a>(elements: &'a [RawElement], sel: &crate::projection::Selection) -> Option<&'a RawElement> {
    // Configurations that select the same features differ only in their bindings; prefer the one
    // the caller just resolved (see `projection::current_config`) when it matches the selection.
    if let Some(cur) = crate::projection::current_config() {
        if let Some(c) = elements.iter().find(|e| {
            e.frontmatter.element_type == Some(ElementType::Configuration) && e.qualified_name == cur
        }) {
            if &crate::projection::canonical_selection(elements, c) == sel {
                return Some(c);
            }
        }
    }
    elements
        .iter()
        .filter(|e| e.frontmatter.element_type == Some(ElementType::Configuration))
        .find(|c| &crate::projection::canonical_selection(elements, c) == sel)
}

/// Replace the placeholders of the projected elements `view` for the configuration matching
/// `sel` (a selection with no matching Configuration uses fixed values and defaults only).
/// `full` is the whole model (feature declarations and the Configuration live there).
pub fn substitute(view: &mut [RawElement], full: &[RawElement], sel: &crate::projection::Selection) {
    if !any(view) {
        return;
    }
    let resolver = Resolver::new(full);
    let cfg = matching_config(full, sel);
    let f = |ph: &Placeholder| value_for(full, &resolver, cfg, ph);
    for e in view.iter_mut() {
        // Placeholder-capable typed fields: resolved, checked against the field, stored typed. An
        // unresolved or invalid value leaves the field unset (E247/E243 report why).
        for (key, raw) in e.frontmatter.placeholder_fields.clone() {
            let (Some(ph), Some(kind)) = (parse_whole(&raw), field_kind(&key)) else { continue };
            if let Some(v) = f(&ph) {
                let param_ok = decl(full, &resolver, &ph.feature, &ph.param).map(|d| check_param(&d, &v).is_ok()).unwrap_or(false);
                if param_ok && check_field(kind, &v).is_ok() {
                    apply_field(&mut e.frontmatter, &key, &v);
                }
            }
        }
        if machine_has_placeholder(e) {
            // a machine's expressions take the variant's parameter values; one that cannot be resolved stays written and
            // lowering reports it (GH #311)
            substitute_machine(&mut e.frontmatter, &f);
        }
        substitute_metadata(e, &f);
        // GH #601: a features entry, Attribute or AttributeDef value bound to a parameter takes the variant's value
        substitute_values(e, &f, &|ph: &Placeholder| decl(full, &resolver, &ph.feature, &ph.param).ok().and_then(|d| unit_of(&d)));
        // GH #609: executable scenario steps read the variant's value, as the machine does; titles never do
        substitute_steps(e, &f);
        if e.doc.contains("{{") {
            e.doc = substitute_text(&e.doc, &f);
        }
        if let Some(n) = e.frontmatter.name.as_deref() {
            if n.contains("{{") {
                e.frontmatter.name = Some(substitute_text(n, &f));
            }
        }
    }
}

/// The model with every placeholder in a state machine, and in the executable scenario steps of a TestCase (GH #609),
/// replaced by its parameter's fixed or default value (with `cfg`, its binding), and every design value `{{Elem.attr}}`
/// in a machine by its value (GH #590), so the symbolic base model can be checked like any other (GH #311). `None`
/// when nothing uses either.
pub fn machines_at_defaults(elements: &[RawElement], cfg: Option<&RawElement>) -> Option<MachinesAtDefaults> {
    let has_values = |e: &RawElement| crate::value_refs::machine_has_refs(&e.frontmatter);
    // GH #601: a step's design value may hold a placeholder (a value bound to a parameter)
    let step_values = |e: &RawElement| runs_steps(e) && !crate::value_refs::scan(&crate::value_refs::step_lines(&e.doc)).is_empty();
    if !elements.iter().any(|e| machine_has_placeholder(e) || has_values(e) || steps_have_placeholder(e) || step_values(e)) {
        return None;
    }
    let resolver = Resolver::new(elements);
    // A parameter with no `value:`/`default:` (the usual `isRequired: true`
    // profile value) has nothing to check the base model at. Its placeholder
    // becomes a neutral literal of the parameter's type, so the rest of the
    // expression is still checked and no parse error points at the `{`; the
    // parameter is reported once instead (W248, GH #328).
    let no_default: std::cell::RefCell<std::collections::BTreeMap<(String, String), (String, std::collections::BTreeSet<String>)>> =
        Default::default();
    let current: std::cell::RefCell<String> = Default::default();
    let f = |ph: &Placeholder| {
        value_for(elements, &resolver, cfg, ph).or_else(|| {
            let d = decl(elements, &resolver, &ph.feature, &ph.param).ok()?;
            // W248 is the base model's finding: in the `--config` lens an unbound required parameter is already W017;
            // a runtime parameter cannot be bound (W027), and a derived or driven one takes its value elsewhere.
            let runtime = BindingTime::from_yaml(d.entry.get("bindingTime")).is_some_and(BindingTime::is_runtime);
            if cfg.is_none() && !runtime && !is_derived(elements, &resolver, &d.feature_qname, &ph.param) {
                let file = resolver.resolve_ref(elements, &d.feature_qname).map(|e| e.file_path.clone()).unwrap_or_default();
                no_default
                    .borrow_mut()
                    .entry((d.feature_qname.clone(), ph.param.clone()))
                    .or_insert_with(|| (file, Default::default()))
                    .1
                    .insert(current.borrow().clone());
            }
            let v = stand_in(&d);
            Some(match (ph.unit, unit_of(&d)) {
                (true, Some(u)) => format!("{v} {u}"),
                _ => v,
            })
        })
    };
    let mut out = elements.to_vec();
    // Design values `{{Elem.attr}}` first (GH #590): one bound to a parameter reads as its placeholder (GH #601),
    // which the substitution below then fills like any other. One that cannot be substituted is E331
    // (`value_refs::findings`) and stands in as `0`, so no parse error points at the braces.
    if elements.iter().any(|e| has_values(e) || step_values(e)) {
        let children = crate::value_refs::ChildIndex::new(elements);
        for e in out.iter_mut().filter(|e| has_values(e)) {
            crate::value_refs::substitute_machine(elements, &resolver, &children, &mut e.frontmatter, true);
        }
        for e in out.iter_mut().filter(|e| step_values(e)) {
            if let std::borrow::Cow::Owned(d) = crate::value_refs::scenario_text(elements, &resolver, &e.doc, true).0 {
                e.doc = d;
            }
        }
    }
    for e in out.iter_mut().filter(|e| machine_has_placeholder(e)) {
        *current.borrow_mut() = e.qualified_name.clone();
        substitute_machine(&mut e.frontmatter, &f);
    }
    // GH #609: the executable steps of a TestCase are checked at the same values as the machines; a placeholder that
    // names no parameter (E241) stands in as `0`, so no parse error (E886) points at the braces.
    // A `{{Elem.attr}}` design value is not ours: `value_refs::scenario_text` substitutes it.
    let g = |ph: &Placeholder| f(ph).or_else(|| (!crate::value_refs::is_value_target(elements, &resolver, &ph.feature)).then(|| "0".to_string()));
    for e in out.iter_mut().filter(|e| steps_have_placeholder(e)) {
        *current.borrow_mut() = e.qualified_name.clone();
        substitute_steps(e, &g);
    }
    let without_default = no_default
        .into_inner()
        .into_iter()
        .map(|((feature, param), (file, machines))| NoDefault { feature, param, file, machines: machines.into_iter().collect() })
        .collect();
    Some(MachinesAtDefaults { elements: out, without_default })
}

/// The base-model view [`machines_at_defaults`] checks machines against.
pub struct MachinesAtDefaults {
    pub elements: Vec<RawElement>,
    /// Parameters a machine uses that have no value to check the base model at.
    pub without_default: Vec<NoDefault>,
}

/// A parameter used in a machine expression with no `value:` or `default:`.
pub struct NoDefault {
    pub feature: String,
    pub param: String,
    /// The declaring FeatureDef's file.
    pub file: String,
    /// Qualified names of the machines, and of the TestCases whose scenario steps, that use it.
    pub machines: Vec<String>,
}

/// A value of the parameter's type that stands in for a missing default, substituted the way a bound value is (raw,
/// so a string or enum placeholder is quoted by the author, as for a binding): the first `enumValues` entry, `false`
/// for a Boolean, the empty string for a String, else the lower bound of `range:` or `0`.
fn stand_in(d: &Decl) -> String {
    if let Some(serde_yaml::Value::Sequence(vs)) = d.entry.get("enumValues") {
        if let Some(v) = vs.first().and_then(scalar) {
            return v;
        }
    }
    let ty = d.entry.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match ty.rsplit("::").next().unwrap_or(ty) {
        "Boolean" => "false".into(),
        "String" => String::new(),
        _ => d
            .entry
            .get("range")
            .and_then(scalar)
            .and_then(|r| r.split_once("..").map(|(lo, _)| lo.trim().to_string()))
            .filter(|lo| lo.parse::<f64>().is_ok())
            .unwrap_or_else(|| "0".into()),
    }
}

/// `(is_error, code, file, message)` for every placeholder problem in the base model.
pub fn findings(elements: &[RawElement], resolver: &Resolver) -> Vec<(bool, &'static str, String, String)> {
    use crate::variability;
    let mut out = Vec::new();
    let has_features = elements.iter().any(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef));
    if has_features {
        for e in elements {
            let mut seen: Vec<String> = Vec::new();
            // GH #609: the executable steps of a TestCase too (they are inside a fence, so `texts` skips them)
            let steps = if runs_steps(e) { crate::value_refs::step_lines(&e.doc) } else { String::new() };
            for raw in texts(e).iter().copied().chain([steps.as_str()]).flat_map(malformed) {
                // `{{Elem.a.b}}` naming a non-FeatureDef element is a value reference (GH #452).
                let head = raw.trim_start_matches('{').trim().split('.').next().unwrap_or("");
                if crate::value_refs::is_value_target(elements, resolver, head) {
                    continue;
                }
                if seen.contains(&raw) {
                    continue;
                }
                let inner = raw.trim_start_matches('{').trim_end_matches('}').split('|').next().unwrap_or("").trim();
                let hint = inner
                    .rsplit_once('.')
                    .and_then(|(f, p)| variability::closest_feature(f, elements).map(|q| format!("; did you mean '{{{{{q}.{p}}}}}'?")))
                    .unwrap_or_default();
                out.push((
                    true,
                    "E241",
                    e.file_path.clone(),
                    format!("placeholder '{raw}' is not a feature-parameter reference ({}){hint}", variability::FORMS_PLACEHOLDER),
                ));
                seen.push(raw);
            }
        }
    }
    if !any(elements) {
        return out;
    }
    let configs: Vec<&RawElement> =
        elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::Configuration)).collect();
    let pkg = variability::package_conditions(elements);
    let alias = variability::feature_id_to_qname(elements);
    let sels: Vec<crate::projection::Selection> =
        configs.iter().map(|c| variability::canon_selection(&c.frontmatter.feature_selections(), &alias)).collect();
    // GH #612: each Configuration's stage and the features it leaves undecided there (`None` when unstaged), the
    // Configurations a staged one derives from, and the features' windows.
    let stages: Vec<Option<StageView>> = if elements.iter().any(|e| e.frontmatter.binding_stage.is_some()) {
        let ctx = crate::staging::StageContext::new(elements);
        elements
            .iter()
            .enumerate()
            .filter(|(_, e)| e.frontmatter.element_type == Some(ElementType::Configuration))
            .map(|(i, _)| ctx.stage(i).map(|stage| StageView { stage, undecided: crate::resolved_variability::undecided_at(&ctx, elements, i, Some(stage)) }))
            .collect()
    } else {
        configs.iter().map(|_| None).collect()
    };
    let partial = crate::staging::partial_config_names(elements);
    let feature_windows = crate::staging::feature_windows(elements);
    let drives = crate::drives::DriveGraph::new(elements);
    for e in elements {
        // A `{{Elem.attr}}` whose element resolves to a non-FeatureDef is a value reference (GH #452).
        let ours = |ph: &Placeholder| !crate::value_refs::is_value_target(elements, resolver, &ph.feature);
        let mut phs: Vec<(Placeholder, Option<ValueUse>)> = of_text(e).into_iter().filter(|ph| ours(ph)).map(|ph| (ph, None)).collect();
        // GH #601: a value bound to a parameter, checked under its entry's condition too (REQ-TRS-VARVAL-004)
        phs.extend(value_uses(e).into_iter().filter(|u| ours(&u.ph)).map(|u| (u.ph.clone(), Some(u))));
        if phs.is_empty() {
            continue;
        }
        if !has_features || configs.is_empty() {
            out.push((
                true,
                "E240",
                e.file_path.clone(),
                "element uses a feature-parameter placeholder, but the model has no FeatureDef or no Configuration".to_string(),
            ));
            continue;
        }
        let status = e.frontmatter.status.as_deref().unwrap_or("");
        let firm = matches!(status, "approved" | "implemented" | "verified");
        // A typed field's value must suit the field in every configuration that fills it (E247); an
        // unknown reference is E241 below and an unbound parameter E243/W245, as for text.
        for (key, raw) in &e.frontmatter.placeholder_fields {
            let (Some(ph), Some(kind)) = (parse_whole(raw), field_kind(key)) else { continue };
            let Ok(d) = decl(elements, resolver, &ph.feature, &ph.param) else { continue };
            for (c, sel) in configs.iter().zip(&sels) {
                if !crate::projection::is_active_canon(e, sel, &pkg, &alias) || sel.get(&d.feature_qname).copied() != Some(true) {
                    continue;
                }
                let Some(v) = value_for(elements, resolver, Some(c), &ph) else { continue };
                if let Err(expect) = check_field(kind, &v).and_then(|()| check_param(&d, &v)) {
                    let cid = c.frontmatter.id.clone().unwrap_or_else(|| c.qualified_name.clone());
                    out.push((
                        true,
                        "E247",
                        e.file_path.clone(),
                        format!("field '{key}': placeholder '{}' is '{v}' in configuration {cid}, but the field accepts {expect}", ph.raw),
                    ));
                }
            }
        }
        let mut seen: Vec<String> = Vec::new();
        for (ph, used) in &phs {
            let key = format!("{}|{}", ph.raw, used.as_ref().map(|u| format!("{}.{}", u.path, u.key)).unwrap_or_default());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            // `features entry `limit` (value): ` before a bound value's messages
            let at = used.as_ref().map(|u| format!("{}: ", u.describe())).unwrap_or_default();
            let d = match decl(elements, resolver, &ph.feature, &ph.param) {
                Ok(d) => d,
                Err(m) => {
                    out.push((true, "E241", e.file_path.clone(), format!("{at}placeholder '{}': {m}", ph.raw)));
                    continue;
                }
            };
            // GH #612 (REQ-TRS-BT-043): the parameter's window decides whether a Configuration's stage leaves it open.
            let window = window_of_decl(&d);
            // E254: a bound value's unit is the parameter's (owner decision 6); an entry with none takes it. A parameter
            // that declares no unit takes the entry's (the ADR addendum): only two declared units that differ clash.
            if let (Some(u), Some(pu)) = (used.as_ref().and_then(|u| u.unit.as_deref()), unit_of(&d)) {
                if !same_unit(u, &pu) {
                    out.push((
                        true,
                        "E254",
                        e.file_path.clone(),
                        format!(
                            "{at}unit `{u}` differs from the unit `{pu}` of parameter {}.{} — write `unit: {pu}`, or omit `unit:` to take the parameter's",
                            d.feature_qname, ph.param
                        ),
                    ));
                }
            }
            // A bound value's own condition: its entry's and every enclosing entry's appliesWhen (REQ-TRS-VARVAL-002).
            let gate = used.as_ref().and_then(|u| {
                let g: Vec<&serde_yaml::Value> = u.gates.iter().collect();
                crate::variant_values::gates_expr(&g, &alias).ok().flatten()
            });
            let active = |sel: &crate::projection::Selection| {
                crate::projection::is_active_canon(e, sel, &pkg, &alias) && gate.as_ref().is_none_or(|x| x.eval(&|q: &str| sel.get(q).copied().unwrap_or(false)))
            };
            let mut escapes: Vec<String> = Vec::new();
            let mut undecided: Vec<String> = Vec::new();
            let mut unbound: Vec<String> = Vec::new();
            let mut no_initial: Vec<String> = Vec::new();
            let derived = crate::drives::takes_value_elsewhere(&drives, &d.feature_qname, &ph.param, d.entry);
            for ((c, sel), st) in configs.iter().zip(&sels).zip(&stages) {
                if !active(sel) {
                    continue;
                }
                let cid = c.frontmatter.id.clone().unwrap_or_else(|| c.qualified_name.clone());
                let st = st.as_ref();
                if sel.get(&d.feature_qname).copied() != Some(true) {
                    // GH #612: a feature a later stage can still deselect is undecided there, not deselected.
                    match st.filter(|s| s.undecided.contains(&d.feature_qname)) {
                        Some(s) => {
                            let later = feature_windows.get(&d.feature_qname).and_then(|w| w.after(s.stage)).map(|w| w.describe());
                            undecided.push(match later {
                                Some(w) => format!("{cid} (stage {}; it can still be deselected at {w})", s.stage.name()),
                                None => format!("{cid} (stage {})", s.stage.name()),
                            });
                        }
                        None => escapes.push(cid),
                    }
                    continue;
                }
                let bound_here = binding(elements, resolver, c, &d.feature_qname, &ph.param).is_some();
                // W246 (owner decision 5): open at runtime, with no initial value from the Configuration, where only the
                // running system can still give one. A Configuration a staged one derives from is completed by that one.
                if let Some(w) = window.filter(|w| w.reaches_runtime() && !derived && !bound_here && !partial.contains(&c.qualified_name)) {
                    let left = match st {
                        Some(s) => w.after(s.stage),
                        None => Some(w),
                    };
                    if left.is_some_and(|l| l.earliest.is_runtime()) {
                        no_initial.push(cid.clone());
                    }
                }
                // REQ-TRS-BT-043: a parameter open at the Configuration's stage is open, not unbound.
                let open_here = match (st, window) {
                    (Some(s), Some(w)) => w.after(s.stage).is_some(),
                    _ => false,
                };
                if !derived && !open_here && value_for(elements, resolver, Some(c), ph).is_none() {
                    unbound.push(cid);
                } else if used.is_some() {
                    // E247 widened to bound values: the parameter's own range / enumValues.
                    if let Some(v) = value_for(elements, resolver, Some(c), ph) {
                        if let Err(expect) = check_param(&d, &v) {
                            out.push((
                                true,
                                "E247",
                                e.file_path.clone(),
                                format!("{at}placeholder '{}' is '{v}' in configuration {cid}, but the value must lie within {expect}", ph.raw),
                            ));
                        }
                    }
                }
            }
            if !escapes.is_empty() {
                out.push((
                    true,
                    "E242",
                    e.file_path.clone(),
                    format!(
                        "{at}placeholder '{}': the {} is active in configuration(s) that do not select '{}': {} — gate it with appliesWhen",
                        ph.raw,
                        if used.as_ref().is_some_and(|u| !u.path.is_empty()) { "entry" } else { "element" },
                        d.feature_qname,
                        escapes.join(", ")
                    ),
                ));
            }
            if !undecided.is_empty() {
                out.push((
                    true,
                    "E242",
                    e.file_path.clone(),
                    format!(
                        "{at}placeholder '{}': the {} is active in configuration(s) where '{}' is still undecided: {} — a later stage can deselect it; gate it with appliesWhen",
                        ph.raw,
                        if used.as_ref().is_some_and(|u| !u.path.is_empty()) { "entry" } else { "element" },
                        d.feature_qname,
                        undecided.join(", ")
                    ),
                ));
            }
            if !no_initial.is_empty() {
                out.push((
                    false,
                    "W246",
                    e.file_path.clone(),
                    format!(
                        "{at}placeholder '{}' references parameter {}.{}, which the running system binds ({}), and no initial value is given in configuration(s): {}",
                        ph.raw,
                        d.feature_qname,
                        ph.param,
                        window.map(|w| w.describe()).unwrap_or_default(),
                        no_initial.join(", ")
                    ),
                ));
            }
            if !unbound.is_empty() {
                out.push((
                    firm,
                    if firm { "E243" } else { "W245" },
                    e.file_path.clone(),
                    format!(
                        "{at}placeholder '{}' has no binding, fixed value or default in configuration(s): {}",
                        ph.raw,
                        unbound.join(", ")
                    ),
                ));
            }
        }
    }
    out
}

/// Where [`bound_value_findings`] messages name the Configurations, before they are joined.
pub const IN_CONFIGS: &str = "\u{1}";

/// `(is_error, code, file, message)`.
type Row = (bool, &'static str, String, String);

/// GH #625 (`REQ-TRS-VARVAL-009`): each value bound to a parameter (`REQ-TRS-VARVAL-004`) checked against its data
/// type in every stored Configuration — that one only with `only_config` (the `--config` lens) — as the literal it takes
/// there would be: `E682` (range, pattern), `E684` (enumeration) and, for an `AttributeDef` default, `E681`. A
/// Configuration checks nothing where the element or entry is inactive, the parameter's feature is not selected, the
/// parameter has no value (`E243`/`W245`), or it is still open at the Configuration's `bindingStage:` and the
/// Configuration does not bind it (`REQ-TRS-BT-043`). One finding per message, naming every Configuration that gives it.
pub fn bound_value_findings(elements: &[RawElement], resolver: &Resolver, only_config: Option<&str>) -> Vec<Row> {
    use crate::variability;
    if !values_any(elements) || !elements.iter().any(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)) {
        return Vec::new();
    }
    let config_idx: Vec<usize> = elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.frontmatter.element_type == Some(ElementType::Configuration) && only_config.is_none_or(|q| e.qualified_name == q))
        .map(|(i, _)| i)
        .collect();
    if config_idx.is_empty() {
        return Vec::new();
    }
    let subjects: Vec<usize> = elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.frontmatter.element_type != Some(ElementType::Configuration) && has_value_uses(e))
        .map(|(i, _)| i)
        .collect();
    let only: std::collections::HashSet<String> = subjects.iter().map(|&i| elements[i].qualified_name.clone()).collect();
    let pkg = variability::package_conditions(elements);
    let alias = variability::feature_id_to_qname(elements);
    let staged = elements.iter().any(|e| e.frontmatter.binding_stage.is_some());
    let ctx = staged.then(|| crate::staging::StageContext::new(elements));
    let unit_of_ph = |ph: &Placeholder| decl(elements, resolver, &ph.feature, &ph.param).ok().and_then(|d| unit_of(&d));
    let mut view: Vec<RawElement> = elements.to_vec();
    // (is_error, code, file, message with IN_CONFIGS) -> the Configurations, in model order
    let mut found: Vec<(Row, Vec<String>)> = Vec::new();
    for &ci in &config_idx {
        let c = &elements[ci];
        let cid = c.frontmatter.id.clone().unwrap_or_else(|| c.qualified_name.clone());
        let sel = variability::canon_selection(&c.frontmatter.feature_selections(), &alias);
        let stage = ctx.as_ref().and_then(|x| x.stage(ci));
        let decide = |u: &ValueUse| -> Option<String> {
            if crate::value_refs::is_value_target(elements, resolver, &u.ph.feature) {
                return None;
            }
            let g: Vec<&serde_yaml::Value> = u.gates.iter().collect();
            if let Some(x) = crate::variant_values::gates_expr(&g, &alias).ok().flatten() {
                if !x.eval(&|q: &str| sel.get(q).copied().unwrap_or(false)) {
                    return None;
                }
            }
            let d = decl(elements, resolver, &u.ph.feature, &u.ph.param).ok()?;
            if sel.get(&d.feature_qname).copied() != Some(true) {
                return None;
            }
            // GH #612: a value still open at the Configuration's stage is not decided there, unless it binds it.
            if let (Some(st), Some(w)) = (stage, window_of_decl(&d)) {
                if w.after(st).is_some() && binding(elements, resolver, c, &d.feature_qname, &u.ph.param).is_none() {
                    return None;
                }
            }
            value_for(elements, resolver, Some(c), &u.ph)
        };
        let mut notes: HashMap<usize, String> = HashMap::new();
        let mut defaults: Vec<usize> = Vec::new();
        for &i in &subjects {
            let e = &elements[i];
            view[i] = e.clone();
            if !crate::projection::is_active_canon(e, &sel, &pkg, &alias) {
                continue;
            }
            if substitute_value_uses(&mut view[i], &decide, &unit_of_ph) {
                substituted_slots(e, &view[i], &mut notes);
                if e.frontmatter.element_type == Some(ElementType::AttributeDef) {
                    defaults.push(i);
                }
            }
        }
        if notes.is_empty() {
            continue;
        }
        let mut here: Vec<Row> = Vec::new();
        // An AttributeDef's own default against its own type (E681), as `data_types::check` reads a literal.
        for &i in &defaults {
            let (def, orig) = (&view[i], &elements[i]);
            let (Some(v), Some(ph)) = (def.frontmatter.default.as_ref(), orig.frontmatter.default.as_ref().and_then(whole)) else { continue };
            if whole(v).is_some() {
                continue;
            }
            if let Some(why) = crate::data_types::violation(v, &crate::data_types::effective(def, &view, resolver)) {
                let shown = crate::data_types::text_of(v);
                let rest = why.strip_prefix("is ").map(str::to_string).unwrap_or_else(|| format!("and {why}"));
                here.push((true, "E681", def.file_path.clone(), format!("{}: default is bound to {}, which is {shown} in {IN_CONFIGS}, {rest}", def.qualified_name, ph.raw)));
            }
        }
        here.extend(
            crate::usage_values::check_bound(&view, resolver, &only, notes)
                .into_iter()
                .filter(|f| matches!(f.1, "E682" | "E684") && f.3.contains(IN_CONFIGS)),
        );
        for f in here {
            match found.iter_mut().find(|(k, _)| *k == f) {
                Some((_, cs)) => cs.push(cid.clone()),
                None => found.push((f, vec![cid.clone()])),
            }
        }
    }
    found
        .into_iter()
        .map(|((err, code, file, msg), cs)| (err, code, file, msg.replace(IN_CONFIGS, &cs.join(", "))))
        .collect()
}

/// For the feature `feature_qname`: parameter name -> qualified names of the elements whose
/// body or name references it (`{{feature.param}}`), sorted.
pub fn consumers(elements: &[RawElement], resolver: &Resolver, feature_qname: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut out: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for e in elements {
        for ph in of_element(e) {
            let q = resolver.resolve_ref(elements, &ph.feature).map(|f| f.qualified_name.as_str()).unwrap_or(&ph.feature);
            // Only declared parameters; a mistyped one is E241, not a consumer.
            if q == feature_qname && decl(elements, resolver, feature_qname, &ph.param).is_ok() {
                let v = out.entry(ph.param.clone()).or_default();
                if !v.contains(&e.qualified_name) {
                    v.push(e.qualified_name.clone());
                }
            }
        }
    }
    for v in out.values_mut() {
        v.sort();
    }
    out
}

/// As [`consumers`], per entry (GH #612, REQ-TRS-BT-044 #feature): a value bound to a parameter is named by its entry
/// (`Elem.path`; an `Attribute`/`AttributeDef` bound by its own value by its qualified name), a placeholder in text,
/// a field, a tagged value or a step by the element. Sorted.
pub fn consumer_entries(elements: &[RawElement], resolver: &Resolver, feature_qname: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut out: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for e in elements {
        let uses = of_text(e).into_iter().map(|ph| (ph, e.qualified_name.clone())).chain(value_uses(e).into_iter().map(|u| {
            let k = if u.path.is_empty() { e.qualified_name.clone() } else { format!("{}.{}", e.qualified_name, u.path) };
            (u.ph, k)
        }));
        for (ph, k) in uses {
            let q = resolver.resolve_ref(elements, &ph.feature).map(|f| f.qualified_name.as_str()).unwrap_or(&ph.feature);
            if q == feature_qname && decl(elements, resolver, feature_qname, &ph.param).is_ok() {
                let v = out.entry(ph.param.clone()).or_default();
                if !v.contains(&k) {
                    v.push(k);
                }
            }
        }
    }
    for v in out.values_mut() {
        v.sort();
    }
    out
}

/// The effective text of `feature.param` in `cfg` (binding, fixed value, derived value, default), with no unit.
pub fn param_text(elements: &[RawElement], resolver: &Resolver, cfg: Option<&RawElement>, feature: &str, param: &str) -> Option<String> {
    let ph = Placeholder { raw: String::new(), feature: feature.to_string(), param: param.to_string(), unit: false };
    value_for(elements, resolver, cfg, &ph)
}

/// The value parameter `param` of `feature_qname` takes in configuration `cfg` (its binding,
/// else the fixed `value:`, else the `default:`), `None` when unbound.
pub fn value_in_config(elements: &[RawElement], resolver: &Resolver, cfg: &RawElement, feature_qname: &str, param: &str) -> Option<String> {
    let ph = Placeholder { raw: String::new(), feature: feature_qname.to_string(), param: param.to_string(), unit: false };
    value_for(elements, resolver, Some(cfg), &ph)
}

/// Whether the parameter takes its value from another parameter (`derivedFrom:`, a driver's `drives:`, a deprecated `bindTo:`)
/// rather than from a binding, so "unbound" would be the wrong thing to report.
pub fn is_derived(elements: &[RawElement], resolver: &Resolver, feature_qname: &str, param: &str) -> bool {
    decl(elements, resolver, feature_qname, param)
        .map(|d| crate::drives::takes_value_elsewhere(&crate::drives::DriveGraph::new(elements), &d.feature_qname, param, d.entry))
        .unwrap_or(false)
}
