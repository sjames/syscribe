//! The project glossary (`ADR-SYS-REQLINT-001` D3): `Term` elements — written one per file
//! (`type: Term`, `TERM-*`) or many to a `type: Glossary` sheet whose `terms:` list the walker
//! explodes into `Term`s — and the matching of their words in requirement statements.
//!
//! A term's `name`, `synonyms` and `acronym` are its **phrases**. [`Glossary::mark`] finds every
//! occurrence of a phrase in a text: case-insensitive, on word boundaries (a letter, digit, `_` or
//! `-` next to it breaks the match), the longest phrase first, a trailing `s`/`es` accepted, any
//! run of whitespace matching a space. The requirement lint (`crate::req_lint`) does not report a
//! `W110`, `W111`, `W115` or `W116` match inside a marked span. A term's `avoid:` words are matched
//! the same way by [`Glossary::avoided`] (`W117`).
//!
//! Scope (owner decision 7): every `Term` of the model, plus the `Term`s of `[repos]` peers reached
//! through `repoImports:` ([`Glossary::build`]).
//!
//! Findings, always on: `E130` a malformed `Term` (no `name`, an empty definition, a `synonyms:` or
//! `avoid:` that is not a list of strings, an `acronym:` that is not one word, a `status` outside
//! `draft | approved | deprecated`, a `replacedBy:` that names no `Term`); `E131` two `Term`s that
//! share a phrase, or a word that is one term's phrase and another's `avoid:` (case-insensitive).

use std::collections::{BTreeMap, HashMap};

use crate::config::ValidateConfig;
use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::validator::{Finding, Severity};

/// The `status:` vocabulary of a `Term`; absent means `approved`.
pub const STATUSES: &[&str] = &["draft", "approved", "deprecated"];

/// How a word relates to a term (`glossary` lookup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Name,
    Synonym,
    Acronym,
    Avoid,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Name => "name",
            Role::Synonym => "synonym",
            Role::Acronym => "acronym",
            Role::Avoid => "avoid",
        }
    }
}

/// One defined term.
#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    /// The `TERM-*` id (or the qualified name when it has none).
    pub id: String,
    pub qname: String,
    /// The term as written ("normal band").
    pub name: String,
    pub synonyms: Vec<String>,
    pub acronym: Option<String>,
    pub avoid: Vec<String>,
    /// `draft`, `approved` (the default) or `deprecated`.
    pub status: String,
    /// `replacedBy:` as written.
    pub replaced_by: Option<String>,
    /// The body: the definition.
    pub definition: String,
    pub file: String,
    /// The `[repos]` alias, for a peer's term.
    pub repo: Option<String>,
}

impl Term {
    /// The term's phrases: name, synonyms and acronym, with their roles.
    pub fn phrases(&self) -> Vec<(&str, Role)> {
        let mut out = vec![(self.name.as_str(), Role::Name)];
        out.extend(self.synonyms.iter().map(|s| (s.as_str(), Role::Synonym)));
        out.extend(self.acronym.iter().map(|s| (s.as_str(), Role::Acronym)));
        out.retain(|(p, _)| !p.trim().is_empty());
        out
    }

    /// The definition's first paragraph on one line (for hover and lists).
    pub fn short_definition(&self) -> String {
        let para = self.definition.trim().split("\n\n").next().unwrap_or("");
        para.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "qualifiedName": self.qname,
            "name": self.name,
            "synonyms": self.synonyms,
            "acronym": self.acronym,
            "avoid": self.avoid,
            "status": self.status,
            "replacedBy": self.replaced_by,
            "definition": self.definition.trim(),
            "file": self.file,
            "repo": self.repo,
        })
    }
}

fn strings(v: Option<&serde_yaml::Value>) -> Result<Vec<String>, ()> {
    match v {
        None | Some(serde_yaml::Value::Null) => Ok(Vec::new()),
        Some(serde_yaml::Value::Sequence(seq)) => seq
            .iter()
            .map(|x| x.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or(()))
            .collect(),
        Some(_) => Err(()),
    }
}

fn scalar(v: Option<&serde_yaml::Value>) -> Option<String> {
    match v? {
        serde_yaml::Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The term of a `Term` element (lenient: a malformed field reads as empty; [`findings`] reports it).
pub fn term_of(e: &RawElement, repo: Option<&str>) -> Option<Term> {
    if e.frontmatter.element_type != Some(ElementType::Term) {
        return None;
    }
    let fm = &e.frontmatter;
    let name = fm.name.as_deref().map(str::trim).filter(|s| !s.is_empty())?.to_string();
    Some(Term {
        id: fm.id.clone().unwrap_or_else(|| e.qualified_name.clone()),
        qname: e.qualified_name.clone(),
        name,
        synonyms: strings(fm.synonyms.as_ref()).unwrap_or_default(),
        acronym: scalar(fm.acronym.as_ref()).filter(|a| !a.contains(char::is_whitespace)),
        avoid: strings(fm.avoid.as_ref()).unwrap_or_default(),
        status: fm.status.clone().unwrap_or_else(|| "approved".to_string()),
        replaced_by: scalar(fm.replaced_by.as_ref()),
        definition: e.doc.trim().to_string(),
        file: e.file_path.clone(),
        repo: repo.map(String::from),
    })
}

/// A marked span of a text: `[start, end)` byte offsets and the index of the term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub term: usize,
}

/// A compiled phrase: with an optional plural suffix, and without.
#[derive(Debug, Clone)]
struct Phrase {
    re: regex::Regex,
    base: regex::Regex,
    len: usize,
    term: usize,
}

impl Phrase {
    fn new(phrase: &str, term: usize) -> Option<Phrase> {
        let words: Vec<String> = phrase.split_whitespace().map(regex::escape).collect();
        if words.is_empty() {
            return None;
        }
        let body = words.join(r"\s+");
        Some(Phrase {
            re: regex::Regex::new(&format!(r"(?i){body}(?:e?s)?")).ok()?,
            base: regex::Regex::new(&format!(r"(?i){body}")).ok()?,
            len: phrase.len(),
            term,
        })
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `[a, b)` of `text` stands on word boundaries: no letter, digit or `_` next to it, and no
/// hyphen joining it to a word (`band-pass`, `well-normal`).
pub fn on_boundary(text: &str, a: usize, b: usize) -> bool {
    let mut back = text[..a].chars().rev();
    let before = back.next();
    let before2 = back.next();
    let mut fwd = text[b..].chars();
    let after = fwd.next();
    let after2 = fwd.next();
    let joined = |c: Option<char>, next: Option<char>| match c {
        Some('-') => next.is_some_and(|n| n.is_alphanumeric()),
        Some(c) => is_word_char(c),
        None => false,
    };
    !joined(before, before2) && !joined(after, after2)
}

/// Every whole-word, case-insensitive occurrence of `phrases` (sorted longest first), non-overlapping.
fn mark_with(phrases: &[Phrase], text: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for p in phrases {
        for m in p.re.find_iter(text) {
            let a = m.start();
            let mut b = m.end();
            if !on_boundary(text, a, b) {
                // The plural suffix may have run into the next word; try the phrase alone.
                match p.base.find_at(text, a).filter(|x| x.start() == a) {
                    Some(x) if on_boundary(text, a, x.end()) => b = x.end(),
                    _ => continue,
                }
            }
            if out.iter().any(|s| a < s.end && s.start < b) {
                continue;
            }
            let at = out.partition_point(|s| s.start < a);
            out.insert(at, Span { start: a, end: b, term: p.term });
        }
    }
    out
}

/// The model's glossary.
#[derive(Debug, Clone, Default)]
pub struct Glossary {
    pub terms: Vec<Term>,
    phrases: Vec<Phrase>,
    avoid: Vec<Phrase>,
}

impl Glossary {
    /// The glossary of these terms.
    pub fn new(terms: Vec<Term>) -> Self {
        let mut phrases: Vec<Phrase> = Vec::new();
        let mut avoid: Vec<Phrase> = Vec::new();
        for (i, t) in terms.iter().enumerate() {
            phrases.extend(t.phrases().into_iter().filter_map(|(p, _)| Phrase::new(p, i)));
            avoid.extend(t.avoid.iter().filter_map(|w| Phrase::new(w, i)));
        }
        phrases.sort_by(|a, b| b.len.cmp(&a.len));
        avoid.sort_by(|a, b| b.len.cmp(&a.len));
        Glossary { terms, phrases, avoid }
    }

    /// The `Term`s of `elements` only.
    pub fn from_elements(elements: &[RawElement]) -> Self {
        Self::new(elements.iter().filter_map(|e| term_of(e, None)).collect())
    }

    /// The `Term`s of `elements`, plus those of the `[repos]` peers mounted by `repoImports:`
    /// (owner decision 7) when `config` has repos.
    pub fn build(elements: &[RawElement], config: Option<&ValidateConfig>) -> Self {
        let mut terms: Vec<Term> = elements.iter().filter_map(|e| term_of(e, None)).collect();
        if let Some(cfg) = config.filter(|c| c.has_repos()) {
            let mounts = if cfg.repo_mounts.is_empty() { crate::config::repo_mounts(elements, &cfg.repos) } else { cfg.repo_mounts.clone() };
            for m in &mounts {
                let Some(repo) = cfg.repos.iter().find(|r| r.alias == m.alias) else { continue };
                let prefix = format!("{}::", m.peer_qname);
                for e in &repo.model.elements {
                    if e.qualified_name == m.peer_qname || e.qualified_name.starts_with(&prefix) || m.peer_qname.is_empty() {
                        if let Some(t) = term_of(e, Some(&repo.alias)) {
                            if !terms.iter().any(|x| x.repo.as_deref() == Some(repo.alias.as_str()) && x.qname == t.qname) {
                                terms.push(t);
                            }
                        }
                    }
                }
            }
        }
        Self::new(terms)
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// Every occurrence of a term's name, synonym or acronym in `text`.
    pub fn mark(&self, text: &str) -> Vec<Span> {
        if self.phrases.is_empty() {
            return Vec::new();
        }
        mark_with(&self.phrases, text)
    }

    /// Every occurrence of a word some term lists under `avoid:`.
    pub fn avoided(&self, text: &str) -> Vec<Span> {
        if self.avoid.is_empty() {
            return Vec::new();
        }
        mark_with(&self.avoid, text)
    }

    /// The terms `word` names, with how: by name, synonym, acronym or `avoid:` (case-insensitive,
    /// a trailing `s`/`es` ignored). A `TERM-*` id or qualified name finds its term by name.
    pub fn lookup(&self, word: &str) -> Vec<(&Term, Role)> {
        let w = word.trim();
        let mut out: Vec<(&Term, Role)> = Vec::new();
        for t in &self.terms {
            if t.id == w || t.qname == w {
                out.push((t, Role::Name));
                continue;
            }
            let hit = |p: &str| {
                Phrase::new(p, 0).is_some_and(|ph| mark_with(&[ph], w).iter().any(|s| s.start == 0 && s.end == w.len()))
            };
            if let Some((_, role)) = t.phrases().into_iter().find(|(p, _)| hit(p)) {
                out.push((t, role));
            } else if t.avoid.iter().any(|a| hit(a)) {
                out.push((t, Role::Avoid));
            }
        }
        out
    }

    /// The term `word` defines (by name, synonym, acronym, id or qualified name), if any.
    pub fn find(&self, word: &str) -> Option<&Term> {
        self.lookup(word).into_iter().find(|(_, r)| *r != Role::Avoid).map(|(t, _)| t)
    }

    /// The term `replacedBy` of `t` names, if it resolves.
    pub fn successor(&self, t: &Term) -> Option<&Term> {
        let r = t.replaced_by.as_deref()?;
        self.terms.iter().find(|x| x.id == r || x.qname == r).or_else(|| self.find(r))
    }

    /// Whether `token` (an acronym candidate) is defined: a term's acronym, name or synonym.
    pub fn defines(&self, token: &str) -> bool {
        self.lookup(token).iter().any(|(_, r)| *r != Role::Avoid)
    }
}

fn err(code: &'static str, file: &str, message: String) -> Finding {
    Finding { code, file: file.to_string(), message, severity: Severity::Error }
}

/// `E130` and `E131` over the model's own `Term`s.
pub fn findings(elements: &[RawElement], resolver: &Resolver) -> Vec<Finding> {
    let mut out = Vec::new();
    let terms: Vec<&RawElement> = elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::Term)).collect();
    for e in &terms {
        let fm = &e.frontmatter;
        let label = fm.id.clone().unwrap_or_else(|| e.qualified_name.clone());
        let mut bad = |m: String| out.push(err("E130", &e.file_path, format!("Term {label}: {m}")));
        if fm.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
            bad("no `name:` — write the term as it appears in the text".into());
        }
        if e.doc.trim().is_empty() {
            bad("the definition is empty — write it in the body (or as `definition:` on a Glossary entry)".into());
        }
        for (key, v) in [("synonyms", fm.synonyms.as_ref()), ("avoid", fm.avoid.as_ref())] {
            if strings(v).is_err() {
                bad(format!("`{key}:` must be a list of non-empty strings"));
            }
        }
        if let Some(a) = fm.acronym.as_ref() {
            if scalar(Some(a)).is_none_or(|s| s.contains(char::is_whitespace)) {
                bad("`acronym:` must be one word (\"MPPT\")".into());
            }
        }
        if let Some(s) = fm.status.as_deref() {
            if !STATUSES.contains(&s) {
                bad(format!("status `{s}` is not one of {}", STATUSES.join(", ")));
            }
        }
        if let Some(r) = fm.replaced_by.as_ref() {
            match scalar(Some(r)) {
                None => bad("`replacedBy:` must name a Term".into()),
                Some(r) => {
                    let t = resolver.resolve_ref(elements, &r);
                    if !t.is_some_and(|t| t.frontmatter.element_type == Some(ElementType::Term)) {
                        bad(format!("`replacedBy: {r}` does not name a Term"));
                    }
                }
            }
        }
    }
    // E131: a phrase shared by two terms, or one term's phrase another's `avoid:` word.
    let parsed: Vec<Term> = terms.iter().filter_map(|e| term_of(e, None)).collect();
    let mut owner: BTreeMap<String, usize> = BTreeMap::new();
    let key = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let mut reported: HashMap<(usize, usize), ()> = HashMap::new();
    for (i, t) in parsed.iter().enumerate() {
        for (p, role) in t.phrases() {
            match owner.get(&key(p)) {
                Some(&j) if j != i => {
                    if reported.insert((j, i), ()).is_none() {
                        out.push(err(
                            "E131",
                            &t.file,
                            format!("Term {}: its {} '{p}' is also a name, synonym or acronym of {} — a word may be defined once", t.id, role.as_str(), parsed[j].id),
                        ));
                    }
                }
                _ => {
                    owner.insert(key(p), i);
                }
            }
        }
    }
    for (i, t) in parsed.iter().enumerate() {
        for a in &t.avoid {
            if let Some(&j) = owner.get(&key(a)) {
                if j != i {
                    out.push(err(
                        "E131",
                        &t.file,
                        format!("Term {}: `avoid:` lists '{a}', which {} defines — a word cannot be both preferred and avoided", t.id, parsed[j].id),
                    ));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(name: &str, syn: &[&str], acr: Option<&str>, avoid: &[&str]) -> Term {
        Term {
            id: format!("TERM-{}", name.to_uppercase().replace(' ', "-")),
            qname: name.into(),
            name: name.into(),
            synonyms: syn.iter().map(|s| s.to_string()).collect(),
            acronym: acr.map(String::from),
            avoid: avoid.iter().map(|s| s.to_string()).collect(),
            status: "approved".into(),
            replaced_by: None,
            definition: "d".into(),
            file: "f".into(),
            repo: None,
        }
    }

    #[test]
    fn marks_whole_words_longest_first_with_plurals() {
        let g = Glossary::new(vec![t("normal band", &["normal operating band"], None, &[]), t("band", &[], None, &[])]);
        let text = "Stay in the Normal\n  Operating Band, or in normal bands; not abnormal band-pass.";
        let spans = g.mark(text);
        let got: Vec<&str> = spans.iter().map(|s| &text[s.start..s.end]).collect();
        assert_eq!(got, ["Normal\n  Operating Band", "normal bands"]);
    }

    #[test]
    fn acronyms_and_lookup() {
        let g = Glossary::new(vec![t("maximum power point tracking", &[], Some("MPPT"), &["max tracking"])]);
        assert_eq!(g.mark("the MPPT loop").len(), 1);
        assert_eq!(g.lookup("mppt")[0].1, Role::Acronym);
        assert_eq!(g.lookup("max tracking")[0].1, Role::Avoid);
        assert!(g.defines("MPPT"));
        assert!(!g.defines("PV"));
        assert_eq!(g.avoided("use max tracking here").len(), 1);
    }
}
