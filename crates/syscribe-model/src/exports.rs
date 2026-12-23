//! The lower-tier interface `exports:` (`ADR-SYS-HPLE-002` decision 6, `REQ-TRS-HPLE-009`).
//!
//! A `Package` or `LibraryPackage` `_index.md` may declare `exports:`, a list of references to the
//! features and parameters of its subtree that an upper tier may name: a `FeatureDef` (qualified
//! name or `FEAT-*` id) exports the feature's selection, a dotted `<FeatureDef>.<param>` exports
//! that parameter, and neither exports the other. The nearest enclosing package that declares
//! `exports:` governs a `FeatureDef`; a `FeatureDef` under none is visible, so a model with no
//! `exports:` exposes everything.
//!
//! [`findings`] is the lower tier's own check (`E525`: malformed, unresolved, or outside the
//! declaring package's subtree). The upper tier's check (`E524`) reads [`Exports`] of each loaded
//! peer: [`crate::cross_tier`] for feature constraints, `parameter_binding_findings` for
//! `parameterBindings:` keys. References within one model, `drives:` and `subConfigurations:` are
//! never governed.

use std::collections::{BTreeSet, HashMap};

use serde_yaml::Value;

use crate::element::{ElementType, RawElement};
use crate::validator::{Finding, Severity};

/// One package's `exports:`.
#[derive(Debug, Clone)]
pub struct ExportDecl {
    /// The declaring package's qualified name (`""` for the model root).
    pub package: String,
    pub file: String,
    /// The entries as written (strings only).
    pub entries: Vec<String>,
    features: BTreeSet<String>,
    params: BTreeSet<String>,
}

impl ExportDecl {
    /// The entries, joined for a message.
    pub fn listing(&self) -> String {
        if self.entries.is_empty() {
            "nothing".to_string()
        } else {
            self.entries.join(", ")
        }
    }
}

/// Every `exports:` of a model.
#[derive(Debug, Clone, Default)]
pub struct Exports {
    /// Deepest package first, so the first that covers a feature is the nearest.
    decls: Vec<ExportDecl>,
}

fn in_subtree(package: &str, qname: &str) -> bool {
    package.is_empty() || qname == package || qname.strip_prefix(package).is_some_and(|r| r.starts_with("::"))
}

fn is_host(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::Package) | Some(ElementType::LibraryPackage))
}

/// What one entry resolves to.
enum Target {
    Feature(String),
    Param(String),
}

struct Lookup {
    alias: HashMap<String, String>,
    params: HashMap<String, BTreeSet<String>>,
}

impl Lookup {
    fn new(elements: &[RawElement]) -> Self {
        let alias = crate::variability::feature_id_to_qname(elements);
        let params = elements
            .iter()
            .filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef))
            .map(|fd| {
                let names = fd.frontmatter.parameters.iter().flatten().filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string)).collect();
                (fd.qualified_name.clone(), names)
            })
            .collect();
        Lookup { alias, params }
    }

    fn feature(&self, r: &str) -> Option<String> {
        let q = crate::variability::canon_feature_ref(r.trim(), &self.alias);
        self.params.contains_key(&q).then_some(q)
    }

    /// Resolve one entry: a `FeatureDef`, else a dotted parameter of one.
    fn resolve(&self, r: &str) -> Result<Target, String> {
        if let Some(q) = self.feature(r) {
            return Ok(Target::Feature(q));
        }
        if let Some((f, p)) = r.trim().rsplit_once('.') {
            if let Some(q) = self.feature(f) {
                return if self.params.get(&q).is_some_and(|ps| ps.contains(p.trim())) {
                    Ok(Target::Param(format!("{q}.{}", p.trim())))
                } else {
                    Err(format!("FeatureDef '{q}' declares no parameter '{}'", p.trim()))
                };
            }
        }
        Err("it names no FeatureDef and no parameter of one (write a qualified name, a FEAT- id or `<FeatureDef>.<param>`)".to_string())
    }
}

impl Exports {
    /// Read the well-formed, resolving entries of every `exports:` of `elements`.
    pub fn read(elements: &[RawElement]) -> Self {
        let look = Lookup::new(elements);
        let mut decls: Vec<ExportDecl> = Vec::new();
        for pkg in elements.iter().filter(|e| is_host(e)) {
            let Some(v) = &pkg.frontmatter.exports else { continue };
            let entries: Vec<String> = match v {
                Value::Sequence(items) => items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect(),
                _ => Vec::new(),
            };
            let mut d = ExportDecl { package: pkg.qualified_name.clone(), file: pkg.file_path.clone(), entries, features: BTreeSet::new(), params: BTreeSet::new() };
            for e in d.entries.clone() {
                match look.resolve(&e) {
                    Ok(Target::Feature(q)) => {
                        d.features.insert(q);
                    }
                    Ok(Target::Param(k)) => {
                        d.params.insert(k);
                    }
                    Err(_) => {}
                }
            }
            decls.push(d);
        }
        decls.sort_by_key(|d| std::cmp::Reverse(d.package.matches("::").count() + usize::from(!d.package.is_empty())));
        Exports { decls }
    }

    /// Whether the model declares any `exports:`.
    pub fn is_empty(&self) -> bool {
        self.decls.is_empty()
    }

    /// The `exports:` that governs the `FeatureDef` `feature` (its qualified name): the nearest
    /// enclosing package declaring one.
    pub fn governing(&self, feature: &str) -> Option<&ExportDecl> {
        self.decls.iter().find(|d| in_subtree(&d.package, feature))
    }

    /// `Err` with the governing declaration when the feature `feature` is governed and not exported.
    pub fn check_feature(&self, feature: &str) -> Result<(), &ExportDecl> {
        match self.governing(feature) {
            Some(d) if !d.features.contains(feature) => Err(d),
            _ => Ok(()),
        }
    }

    /// `Err` with the governing declaration when the parameter `key` (`<FeatureDef qname>.<param>`)
    /// is governed and not exported.
    pub fn check_param(&self, key: &str) -> Result<(), &ExportDecl> {
        let feature = key.rsplit_once('.').map_or(key, |(f, _)| f);
        match self.governing(feature) {
            Some(d) if !d.params.contains(key) => Err(d),
            _ => Ok(()),
        }
    }
}

fn e525(file: &str, message: String) -> Finding {
    Finding { code: "E525", file: file.to_string(), message, severity: Severity::Error }
}

/// `E525`: an `exports:` that is not a list of strings, an entry that does not resolve, and an entry
/// outside the declaring package's subtree. Run by `validate` on the model that declares it.
pub fn findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut f = Vec::new();
    let hosts: Vec<&RawElement> = elements.iter().filter(|e| is_host(e) && e.frontmatter.exports.is_some()).collect();
    if hosts.is_empty() {
        return f;
    }
    let look = Lookup::new(elements);
    for pkg in hosts {
        let file = &pkg.file_path;
        let pname = if pkg.qualified_name.is_empty() { "the model root".to_string() } else { format!("'{}'", pkg.qualified_name) };
        let Some(Value::Sequence(items)) = &pkg.frontmatter.exports else {
            f.push(e525(file, format!("`exports:` on package {pname} is not a list — write `exports: [<FeatureDef>, <FeatureDef>.<param>, …]`")));
            continue;
        };
        for item in items {
            let Some(r) = item.as_str() else {
                f.push(e525(file, format!("`exports:` entry {} on package {pname} is not a string", serde_json::to_string(item).unwrap_or_default())));
                continue;
            };
            let (what, q) = match look.resolve(r) {
                Err(why) => {
                    f.push(e525(file, format!("`exports:` entry '{r}' on package {pname} does not resolve: {why}")));
                    continue;
                }
                Ok(Target::Feature(q)) => ("FeatureDef", q),
                Ok(Target::Param(k)) => ("parameter", k),
            };
            let feature = if what == "parameter" { q.rsplit_once('.').map_or(q.as_str(), |(a, _)| a) } else { q.as_str() };
            if !in_subtree(&pkg.qualified_name, feature) {
                f.push(e525(file, format!(
                    "`exports:` entry '{r}' on package {pname} names the {what} '{q}', which is outside the package — a package exports only what its subtree declares")));
            }
        }
    }
    f
}
