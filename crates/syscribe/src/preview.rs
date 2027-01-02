//! The preview step shared by every checked write (`bind`, `new`, and the language server's `syscribe/preview` and
//! `syscribe.apply`): apply the planned files to a **candidate copy** of the model through the guarded-write engine in
//! dry-run mode, and report what validation would say. Nothing on disk changes.

use std::path::{Path, PathBuf};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::mutate::guard::{guarded_write_inspect, GuardedWriteOutcome};

/// Preview writing `files` (absolute path, full content; a missing file is created) into the model at `model_root`.
pub fn preview_files(model_root: &Path, elements: &[RawElement], config: &ValidateConfig, files: &[(PathBuf, String)]) -> Result<GuardedWriteOutcome, String> {
    let model_abs = std::fs::canonicalize(model_root).unwrap_or_else(|_| model_root.to_path_buf());
    let mut rels: Vec<(PathBuf, String)> = Vec::new();
    for (path, content) in files {
        // The parent exists even when the file does not, so canonicalise that to compare with the canonical root.
        let abs = std::fs::canonicalize(path.parent().unwrap_or(Path::new("."))).map(|p| p.join(path.file_name().unwrap_or_default())).unwrap_or_else(|_| path.clone());
        let rel = abs.strip_prefix(&model_abs).or_else(|_| path.strip_prefix(model_root)).map_err(|_| format!("{} is not under the model root", path.display()))?;
        rels.push((rel.to_path_buf(), content.clone()));
    }
    let (outcome, _) = guarded_write_inspect(
        model_root,
        elements,
        config,
        true, // dry run: the candidate copy only
        false,
        true,
        move |root: &Path| {
            for (rel, content) in &rels {
                let p = root.join(rel);
                if let Some(d) = p.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                std::fs::write(&p, content).map_err(|e| e.to_string())?;
            }
            Ok(())
        },
        None::<&dyn Fn(&[RawElement]) -> ()>,
        |_| false,
    );
    match &outcome.reason {
        Some(r) => Err(r.clone()),
        None => Ok(outcome),
    }
}

/// How many distinct errors the preview added (the same finding can be raised by two checks).
///
/// Configuration validity (`E216`–`E220`, `E244`) is reported but never counted: a product is often made
/// valid again in a second edit (switching an alternative), so it does not refuse a write
/// (`ADR-SYS-CFGVAL-001` decision 7, `REQ-TRS-CFGVAL-005`).
pub fn new_error_count(outcome: &GuardedWriteOutcome) -> usize {
    outcome
        .new_errors
        .iter()
        .filter(|e| !syscribe_model::feature_model::CONFIG_VALIDITY_CODES.contains(&e.0.as_str()))
        .map(|e| (e.0.clone(), e.2.clone()))
        .collect::<std::collections::HashSet<_>>()
        .len()
}

/// The configuration-validity codes (`E216`–`E220`, `E244`) among the errors the preview added, each once, in the
/// order found. They are listed in the delta but do not refuse the write ([`new_error_count`]).
pub fn validity_codes(outcome: &GuardedWriteOutcome) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in &outcome.new_errors {
        if syscribe_model::feature_model::CONFIG_VALIDITY_CODES.contains(&e.0.as_str()) && !out.contains(&e.0) {
            out.push(e.0.clone());
        }
    }
    out
}

/// What a report says when a write that is not refused adds configuration-validity errors (GH #641): the write goes
/// ahead, the Configuration is invalid until a further change, and why. `None` when there is none or the write is
/// refused for another error. `dry` words it for a preview.
pub fn validity_note(outcome: &GuardedWriteOutcome, refused: bool, dry: bool) -> Option<String> {
    let codes = validity_codes(outcome);
    if codes.is_empty() || refused {
        return None;
    }
    let list = codes.join(", ");
    let (verb, state) = if dry { ("would not be refused", "would leave") } else { ("was not refused", "leaves") };
    Some(format!(
        "Note: {list} {} a configuration-validity error (E216–E220, E244). Such an error is reported but does not refuse \
         a write, because a selection is often changed in several steps; this write {verb} and {state} the \
         Configuration invalid. Make the next change (`bind`, or `configure <Configuration>` to see what is forced), \
         then run `validate`.",
        if codes.len() == 1 { "is" } else { "are" }
    ))
}
