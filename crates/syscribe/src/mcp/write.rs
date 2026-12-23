//! Thin MCP-side shim over the shared guarded-write engine in
//! `syscribe_model::mutate`: reshapes the model-layer `GuardedWriteOutcome` into
//! the MCP tool response JSON (`written` / `validationDelta` / `diff` / `reason`),
//! reloads the MCP store on a successful commit, and is the one place that reads
//! `SYSCRIBE_MCP_ALLOW_NEW_ERRORS` — the shared engine only takes an explicit
//! `allow_new_errors: bool`, so this env var stays an MCP-specific escape hatch
//! rather than something a diagram-editor (or any other) caller would silently
//! inherit.

use std::path::Path;

use serde_json::{json, Map, Value};
use syscribe_model::mutate::{guarded_write_cached, guarded_write_live, Baseline, Entry, GuardedWriteOutcome, LiveModel};

use super::store::{McpStore, RELEASE_ABOVE};
use super::watch::{fingerprint_entries, fingerprint_hash, only_changed};

/// Elements (other than the target) that hold a cross-reference resolving to a
/// given qualified name — used by `delete_element`'s reference-impact guard.
pub use syscribe_model::mutate::referrers;

fn entries_json(outcome: &GuardedWriteOutcome, entries: &[Entry], severity: &str) -> Vec<Value> {
    entries
        .iter()
        .map(|e| {
            let mut v = json!({ "code": e.0, "severity": severity, "file": e.1, "message": e.2 });
            // Errors say whether they can refuse a commit (GH #187): `true` for an unresolved
            // reference or link-type error (or E004/E770/E771 on an element of a declared type),
            // `false` for every other validator error.
            if severity == "error" {
                v["gating"] = Value::Bool(outcome.gates(e));
            }
            v
        })
        .collect()
}

fn empty_delta() -> Value {
    json!({
        "newErrors": [],
        "resolvedErrors": [],
        "newWarnings": [],
        "resolvedWarnings": [],
    })
}

fn delta_json(outcome: &GuardedWriteOutcome) -> Value {
    json!({
        "newErrors": entries_json(outcome, &outcome.new_errors, "error"),
        "resolvedErrors": entries_json(outcome, &outcome.resolved_errors, "error"),
        "newWarnings": entries_json(outcome, &outcome.new_warnings, "warning"),
        "resolvedWarnings": entries_json(outcome, &outcome.resolved_warnings, "warning"),
    })
}

/// Assemble a result object from tool-specific `extra` fields plus the standard
/// `written` / `validationDelta` / `diff` (and an optional `reason`).
fn result(
    extra: &Map<String, Value>,
    written: bool,
    delta: Value,
    diff: &str,
    reason: Option<&str>,
) -> Value {
    let mut obj = extra.clone();
    obj.insert("written".into(), Value::Bool(written));
    obj.insert("validationDelta".into(), delta);
    obj.insert("diff".into(), Value::String(diff.to_string()));
    if let Some(r) = reason {
        obj.insert("reason".into(), Value::String(r.to_string()));
    }
    Value::Object(obj)
}

/// A guard refusal that never touched disk and computed no delta/diff (e.g. an
/// invalid or traversal qname, or a blocked delete, caught before candidate work).
pub fn refuse(extra: Map<String, Value>, reason: &str) -> Value {
    result(&extra, false, empty_delta(), "", Some(reason))
}

/// Run a guarded write against `store`'s live model. `apply` performs the edit
/// against an arbitrary model root (invoked once on a temp copy to compute the
/// candidate, and a second time on the real model only when committing a clean
/// change).
///
/// On `dry_run` (the default) disk is never touched. On commit, when `gate` is
/// true a change that introduces a newly-unresolved cross-reference is refused
/// (unless `SYSCRIBE_MCP_ALLOW_NEW_ERRORS=1`). `delete_element` passes `gate=false`
/// because its own reference-impact guard already governs safety.
/// Run the model-layer guarded write against `store` using its kept baseline (computed
/// on first use, from the store's memoized validation).
///
/// GH #583: when the store is in step with the disk (its fingerprint is the inputs' now), the
/// write is revalidated incrementally (`guarded_write_live`): the edited files are spliced into
/// the store's model, which is moved into the write, not copied, so one model is held. After a
/// dry run or refusal the model is spliced back; after a commit the spliced model is kept when
/// nothing but the write's own files changed on disk meanwhile, and read again otherwise. A store
/// out of step, or an edit the splice cannot reproduce, takes the reference path (the copy walked,
/// a large model dropped while it is and read again afterwards).
///
/// On a commit the store is the new model and its baseline the candidate's findings; the third
/// result is the error of reading it again, if that failed. Returns the outcome and whatever
/// `inspect` produced.
#[allow(clippy::too_many_arguments)]
fn run_guarded<F, I>(
    store: &mut McpStore,
    dry_run: bool,
    gate: bool,
    allow_new_errors: bool,
    apply: F,
    inspect: Option<&dyn Fn(&[syscribe_model::element::RawElement]) -> I>,
    proceed: impl Fn(&Option<I>) -> bool,
) -> (GuardedWriteOutcome, Option<I>, Option<String>)
where
    F: Fn(&Path) -> Result<(), String>,
{
    let baseline = store.take_baseline();
    let before = fingerprint_entries(&store.inputs);
    // A store emptied by a failed reload keeps its old fingerprint: it holds no model to splice into.
    if store.elements.is_empty() || fingerprint_hash(&store.inputs, &before) != store.fingerprint {
        return run_reference(store, baseline, dry_run, gate, allow_new_errors, apply, inspect, proceed);
    }
    let mut elements = std::mem::take(&mut store.elements);
    store.forget_validation();
    let lw = guarded_write_live(&store.model_root, &mut elements, RELEASE_ABOVE, &baseline, &store.config, dry_run, gate, allow_new_errors, apply, inspect, proceed);
    let refreshed = match lw.live {
        LiveModel::Unchanged => {
            // The model as it was: the graph and resolver built from it still hold.
            store.elements = elements;
            store.baseline = Some(baseline);
            None
        }
        LiveModel::Committed => {
            let after = fingerprint_entries(&store.inputs);
            if only_changed(&before, &after, &lw.changed) {
                let fp = fingerprint_hash(&store.inputs, &after);
                store.adopt(elements, fp);
                store.baseline = lw.candidate;
                None
            } else {
                drop(elements);
                let reloaded = store.reload();
                store.baseline = lw.candidate;
                reloaded.err().map(|e| e.to_string())
            }
        }
        LiveModel::Reload if lw.outcome.written => {
            drop(elements);
            let reloaded = store.reload();
            store.baseline = lw.candidate;
            reloaded.err().map(|e| e.to_string())
        }
        LiveModel::Reload => {
            drop(elements);
            store.release_model();
            settle_after_refusal(store, baseline, true);
            None
        }
    };
    (lw.outcome, lw.inspected, refreshed)
}

/// The reference path of [`run_guarded`]: the candidate copy walked, the live model dropped while
/// it is when large, the store read again after a commit (and after a refusal when dropped).
#[allow(clippy::too_many_arguments)]
fn run_reference<F, I>(
    store: &mut McpStore,
    baseline: Baseline,
    dry_run: bool,
    gate: bool,
    allow_new_errors: bool,
    apply: F,
    inspect: Option<&dyn Fn(&[syscribe_model::element::RawElement]) -> I>,
    proceed: impl Fn(&Option<I>) -> bool,
) -> (GuardedWriteOutcome, Option<I>, Option<String>)
where
    F: Fn(&Path) -> Result<(), String>,
{
    let released = store.elements.len() >= RELEASE_ABOVE;
    if released {
        store.release_model();
    }
    let (outcome, inspected, candidate) =
        guarded_write_cached(&store.model_root, &baseline, &store.config, dry_run, gate, allow_new_errors, apply, inspect, proceed);
    if !outcome.written {
        settle_after_refusal(store, baseline, released);
        return (outcome, inspected, None);
    }
    let reloaded = store.reload();
    store.baseline = candidate;
    (outcome, inspected, reloaded.err().map(|e| e.to_string()))
}

/// Put the store back as it was after a write that changed nothing on disk, and decide
/// whether the baseline taken out for it is still the live model's (GH #196).
///
/// A model that was released for the candidate build is reloaded from disk. The kept
/// baseline describes the model as it stood *before*; it is restored only when the reload
/// read the same inputs (same fingerprint). If something else edited the model meanwhile,
/// or the reload failed, the reloaded model no longer matches that baseline: it is dropped,
/// so the next write recomputes it rather than reporting a delta against a stale one.
fn settle_after_refusal(store: &mut McpStore, baseline: Baseline, released: bool) {
    if !released {
        store.baseline = Some(baseline);
        return;
    }
    let fingerprint_before = store.fingerprint;
    match store.reload() {
        Ok(()) if store.fingerprint == fingerprint_before => store.baseline = Some(baseline),
        Ok(()) => store.baseline = None,
        Err(e) => {
            tracing_warn(&format!("rebuilding the model after a refused write failed: {e}"));
            store.baseline = None;
        }
    }
}

fn tracing_warn(msg: &str) {
    eprintln!("syscribe mcp: {msg}");
}

pub fn guarded_write<F>(
    store: &mut McpStore,
    dry_run: bool,
    gate: bool,
    extra: Map<String, Value>,
    apply: F,
) -> Value
where
    F: Fn(&Path) -> Result<(), String>,
{
    let allow_new_errors = std::env::var("SYSCRIBE_MCP_ALLOW_NEW_ERRORS")
        .map(|v| v == "1")
        .unwrap_or(false);
    // Every MCP client is an agent: whatever tool made the change, it may not answer a question reserved to a
    // person (GH #457). Judged on the candidate model, so `update_element`, `batch` or any later tool cannot go
    // round it; refused under a dry run too, so the preview says what the commit would be refused.
    let policy = syscribe_model::agent_policy::load(&store.model_root);
    let default_human = syscribe_model::agent_policy::default_human(policy.as_ref());
    let before = syscribe_model::questions::collect(&store.elements);
    // Nor may it review a trace link, or lift one's need for review (ADR-SYS-LINKPROV-001). `move_element` (the
    // only tool with a `dest`) renames owners and targets, so it is not compared by name; it edits no entry.
    let links_before = (!extra.contains_key("dest")).then(|| syscribe_model::link_provenance::collect(&store.elements));
    // `[reqLint] human_waivers = true` (ADR-SYS-REQLINT-001, owner decision 5): nor may it write a lint waiver.
    let waivers_before = (syscribe_model::req_lint::ReqLintConfig::load(&store.model_root).human_waivers && !extra.contains_key("dest"))
        .then(|| syscribe_model::req_lint::collect_waivers(&store.elements));
    // Under the `[agents]` policy, nor may it remove or reword a PlanningItem acceptance criterion (GH #624,
    // ADR-SYS-PLANITEM-003 decision 8); adding one is free. A move renames the item and changes no criterion.
    let acceptance_before = (policy.is_some() && !extra.contains_key("dest")).then(|| syscribe_model::acceptance::snapshot(&store.elements));
    let check = move |elems: &[syscribe_model::element::RawElement]| {
        syscribe_model::agent_policy::check_answer_change(&before, &syscribe_model::questions::collect(elems), default_human).map_err(|r| ("human_only_answers", r.to_string()))?;
        if let Some(b) = &acceptance_before {
            syscribe_model::acceptance::check_change(b, &syscribe_model::acceptance::snapshot(elems)).map_err(|m| ("acceptance criteria", m))?;
        }
        if let Some(b) = &waivers_before {
            syscribe_model::req_lint::check_waiver_change(b, &syscribe_model::req_lint::collect_waivers(elems)).map_err(|r| ("human_waivers", r))?;
        }
        match &links_before {
            Some(b) => syscribe_model::link_provenance::check_change(b, &syscribe_model::link_provenance::collect(elems)).map_err(|r| ("link review", r.to_string())),
            None => Ok(()),
        }
    };
    let (outcome, checked, refresh_error) = run_guarded(store, dry_run, gate, allow_new_errors, apply, Some(&check), |c: &Option<Result<(), (&str, String)>>| !matches!(c, Some(Err(_))));
    let delta = delta_json(&outcome);
    if let Some(Err((rule, m))) = &checked {
        let mut extra = extra;
        extra.insert("refusedBy".into(), Value::String(rule.to_string()));
        return result(&extra, false, delta, &outcome.diff, Some(m));
    }
    if !outcome.written {
        return result(&extra, false, delta, &outcome.diff, outcome.reason.as_deref());
    }
    // Commit succeeded on disk; `run_guarded` refreshed the store (the spliced model kept, or the
    // model read again) and kept the candidate's findings as the next baseline.
    if let Some(e) = refresh_error {
        return result(
            &extra,
            true,
            delta,
            &outcome.diff,
            Some(&format!("written, but reload failed: {e}")),
        );
    }
    result(&extra, true, delta, &outcome.diff, None)
}

/// Apply one semantic feature-model edit (`REQ-TRS-FMED-004`) through the guarded
/// write, as `POST /api/feature-model/edit` does for the browser.
///
/// The result carries the standard `written`/`validationDelta`/`diff`, plus
/// `featureDelta` (what the edit does to the model's validity: features that become
/// dead or false-optional, a model that becomes void, configurations that become
/// invalid), `needsConfirmation` when it makes things worse and `accept_worse` was
/// not given, and, on a commit, `undo`: the operation that reverses it.
pub fn feature_edit(store: &mut McpStore, op: syscribe_model::feature_edit::EditOp, dry_run: bool, accept_worse: bool, extra: Map<String, Value>) -> Value {
    use std::sync::{Arc, Mutex};
    use syscribe_model::feature_edit::{analysis_delta, apply};
    use syscribe_model::feature_model::analysis_json;

    let allow_new_errors = std::env::var("SYSCRIBE_MCP_ALLOW_NEW_ERRORS").map(|v| v == "1").unwrap_or(false);
    let before = analysis_json(&store.elements);
    let undo: Arc<Mutex<Option<(syscribe_model::feature_edit::EditOp, Option<String>)>>> = Arc::new(Mutex::new(None));
    let sink = undo.clone();
    let apply_op = move |root: &Path| -> Result<(), String> {
        let out = apply(root, &op)?;
        *sink.lock().unwrap() = Some((out.undo, out.feature));
        Ok(())
    };
    let before_c = before.clone();
    let (outcome, after, refresh_error) = run_guarded(
        store,
        dry_run,
        true,
        allow_new_errors,
        apply_op,
        Some(&|elems: &[syscribe_model::element::RawElement]| analysis_json(elems)),
        |after: &Option<Value>| accept_worse || after.as_ref().map(|a| analysis_delta(&before_c, a)["worsens"] != true).unwrap_or(true),
    );
    let delta = delta_json(&outcome);
    let feature_delta = after.as_ref().map(|a| analysis_delta(&before, a));
    let worsens = feature_delta.as_ref().is_some_and(|d| d["worsens"] == true);
    let needs_confirmation = !dry_run && !accept_worse && !outcome.written && worsens && outcome.reason.is_none();
    let mut obj = extra;
    obj.insert("featureDelta".into(), feature_delta.unwrap_or(Value::Null));
    obj.insert("needsConfirmation".into(), Value::Bool(needs_confirmation));
    let (undo_op, feature) = match undo.lock().unwrap().clone() {
        Some((u, f)) => (serde_json::to_value(u).ok(), f),
        None => (None, None),
    };
    obj.insert("feature".into(), feature.map(Value::String).unwrap_or(Value::Null));
    let reason = if needs_confirmation { Some("this edit makes the feature model worse; resend with accept_worse:true to apply it".to_string()) } else { outcome.reason.clone() };
    if !outcome.written {
        return result(&obj, false, delta, &outcome.diff, reason.as_deref());
    }
    obj.insert("undo".into(), undo_op.unwrap_or(Value::Null));
    if let Some(e) = refresh_error {
        return result(&obj, true, delta, &outcome.diff, Some(&format!("written, but reload failed: {e}")));
    }
    result(&obj, true, delta, &outcome.diff, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let r = std::env::temp_dir().join(format!("syscribe-mcp-settle-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(&r).unwrap();
        std::fs::write(r.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
        std::fs::write(r.join("A.md"), "---\ntype: PartDef\nname: A\n---\n").unwrap();
        r
    }

    fn marker() -> Baseline {
        Baseline { errors: vec![("E999".into(), "f".into(), "kept".into())], warnings: Vec::new() }
    }

    #[test]
    fn a_large_model_keeps_its_baseline_when_the_post_refusal_reload_read_the_same_inputs() {
        let r = model();
        let mut store = McpStore::load(&r).unwrap();
        settle_after_refusal(&mut store, marker(), true);
        let b = store.baseline.expect("baseline restored");
        assert_eq!(b.errors[0].2, "kept");
    }

    #[test]
    fn a_post_refusal_reload_that_saw_an_outside_edit_drops_the_stale_baseline() {
        let r = model();
        let mut store = McpStore::load(&r).unwrap();
        std::fs::write(r.join("B.md"), "---\ntype: PartDef\nname: B\n---\n").unwrap();
        settle_after_refusal(&mut store, marker(), true);
        assert!(store.baseline.is_none(), "a baseline of the pre-edit model must not outlive the reload");
        assert!(store.elements.iter().any(|e| e.qualified_name == "B"), "the reload picked the edit up");
    }

    #[test]
    fn a_small_model_is_not_reloaded_and_keeps_its_baseline() {
        let r = model();
        let mut store = McpStore::load(&r).unwrap();
        std::fs::write(r.join("B.md"), "---\ntype: PartDef\nname: B\n---\n").unwrap();
        settle_after_refusal(&mut store, marker(), false);
        assert!(store.baseline.is_some());
        assert!(!store.elements.iter().any(|e| e.qualified_name == "B"), "no reload happened");
    }
}
