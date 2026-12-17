//! GH #572 (`REQ-TRS-SYSMLV2-109`): `export-sysml` writes an operation call (`operation:` with its
//! arguments on a `SendAction`/`PerformAction`), an `AcceptAction`'s `after:`, a `LoopAction` with no
//! `loopKind` (and `isParallel:`) and a call's `timeout:` in a form the 0.62 parser and ingestion read
//! back to the same fields — the native statement where SysML v2 has one, `@SyscribeStep` for the
//! fields it has none for.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_yaml::Value;
use syscribe_model::element::RawElement;
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-sysmlv2-calls-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn native(files: &[(&str, &str)]) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "B/_index.md", "---\ntype: Package\nname: B\n---\n");
    for (p, c) in files {
        write(&r, p, c);
    }
    walk_model(&r).unwrap()
}

fn reimport(text: &str) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "Imp/_index.md", "---\ntype: Package\nname: Imp\nsysmlSubmodel: true\n---\n");
    write(&r, "Imp/out.sysml", text);
    let els = walk_model(&r).unwrap();
    let bad: Vec<_> = els.iter().flat_map(|e| e.derive_findings.iter()).filter(|(c, _, _)| c == "W541").collect();
    assert!(bad.is_empty(), "parse-back failed: {bad:?}\n{text}");
    els
}

fn find<'a>(els: &'a [RawElement], q: &str) -> &'a RawElement {
    els.iter().find(|e| e.qualified_name == q).unwrap_or_else(|| panic!("no {q}"))
}

/// The authored entries with the one default ingestion spells out: a `LoopAction` with no
/// `loopKind` is a `while` loop (`loop` when it has no condition either), `isParallel: false`
/// is the absent default, and a YAML number `value: 7` is the expression text `"7"`.
fn with_defaults(v: &Value) -> Value {
    match v {
        Value::Mapping(m) => {
            let mut out = serde_yaml::Mapping::new();
            for (k, x) in m {
                if k.as_str() == Some("isParallel") && x == &Value::Bool(false) {
                    continue;
                }
                if let (Some("value"), Value::Number(n)) = (k.as_str(), x) {
                    out.insert(k.clone(), Value::String(n.to_string()));
                    continue;
                }
                out.insert(k.clone(), with_defaults(x));
            }
            if m.get("kind").and_then(Value::as_str) == Some("LoopAction") && m.get("loopKind").is_none() {
                let k = if m.get("condition").is_some() { "while" } else { "loop" };
                out.insert(Value::String("loopKind".into()), Value::String(k.into()));
            }
            Value::Mapping(out)
        }
        Value::Sequence(s) => Value::Sequence(s.iter().map(with_defaults).collect()),
        other => other.clone(),
    }
}

fn subs(e: &RawElement) -> Value {
    Value::Sequence(e.frontmatter.sub_actions.clone().unwrap_or_default())
}

/// The GH #365 worked example (`model_gti`'s `Behavior::ReportFault`), widened with the forms it
/// does not use: a payload-less `after:`, a call's `timeout:`, `to:` on a perform, a quantity
/// argument, a loop with no `loopKind`, a parallel loop and one with no condition.
const REPORT_FAULT: &str = r#"---
type: ActionDef
name: ReportFault
subActions:
  - name: logFault
    kind: SendAction
    operation: Ifc::EventLog::record
    parameters:
      - {name: code, value: "7"}
  - {name: confirm, kind: PerformAction, operation: Ifc::EventLog::lastCode}
  - name: latch
    kind: PerformAction
    operation: Sys::Supervisor::enterFault
    to: Sys::Supervisor
    timeout: "50 ms"
    parameters:
      - {name: reason, value: 7}
      - {name: hold, value: "2 s"}
  - {name: notify, kind: SendAction, operation: Ifc::EventLog::record, to: Sys::Logger, timeout: "1 s", parameters: [{name: code, value: "9"}]}
  - {name: openRelays, kind: SendAction, payload: Ifc::Trip, to: Sys::Protection}
  - name: awaitRearm
    kind: AcceptAction
    payload: Ifc::Rearm
    via: Sys::Comms
    after: "2 s"
  - {name: settle, kind: AcceptAction, after: "500 ms"}
  - name: decide
    kind: IfAction
    condition: "retries == 0"
    then:
      - {name: restart, kind: SendAction, payload: Ifc::Enable, to: Sys::Grid}
    else:
      - {name: report, kind: SendAction, payload: Ifc::GridLost, to: Sys::Comms}
  - name: flush
    kind: LoopAction
    loopKind: while
    condition: "retries < 3"
    body:
      - {name: drainLog, kind: PerformAction, operation: Ifc::EventLog::drain}
      - name: giveUp
        kind: IfAction
        condition: "retries > 1"
        then:
          - {name: alarm, kind: SendAction, payload: Ifc::Shutdown, to: Sys::Comms}
          - {name: stop, kind: TerminateAction}
  - name: poll
    kind: LoopAction
    condition: "pending > 0"
    body:
      - {name: drainMore, kind: PerformAction, operation: Ifc::EventLog::drain}
  - name: fanOut
    kind: LoopAction
    isParallel: true
    condition: "n < 4"
    body:
      - {name: ping, kind: SendAction, payload: Ifc::Ping, to: Sys::Comms}
  - name: spin
    kind: LoopAction
    body:
      - {name: idle, kind: PerformAction, typedBy: Idle}
---
"#;

fn round_trip() -> (String, RawElement, RawElement) {
    let els = native(&[("B/ReportFault.md", REPORT_FAULT)]);
    let out = export_sysml(&els, None).unwrap();
    let back = reimport(&out.text);
    (out.text.clone(), find(&els, "B::ReportFault").clone(), find(&back, "Imp::B::ReportFault").clone())
}

#[test]
fn every_construct_exports_with_no_degradation() {
    let els = native(&[("B/ReportFault.md", REPORT_FAULT)]);
    let out = export_sysml(&els, None).unwrap();
    assert_eq!(out.report.degraded_behaviour, 0, "{}", out.text);
    assert!(!out.text.contains("not exported"), "{}", out.text);
}

#[test]
fn every_construct_reads_back_to_the_same_fields() {
    let (text, orig, back) = round_trip();
    assert_eq!(subs(&back), with_defaults(&subs(&orig)), "\n{text}");
}

#[test]
fn an_operation_call_is_a_typed_action_with_its_arguments() {
    let (text, _, back) = round_trip();
    for needle in [
        "action latch : Sys::Supervisor::enterFault {",
        "in reason = 7;",
        "in hold = 2 [s];",
        "operation = 'Sys::Supervisor::enterFault';",
        "send logFault : Ifc::EventLog::record {",
        "in code = 7;",
        "send notify : Ifc::EventLog::record to Sys::Logger {",
    ] {
        assert!(text.contains(needle), "missing `{needle}` in\n{text}");
    }
    let latch = back.frontmatter.sub_actions.as_ref().unwrap().iter().find(|v| v["name"] == "latch").unwrap();
    assert_eq!(latch["operation"], "Sys::Supervisor::enterFault");
    assert!(latch.get("typedBy").is_none(), "the typing restates the operation: {latch:?}");
    assert_eq!(latch["parameters"][1]["value"], "2 s");
}

#[test]
fn after_is_a_time_trigger_or_an_annotation_beside_a_payload() {
    let (text, _, back) = round_trip();
    assert!(text.contains("action settle accept after 500 [ms] {"), "{text}");
    assert!(text.contains("accept awaitRearm : Ifc::Rearm via Sys::Comms {"), "{text}");
    // `after` is a reserved word, so the annotation key is a quoted name.
    assert!(text.contains("'after' = '2 s';"), "{text}");
    let settle = back.frontmatter.sub_actions.as_ref().unwrap().iter().find(|v| v["name"] == "settle").unwrap();
    assert_eq!(settle["after"], "500 ms");
    assert!(settle.get("trigger").is_none(), "{settle:?}");
}

#[test]
fn a_loop_with_no_loop_kind_is_a_while_loop_and_keeps_is_parallel() {
    let (text, _, back) = round_trip();
    assert!(text.contains("action poll {") || text.contains("while pending > 0 {"), "{text}");
    assert!(text.contains("isParallel = 'true';"), "{text}");
    let get = |n: &str| back.frontmatter.sub_actions.as_ref().unwrap().iter().find(|v| v["name"] == n).unwrap().clone();
    assert_eq!(get("poll")["loopKind"], "while");
    assert_eq!(get("poll")["condition"], "pending > 0");
    assert_eq!(get("fanOut")["isParallel"], Value::Bool(true));
    assert_eq!(get("fanOut")["condition"], "n < 4");
    assert_eq!(get("spin")["loopKind"], "loop");
}

#[test]
fn a_call_timeout_survives_the_round_trip() {
    let (text, _, back) = round_trip();
    assert!(text.contains("timeout = '50 ms';") && text.contains("timeout = '1 s';"), "{text}");
    let get = |n: &str| back.frontmatter.sub_actions.as_ref().unwrap().iter().find(|v| v["name"] == n).unwrap().clone();
    assert_eq!(get("latch")["timeout"], "50 ms");
    assert_eq!(get("notify")["timeout"], "1 s");
    assert_eq!(get("latch")["to"], "Sys::Supervisor");
}
