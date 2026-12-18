//! Per-stage wall-clock timing of a validation run (GH #429, `REQ-TRS-PERF-002`).
//!
//! Off by default: [`mark`] is one thread-local flag test when nothing is recording. A caller
//! (the incremental-validation benchmark) wraps a run in [`record`] and gets back the time spent
//! between consecutive marks, labelled with the mark that ends each stage. Nothing here changes
//! what validation computes.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
    static STAGES: RefCell<Vec<(&'static str, Duration)>> = const { RefCell::new(Vec::new()) };
}

/// Close the current stage under `label` (a no-op unless [`record`] is running on this thread).
#[inline]
pub fn mark(label: &'static str) {
    if !ON.with(Cell::get) {
        return;
    }
    let now = Instant::now();
    let since = LAST.with(|l| l.replace(Some(now))).map(|t| now - t).unwrap_or_default();
    STAGES.with(|s| s.borrow_mut().push((label, since)));
}

/// Run `f` with stage recording on; return its result and the stages, in order. A label marked
/// more than once (a stage inside a loop) is summed into its first position.
pub fn record<T>(f: impl FnOnce() -> T) -> (T, Vec<(&'static str, Duration)>) {
    let was = ON.with(|o| o.replace(true));
    LAST.with(|l| l.set(Some(Instant::now())));
    let saved = STAGES.with(|s| std::mem::take(&mut *s.borrow_mut()));
    let out = f();
    let raw = STAGES.with(|s| std::mem::replace(&mut *s.borrow_mut(), saved));
    ON.with(|o| o.set(was));
    let mut stages: Vec<(&'static str, Duration)> = Vec::new();
    for (label, d) in raw {
        match stages.iter_mut().find(|(l, _)| *l == label) {
            Some((_, acc)) => *acc += d,
            None => stages.push((label, d)),
        }
    }
    (out, stages)
}
