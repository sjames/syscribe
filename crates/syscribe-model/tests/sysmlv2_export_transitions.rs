//! GH #579 (`REQ-TRS-SYSMLV2-114`): `export-sysml` writes the executable state-machine fields of a
//! transition (`accept: {payload, via, as}`, `accept: {after}`/`{when}`, `effect: {send, via,
//! payload}`, `assign:`, `internal: true`) and a `{send, via, payload}` entry/do/exit action in a form
//! the 0.62 parser and ingestion read back to the same fields: the native statement where SysML v2 has
//! one, `@SyscribeStep` in the transition's body for the rest. A feature-parameter placeholder
//! (`{{Feature.param}}`) has no SysML v2 form and stays a `// … not exported (…)` comment.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_yaml::{Mapping, Value};
use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-sysmlv2-transitions-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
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

/// The one rendering difference the read-back keeps (`REQ-TRS-SYSMLV2-068`): a guard written natively
/// comes back in the parser's operator spelling (`and` as `&&`, `or` as `||`), an equal expression.
fn norm(v: &Value) -> Value {
    match v {
        Value::Mapping(m) => {
            let mut out = Mapping::new();
            for (k, x) in m {
                let x = match (k.as_str(), x) {
                    (Some("guard"), Value::String(g)) => Value::String(g.replace(" and ", " && ").replace(" or ", " || ")),
                    _ => norm(x),
                };
                out.insert(k.clone(), x);
            }
            Value::Mapping(out)
        }
        Value::Sequence(s) => Value::Sequence(s.iter().map(norm).collect()),
        other => other.clone(),
    }
}

fn seq(v: &Option<Vec<Value>>) -> Value {
    norm(&Value::Sequence(v.clone().unwrap_or_default()))
}

/// Every transition form of `model_gti`'s machines that has a SysML v2 form, plus the variants they do
/// not use: a `when:` trigger, an `after:` over a variable, a multi-statement `assign:` beside a send,
/// an `exitAction:`, and top-level (sourced) ordinary and internal transitions.
const GRID: &str = r#"---
type: StateDef
name: Grid
variables:
  - {name: vSet, value: "1.0"}
  - {name: island, value: "0"}
  - {name: dv, value: "0 SI::V"}
  - {name: iInj, value: "0 SI::A"}
  - {name: deadline, value: "2 s"}
subStates:
  - name: Live
    isInitial: true
    transitions:
      - {target: Live, accept: {payload: Set, as: m}, guard: "m.v >= 0.5", assign: "vSet := m.v; island := 0", effect: {send: GridSample, via: out, payload: {v: "m.v", f: "m.f"}}}
      - {internal: true, accept: Breaker, assign: "island := 1"}
      - {internal: true, accept: {payload: SampleReq, via: req}, effect: {send: Probe, via: probe, payload: {v: "vSet + dv / (230 SI::V)"}}}
      - {target: Lost, accept: {payload: Probe, via: samples, as: s}, guard: "(vSet - s.v) * (230 SI::V) >= iInj * (0.1 SI::ohm) and s.v > 0.1", assign: "iInj := 0.2 SI::A"}
      - {target: Lost, accept: {after: "100 ms"}}
      - {target: Lost, accept: {after: deadline}, effect: {send: SampleReq, via: req}}
      - {target: Live, accept: {when: "island > 0"}, assign: "island := 0"}
  - name: Lost
    entryAction: {send: GridLost, via: trip}
    exitAction: {send: Rearm, via: trip}
    transitions:
      - {target: Live, accept: {payload: GridSample, via: samples, as: s}, guard: "s.v > 1.2 or s.v < 0.45", effect: {send: Trip, via: out}}
transitions:
  - {source: Lost, target: Live, accept: Start, assign: "island := 0"}
  - {source: Lost, internal: true, accept: Ping, effect: {send: Pong, via: out}}
---
"#;

const SHUT: &str = "---\ntype: StateDef\nname: Shut\nentryAction: {send: Shutdown, via: gridCtl}\nsubStates:\n  - {name: Idle, isInitial: true}\n---\n";

#[test]
fn every_transition_form_exports_with_no_degradation() {
    let els = native(&[("B/Grid.md", GRID), ("B/Shut.md", SHUT)]);
    let out = export_sysml(&els, None).unwrap();
    assert!(!out.text.contains("not exported"), "{}", out.text);
    assert_eq!(out.report.degraded_behaviour, 0, "{}", out.text);
}

#[test]
fn every_transition_form_reads_back_to_the_same_fields() {
    let els = native(&[("B/Grid.md", GRID), ("B/Shut.md", SHUT)]);
    let text = export_sysml(&els, None).unwrap().text;
    let back = reimport(&text);
    let (a, b) = (find(&els, "B::Grid"), find(&back, "Imp::B::Grid"));
    assert_eq!(seq(&b.frontmatter.sub_states), seq(&a.frontmatter.sub_states), "{text}");
    assert_eq!(seq(&b.frontmatter.transitions), seq(&a.frontmatter.transitions), "{text}");
    let (a, b) = (find(&els, "B::Shut"), find(&back, "Imp::B::Shut"));
    assert_eq!(b.frontmatter.entry_action, a.frontmatter.entry_action, "{text}");
}

#[test]
fn accept_as_via_guard_and_a_send_effect_are_native() {
    let els = native(&[("B/Grid.md", GRID)]);
    let text = export_sysml(&els, None).unwrap().text;
    for needle in [
        "accept s : GridSample via samples if s.v > 1.2 or s.v < 0.45 do send new Trip() via 'out' then Live;",
        "accept m : Set if m.v >= 0.5 do action {",
        "send new GridSample(v = m.v, f = m.f) via 'out';",
        "then assign vSet := m.v;",
        "then assign island := 0;",
        "do send new Probe(v = vSet + dv / (230 [SI::V])) via probe then Live",
    ] {
        assert!(text.contains(needle), "missing `{needle}`:\n{text}");
    }
}

#[test]
fn a_quantity_is_bracketed_and_the_authored_text_is_annotated() {
    let els = native(&[("B/Grid.md", GRID)]);
    let text = export_sysml(&els, None).unwrap().text;
    for needle in [
        "if (vSet - s.v) * (230 [SI::V]) >= iInj * (0.1 [SI::ohm]) and s.v > 0.1 do assign iInj := 0.2 [SI::A] then Lost {",
        "guard = '(vSet - s.v) * (230 SI::V) >= iInj * (0.1 SI::ohm) and s.v > 0.1';",
        "'assign' = 'iInj := 0.2 SI::A';",
    ] {
        assert!(text.contains(needle), "missing `{needle}`:\n{text}");
    }
}

#[test]
fn after_and_when_are_time_and_change_triggers_with_the_authored_text() {
    let els = native(&[("B/Grid.md", GRID)]);
    let text = export_sysml(&els, None).unwrap().text;
    for needle in ["accept after 100 [ms] then Lost {", "'after' = '100 ms';", "accept after deadline do send new SampleReq() via req then Lost {", "'after' = 'deadline';", "accept when island > 0 do assign island := 0 then Live {", "'when' = 'island > 0';"] {
        assert!(text.contains(needle), "missing `{needle}`:\n{text}");
    }
    let back = reimport(&text);
    let live = &find(&back, "Imp::B::Grid").frontmatter.sub_states.as_ref().unwrap()[0];
    let accepts: Vec<Value> = live.get("transitions").unwrap().as_sequence().unwrap().iter().filter_map(|t| t.get("accept").cloned()).collect();
    assert!(accepts.contains(&serde_yaml::from_str("{after: 100 ms}").unwrap()), "{accepts:?}");
    assert!(accepts.contains(&serde_yaml::from_str("{after: deadline}").unwrap()), "{accepts:?}");
    assert!(accepts.contains(&serde_yaml::from_str("{when: island > 0}").unwrap()), "{accepts:?}");
}

#[test]
fn an_internal_transition_is_a_self_transition_marked_internal() {
    let els = native(&[("B/Grid.md", GRID)]);
    let text = export_sysml(&els, None).unwrap().text;
    assert!(text.contains("accept Breaker do assign island := 1 then Live {"), "{text}");
    assert!(text.contains("transition first Lost accept Ping do send new Pong() via 'out' then Lost {"), "{text}");
    assert_eq!(text.matches("internal = 'true';").count(), 3, "{text}");
    let back = reimport(&text);
    let g = find(&back, "Imp::B::Grid");
    let top = g.frontmatter.transitions.as_ref().unwrap();
    let ping = top.iter().find(|t| t.get("accept").and_then(Value::as_str) == Some("Ping")).unwrap();
    assert_eq!(ping.get("internal"), Some(&Value::Bool(true)));
    assert!(ping.get("target").is_none(), "{ping:?}");
}

#[test]
fn a_send_entry_or_exit_action_is_a_native_send() {
    let els = native(&[("B/Grid.md", GRID), ("B/Shut.md", SHUT)]);
    let text = export_sysml(&els, None).unwrap().text;
    for needle in ["entry send new GridLost() via trip;", "exit send new Rearm() via trip;", "entry send new Shutdown() via gridCtl;"] {
        assert!(text.contains(needle), "missing `{needle}`:\n{text}");
    }
}

#[test]
fn a_feature_parameter_placeholder_stays_a_comment_with_its_reason() {
    let sm = "---\ntype: StateDef\nname: P\nsubStates:\n  - name: a\n    isInitial: true\n    transitions:\n\
              \x20     - {target: b, accept: {payload: S, as: s}, guard: \"s.v > {{Features::Grid.over}}\"}\n\
              \x20     - {target: b, accept: {after: \"{{Features::Grid.clearMs}} ms\"}}\n\
              \x20     - {target: b, accept: S}\n  - name: b\n---\n";
    let out = export_sysml(&native(&[("B/P.md", sm)]), None).unwrap();
    assert_eq!(out.report.degraded_behaviour, 2, "{}", out.text);
    assert_eq!(out.text.matches("not exported (feature-parameter placeholder").count(), 2, "{}", out.text);
    assert!(out.text.contains("accept S then b;"), "{}", out.text);
    assert!(!out.text.contains("{{"), "no placeholder text in the SysML: {}", out.text);
}

// ── Ingestion of plain SysML v2 (no annotation) ────────────────────────────

fn ingest_state(body: &str) -> RawElement {
    let els = reimport(&format!("package Q {{\n  state def X {{\n{body}\n  }}\n}}\n"));
    els.into_iter().find(|e| e.qualified_name == "Imp::Q::X").unwrap()
}

#[test]
fn plain_sysml_reads_a_named_payload_a_constructed_send_and_a_send_entry() {
    let x = ingest_state(
        "    state a { entry send new Shutdown() via gridCtl; accept cmd : StartCmd do send new Trip(code = 3, t = 2 [s]) via out then b; }\n    state b;\n    then a;",
    );
    let a = &x.frontmatter.sub_states.as_ref().unwrap()[0];
    let want: Value = serde_yaml::from_str("{send: Shutdown, via: gridCtl}").unwrap();
    assert_eq!(a.get("entryAction"), Some(&want));
    let t = &a.get("transitions").unwrap().as_sequence().unwrap()[0];
    let want: Value = serde_yaml::from_str("{payload: StartCmd, as: cmd}").unwrap();
    assert_eq!(t.get("accept"), Some(&want));
    let want: Value = serde_yaml::from_str("{send: Trip, via: out, payload: {code: '3', t: 2 s}}").unwrap();
    assert_eq!(t.get("effect"), Some(&want));
}

#[test]
fn plain_sysml_assign_effects_and_time_triggers_ingest_as_before() {
    // Without the annotation an assignment stays the display-only effect and a time trigger the
    // `{payload: "after …"}` text: a machine read from foreign SysML has no `variables:` for an
    // `assign:` to name, so reading it as one would raise E884 on a model that validated before.
    let x = ingest_state("    state a { accept S do assign x := 1 then b; accept after 5 [s] then b; }\n    state b;\n    then a;");
    let ts = x.frontmatter.sub_states.as_ref().unwrap()[0].get("transitions").unwrap().as_sequence().unwrap().clone();
    let want: Value = serde_yaml::from_str("{name: 'x := 1'}").unwrap();
    assert_eq!(ts[0].get("effect"), Some(&want));
    assert!(ts[0].get("assign").is_none());
    let want: Value = serde_yaml::from_str("{payload: 'after 5 [s]'}").unwrap();
    assert_eq!(ts[1].get("accept"), Some(&want));
}

// ── model_gti ──────────────────────────────────────────────────────────────

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// A transition that names a feature parameter, which the export leaves as a comment.
fn has_placeholder(v: &Value) -> bool {
    serde_yaml::to_string(v).is_ok_and(|s| s.contains("{{"))
}

fn without_placeholders(v: &Value) -> Value {
    match v {
        Value::Mapping(m) => {
            let mut out = Mapping::new();
            for (k, x) in m {
                let x = match (k.as_str(), x) {
                    (Some("transitions"), Value::Sequence(ts)) => Value::Sequence(ts.iter().filter(|t| !has_placeholder(t)).map(without_placeholders).collect()),
                    _ => without_placeholders(x),
                };
                if !matches!(&x, Value::Sequence(s) if s.is_empty() && k.as_str() == Some("transitions")) {
                    out.insert(k.clone(), x);
                }
            }
            Value::Mapping(out)
        }
        Value::Sequence(s) => Value::Sequence(s.iter().map(without_placeholders).collect()),
        other => other.clone(),
    }
}

#[test]
fn model_gti_state_machines_read_back_to_the_same_fields() {
    let els = walk_model(&repo_root().join("model_gti")).unwrap();
    let out = export_sysml(&els, None).unwrap();
    let back = reimport(&out.text);
    let machines: Vec<&RawElement> = els.iter().filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::StateDef))).collect();
    assert!(machines.len() >= 10, "model_gti's machines (saw {})", machines.len());
    for m in machines {
        let b = find(&back, &format!("Imp::{}", m.qualified_name));
        for (what, x, y) in [
            ("subStates", &m.frontmatter.sub_states, &b.frontmatter.sub_states),
            ("transitions", &m.frontmatter.transitions, &b.frontmatter.transitions),
        ] {
            assert_eq!(seq(y), without_placeholders(&seq(x)), "{} {what}", m.qualified_name);
        }
        assert_eq!(b.frontmatter.entry_action, m.frontmatter.entry_action, "{}", m.qualified_name);
    }
}
