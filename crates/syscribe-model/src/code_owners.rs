//! Code-to-model lookup (GH #485, `ADR-SYS-HARNESS-001` decision 5, `REQ-TRS-HARNESS-004`): given a source path,
//! a directory, or `path#symbol`, the design elements whose `implementedBy:` names it, the requirements they
//! satisfy, and the TestCases that verify those (with the TestCases whose `sourceFile:` names the path).
//!
//! It is the reverse of [`crate::trace_code`]'s question and uses the same rules: every entry is resolved like
//! `W023` ([`crate::trace_code::entry_rel`], i.e. `ValidateConfig::classify_source`), made relative to the
//! repository, and matched by [`crate::trace_code::names`] — the entry is the path, a path inside it, or a
//! directory above it. A `path#symbol` entry (GH #564) names its file; when both the query and the entry carry a
//! symbol, they must agree.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config::{SourceLocation, ValidateConfig};
use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::trace_code::{entry_rel, names, rel_to};

/// A resolved query: a repository-relative path and an optional symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    /// What was asked, as given.
    pub raw: String,
    /// Repository-relative, `/`-separated; empty for the repository root.
    pub rel: String,
    pub symbol: Option<String>,
}

/// One element, as the report shows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct ElementRef {
    pub id: String,
    pub qualified_name: String,
    #[serde(rename = "type")]
    pub element_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

/// How one entry names the queried path.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Naming {
    /// The entry as written (`repo:crates/x/src/lib.rs#parse`).
    pub entry: String,
    /// `implementedBy` or `sourceFile`.
    pub via: &'static str,
    /// `exact` (the path itself), `inside` (a path inside the queried directory) or `above` (a directory
    /// containing the queried path, the repository root included).
    pub relation: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Owner {
    #[serde(flatten)]
    pub element: ElementRef,
    pub names: Vec<Naming>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RequirementHit {
    #[serde(flatten)]
    pub element: ElementRef,
    /// The design elements that satisfy it (or the requirement itself, when its own `implementedBy:` names the path).
    pub satisfied_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TestHit {
    #[serde(flatten)]
    pub element: ElementRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_level: Option<String>,
    /// What it verifies: every target when its own `sourceFile:` names the path, else the requirements and
    /// design elements of this report.
    pub verifies: Vec<String>,
    /// Set when its own `sourceFile:` names the path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_file: Option<Naming>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub query: String,
    /// Repository-relative path looked up.
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub design_elements: Vec<Owner>,
    pub requirements: Vec<RequirementHit>,
    pub tests: Vec<TestHit>,
}

impl Report {
    /// Nothing in the model names the path.
    pub fn is_empty(&self) -> bool {
        self.design_elements.is_empty() && self.tests.is_empty() && self.requirements.is_empty()
    }
}

fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

fn element_ref(e: &RawElement) -> ElementRef {
    ElementRef {
        id: label(e),
        qualified_name: e.qualified_name.clone(),
        element_type: e.frontmatter.element_type.as_ref().map(crate::baseline::element_type_name).unwrap_or_default(),
        name: e.frontmatter.name.clone(),
        status: e.frontmatter.status.clone(),
    }
}

/// Turn what was asked into a repository-relative path. A `repo:`/`model:` prefix resolves like `W023`; an
/// absolute path is taken as it is; a relative one is read against `cwd` when it exists there, else against the
/// repository root (so `crates/x/src/lib.rs` works from anywhere in the repository, and over MCP).
pub fn resolve_query(config: &ValidateConfig, repo_root: &Path, raw: &str, cwd: Option<&Path>) -> Result<Query, String> {
    let raw_t = raw.trim();
    if raw_t.is_empty() {
        return Err("name a path, a directory or path#symbol".to_string());
    }
    if crate::config::is_external_source_ref(raw_t) {
        return Err(format!("`{raw_t}` is a remote or package reference, not a path in this repository"));
    }
    let (path, symbol) = match crate::code_symbols::split(raw_t) {
        Some((p, s)) => (p, Some(s.to_string())),
        None => (raw_t, None),
    };
    let path = path.replace('\\', "/");
    let abs: PathBuf = if path.starts_with("repo:") || path.starts_with("model:") {
        match config.classify_source(&path) {
            SourceLocation::Local(p) => p,
            SourceLocation::Remote(r) => return Err(format!("`{r}` is not a local path")),
        }
    } else if Path::new(&path).is_absolute() {
        PathBuf::from(&path)
    } else {
        match cwd.map(|c| c.join(&path)).filter(|p| p.exists()) {
            Some(p) => p,
            None => repo_root.join(&path),
        }
    };
    // GH #589: say what to do — code in another git repository needs `repo_root` set to a common parent.
    let rel = rel_to(repo_root, &abs).ok_or_else(|| {
        format!(
            "`{raw_t}` is outside the repository {} — to own code in another git repository (a sibling checkout), set `repo_root` in .syscribe.toml to a common parent of both repositories and name the code relative to it (`repo:<repo>/<path>`), or make it a git submodule; see `syscribe help owners`",
            repo_root.display()
        )
    })?;
    Ok(Query { raw: raw_t.to_string(), rel, symbol })
}

/// How the entry `named` (repository-relative) names `q`, if it does.
fn relation(named: &str, q: &str) -> Option<&'static str> {
    if !names(named, q) {
        return None;
    }
    Some(if named == q {
        "exact"
    } else if named.starts_with(&format!("{q}/")) || (q.is_empty() && !named.is_empty()) {
        "inside"
    } else {
        "above"
    })
}

/// Resolve a reference, also when it cites an item (`REQ-X#slug`).
fn resolve<'a>(elements: &'a [RawElement], resolver: &Resolver, r: &str) -> Option<&'a RawElement> {
    resolver.resolve_ref(elements, r).or_else(|| r.split_once('#').and_then(|(base, _)| resolver.resolve_ref(elements, base)))
}

/// The lookup. `repo_root` is the repository the query was resolved against
/// ([`crate::trace_code::repo_root_for`]).
pub fn lookup(elements: &[RawElement], config: &ValidateConfig, repo_root: &Path, q: &Query) -> Report {
    let repo_root = crate::config::lenient_canonical(repo_root);
    let resolver = Resolver::new(elements);
    let mut owners: Vec<Owner> = Vec::new();
    let mut source_tests: BTreeMap<String, (&RawElement, Naming)> = BTreeMap::new();

    for e in elements {
        let mut named: Vec<Naming> = Vec::new();
        for entry in e.frontmatter.implemented_by.as_deref().unwrap_or(&[]) {
            let (path, symbol) = match crate::code_symbols::split(entry) {
                Some((p, s)) => (p, Some(s)),
                None => (entry.as_str(), None),
            };
            if let (Some(want), Some(have)) = (q.symbol.as_deref(), symbol) {
                if want != have {
                    continue;
                }
            }
            if let Some(rel) = entry_rel(config, &repo_root, path).and_then(|r| relation(&r, &q.rel)) {
                named.push(Naming { entry: entry.clone(), via: "implementedBy", relation: rel });
            }
        }
        if !named.is_empty() {
            owners.push(Owner { element: element_ref(e), names: named });
        }
        if e.frontmatter.element_type == Some(ElementType::TestCase) {
            if let Some(sf) = &e.frontmatter.source_file {
                if let Some(rel) = entry_rel(config, &repo_root, sf).and_then(|r| relation(&r, &q.rel)) {
                    source_tests.insert(label(e), (e, Naming { entry: sf.clone(), via: "sourceFile", relation: rel }));
                }
            }
        }
    }
    owners.sort_by(|a, b| a.element.cmp(&b.element));

    // Requirements: those the design elements satisfy, and a requirement whose own implementedBy: names the path.
    let mut reqs: BTreeMap<String, (&RawElement, BTreeSet<String>)> = BTreeMap::new();
    let mut design_q: BTreeSet<String> = BTreeSet::new();
    for o in &owners {
        let Some(e) = resolver.get(elements, &o.element.qualified_name) else { continue };
        design_q.insert(e.qualified_name.clone());
        if e.frontmatter.element_type == Some(ElementType::Requirement) {
            reqs.entry(label(e)).or_insert_with(|| (e, BTreeSet::new())).1.insert(format!("{} (its own implementedBy)", label(e)));
        }
        for s in e.frontmatter.satisfies.as_deref().unwrap_or(&[]) {
            if let Some(r) = resolve(elements, &resolver, s) {
                reqs.entry(label(r)).or_insert_with(|| (r, BTreeSet::new())).1.insert(label(e));
            }
        }
    }
    let req_q: BTreeSet<&str> = reqs.values().map(|(r, _)| r.qualified_name.as_str()).collect();

    // Tests: those verifying a requirement or a design element above, and those whose sourceFile: names the path.
    let mut tests: BTreeMap<String, TestHit> = BTreeMap::new();
    for tc in elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::TestCase)) {
        // A test whose own sourceFile: names the path lists everything it verifies; any other test, what of this
        // report it verifies.
        let own = source_tests.remove(&label(tc)).map(|(_, n)| n);
        let mut verifies: Vec<String> = Vec::new();
        for v in tc.frontmatter.verifies.as_deref().unwrap_or(&[]) {
            if let Some(t) = resolve(elements, &resolver, v) {
                if own.is_some() || req_q.contains(t.qualified_name.as_str()) || design_q.contains(&t.qualified_name) {
                    let l = label(t);
                    if !verifies.contains(&l) {
                        verifies.push(l);
                    }
                }
            }
        }
        if !verifies.is_empty() || own.is_some() {
            tests.insert(
                label(tc),
                TestHit { element: element_ref(tc), test_level: tc.frontmatter.test_level.clone(), verifies, source_file: own },
            );
        }
    }

    Report {
        query: q.raw.clone(),
        path: q.rel.clone(),
        symbol: q.symbol.clone(),
        design_elements: owners,
        requirements: reqs
            .into_values()
            .map(|(r, by)| RequirementHit { element: element_ref(r), satisfied_by: by.into_iter().collect() })
            .collect(),
        tests: tests.into_values().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relation_names_the_three_ways() {
        assert_eq!(relation("crates/a/src/x.rs", "crates/a/src/x.rs"), Some("exact"));
        assert_eq!(relation("crates/a", "crates/a/src/x.rs"), Some("above"));
        assert_eq!(relation("crates/a/src/x.rs", "crates/a"), Some("inside"));
        assert_eq!(relation("", "crates/a"), Some("above"));
        assert_eq!(relation("crates/ab", "crates/a"), None);
        assert_eq!(relation("crates/b", "crates/a/src/x.rs"), None);
    }
}
