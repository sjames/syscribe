//! Guarded-write / element-mutation engine (ADR-SYS-DE-001, REQ-TRS-DE-001):
//! path-confined writes, referential-integrity dry-run/commit staging, stable-id
//! allocation for new elements, and qualified-name move/rename with reference
//! rewriting.
//!
//! This is the shared machinery behind `syscribe mv` and the MCP guarded-write
//! tools (`create_element` / `update_element` / `move_element` / `delete_element`
//! / `apply_changes`); any crate depending on `syscribe-model` (`syscribe` today,
//! `syscribe-server` later) can build on it rather than re-implementing it.

pub mod create;
pub mod diff;
pub mod guard;
pub mod mv;
pub mod update;

pub use create::{plan_create, plan_create_in,CreateError, CreatePlan};
pub use diff::{file_unified_diff, tree_unified_diff};
pub use guard::{
    baseline_from_findings, compute_baseline, element_ref_strings, guarded_write, guarded_write_cached, guarded_write_inspect, guarded_write_live, Baseline, FileChange, is_gating_error, LiveModel, LiveWrite, ref_errors, ref_errors_in, referrers, validator_warnings,
    write_confined, Entry, GuardedWriteOutcome, WriteConfinedError,
};
pub use mv::{apply_edits, move_element, reference_edits, valid_move_dest, valid_qname, MoveError, MoveReport};
pub use update::apply_update_fields;

/// The model `elements` (a walk of `model_root`) as it would be with each `(path, text)` of `files` written:
/// the edited files spliced in ([`crate::incremental::Revalidator`]), or the model walked with them in place when
/// a splice cannot reproduce the edit. Nothing is written. A write is judged on it before it is made, so a rule
/// sees every field the write sets (GH #597: evidence and `status: done` in one update).
pub fn elements_with(model_root: &std::path::Path, elements: &[crate::element::RawElement], files: &[(std::path::PathBuf, String)]) -> Vec<crate::element::RawElement> {
    crate::incremental::Revalidator::new(model_root, elements).elements(elements, files).into_owned()
}
