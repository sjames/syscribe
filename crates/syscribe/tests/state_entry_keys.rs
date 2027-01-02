//! TC-TRS-SCHEMA-004 (GH #642): `W047` for an unrecognised key inside a `subStates:` or `transitions:` entry, at the
//! command line.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(model: &Path, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), o.status.code().unwrap_or(-1))
}

/// The model of GH #642: a timer transition gated by a feature the Configuration does not select.
fn model(tag: &str, door: &str) -> PathBuf {
    let m = std::env::temp_dir().join(format!("syscribe-statekeys-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&m);
    std::fs::create_dir_all(m.join("Features")).unwrap();
    std::fs::write(m.join("_index.md"), "---\ntype: Package\nname: Demo\n---\n").unwrap();
    std::fs::write(m.join("Features/_index.md"), "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - name: AutoClose\n---\n").unwrap();
    std::fs::write(
        m.join("CONF-BASIC-001.md"),
        "---\ntype: Configuration\nid: CONF-BASIC-001\nname: Basic\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::AutoClose: false\n---\n",
    )
    .unwrap();
    std::fs::write(m.join("Door.md"), door).unwrap();
    m
}

const GATED: &str = "---
type: StateDef
name: Door
testExempt: fixture
subStates:
  - name: open
    isInitial: true
    transitions:
      - {target: closed, accept: Button}
      - {target: closed, accept: {after: 5 min}, appliesWhen: Features::AutoClose}
  - name: closed
    transitions:
      - {target: open, accept: Button}
---
";

fn w047(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("| W047 ")).collect()
}

#[test]
fn applies_when_on_a_transition_is_reported_by_validate_and_under_a_configuration() {
    let m = model("gated", GATED);
    for args in [&["validate"][..], &["validate", "--config", "CONF-BASIC-001"][..]] {
        let (out, code) = run(&m, args);
        let hits = w047(&out);
        assert_eq!(hits.len(), 1, "{args:?}: {out}");
        assert!(hits[0].contains("'appliesWhen'") && hits[0].contains("open → closed (transitions[1] of sub-state 'open')"), "{}", hits[0]);
        assert!(hits[0].contains("stays in every product") && hits[0].contains("StateDef of its own"), "{}", hits[0]);
        assert_eq!(code, 0, "a warning: {out}");
    }
    assert_eq!(run(&m, &["validate", "--deny", "W047"]).1, 2, "the warning gates a build");
    let _ = std::fs::remove_dir_all(&m);
}

#[test]
fn a_machine_that_uses_only_recognised_keys_raises_nothing() {
    let m = model("clean", &GATED.replace(", appliesWhen: Features::AutoClose", ""));
    let (out, code) = run(&m, &["validate"]);
    assert!(w047(&out).is_empty(), "{out}");
    assert_eq!(code, 0);
    let _ = std::fs::remove_dir_all(&m);
}

/// The catalogue entry an agent reads (`explain W047`) names the new case and the workaround.
#[test]
fn explain_names_the_state_machine_case() {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["explain", "W047"]).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    assert!(text.contains("transitions:") && text.contains("appliesWhen") && text.contains("REQ-TRS-SCHEMA-004"), "{text}");
}
