//! Guarded-write machinery shared by element-creation, update, move, and delete
//! flows: candidate validation via a throwaway temp copy of the model, a
//! baseline/candidate diff, and the commit gate.
//!
//! The edit is made in the copy. [`guarded_write_cached`] then walks the copy (the
//! reference path); [`guarded_write_live`], for a caller holding the loaded model,
//! reads back only the files the edit changed and splices them into that model
//! ([`crate::incremental::Revalidator::splice`], GH #583), validating it with the same
//! full validation, and keeps the spliced model after a commit. Both decide every
//! write the same way (`TC-TRS-MCP-051`).
//!
//! The commit gate is **referential integrity**: a write is refused if it would
//! leave a cross-reference (`supertype`, `typedBy`, `verifies`, …, and the
//! PlanningItem `parent`/`achieves`/`blockedBy` and a requirement's `breakdownAdr`,
//! GH #594; [`element_ref_strings`] lists them) that no longer resolves. The full validator's *warnings* are surfaced in the delta's warning
//! channels for context, but only newly-unresolved references gate a commit — so
//! e.g. creating a not-yet-fleshed-out draft requirement is allowed, while
//! pointing a `supertype:` at a non-existent element is refused.
//!
//! User-defined link types (ADR-SYS-LINKTYPE-001) extend both channels: the
//! validator's link-type *errors* (`E630`–`E636`) a write introduces are reported
//! as new errors and gate the commit like an unresolved reference — so an MCP
//! write using an undeclared link type is refused with the `E630` message that
//! names the declared types — while `W630`/`W631` ride the existing warning
//! channel. A reference to the wrong kind of element (`E104`, `E105`, `E235`, `E311`,
//! `E711`, `E715`) and an unwaived `evidence[].ref` that resolves to nothing (`E716`)
//! gate the same way (GH #603, [`GATED_TARGET_ERRORS`]). Every other validator error
//! stays out of the gate, unchanged.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::ValidateConfig;
use crate::element::RawElement;
use crate::resolver::{is_builtin_type, Resolver};
use crate::validator::{validate_with_config, Severity};

use super::diff::tree_unified_diff;

/// A normalised finding: `(code, model-root-relative file, message)`.
pub type Entry = (String, String, String);

/// Failure confining a write under the model root (defeats `..`/symlink traversal).
#[derive(Debug, thiserror::Error)]
pub enum WriteConfinedError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("resolved path escapes the model root")]
    Escapes,
}

/// Write `content` to `<root>/<rel>`, confirming the resolved parent stays within
/// the canonicalized model root (defeats `..`/symlink traversal).
pub fn write_confined(root: &Path, rel: &str, content: &str) -> Result<(), WriteConfinedError> {
    // Refuse an absolute path or `..` before anything is created, so a refused write leaves no
    // directories behind outside the root.
    if rel.is_empty() || !Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_))) {
        return Err(WriteConfinedError::Escapes);
    }
    let target = root.join(rel);
    crate::fsio::check_model_guards(&target)?;
    let canon_root = std::fs::canonicalize(root)?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
        let canon_parent = std::fs::canonicalize(parent)?;
        if !canon_parent.starts_with(&canon_root) {
            return Err(WriteConfinedError::Escapes);
        }
    }
    std::fs::write(&target, content)?;
    Ok(())
}

/// Recursively copy `src` into `dst` (creating `dst`).
#[cfg(test)]
fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    copy_tree(src, dst, false).map(|_| ())
}

/// The modification time every file of a recorded candidate copy is given ([`make_recorded_copy`]): a file
/// the edit writes has another, so the files it changed are found without reading the tree.
const COPY_MTIME: std::time::Duration = std::time::Duration::from_secs(1);

/// Copy one file, giving the copy [`COPY_MTIME`] and the source's permissions.
fn copy_marked(from: &Path, to: &Path, permissions: &std::fs::Permissions) -> std::io::Result<()> {
    let mut src = std::fs::File::open(from)?;
    let mut dst = std::fs::File::create(to)?;
    std::io::copy(&mut src, &mut dst)?;
    dst.set_modified(UNIX_EPOCH + COPY_MTIME)?;
    drop(dst);
    std::fs::set_permissions(to, permissions.clone())
}

/// A file to copy: source, destination, path relative to the copy's root, permissions.
type CopyItem = (PathBuf, PathBuf, String, std::fs::Permissions);

/// How many threads copy or remove a candidate's files: the work is system calls, which run in parallel.
fn io_workers(items: usize) -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(items.div_ceil(256)).max(1)
}

/// Copy the tree `src` into `dst` (created): the directories first, then the files on [`io_workers`] threads.
/// With `mark`, each copy is marked ([`copy_marked`]). Returns the copied files' paths relative to `dst`.
fn copy_tree(src: &Path, dst: &Path, mark: bool) -> std::io::Result<Vec<String>> {
    let mut items: Vec<CopyItem> = Vec::new();
    plan_tree(src, dst, "", 0, &mut items)?;
    let chunk = items.len().div_ceil(io_workers(items.len())).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = items
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || -> std::io::Result<()> {
                    for (from, to, _, permissions) in part {
                        if mark {
                            copy_marked(from, to, permissions)?;
                        } else {
                            std::fs::copy(from, to)?;
                        }
                    }
                    Ok(())
                })
            })
            .collect();
        workers.into_iter().try_for_each(|w| w.join().map_err(|_| std::io::Error::other("a copy thread panicked"))?)
    })?;
    Ok(items.into_iter().map(|(_, _, rel, _)| rel).collect())
}

/// Create `dst` and its directories as `src` has them, and list the files to copy. Symlinks are followed (a
/// linked directory is part of the model); a dangling one is skipped, and the depth cap stops a link cycle
/// from recursing forever.
fn plan_tree(src: &Path, dst: &Path, prefix: &str, depth: usize, out: &mut Vec<CopyItem>) -> std::io::Result<()> {
    if depth > 64 {
        return Err(std::io::Error::other(format!("{} is nested more than 64 levels deep (a symlink cycle?)", src.display())));
    }
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let Ok(meta) = std::fs::metadata(&from) else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        if meta.is_dir() {
            plan_tree(&from, &to, &rel, depth + 1, out)?;
        } else {
            out.push((from, to, rel, meta.permissions()));
        }
    }
    Ok(())
}

/// Make a throwaway copy of the model tree; returns the copy's root.
///
/// The directory is unique to this call (GH #156). A name made only of the
/// process id and a nanosecond timestamp is not: two threads can read the same
/// timestamp, and two concurrent guarded writes in one process would then
/// share a candidate directory. One would copy its edit over the other's, and
/// the first to finish would delete the directory while the other was still
/// using it. The name therefore adds a process-wide sequence number, and the
/// directory is claimed with an exclusive `create_dir`, retried on a clash
/// (for example a leftover directory from an earlier process with the same pid).
fn make_temp_copy(model_root: &Path) -> std::io::Result<PathBuf> {
    make_copy(model_root, false).map(|(root, _)| root)
}

/// [`make_temp_copy`] that marks the files it copies and returns them, for [`changed_files`].
fn make_recorded_copy(model_root: &Path) -> std::io::Result<(PathBuf, Vec<String>)> {
    make_copy(model_root, true)
}

fn make_copy(model_root: &Path, mark: bool) -> std::io::Result<(PathBuf, Vec<String>)> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // GH #186: stage the copy as a *sibling* of the model root, so a path that is relative to
    // the model root and leaves it (`style_file = "../.plantuml/x.iuml"`, a `sourceFile:
    // ../tests/t.py`, a `[repos]` peer) resolves to the same file it does for the real tree.
    // Falls back to the system temp dir when the parent is missing or not writable, where such
    // paths cannot resolve (the delta then over-reports missing-path findings).
    let sibling_parent = model_root.canonicalize().ok().and_then(|r| r.parent().map(Path::to_path_buf));
    let claim = |base: &Path| -> std::io::Result<PathBuf> {
        loop {
            let candidate = base.join(format!(
                ".syscribe-mcp-cand-{}-{}-{}",
                std::process::id(),
                nanos,
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            match std::fs::create_dir(&candidate) {
                Ok(()) => return Ok(candidate),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    };
    let root = match sibling_parent.as_deref().map(claim) {
        Some(Ok(dir)) => dir,
        _ => claim(&std::env::temp_dir())?,
    };
    match copy_tree(model_root, &root, mark) {
        Ok(copied) => Ok((root, copied)),
        Err(e) => {
            remove_candidate(&root);
            Err(e)
        }
    }
}

/// Collect the qualified-name strings from a `supertype`/`typedBy`/`redefines`
/// field that may be a YAML string or sequence of strings.
fn yaml_strings(v: &serde_yaml::Value) -> Vec<String> {
    match v {
        serde_yaml::Value::String(s) => vec![s.clone()],
        serde_yaml::Value::Sequence(seq) => {
            seq.iter().filter_map(|x| x.as_str().map(String::from)).collect()
        }
        _ => Vec::new(),
    }
}

/// `allocatedFrom`/`allocatedTo` references declared inside a `type: Allocation`
/// element's `features:` list entries (`REQ-TRS-MCP-047`) — the conventional
/// shape for grouping many allocation pairs under one `Allocation` element
/// (see `model/Allocations/*.md`), distinct from the top-level scalar/list
/// `allocatedFrom:`/`allocatedTo:` fields already scanned above.
fn nested_allocation_refs(e: &RawElement) -> Vec<(&'static str, String)> {
    let Some(features) = &e.frontmatter.features else { return Vec::new() };
    let mut refs = Vec::new();
    for feature in features {
        let serde_yaml::Value::Mapping(m) = feature else { continue };
        let is_allocation = m
            .get(serde_yaml::Value::from("type"))
            .and_then(|v| v.as_str())
            == Some("Allocation");
        if !is_allocation {
            continue;
        }
        for field in ["allocatedFrom", "allocatedTo"] {
            if let Some(s) = m.get(serde_yaml::Value::from(field)).and_then(|v| v.as_str()) {
                refs.push((field, s.to_string()));
            }
        }
    }
    refs
}

/// Every cross-reference string an element holds, paired with its field name.
pub fn element_ref_strings(e: &RawElement) -> Vec<(&'static str, String)> {
    let fm = &e.frontmatter;
    let mut refs: Vec<(&'static str, String)> = Vec::new();
    for (field, val) in [
        ("supertype", &fm.supertype),
        ("typedBy", &fm.typed_by),
        ("redefines", &fm.redefines),
    ] {
        if let Some(v) = val {
            for s in yaml_strings(v) {
                refs.push((field, s));
            }
        }
    }
    // The PlanningItem tree and the requirement breakdown (GH #594): a `parent:`, `achieves:` or
    // `blockedBy:` entry, or a `breakdownAdr:`, that resolves to nothing is as broken a reference as a
    // dangling `verifies:` — the validator reports it (`E710`/`E714`/`E720`/`E311`) and the commit gate
    // refuses it, and an element they name is a referrer for `delete_element`.
    for (field, val) in [("parent", &fm.parent), ("breakdownAdr", &fm.breakdown_adr)] {
        if let Some(s) = val {
            refs.push((field, s.clone()));
        }
    }
    for (field, list) in [
        ("subsets", &fm.subsets),
        ("references", &fm.references),
        ("crosses", &fm.crosses),
        ("verifies", &fm.verifies),
        ("derivedFrom", &fm.derived_from),
        ("satisfies", &fm.satisfies),
        ("allocatedFrom", &fm.allocated_from),
        ("allocatedTo", &fm.allocated_to),
        ("achieves", &fm.achieves),
        ("blockedBy", &fm.blocked_by),
    ] {
        if let Some(l) = list {
            for s in l {
                refs.push((field, s.clone()));
            }
        }
    }
    refs.extend(nested_allocation_refs(e));
    // `plant: <PlantDef>` or `plant: {def: <PlantDef>, …}` (GH #340)
    if let Some(d) = crate::plant_def::plant_def_ref(fm.plant.as_ref()) {
        refs.push(("plant", d));
    }
    // User-defined links (REQ-TRS-LINKTYPE-002): every well-formed `links:` target
    // is a cross-reference too, so `delete_element` sees it as a referrer and a
    // write introducing a dangling one is refused like any other.
    if let crate::link_types::LinksField::Entries(entries) = crate::link_types::parse_links(fm) {
        for entry in entries.into_iter().filter(|x| x.key_ok) {
            for t in entry.targets.unwrap_or_default() {
                refs.push(("links", t));
            }
        }
    }
    refs
}

/// Resolve one reference of `field`: a `blockedBy:` entry citing a question (`PI-X#Q1`, GH #595) resolves to
/// the item that has that question (`Err` with why when it does not), any other reference as the resolver does.
fn resolve_field<'a>(elements: &'a [RawElement], resolver: &Resolver, field: &str, r: &str) -> Result<&'a RawElement, Option<String>> {
    if field == "blockedBy" {
        if let Some(cited) = crate::questions::resolve_cited(elements, resolver, r) {
            return cited.map(|(item, _)| item).map_err(Some);
        }
    }
    resolver.resolve_ref(elements, r).ok_or(None)
}

/// The `ref:` of each unwaived PlanningItem `evidence:` entry: a referrer for `delete_element` (GH #603), since
/// leaving one dangling is `E716`, which the commit gate refuses.
fn unwaived_evidence_refs(e: &RawElement) -> Vec<String> {
    if e.frontmatter.element_type != Some(crate::element::ElementType::PlanningItem) {
        return Vec::new();
    }
    e.frontmatter
        .evidence
        .iter()
        .flatten()
        .filter(|v| !crate::validator::evidence_entry_is_waived(v))
        .filter_map(|v| v.as_mapping()?.get(serde_yaml::Value::from("ref"))?.as_str().map(String::from))
        .collect()
}

/// Elements (other than the target) that hold a cross-reference resolving to
/// `target_qname` — used by `delete_element`'s reference-impact guard. Returns
/// `(qname, id)` of each distinct referrer.
pub fn referrers(elements: &[RawElement], target_qname: &str) -> Vec<(String, Option<String>)> {
    let resolver = Resolver::new(elements);
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for e in elements {
        if e.qualified_name == target_qname {
            continue;
        }
        // Reference-typed tagged values of a stereotype (REQ-TRS-META-013) are referrers too.
        let tagged = crate::tagged_values::reference_values(elements, &resolver, e).into_iter().map(|(_, r)| ("tagged", r));
        let evidence = unwaived_evidence_refs(e).into_iter().map(|r| ("evidence", r));
        let hits = element_ref_strings(e).into_iter().chain(tagged).chain(evidence).any(|(field, r)| {
            resolve_field(elements, &resolver, field, &r).is_ok_and(|t| t.qualified_name == target_qname)
        });
        if hits {
            out.push((e.qualified_name.clone(), e.frontmatter.id.clone()));
        }
    }
    out
}

/// Every cross-reference in the model that does not resolve, as error entries.
/// Built-in standard-library type references (`ScalarValues::Real`, …) are exempt.
pub fn ref_errors(elements: &[RawElement], root: &Path) -> Vec<Entry> {
    ref_errors_in(elements, root, None)
}

/// [`ref_errors`], with a reference that names an element of a loaded `[repos]` peer (`config`) counted as
/// resolving, as the validator counts it (a peer `breakdownAdr:`, `REQ-TRS-REPO-005`; a cross-repo `verifies:`).
pub fn ref_errors_in(elements: &[RawElement], root: &Path, config: Option<&ValidateConfig>) -> Vec<Entry> {
    let resolver = Resolver::new(elements);
    let mut out = Vec::new();
    for e in elements {
        for (field, r) in element_ref_strings(e) {
            if is_builtin_type(&r) || config.is_some_and(|c| c.peer_resolves(&r)) {
                continue;
            }
            if let Err(why) = resolve_field(elements, &resolver, field, &r) {
                let why = why.map(|w| format!(" ({w})")).unwrap_or_default();
                out.push((
                    "EREF".to_string(),
                    rel_file(&e.file_path, root),
                    format!("`{field}` reference '{r}' does not resolve to any model element{why}"),
                ));
            }
        }
    }
    out
}

/// The full validator's *warning*-severity findings, normalised.
pub fn validator_warnings(elements: &[RawElement], config: &ValidateConfig, root: &Path) -> Vec<Entry> {
    validator_findings(elements, config, root).1
}

/// Validator error codes that gate a guarded write alongside `EREF`: the
/// user-defined link-type errors (REQ-TRS-LINKTYPE-002..005).
const GATED_VALIDATOR_ERRORS: &[&str] = &["E630", "E631", "E632", "E633", "E634", "E635", "E636"];

/// Value errors that gate a guarded write: a PlanningItem `priority:` outside urgent/high/medium/low
/// (`E729`, GH #622, `REQ-TRS-PLANITEM-011`). A wrong priority is never an incomplete draft — it silently
/// reorders `next` for every agent — so it is refused rather than reported. Likewise a malformed
/// `acceptance:` list (`E734`), a duplicate criterion id (`E735`) and an evidence `criterion:` that is
/// malformed or names no criterion of the item (`E736`, GH #624, `REQ-TRS-PLANITEM-018` #mcp-gate): an
/// unreadable or mistyped criterion silently lets an item pass with a part missing.
const GATED_VALUE_ERRORS: &[&str] = &["E729", "E734", "E735", "E736"];

/// Validator error codes that say a reference on a gated field points at the wrong
/// kind of element, or (`E716`) that an unwaived `evidence[].ref` points at nothing
/// (GH #603, `REQ-TRS-MCP-008`). Each one is about the target of a reference, never
/// about a missing or incomplete field, so a draft stays creatable:
/// - `E104` `verifies:` / `E105` `derivedFrom:` not a native Requirement;
/// - `E235` a Configuration's `derivedFrom:` base not a Configuration;
/// - `E311` `breakdownAdr:` not an ADR (its dangling half is also `EREF`);
/// - `E711` `parent:` not a PlanningItem; `E715` `achieves:` not an achievable kind;
/// - `E716` an unwaived `evidence[].ref` that resolves to nothing (a waived entry,
///   with a `rationale:`, raises nothing).
const GATED_TARGET_ERRORS: &[&str] = &["E104", "E105", "E235", "E311", "E711", "E715", "E716"];

/// Errors that gate a guarded write only on an element of a type declared in `[types]` (ADR-SYS-USERTYPE-001
/// addendum 2026-12-23, `REQ-TRS-USERTYPE-007`): a missing identity or required field (`E004`), an ill-typed
/// declared value (`E770`) and a link or relationship field the type does not admit (`E771`) — the checks
/// `set custom.<f>=` already applies before writing. A built-in element's `E004` stays a non-gating draft
/// finding.
pub const GATED_USER_TYPE_ERRORS: &[&str] = &["E004", "E770", "E771"];

/// Whether an error code can refuse a guarded commit: an unresolved reference (`EREF`),
/// a reference to the wrong kind of element or an unwaived dangling evidence `ref`
/// ([`GATED_TARGET_ERRORS`]), a user-defined link-type error (`E630`–`E636`), or a
/// PlanningItem priority outside its four values ([`GATED_VALUE_ERRORS`]). Every
/// other validator error is still reported in the delta (GH #187) but never blocks —
/// incremental authoring of incomplete drafts must stay possible (`REQ-TRS-MCP-008`).
pub fn is_gating_error(code: &str) -> bool {
    code == "EREF" || GATED_VALIDATOR_ERRORS.contains(&code) || GATED_TARGET_ERRORS.contains(&code) || GATED_VALUE_ERRORS.contains(&code)
}

/// One validator run, normalised: `(all errors, all warnings)`.
fn validator_findings(elements: &[RawElement], config: &ValidateConfig, root: &Path) -> (Vec<Entry>, Vec<Entry>) {
    normalised(&validate_with_config(elements, config).findings, root)
}

/// Findings normalised: `(all errors, all warnings)`.
fn normalised(findings: &[crate::validator::Finding], root: &Path) -> (Vec<Entry>, Vec<Entry>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    for f in findings {
        let entry = (f.code.to_string(), rel_file(&f.file, root), f.message.clone());
        match f.severity {
            Severity::Warning => warnings.push(entry),
            Severity::Error => errors.push(entry),
            _ => {}
        }
    }
    (errors, warnings)
}

/// Rewrite the candidate copy's root path to the real model root inside finding messages
/// (GH #186), so a finding present both before and after the change has identical text
/// and cancels out of the delta instead of showing as one new plus one resolved.
fn normalise_root(entries: Vec<Entry>, cand_root: &Path, real_root: &Path) -> Vec<Entry> {
    let (from, to) = (cand_root.to_string_lossy(), real_root.to_string_lossy());
    entries.into_iter().map(|(c, f, m)| (c, f, m.replace(from.as_ref(), to.as_ref()))).collect()
}

/// Normalise an absolute file path to a model-root-relative path, so findings
/// produced against a temp copy and against the real model compare equal.
fn rel_file(file: &str, root: &Path) -> String {
    let root_s = root.to_string_lossy();
    file.strip_prefix(root_s.as_ref())
        .map(|s| s.trim_start_matches(['/', '\\']).to_string())
        .unwrap_or_else(|| file.to_string())
}

/// Model-relative files of the elements of a declared type (`[types]`, ADR-SYS-USERTYPE-001).
fn declared_files(elems: &[RawElement], root: &Path) -> HashSet<String> {
    elems
        .iter()
        .filter(|e| matches!(e.frontmatter.element_type, Some(crate::element::ElementType::User(_))))
        .map(|e| rel_file(&e.file_path, root))
        .collect()
}

/// `candidate \ baseline`, as entries.
fn added(candidate: &[Entry], baseline: &HashSet<&Entry>) -> Vec<Entry> {
    candidate.iter().filter(|e| !baseline.contains(e)).cloned().collect()
}

/// The result of a guarded write: whether it committed, the before/after
/// validation delta, a unified diff preview, and a refusal/failure reason (if any).
#[derive(Debug, Default, Clone)]
pub struct GuardedWriteOutcome {
    pub written: bool,
    pub new_errors: Vec<Entry>,
    pub resolved_errors: Vec<Entry>,
    pub new_warnings: Vec<Entry>,
    pub resolved_warnings: Vec<Entry>,
    pub diff: String,
    pub reason: Option<String>,
    /// Model-relative files of the candidate's elements of a declared type, on which
    /// [`GATED_USER_TYPE_ERRORS`] gate (see [`GuardedWriteOutcome::gates`]).
    pub declared_type_files: HashSet<String>,
}

impl GuardedWriteOutcome {
    /// Whether a new error can refuse this write: [`is_gating_error`], or one of
    /// [`GATED_USER_TYPE_ERRORS`] on an element of a declared type.
    pub fn gates(&self, e: &Entry) -> bool {
        is_gating_error(&e.0) || (GATED_USER_TYPE_ERRORS.contains(&e.0.as_str()) && self.declared_type_files.contains(&e.1))
    }

    fn refused(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
            ..Default::default()
        }
    }
}

/// The validation findings of a model, as the guarded write compares them: every
/// error (unresolved references and link-type errors) and every warning, with file
/// paths relative to the model root. A write's delta is the candidate's findings
/// minus the live model's, so the live model's can be kept between writes instead of
/// recomputed from a model held in memory (`REQ-TRS-MCP-MEM-000`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Baseline {
    pub errors: Vec<Entry>,
    pub warnings: Vec<Entry>,
}

/// The findings of the live model `elements`, to hand to [`guarded_write_cached`].
pub fn compute_baseline(model_root: &Path, elements: &[RawElement], config: &ValidateConfig) -> Baseline {
    baseline_from_findings(model_root, elements, config, &validate_with_config(elements, config).findings)
}

/// [`compute_baseline`] from the findings of a validation of `elements` already run (a store's memoized one).
pub fn baseline_from_findings(model_root: &Path, elements: &[RawElement], config: &ValidateConfig, findings: &[crate::validator::Finding]) -> Baseline {
    let (base_link_errs, warnings) = normalised(findings, model_root);
    let mut errors = ref_errors_in(elements, model_root, Some(config));
    errors.extend(base_link_errs);
    Baseline { errors, warnings }
}

/// Run a guarded write. `apply` performs the edit against an arbitrary model root
/// (invoked once on a temp copy to compute the candidate, and a second time on the
/// real model only when committing a clean change).
///
/// On `dry_run` (the default) disk is never touched. On commit, when `gate` is
/// true a change that introduces a newly-unresolved cross-reference is refused
/// unless `allow_new_errors` is set (callers decide how that escape hatch is
/// sourced — e.g. an env var — this function only consumes the decision).
/// A delete-style caller passes `gate=false` because its own reference-impact
/// guard already governs safety.
///
/// This function never reloads or mutates any caller-side model cache — on a
/// successful commit the caller is responsible for re-reading the model from
/// `model_root` to refresh its own derived state.
pub fn guarded_write<F>(
    model_root: &Path,
    elements: &[RawElement],
    config: &ValidateConfig,
    dry_run: bool,
    gate: bool,
    allow_new_errors: bool,
    apply: F,
) -> GuardedWriteOutcome
where
    F: Fn(&Path) -> Result<(), String>,
{
    guarded_write_inspect(model_root, elements, config, dry_run, gate, allow_new_errors, apply, None::<&dyn Fn(&[RawElement]) -> serde_json::Value>, |_| true).0
}

/// [`guarded_write`] that also lets the caller look at the **candidate** model
/// (the one the edit would produce) and decide whether the commit may go ahead.
///
/// `inspect` runs once on the candidate's elements and its result is returned
/// beside the outcome (`None` when the candidate failed to load). `proceed` is
/// then asked, with that result, whether to commit: returning `false` stops after
/// the preview exactly as a dry run does, leaving the model untouched. This is how
/// the feature editor previews an edit's effect on the model's validity
/// (`REQ-TRS-FMED-004`) without a second candidate copy.
#[allow(clippy::too_many_arguments)]
pub fn guarded_write_inspect<F, I>(
    model_root: &Path,
    elements: &[RawElement],
    config: &ValidateConfig,
    dry_run: bool,
    gate: bool,
    allow_new_errors: bool,
    apply: F,
    inspect: Option<&dyn Fn(&[RawElement]) -> I>,
    proceed: impl Fn(&Option<I>) -> bool,
) -> (GuardedWriteOutcome, Option<I>)
where
    F: Fn(&Path) -> Result<(), String>,
{
    let baseline = compute_baseline(model_root, elements, config);
    // Revalidated incrementally (GH #583) over a copy of the caller's model, which it keeps.
    let mut live = elements.to_vec();
    let lw = guarded_write_live(model_root, &mut live, usize::MAX, &baseline, config, dry_run, gate, allow_new_errors, apply, inspect, proceed);
    (lw.outcome, lw.inspected)
}

/// [`guarded_write_inspect`] against a precomputed [`Baseline`] instead of the live
/// elements, so the caller may drop the live model while the candidate is built and
/// validated: only one full model is in memory at a time. On a successful commit the
/// third result is the candidate's findings, which are the live model's from then on
/// (the caller reloads and keeps them as the next baseline).
///
/// This is the reference path: the candidate is a fresh walk of the edited copy. [`guarded_write_live`]
/// splices the edit into the loaded model instead and must decide every write the same way.
#[allow(clippy::too_many_arguments)]
pub fn guarded_write_cached<F, I>(
    model_root: &Path,
    baseline: &Baseline,
    config: &ValidateConfig,
    dry_run: bool,
    gate: bool,
    allow_new_errors: bool,
    apply: F,
    inspect: Option<&dyn Fn(&[RawElement]) -> I>,
    proceed: impl Fn(&Option<I>) -> bool,
) -> (GuardedWriteOutcome, Option<I>, Option<Baseline>)
where
    F: Fn(&Path) -> Result<(), String>,
{
    let cand_root = match make_temp_copy(model_root) {
        Ok(p) => p,
        Err(e) => return (GuardedWriteOutcome::refused(format!("could not stage candidate: {e}")), None, None),
    };
    crate::stage_timer::mark("guard: candidate copy");
    // Apply the edit to the candidate copy. A failure here (invalid dest, planning
    // error, …) is a refusal — the real model is never touched.
    if let Err(e) = apply(&cand_root) {
        remove_candidate(&cand_root);
        return (GuardedWriteOutcome::refused(e), None, None);
    }
    crate::stage_timer::mark("guard: apply edit");
    let (outcome, inspected, candidate, _) =
        judge(model_root, &cand_root, Candidate::Walk, None, baseline, config, dry_run, gate, allow_new_errors, &apply, inspect, proceed);
    (outcome, inspected, candidate)
}

/// How the candidate model is obtained.
enum Candidate {
    /// Walk the candidate copy (the reference).
    Walk,
    /// The loaded model with the edited files spliced in ([`crate::incremental::Revalidator::splice`]); paths
    /// are the real model root's.
    Spliced(Vec<RawElement>),
}

/// One file an edit changed: its model-root-relative path, and its bytes before and after (`None`: absent).
#[derive(Debug, Clone)]
pub struct FileChange {
    pub rel: String,
    pub old: Option<Vec<u8>>,
    pub new: Option<Vec<u8>>,
}

/// The files the edit changed in a recorded candidate copy (`copied`: the files [`make_recorded_copy`] wrote,
/// each marked): a file with another modification time, or added, or removed, whose bytes differ from the
/// real model's. Equals [`super::diff::tree_changed_files`] without reading the unchanged files.
fn changed_files(model_root: &Path, cand_root: &Path, copied: &[String]) -> Vec<FileChange> {
    let copied_set: HashSet<&str> = copied.iter().map(String::as_str).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for entry in walkdir::WalkDir::new(cand_root).follow_links(false).into_iter().filter_map(|e| e.ok()).filter(|e| e.file_type().is_file()) {
        let Ok(rel) = entry.path().strip_prefix(cand_root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let known = copied_set.contains(rel.as_str());
        if known {
            seen.insert(rel.clone());
            let marked = entry.metadata().ok().and_then(|m| m.modified().ok()) == Some(UNIX_EPOCH + COPY_MTIME);
            if marked {
                continue;
            }
        }
        let new = std::fs::read(entry.path()).ok();
        let old = std::fs::read(model_root.join(&rel)).ok();
        if old != new {
            out.push(FileChange { rel, old, new });
        }
    }
    for rel in copied.iter().filter(|r| !seen.contains(r.as_str())) {
        let old = std::fs::read(model_root.join(rel)).ok();
        if old.is_some() {
            out.push(FileChange { rel: rel.clone(), old, new: None });
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

/// The unified diff of `changes`, as [`tree_unified_diff`] gives it for the whole trees.
fn changes_diff(changes: &[FileChange]) -> String {
    let text = |b: &Option<Vec<u8>>| b.as_ref().and_then(|b| String::from_utf8(b.clone()).ok());
    let mut out = String::new();
    for c in changes {
        let (old, new) = (text(&c.old), text(&c.new));
        if old != new {
            out.push_str(&super::diff::file_unified_diff(&c.rel, old.as_deref(), new.as_deref()));
        }
    }
    out
}

/// Validate the candidate, preview, and commit or refuse: the part of a guarded write after the edit was made
/// in the candidate copy at `cand_root` (removed here). With `changes`, the diff and the model guards read only
/// the changed files. The last result is the spliced candidate, handed back for the caller to keep or revert.
#[allow(clippy::too_many_arguments)]
fn judge<F, I>(
    model_root: &Path,
    cand_root: &Path,
    candidate: Candidate,
    changes: Option<&[FileChange]>,
    baseline: &Baseline,
    config: &ValidateConfig,
    dry_run: bool,
    gate: bool,
    allow_new_errors: bool,
    apply: &F,
    inspect: Option<&dyn Fn(&[RawElement]) -> I>,
    proceed: impl Fn(&Option<I>) -> bool,
) -> (GuardedWriteOutcome, Option<I>, Option<Baseline>, Option<Vec<RawElement>>)
where
    F: Fn(&Path) -> Result<(), String>,
{
    let base_errs = &baseline.errors;
    let base_warns = &baseline.warnings;

    let inspected: Option<I>;
    let declared_type_files: HashSet<String>;
    let (cand_errs, cand_warns, spliced) = match candidate {
        Candidate::Walk => match crate::walker::walk_model(cand_root) {
            Ok(elems) => {
                crate::stage_timer::mark("guard: candidate walk");
                inspected = inspect.map(|f| f(&elems));
                declared_type_files = declared_files(&elems, cand_root);
                let cfg = ValidateConfig::with_model_root(cand_root);
                crate::stage_timer::mark("guard: inspect, config");
                let (link_errs, warns) = validator_findings(&elems, &cfg, cand_root);
                crate::stage_timer::mark("guard: validation tail");
                let (link_errs, warns) = (normalise_root(link_errs, cand_root, model_root), normalise_root(warns, cand_root, model_root));
                // `with_model_root` installed the candidate's link-type vocabulary
                // and `[ids.prefixes]` as the process-wide ones; restore the
                // caller's (same content unless the write edits `.syscribe.toml`).
                crate::link_types::install(&config.link_types);
                crate::resolver::set_extra_id_prefixes_by_type(&config.id_extra_prefixes);
                let mut errs = ref_errors_in(&elems, cand_root, Some(&cfg));
                errs.extend(link_errs);
                crate::stage_timer::mark("guard: ref errors");
                (errs, warns, None)
            }
            Err(e) => {
                remove_candidate(cand_root);
                return (GuardedWriteOutcome::refused(format!("candidate model failed to load: {e}")), None, None, None);
            }
        },
        Candidate::Spliced(elems) => {
            inspected = inspect.map(|f| f(&elems));
            declared_type_files = declared_files(&elems, model_root);
            // The configuration a walk of the copy would read: only model documents changed, so the real
            // root's (whose paths the spliced elements carry).
            let cfg = ValidateConfig::with_model_root(model_root);
            crate::stage_timer::mark("guard: inspect, config");
            let (link_errs, warns) = validator_findings(&elems, &cfg, model_root);
            crate::stage_timer::mark("guard: validation tail");
            crate::link_types::install(&config.link_types);
            crate::resolver::set_extra_id_prefixes_by_type(&config.id_extra_prefixes);
            let mut errs = ref_errors_in(&elems, model_root, Some(&cfg));
            errs.extend(link_errs);
            crate::stage_timer::mark("guard: ref errors");
            (errs, warns, Some(elems))
        }
    };

    // Unified diff of the would-be change (real tree vs candidate tree).
    let diff = match changes {
        Some(c) => changes_diff(c),
        None => tree_unified_diff(model_root, cand_root),
    };
    crate::stage_timer::mark("guard: diff");
    // ADR-SYS-OVERLAY-001 point 6: the `fsio` model guards (read-only base files of `importedFrom:` packages)
    // see every file the commit would change, so no write tool can edit, delete or create one — refused in a
    // dry run too, which must report what a real run would be refused.
    let guard_refusal = if crate::fsio::has_model_guards() {
        let changed: Vec<String> = match changes {
            Some(c) => c.iter().map(|c| c.rel.clone()).collect(),
            None => crate::mutate::diff::tree_changed_files(model_root, cand_root),
        };
        changed.iter().find_map(|rel| crate::fsio::check_model_guards(&model_root.join(rel)).err()).map(|e| format!("refused: {e}"))
    } else {
        None
    };
    remove_candidate(cand_root);
    crate::stage_timer::mark("guard: model guards, cleanup");

    let base_err_set: HashSet<&Entry> = base_errs.iter().collect();
    let cand_err_set: HashSet<&Entry> = cand_errs.iter().collect();
    let base_warn_set: HashSet<&Entry> = base_warns.iter().collect();
    let cand_warn_set: HashSet<&Entry> = cand_warns.iter().collect();

    let new_errors = added(&cand_errs, &base_err_set);
    let resolved_errors = added(base_errs, &cand_err_set);
    let new_warnings = added(&cand_warns, &base_warn_set);
    let resolved_warnings = added(base_warns, &cand_warn_set);
    let mut outcome = GuardedWriteOutcome {
        written: false,
        new_errors,
        resolved_errors,
        new_warnings,
        resolved_warnings,
        diff,
        reason: None,
        declared_type_files,
    };
    let new_error_count = outcome.new_errors.iter().filter(|e| outcome.gates(e)).count();

    if let Some(reason) = guard_refusal {
        outcome.reason = Some(reason);
        return (outcome, inspected, None, spliced);
    }

    if dry_run || !proceed(&inspected) {
        return (outcome, inspected, None, spliced);
    }

    if gate && new_error_count > 0 && !allow_new_errors {
        let has = |codes: &[&str]| outcome.new_errors.iter().any(|(c, _, _)| codes.contains(&c.as_str()));
        let mut kinds: Vec<&str> = Vec::new();
        if has(&["EREF"]) {
            kinds.push("an unresolved reference");
        }
        if has(GATED_TARGET_ERRORS) {
            kinds.push("a reference to the wrong kind of element or an unwaived evidence ref that resolves to nothing");
        }
        if has(GATED_VALIDATOR_ERRORS) {
            kinds.push(if kinds.is_empty() { "a link-type error (E630–E636; see newErrors)" } else { "a link-type error" });
        }
        let declared = |codes: &[&str]| outcome.new_errors.iter().any(|e| codes.contains(&e.0.as_str()) && !is_gating_error(&e.0) && outcome.gates(e));
        if declared(GATED_USER_TYPE_ERRORS) {
            kinds.push("a missing required field, an ill-typed value or an inadmissible link on an element of a declared type (E004/E770/E771)");
        }
        if has(GATED_VALUE_ERRORS) {
            if has(&["E729"]) {
                kinds.push("a PlanningItem priority outside urgent, high, medium, low (E729)");
            }
            if has(&["E734", "E735", "E736"]) {
                kinds.push("a malformed PlanningItem acceptance criterion or an evidence `criterion:` naming none of the item's (E734–E736)");
            }
        }
        let mut why = kinds.join(" and ");
        if kinds.len() > 1 {
            why.push_str(" (see newErrors)");
        }
        // Name the first one, so a client that reads only `reason` knows what to fix (GH #594).
        let first = outcome.new_errors.iter().find(|e| outcome.gates(e)).map(|(c, f, m)| format!(": {c} {f}: {m}")).unwrap_or_default();
        outcome.reason = Some(format!("refused: commit would introduce {why}{first}"));
        return (outcome, inspected, None, spliced);
    }

    // Commit: apply to the real model.
    if let Err(e) = apply(model_root) {
        outcome.reason = Some(format!("commit failed: {e}"));
        return (outcome, inspected, None, spliced);
    }
    outcome.written = true;
    crate::stage_timer::mark("guard: commit");
    (outcome, inspected, Some(Baseline { errors: cand_errs, warnings: cand_warns }), spliced)
}

/// Remove a candidate copy: its files on [`io_workers`] threads, then the directories. Before returning: a
/// background removal would outlive a CLI process that exits right after its write and leave the copy beside
/// the model.
fn remove_candidate(cand_root: &Path) {
    let files: Vec<PathBuf> = walkdir::WalkDir::new(cand_root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_type().is_dir())
        .map(|e| e.into_path())
        .collect();
    let chunk = files.len().div_ceil(io_workers(files.len())).max(1);
    std::thread::scope(|scope| {
        for part in files.chunks(chunk) {
            scope.spawn(move || {
                for f in part {
                    let _ = std::fs::remove_file(f);
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(cand_root);
}

/// What the loaded model is after [`guarded_write_live`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveModel {
    /// The model as it was before the write: nothing was committed.
    Unchanged,
    /// The write committed and the model is the committed one, spliced: equal to a walk of the model root as
    /// the write left it. [`LiveWrite::changed`] names the files it wrote.
    Committed,
    /// The model was dropped (or a commit failed part-way): read it again from disk.
    Reload,
}

/// The result of [`guarded_write_live`].
pub struct LiveWrite<I> {
    pub outcome: GuardedWriteOutcome,
    pub inspected: Option<I>,
    /// On a commit, the candidate's findings: the live model's from then on.
    pub candidate: Option<Baseline>,
    pub live: LiveModel,
    /// Whether the candidate was spliced into the loaded model (`false`: it was walked).
    pub incremental: bool,
    /// The model-root-relative paths of the files the write changed.
    pub changed: Vec<String>,
}

/// [`guarded_write_cached`] for a store holding the loaded model `elements` (a walk of `model_root` as it is
/// on disk), revalidated incrementally (GH #583, `ADR-SYS-LSP-006`): the edit is still made in a candidate copy,
/// but only the files it changed are read back and spliced into the loaded model
/// ([`crate::incremental::Revalidator::splice`]) instead of the copy being walked, and the diff and the model
/// guards read only those files. The findings, the delta and every refusal are those of
/// [`guarded_write_cached`]; validation is the same full validation.
///
/// The model is moved, not copied, so one model is held. After the write `elements` holds what
/// [`LiveWrite::live`] says: the model as it was (a refusal, a dry run: the edit is spliced back out), the
/// committed model (no reload needed), or nothing (reload). An edit the splice cannot reproduce (a change to a
/// file that is not a model document, such as `.syscribe.toml` or a sidecar, or one of the cases in the
/// `incremental` module docs) walks the copy as [`guarded_write_cached`] does, dropping `elements` first when
/// it has at least `release_above` elements.
#[allow(clippy::too_many_arguments)]
pub fn guarded_write_live<F, I>(
    model_root: &Path,
    elements: &mut Vec<RawElement>,
    release_above: usize,
    baseline: &Baseline,
    config: &ValidateConfig,
    dry_run: bool,
    gate: bool,
    allow_new_errors: bool,
    apply: F,
    inspect: Option<&dyn Fn(&[RawElement]) -> I>,
    proceed: impl Fn(&Option<I>) -> bool,
) -> LiveWrite<I>
where
    F: Fn(&Path) -> Result<(), String>,
{
    let refused = |reason: String| LiveWrite {
        outcome: GuardedWriteOutcome::refused(reason),
        inspected: None,
        candidate: None,
        live: LiveModel::Unchanged,
        incremental: false,
        changed: Vec::new(),
    };
    let (cand_root, copied) = match make_recorded_copy(model_root) {
        Ok(p) => p,
        Err(e) => return refused(format!("could not stage candidate: {e}")),
    };
    crate::stage_timer::mark("guard: candidate copy");
    if let Err(e) = apply(&cand_root) {
        remove_candidate(&cand_root);
        return refused(e);
    }
    crate::stage_timer::mark("guard: apply edit");
    let changes = changed_files(model_root, &cand_root, &copied);
    let changed: Vec<String> = changes.iter().map(|c| c.rel.clone()).collect();
    crate::stage_timer::mark("guard: changed files");

    // Splice when every change is to a model document in UTF-8 (the walker skips a file it cannot read as text).
    let as_text = |b: &Option<Vec<u8>>| -> Option<Option<String>> {
        match b {
            None => Some(None),
            Some(b) => String::from_utf8(b.clone()).ok().map(Some),
        }
    };
    let dirty: Option<Vec<(PathBuf, Option<String>)>> = changes
        .iter()
        .map(|c| if c.rel.ends_with(".md") { as_text(&c.new).map(|t| (model_root.join(&c.rel), t)) } else { None })
        .collect();
    let mut spliced = None;
    let before = shape(elements);
    if let Some(dirty) = &dirty {
        let rv = crate::incremental::Revalidator::new(model_root, elements);
        match rv.splice(std::mem::take(elements), dirty) {
            Ok(cand) => spliced = Some(cand),
            Err(base) => *elements = base,
        }
    }
    crate::stage_timer::mark("guard: splice");

    let Some(cand) = spliced else {
        // The reference path: walk the copy, with the live model dropped first when it is large.
        let released = elements.len() >= release_above;
        if released {
            *elements = Vec::new();
        }
        let (outcome, inspected, candidate, _) =
            judge(model_root, &cand_root, Candidate::Walk, Some(&changes), baseline, config, dry_run, gate, allow_new_errors, &apply, inspect, proceed);
        let live = if outcome.written || released { LiveModel::Reload } else { LiveModel::Unchanged };
        return LiveWrite { outcome, inspected, candidate, live, incremental: false, changed };
    };

    let (outcome, inspected, candidate, spliced) =
        judge(model_root, &cand_root, Candidate::Spliced(cand), Some(&changes), baseline, config, dry_run, gate, allow_new_errors, &apply, inspect, proceed);
    let cand = spliced.unwrap_or_default();
    let live = if outcome.written {
        // The commit applied the edit again, to the real model: keep the candidate only if it wrote the same.
        if changes.iter().all(|c| std::fs::read(model_root.join(&c.rel)).ok() == c.new) {
            *elements = cand;
            LiveModel::Committed
        } else {
            LiveModel::Reload
        }
    } else if outcome.reason.as_deref().is_some_and(|r| r.starts_with("commit failed")) {
        // The commit may have written part of the change: the disk is the truth.
        LiveModel::Reload
    } else {
        match unsplice(model_root, cand, &changes) {
            // What a store built from the model (graph, resolver) indexes it by: unchanged, or rebuilt.
            Some(base) if shape(&base) == before => {
                *elements = base;
                LiveModel::Unchanged
            }
            // Splicing back needs a walk (a sheet regaining the rows the edit removed), or would rebuild.
            _ => LiveModel::Reload,
        }
    };
    crate::stage_timer::mark("guard: keep the model");
    LiveWrite { outcome, inspected, candidate, live, incremental: true, changed }
}

/// A hash of each element's identity and position (qualified name, file, id, type), the order included.
fn shape(elements: &[RawElement]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for e in elements {
        e.qualified_name.hash(&mut h);
        e.file_path.hash(&mut h);
        e.frontmatter.id.hash(&mut h);
        format!("{:?}", e.frontmatter.element_type).hash(&mut h);
    }
    h.finish()
}

/// The loaded model back from the spliced candidate `cand`: the changed files spliced back to their text on
/// disk, the files the edit removed re-added and those it added removed. `None` when that needs a walk.
fn unsplice(model_root: &Path, cand: Vec<RawElement>, changes: &[FileChange]) -> Option<Vec<RawElement>> {
    let mut back = Vec::with_capacity(changes.len());
    for c in changes {
        let text = match &c.old {
            None => None,
            Some(b) => Some(String::from_utf8(b.clone()).ok()?),
        };
        back.push((model_root.join(&c.rel), text));
    }
    // A file the edit removed is on disk but not in the candidate: re-adding it is a new file.
    let absent = changes.iter().filter(|c| c.new.is_none() && c.old.is_some()).map(|c| model_root.join(&c.rel));
    let rv = crate::incremental::Revalidator::new(model_root, &cand).with_absent(absent);
    rv.splice(cand, &back).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::RawFrontmatter;

    #[cfg(unix)]
    #[test]
    fn the_candidate_copy_follows_directory_symlinks_and_skips_dangling_ones() {
        let base = std::env::temp_dir().join(format!("syscribe-cp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (src, shared) = (base.join("model"), base.join("shared"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("A.md"), "a").unwrap();
        std::os::unix::fs::symlink(&shared, src.join("Linked")).unwrap();
        std::os::unix::fs::symlink(base.join("missing"), src.join("Dangling")).unwrap();
        std::os::unix::fs::symlink(&src, src.join("Loop")).unwrap();
        // The self-referencing link must not hang or fail the copy (the OS stops following it).
        let dst = base.join("copy");
        copy_dir_all(&src, &dst).unwrap();
        assert!(dst.join("Linked/A.md").is_file());
        assert!(!dst.join("Dangling").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_refused_write_creates_nothing_outside_the_root() {
        let base = std::env::temp_dir().join(format!("syscribe-wc-{}", std::process::id()));
        let root = base.join("model");
        std::fs::create_dir_all(&root).unwrap();
        for rel in ["../escaped/dir/x.md", "/tmp/syscribe-wc-abs/x.md", "", "a/../../escaped/x.md"] {
            assert!(matches!(write_confined(&root, rel, "x"), Err(WriteConfinedError::Escapes)), "{rel:?}");
        }
        assert!(!base.join("escaped").exists(), "no directory was created beside the model");
        assert!(!Path::new("/tmp/syscribe-wc-abs").exists());
        write_confined(&root, "ok/deep/x.md", "x").unwrap();
        assert!(root.join("ok/deep/x.md").is_file());
        let _ = std::fs::remove_dir_all(&base);
    }

    fn elem(qname: &str, fm: RawFrontmatter) -> RawElement {
        RawElement {
            qualified_name: qname.to_string(),
            file_path: format!("/model/{}.md", qname.replace("::", "/")),
            frontmatter: fm,
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: Vec::new(),
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    fn allocation_elem(qname: &str, allocated_from: &str, allocated_to: &str) -> RawElement {
        let feature: serde_yaml::Value = serde_yaml::from_str(&format!(
            "name: someAllocation\ntype: Allocation\nallocatedFrom: {allocated_from}\nallocatedTo: {allocated_to}\n"
        ))
        .unwrap();
        elem(
            qname,
            RawFrontmatter {
                features: Some(vec![feature]),
                ..Default::default()
            },
        )
    }

    /// GH #156: concurrent guarded writes in one process must never share a
    /// candidate directory. Many threads released together by a barrier read
    /// the same nanosecond timestamp often enough to collide under the old
    /// pid+nanos naming; every call must now get its own fresh directory.
    #[test]
    fn concurrent_temp_copies_never_share_a_directory() {
        use std::sync::{Arc, Barrier};
        let src = std::env::temp_dir().join(format!(
            "syscribe-guard-src-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
        ));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("A.md"), "---\ntype: PartDef\nname: A\n---\n").unwrap();
        const THREADS: usize = 16;
        const ROUNDS: usize = 50;
        for _ in 0..ROUNDS {
            let barrier = Arc::new(Barrier::new(THREADS));
            let handles: Vec<_> = (0..THREADS)
                .map(|_| {
                    let (b, s) = (barrier.clone(), src.clone());
                    std::thread::spawn(move || {
                        b.wait();
                        make_temp_copy(&s).unwrap()
                    })
                })
                .collect();
            let dirs: Vec<PathBuf> = handles.into_iter().map(|h| h.join().unwrap()).collect();
            let unique: HashSet<&PathBuf> = dirs.iter().collect();
            assert_eq!(unique.len(), THREADS, "two guarded writes shared a candidate directory");
            for d in &dirs {
                assert!(d.join("A.md").is_file());
                std::fs::remove_dir_all(d).unwrap();
            }
        }
        std::fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn nested_allocation_refs_extracted_from_allocation_typed_feature() {
        let e = allocation_elem("Allocations::Foo", "Requirements::Req1", "UAV::Target");
        let refs = nested_allocation_refs(&e);
        assert_eq!(
            refs,
            vec![
                ("allocatedFrom", "Requirements::Req1".to_string()),
                ("allocatedTo", "UAV::Target".to_string()),
            ]
        );
    }

    #[test]
    fn nested_allocation_refs_ignored_for_non_allocation_feature() {
        let feature: serde_yaml::Value =
            serde_yaml::from_str("name: port\ntype: Port\nallocatedTo: UAV::Target\n").unwrap();
        let e = elem(
            "Foo::Bar",
            RawFrontmatter {
                features: Some(vec![feature]),
                ..Default::default()
            },
        );
        assert!(nested_allocation_refs(&e).is_empty());
    }

    /// REQ-TRS-MCP-047 / TC-TRS-MCP-048, scenario 1: deleting an element
    /// referenced only via a nested allocation entry is blocked.
    #[test]
    fn referrers_sees_nested_allocation_reference() {
        let target = elem("UAV::Target", RawFrontmatter::default());
        let allocation = allocation_elem("Allocations::Foo", "Requirements::Req1", "UAV::Target");
        let elements = vec![target, allocation];

        let refs = referrers(&elements, "UAV::Target");
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].0, "Allocations::Foo");
    }

    /// TC-TRS-MCP-048, scenario 3: a nested `allocatedTo` pointing at a
    /// nonexistent qname raises an EREF finding, same as a top-level one.
    #[test]
    fn ref_errors_flags_dangling_nested_allocation_reference() {
        let allocation = allocation_elem("Allocations::Foo", "Requirements::Req1", "Nonexistent::Ghost");
        let elements = vec![allocation];

        let errors = ref_errors(&elements, Path::new("/model"));
        assert!(
            errors.iter().any(|(code, _, msg)| code == "EREF"
                && msg.contains("allocatedTo")
                && msg.contains("Nonexistent::Ghost")),
            "expected an EREF for the dangling nested allocatedTo, got {errors:?}"
        );
    }

    /// GH #594 (TC-TRS-MCP-052): a PlanningItem `parent:`/`achieves:`/`blockedBy:` entry and a `breakdownAdr:` are
    /// cross-references: dangling ones are `EREF`, and the element they name is a referrer.
    #[test]
    fn planning_and_breakdown_references_are_checked() {
        let item = elem(
            "Planning::PI-GT-002",
            RawFrontmatter {
                id: Some("PI-GT-002".into()),
                parent: Some("PI-GT-001".into()),
                achieves: Some(vec!["REQ-GONE-001".into()]),
                blocked_by: Some(vec!["PI-GONE-002".into()]),
                breakdown_adr: Some("Decisions::Gone".into()),
                ..Default::default()
            },
        );
        let fields: Vec<String> = ref_errors(std::slice::from_ref(&item), Path::new("/model")).into_iter().map(|(_, _, m)| m).collect();
        for f in ["`parent` reference 'PI-GT-001'", "`achieves` reference 'REQ-GONE-001'", "`blockedBy` reference 'PI-GONE-002'", "`breakdownAdr` reference 'Decisions::Gone'"] {
            assert!(fields.iter().any(|m| m.starts_with(f)), "{f}: {fields:?}");
        }
        let parent = elem("Planning::PI-GT-001", RawFrontmatter { id: Some("PI-GT-001".into()), ..Default::default() });
        let elements = vec![parent, item];
        assert_eq!(referrers(&elements, "Planning::PI-GT-001").len(), 1);
        assert!(!ref_errors(&elements, Path::new("/model")).iter().any(|(_, _, m)| m.contains("`parent`")));
    }

    /// GH #595/#603 (TC-TRS-PIBQ-001, TC-TRS-MCP-053): a `blockedBy:` entry citing a question resolves to the item
    /// that has it (else an `EREF` saying why), and an unwaived evidence `ref` makes its target a referrer.
    #[test]
    fn question_blockers_and_evidence_refs_are_references() {
        use crate::element::ElementType;
        let questions: serde_yaml::Value = serde_yaml::from_str("[{id: Q1, text: ok?, status: open}]").unwrap();
        let goal = elem(
            "Planning::PI-GT-010",
            RawFrontmatter { id: Some("PI-GT-010".into()), element_type: Some(ElementType::PlanningItem), questions: Some(questions), ..Default::default() },
        );
        let step = |id: &str, blocked: &str, evidence: Option<&str>| {
            elem(
                &format!("Planning::{id}"),
                RawFrontmatter {
                    id: Some(id.into()),
                    element_type: Some(ElementType::PlanningItem),
                    blocked_by: Some(vec![blocked.into()]),
                    evidence: evidence.map(|e| serde_yaml::from_str(e).unwrap()),
                    ..Default::default()
                },
            )
        };
        let ok = vec![goal.clone(), step("PI-GT-011", "PI-GT-010#Q1", None)];
        assert!(ref_errors(&ok, Path::new("/model")).is_empty(), "{:?}", ref_errors(&ok, Path::new("/model")));
        assert_eq!(referrers(&ok, "Planning::PI-GT-010").len(), 1);
        let bad = vec![goal.clone(), step("PI-GT-012", "PI-GT-010#Q9", None)];
        let errs = ref_errors(&bad, Path::new("/model"));
        assert!(errs.iter().any(|(c, _, m)| c == "EREF" && m.contains("has no question Q9")), "{errs:?}");
        // Evidence: an unwaived ref names a referrer, a waived one does not.
        let cited = vec![goal.clone(), step("PI-GT-013", "PI-GT-099", Some("[{ref: PI-GT-010}]"))];
        assert_eq!(referrers(&cited, "Planning::PI-GT-010").len(), 1);
        let waived = vec![goal, step("PI-GT-014", "PI-GT-099", Some("[{ref: PI-GT-010, rationale: later}]"))];
        assert!(referrers(&waived, "Planning::PI-GT-010").is_empty());
    }

    #[test]
    fn referrers_unaffected_by_unrelated_elements() {
        let target = elem("UAV::Target", RawFrontmatter::default());
        let unrelated = elem("Other::Thing", RawFrontmatter::default());
        let elements = vec![target, unrelated];
        assert!(referrers(&elements, "UAV::Target").is_empty());
    }
}
