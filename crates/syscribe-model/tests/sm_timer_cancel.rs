//! TC-TRS-SMEXEC-002 / REQ-TRS-SMEXEC-002 (GH #512): leaving a state cancels every timer it armed, including a
//! timer that came due at the same instant and is waiting in the run-to-completion queue; re-entry arms each
//! afresh from the entry time. An internal transition neither exits nor re-enters, so it leaves the timers alone.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::ir::{lower, Machine};
use syscribe_model::sm_run::{Options, Run};
use syscribe_model::walker::walk_model;

fn machine(yaml: &str) -> Machine {
    static N: AtomicU64 = AtomicU64::new(0);
    let root: PathBuf = std::env::temp_dir().join(format!("syscribe-smtimer-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    std::fs::write(root.join("M.md"), format!("---\ntype: StateDef\nname: M\n{yaml}---\n")).unwrap();
    let elems = walk_model(&root).unwrap();
    lower(&elems, "M").unwrap_or_else(|d| panic!("lowering failed: {d:?}"))
}

fn num(r: &Run, name: &str) -> String {
    syscribe_model::expr::format_value(&r.var(name).unwrap())
}

/// The causes of the steps taken at virtual time `t`.
fn steps_at(r: &Run, t: f64) -> Vec<String> {
    r.trace().iter().filter(|s| (s.time - t).abs() < 1e-9 && s.transition.is_some()).map(|s| s.cause.clone()).collect()
}

#[test]
fn equal_timers_where_one_is_a_self_transition_fire_only_the_self_transition() {
    // the issue's shape: both due at 1 s; the self-transition leaves A, which cancels the other
    let m = machine(
        "subStates:
  - name: A
    isInitial: true
    transitions:
      - {target: A, accept: {after: \"1 s\"}}
      - {target: B, accept: {after: \"1 s\"}}
  - name: B
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(1.0);
    assert_eq!(r.active(), ["A"], "{:?}", r.trace());
    assert_eq!(steps_at(&r, 1.0), ["timer t0"], "only the self-transition fires at 1 s");
    assert_eq!(r.next_timer(), Some(2.0), "both timers re-armed from the re-entry at 1 s");
    r.advance(3.5);
    assert_eq!(r.active(), ["A"], "the self-loop keeps cancelling the timer to B");
    let cov = r.coverage();
    assert!(!cov.timers_fired.contains(&1), "the timer to B never fired");
    assert!(cov.timers_cancelled.contains(&1), "the timer to B was cancelled");
}

#[test]
fn an_external_self_transition_cancels_a_periodic_internal_timer_due_at_the_same_instant() {
    // different durations: an internal 1 s tick and a 3 s external self-transition meet at 3 s
    let m = machine(
        "variables:
  - {name: ticks, value: \"0\"}
  - {name: entries, value: \"0\"}
subStates:
  - name: A
    isInitial: true
    entryAction: {assign: \"entries := entries + 1\"}
    transitions:
      - {target: A, accept: {after: \"3 s\"}}
      - {internal: true, accept: {after: \"1 s\"}, assign: \"ticks := ticks + 1\"}
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(3.0);
    assert_eq!(steps_at(&r, 3.0), ["timer t0"], "the tick due at 3 s died with the old activation of A");
    assert_eq!((num(&r, "ticks"), num(&r, "entries")), ("2".into(), "2".into()));
    r.advance(1.0);
    assert_eq!(steps_at(&r, 4.0), ["timer t1"], "one tick at 4 s, not two");
    assert_eq!(num(&r, "ticks"), "3");
    r.advance(2.0);
    assert_eq!((num(&r, "ticks"), num(&r, "entries")), ("4".into(), "3".into()), "tick at 5 s, re-entry at 6 s");
}

#[test]
fn a_parent_self_transition_cancels_the_timers_of_its_children_due_at_the_same_instant() {
    let m = machine(
        "subStates:
  - name: P
    isInitial: true
    transitions:
      - {target: P, accept: {after: \"1 s\"}}
    subStates:
      - name: C
        isInitial: true
        transitions:
          - {target: D, accept: {after: \"1 s\"}}
      - name: D
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(1.0);
    assert_eq!(r.active(), ["P", "P.C"], "{:?}", r.trace());
    assert_eq!(steps_at(&r, 1.0), ["timer t0"]);
    r.advance(2.5);
    assert_eq!(r.active(), ["P", "P.C"]);
}

#[test]
fn a_child_self_transition_keeps_the_parents_timer() {
    // the parent is not exited, so its timer runs on from the parent's own entry
    let m = machine(
        "subStates:
  - name: P
    isInitial: true
    transitions:
      - {target: Out, accept: {after: \"2.5 s\"}}
    subStates:
      - name: C
        isInitial: true
        transitions:
          - {target: C, accept: {after: \"1 s\"}}
  - name: Out
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(2.4);
    assert_eq!(r.active(), ["P", "P.C"]);
    r.advance(0.2);
    assert_eq!(r.active(), ["Out"], "the parent's 2.5 s timer was not reset by the child's self-loops");
}

#[test]
fn an_internal_transition_does_not_restart_the_states_timers() {
    let m = machine(
        "variables:
  - {name: pokes, value: \"0\"}
subStates:
  - name: A
    isInitial: true
    transitions:
      - {internal: true, accept: Pkg::Poke, assign: \"pokes := pokes + 1\"}
      - {target: B, accept: {after: \"2 s\"}}
  - name: B
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(1.5);
    r.send("Pkg::Poke", &[]);
    r.advance(0.4);
    assert_eq!(r.active(), ["A"]);
    r.advance(0.2);
    assert_eq!((r.active(), num(&r, "pokes")), (vec!["B".to_string()], "1".into()), "due at 2 s from the first entry");
}

#[test]
fn an_internal_timer_at_the_same_instant_as_another_does_not_cancel_it() {
    // nothing is exited, so a sibling timer due at the same instant still fires
    let m = machine(
        "variables:
  - {name: ticks, value: \"0\"}
subStates:
  - name: A
    isInitial: true
    transitions:
      - {internal: true, accept: {after: \"1 s\"}, assign: \"ticks := ticks + 1\"}
      - {target: B, accept: {after: \"2 s\"}}
  - name: B
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(2.0);
    assert_eq!((r.active(), num(&r, "ticks")), (vec!["B".to_string()], "2".into()));
    assert_eq!(r.next_timer(), None, "leaving A cancelled the re-armed tick");
}

#[test]
fn a_run_to_completion_step_leaves_no_stale_timer_or_signal() {
    let m = machine(
        "subStates:
  - name: A
    isInitial: true
    transitions:
      - {target: A, accept: {after: \"1 s\"}}
      - {target: B, accept: {after: \"1 s\"}}
      - {target: C, accept: {after: \"1 s\"}}
  - name: B
  - name: C
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(1.0);
    assert_eq!(r.active(), ["A"]);
    assert_eq!(r.trace().iter().filter(|s| s.time == 1.0).count(), 1, "{:?}", r.trace());
    assert_eq!(r.next_timer(), Some(2.0));
}

#[test]
fn the_choice_state_workaround_behaves_as_before() {
    // GH #512's workaround: one timer per state, the decision taken by eventless transitions out of a choice state
    let m = machine(
        "variables:
  - {name: n, value: \"0\"}
subStates:
  - name: A
    isInitial: true
    transitions:
      - {target: Choice, accept: {after: \"1 s\"}}
  - name: Choice
    transitions:
      - {target: A, guard: \"n < 2\", assign: \"n := n + 1\"}
      - {target: B, guard: \"n >= 2\"}
  - name: B
",
    );
    let mut r = Run::new(&m, Options::default());
    r.advance(2.5);
    assert_eq!((r.active(), num(&r, "n")), (vec!["A".to_string()], "2".into()));
    r.advance(0.5);
    assert_eq!(r.active(), ["B"], "the third timeout takes the other branch");
    assert_eq!(steps_at(&r, 3.0), ["timer t0", "eventless"]);
}

#[test]
fn a_timer_event_of_an_earlier_activation_is_ignored() {
    // GH #512: <cancel> cannot recall a delayed event already in the external queue, so each entry bumps a
    // generation that the event carries and the transition checks
    let (doc, _) = syscribe_model::sm_scxml::export(&machine(
        "subStates:\n  - name: A\n    isInitial: true\n    transitions:\n      - {target: A, accept: {after: \"1 s\"}}\n      - {target: B, accept: {after: \"1 s\"}, guard: \"true\"}\n  - name: B\n",
    ));
    assert!(doc.contains("<data id=\"gen_t0\" expr=\"0\"/>") && doc.contains("<data id=\"gen_t1\" expr=\"0\"/>"), "{doc}");
    let entry = doc.find("<assign location=\"gen_t1\" expr=\"gen_t1 + 1\"/>").expect("the entry bumps the generation");
    let send = doc.find("<send id=\"timer_t1\" event=\"timer.t1\" delay=\"1000ms\"><param name=\"gen\" expr=\"gen_t1\"/></send>").expect(&doc);
    assert!(entry < send, "bumped before the send: {doc}");
    assert!(doc.contains("<cancel sendid=\"timer_t1\"/>"), "{doc}");
    assert!(doc.contains("event=\"timer.t0\" cond=\"_event.data.gen === gen_t0\" target=\"A\""), "{doc}");
    assert!(doc.contains("event=\"timer.t1\" cond=\"_event.data.gen === gen_t1 &amp;&amp; (true)\" target=\"B\""), "{doc}");
}
