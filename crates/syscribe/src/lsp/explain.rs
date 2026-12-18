//! Self-explaining diagnostics (GH #386, `REQ-TRS-LSP-048`..`050`, `052`).
//!
//! * `codeDescription.href`: the section of the rule reference (`docs/validation/rules.md`, embedded)
//!   whose table lists the code, with the anchor the documentation build gives that heading. The site
//!   is the published one (`site_url` in `mkdocs.yml`) unless the initialization option `docsBaseUrl`
//!   names another (or `""`, none).
//! * `relatedInformation`: for the findings that involve another element, that element, found through
//!   the resolver from the reference fields of the element the finding is on ([`Related`]).
//! * The explanation on hover: the text `syscribe explain` prints (the embedded catalogue
//!   `prompts/spec/validation.md`, through [`crate::explain::describe`]), with the quick fixes the server
//!   offers for the code, which the caller takes from the code actions themselves.
//! * Severity by code class, and `DiagnosticTag.Deprecated` for a finding whose catalogue row calls the
//!   keys it reports deprecated, on the first of those keys.

use std::collections::HashMap;
use std::sync::OnceLock;

use tower_lsp::lsp_types::*;

use syscribe_model::element::RawElement;
use syscribe_model::projection::{outbound_refs, RefKind};
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::{Finding, Severity};

use super::store::LspStore;

/// The published documentation (`site_url` in `mkdocs.yml`).
pub(super) const DEFAULT_DOCS_BASE: &str = "https://sjames.github.io/syscribe/";

/// The rule reference, as the documentation build reads it.
const RULES_MD: &str = include_str!("../../../../docs/validation/rules.md");

// ── codeDescription ──────────────────────────────────────────────────────────

/// The anchor Python-Markdown's `toc` extension gives a heading (its default `slugify`): the text
/// reduced to ASCII (a non-ASCII character is dropped, as NFKD-then-ASCII drops `–`, `§`, `↔`),
/// characters other than word characters, spaces and hyphens removed, trimmed, lower-cased, and each
/// run of spaces and hyphens made one `-`.
pub(super) fn slugify(heading: &str) -> String {
    let kept: String = heading.chars().filter(|c| c.is_ascii() && (c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || c.is_ascii_whitespace())).collect();
    let mut out = String::new();
    let mut sep = false;
    for c in kept.trim().to_ascii_lowercase().chars() {
        if c == '-' || c.is_ascii_whitespace() {
            sep = true;
            continue;
        }
        if sep && !out.is_empty() {
            out.push('-');
        }
        sep = false;
        out.push(c);
    }
    if sep && !out.is_empty() {
        // A trailing hyphen run collapses to one hyphen, as the regex keeps it.
        out.push('-');
    }
    out
}

/// A `E###`/`W###`/`I###` code.
fn is_code(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 4 && matches!(b[0], b'E' | b'W' | b'I') && b[1..].iter().all(u8::is_ascii_digit)
}

/// Code → anchor of the first section of the rule reference whose table has a row for it.
fn anchors_in(md: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut current = String::new();
    let mut in_fence = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(h) = line.strip_prefix('#') {
            let text = h.trim_start_matches('#');
            if text.starts_with(' ') {
                let base = slugify(text);
                // `toc` makes a repeated id unique with `_1`, `_2`, …
                let n = used.entry(base.clone()).or_insert(0);
                current = if *n == 0 { base.clone() } else { format!("{base}_{n}") };
                *n += 1;
                continue;
            }
        }
        let t = line.trim();
        if let Some(rest) = t.strip_prefix('|') {
            let first = rest.split('|').next().unwrap_or("").trim().trim_matches('`').trim();
            if is_code(first) && !current.is_empty() {
                out.entry(first.to_string()).or_insert_with(|| current.clone());
            }
        }
    }
    out
}

fn anchors() -> &'static HashMap<String, String> {
    static A: OnceLock<HashMap<String, String>> = OnceLock::new();
    A.get_or_init(|| anchors_in(RULES_MD))
}

/// The anchor of `code` in the rule reference.
pub(super) fn anchor(code: &str) -> Option<&'static str> {
    anchors().get(code).map(String::as_str)
}

/// The `docsBaseUrl` initialization option (top level or under `syscribe`): the rule reference page
/// under that site, `None` for an empty value. Unset: the published site.
pub(super) fn docs_setting(options: Option<&serde_json::Value>) -> Option<String> {
    let raw = options.and_then(|o| o.get("syscribe").and_then(|s| s.get("docsBaseUrl")).or_else(|| o.get("docsBaseUrl")));
    match raw {
        Some(serde_json::Value::String(s)) => rules_page(s.trim()),
        Some(serde_json::Value::Null) => None,
        _ => rules_page(DEFAULT_DOCS_BASE),
    }
}

/// The rule reference page under the documentation site `base`: `validation/rules/`, or
/// `validation/rules/index.html` under a `file:` base (a site read from disk has no directory index).
pub(super) fn rules_page(base: &str) -> Option<String> {
    if base.is_empty() {
        return None;
    }
    let base = if base.ends_with('/') { base.to_string() } else { format!("{base}/") };
    let page = if base.starts_with("file:") { "validation/rules/index.html" } else { "validation/rules/" };
    Some(format!("{base}{page}"))
}

/// The link of `code` on the rule reference `page`: the code's section, else the page.
pub(super) fn href(page: &str, code: &str) -> Option<Url> {
    match anchor(code) {
        Some(a) => Url::parse(&format!("{page}#{a}")).ok(),
        None => Url::parse(page).ok(),
    }
}

// ── severity and tags ────────────────────────────────────────────────────────

/// The severity of a finding by its class: `I` codes are information, `E` errors, `W` warnings.
pub(super) fn severity(f: &Finding) -> DiagnosticSeverity {
    match f.code.as_bytes().first() {
        Some(b'I') => DiagnosticSeverity::INFORMATION,
        Some(b'E') => DiagnosticSeverity::ERROR,
        Some(b'W') => DiagnosticSeverity::WARNING,
        _ => match f.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
            Severity::Info => DiagnosticSeverity::INFORMATION,
        },
    }
}

/// The keys a catalogue row calls deprecated: the backticked keys after "deprecated" and before
/// "key(s)"/"field(s)" (`the deprecated `from:`/`to:`/`trigger:` keys` → `from`, `to`, `trigger`).
fn deprecated_keys_in(text: &str) -> Vec<String> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?i)\bdeprecated\s+((?:`[^`]+`\s*(?:/|,|\bor\b|\band\b)?\s*)+)(?:keys?|fields?)\b").expect("regex"));
    let mut out = Vec::new();
    for c in re.captures_iter(text) {
        for span in c[1].split('`').skip(1).step_by(2) {
            let k = span.trim().trim_end_matches(':');
            if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !out.iter().any(|x| x == k) {
                out.push(k.to_string());
            }
        }
    }
    out
}

/// The keys `code`'s catalogue row calls deprecated; empty for a code that reports none.
pub(super) fn deprecated_keys(code: &str) -> &'static [String] {
    static D: OnceLock<std::sync::Mutex<HashMap<String, &'static [String]>>> = OnceLock::new();
    let m = D.get_or_init(Default::default);
    let Ok(mut m) = m.lock() else { return &[] };
    *m.entry(code.to_string()).or_insert_with(|| {
        let keys = crate::explain::describe(code).map(|(t, _)| deprecated_keys_in(&t)).unwrap_or_default();
        Box::leak(keys.into_boxed_slice())
    })
}

/// The range of the first of `keys` used as a frontmatter key in `text` (`key:` or `- key:`).
pub(super) fn key_range(text: &str, keys: &[String]) -> Option<Range> {
    let mut lines = text.lines();
    if lines.next()? != "---" {
        return None;
    }
    for (i, line) in lines.enumerate() {
        if line == "---" {
            return None;
        }
        let indent = line.len() - line.trim_start().len();
        let rest = &line[indent..];
        let (col, rest) = match rest.strip_prefix("- ") {
            Some(r) => (indent + 2 + (r.len() - r.trim_start().len()), r.trim_start()),
            None => (indent, rest),
        };
        if let Some(k) = keys.iter().find(|k| rest.strip_prefix(k.as_str()).is_some_and(|r| r.starts_with(':'))) {
            let line_no = (i + 1) as u32;
            return Some(Range::new(Position::new(line_no, col as u32), Position::new(line_no, (col + k.len()) as u32)));
        }
    }
    None
}

// ── relatedInformation ───────────────────────────────────────────────────────

/// The codes [`Related::of`] knows the other element of.
pub(super) const RELATED_CODES: &[&str] = &["E101", "E108", "E310", "W303", "E312", "E226", "W019"];

/// Finds the other elements of a finding, over the elements a diagnostics pass validated.
pub(super) struct Related<'a> {
    store: &'a LspStore,
    elements: &'a [RawElement],
    resolver: OnceLock<Resolver>,
    /// The selected configuration's label, for the escaping references.
    label: Option<String>,
}

impl<'a> Related<'a> {
    pub(super) fn new(store: &'a LspStore, elements: &'a [RawElement], label: Option<String>) -> Related<'a> {
        Related { store, elements, resolver: OnceLock::new(), label }
    }

    fn resolve(&self, r: &str) -> Option<&'a RawElement> {
        let resolver = self.resolver.get_or_init(|| Resolver::new(self.elements));
        resolver.resolve_ref(self.elements, r)
    }

    fn info(&self, e: &RawElement, message: String) -> Option<DiagnosticRelatedInformation> {
        let uri = super::path_to_uri(&e.file_path)?;
        Some(DiagnosticRelatedInformation { location: Location { uri, range: super::definition_range(self.store, e) }, message })
    }

    /// The other elements `f` involves, each with what it is.
    pub(super) fn of(&self, f: &Finding) -> Vec<DiagnosticRelatedInformation> {
        if !RELATED_CODES.contains(&f.code) {
            return Vec::new();
        }
        let holders: Vec<&RawElement> = self.elements.iter().filter(|e| e.file_path == f.file).collect();
        let mut out: Vec<DiagnosticRelatedInformation> = Vec::new();
        let push = |e: &RawElement, m: String, out: &mut Vec<DiagnosticRelatedInformation>| {
            if let Some(i) = self.info(e, m) {
                if !out.iter().any(|o| o.location == i.location) {
                    out.push(i);
                }
            }
        };
        let name = |e: &RawElement| e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone());
        for h in holders {
            let fm = &h.frontmatter;
            match f.code {
                "E101" => {
                    let Some(id) = fm.id.as_deref() else { continue };
                    for o in self.elements.iter().filter(|o| o.file_path != f.file && o.frontmatter.id.as_deref() == Some(id)) {
                        push(o, format!("also declares the id `{id}` ({})", o.qualified_name), &mut out);
                    }
                }
                "E108" => {
                    for o in self.elements.iter().filter(|o| o.file_path != f.file && o.qualified_name == h.qualified_name) {
                        push(o, format!("also has the qualified name `{}`", h.qualified_name), &mut out);
                    }
                }
                "E310" => {
                    for r in fm.derived_from.iter().flatten() {
                        if let Some(p) = self.resolve(r) {
                            push(p, format!("the parent `{}` named by `derivedFrom:`: breaking it down needs a `breakdownAdr:`", name(p)), &mut out);
                        }
                    }
                }
                "W303" => {
                    if let Some(a) = fm.breakdown_adr.as_deref().and_then(|r| self.resolve(r)) {
                        let status = a.frontmatter.status.as_deref().unwrap_or("-");
                        push(a, format!("the breakdown ADR `{}` (status `{status}`)", name(a)), &mut out);
                    }
                }
                "E312" => {
                    // The elements whose `satisfies:` (or a link type extending it) names this parent.
                    let cov = syscribe_model::link_types::coverage_view(self.elements, &self.store.config.link_types);
                    for (i, e) in cov.iter().enumerate() {
                        let hit = e.frontmatter.satisfies.iter().flatten().any(|s| self.resolve(s).is_some_and(|t| t.qualified_name == h.qualified_name));
                        if hit {
                            let src = self.elements.get(i).unwrap_or(e);
                            push(src, format!("`{}` lists this parent requirement in `satisfies:`", name(src)), &mut out);
                        }
                    }
                }
                "E226" | "W019" => {
                    let kind = if f.code == "E226" { RefKind::Structural } else { RefKind::Traceability };
                    for (k, t) in outbound_refs(h) {
                        if k != kind || !f.message.contains(&format!("'{t}'")) {
                            continue;
                        }
                        if let Some(target) = self.resolve(&t) {
                            let m = match &self.label {
                                Some(l) => format!("`{}`, not active in {l}", name(target)),
                                None => format!("`{}`, not active in the selected configuration", name(target)),
                            };
                            push(target, m, &mut out);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }
}

// ── the explanation on hover ─────────────────────────────────────────────────

/// The hover section of one code: severity, the link to its rule, what it checks (and the fix, when the
/// catalogue gives one), the quick fixes on offer and the commands the explanation names. `None` for a
/// code the catalogue does not know.
pub(super) fn section(code: &str, page: Option<&str>, fixes: &[String]) -> Option<String> {
    let (text, commands) = crate::explain::describe(code)?;
    let sev = match code.as_bytes().first() {
        Some(b'E') => "error",
        Some(b'W') => "warning",
        _ => "information",
    };
    let mut md = format!("**{code}** · {sev}");
    if let Some(h) = page.and_then(|p| href(p, code)) {
        md.push_str(&format!(" · [rule reference]({h})"));
    }
    md.push_str("\n\n");
    // "… Fix: …" in a catalogue row: the check, then the fix.
    match text.split_once(" Fix: ").or_else(|| text.split_once(". Fix: ")) {
        Some((checks, fix)) => md.push_str(&format!("{}\n\n**Fix:** {}", checks.trim_end_matches('.'), fix.trim())),
        None => md.push_str(&text),
    }
    match fixes {
        [] => {}
        [one] => md.push_str(&format!("\n\n**Quick fix:** {one}")),
        many => {
            md.push_str("\n\n**Quick fixes:**");
            for f in many {
                md.push_str(&format!("\n- {f}"));
            }
        }
    }
    if !commands.is_empty() {
        let list: Vec<String> = commands.iter().map(|c| format!("`syscribe help {c}`")).collect();
        md.push_str(&format!("\n\nSee {}.", list.join(", ")));
    }
    Some(md)
}

/// The titles of the code actions in `actions` that answer `code` (`data.code`), in order.
pub(super) fn fixes_for(actions: &[CodeActionOrCommand], code: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in actions {
        if let CodeActionOrCommand::CodeAction(a) = a {
            if a.data.as_ref().and_then(|d| d.get("code")).and_then(|c| c.as_str()) == Some(code) && !out.contains(&a.title) {
                out.push(a.title.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_follow_python_markdown_toc() {
        assert_eq!(slugify(" Parse-time errors (E000–E027)"), "parse-time-errors-e000e027");
        assert_eq!(slugify(" §12 Traceability errors (E310–E316, E319)"), "12-traceability-errors-e310e316-e319");
        assert_eq!(slugify(" Safety / ASPICE warnings (W701–W703, W807, W029)"), "safety-aspice-warnings-w701w703-w807-w029");
        assert_eq!(slugify(" Safety↔security co-engineering (E844, W030)"), "safetysecurity-co-engineering-e844-w030");
        assert_eq!(slugify(" Feature-model check (`feature-check` command)"), "feature-model-check-feature-check-command");
        assert_eq!(slugify(" Deep analysis (`feature-check --deep`)"), "deep-analysis-feature-check-deep");
    }

    #[test]
    fn repeated_headings_get_a_suffix_and_codes_take_their_first_section() {
        let md = "# T\n\n## A (W1)\n\n| Code | C |\n|---|---|\n| W001 | x |\n\n## A (W1)\n\n| Code | C |\n|---|---|\n| `W002` | y |\n| W001 | again |\n";
        let a = anchors_in(md);
        assert_eq!(a.get("W001").map(String::as_str), Some("a-w1"));
        assert_eq!(a.get("W002").map(String::as_str), Some("a-w1_1"));
    }

    /// Every code the catalogue explains has a section in the rule reference, so every diagnostic links
    /// to its rule (REQ-TRS-LSP-050 #complete; `catalogue_tests` covers the explanations themselves).
    #[test]
    fn every_catalogued_code_has_a_rule_reference_section() {
        let (_, catalogue) = crate::spec::SECTIONS.iter().find(|(n, _)| *n == "validation").unwrap();
        let mut missing = Vec::new();
        for line in catalogue.lines() {
            let first = line.trim().trim_start_matches('|').split('|').next().unwrap_or("").trim().trim_matches('`').trim();
            if is_code(first) && anchor(first).is_none() {
                missing.push(first.to_string());
            }
        }
        assert!(missing.is_empty(), "no rule reference section for {missing:?}");
        assert_eq!(anchor("W005"), Some("coverage-warnings-w002w005"));
        assert_eq!(anchor("E101"), Some("cross-reference-errors-e101e106-e110e128"));
    }

    #[test]
    fn the_rules_page_follows_the_base() {
        assert_eq!(docs_setting(None).as_deref(), Some("https://sjames.github.io/syscribe/validation/rules/"));
        assert_eq!(docs_setting(Some(&serde_json::json!({"syscribe": {"docsBaseUrl": "file:///d"}}))).as_deref(), Some("file:///d/validation/rules/index.html"));
        assert_eq!(docs_setting(Some(&serde_json::json!({"docsBaseUrl": "http://h/x/"}))).as_deref(), Some("http://h/x/validation/rules/"));
        assert_eq!(docs_setting(Some(&serde_json::json!({"docsBaseUrl": ""}))), None);
        let h = href("https://sjames.github.io/syscribe/validation/rules/", "W005").unwrap();
        assert_eq!(h.as_str(), "https://sjames.github.io/syscribe/validation/rules/#coverage-warnings-w002w005");
    }

    /// The deprecated-key codes are read from the catalogue: W075 today, and nothing that merely
    /// mentions a `deprecated` status.
    #[test]
    fn deprecated_keys_come_from_the_catalogue() {
        assert_eq!(deprecated_keys("W075"), ["from", "to", "trigger"]);
        for code in ["E304", "E926", "W093", "W975", "W005"] {
            assert!(deprecated_keys(code).is_empty(), "{code}");
        }
        let (_, catalogue) = crate::spec::SECTIONS.iter().find(|(n, _)| *n == "validation").unwrap();
        let tagged: Vec<String> = catalogue
            .lines()
            .filter_map(|l| {
                let c = l.trim().trim_start_matches('|').split('|').next()?.trim().trim_matches('`').trim();
                (is_code(c) && !deprecated_keys(c).is_empty()).then(|| c.to_string())
            })
            .collect();
        assert_eq!(tagged, ["W075"]);
    }

    #[test]
    fn the_key_range_is_the_first_deprecated_key() {
        let t = "---\ntype: StateDef\nsubStates:\n  - name: a\n    transitions:\n      - to: b\n        trigger: x\n---\nto: body\n";
        let keys = ["from".to_string(), "to".to_string(), "trigger".to_string()];
        assert_eq!(key_range(t, &keys), Some(Range::new(Position::new(5, 8), Position::new(5, 10))));
        assert_eq!(key_range("---\nname: x\n---\nto: y\n", &keys), None);
    }

    #[test]
    fn a_section_splits_the_fix_and_lists_quick_fixes() {
        let s = section("W093", Some("https://x/validation/rules/"), &["Do it".to_string()]).unwrap();
        assert!(s.starts_with("**W093** · warning · [rule reference](https://x/validation/rules/#"), "{s}");
        assert!(s.contains("\n\n**Fix:** answer the question"), "{s}");
        assert!(s.contains("**Quick fix:** Do it"), "{s}");
        assert!(section("X999", None, &[]).is_none());
    }
}
