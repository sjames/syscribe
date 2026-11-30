//! TC-TRS-SETGEN-002 / GH #537 — `set` adds to and removes from a TestPlan's `configurations:`,
//! `testCases:` and `runsOn:`, checking that the entry names an element of the right type.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn model() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let r = std::env::temp_dir().join(format!("syscribe-setlist-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let w = |rel: &str, c: &str| {
        let p = r.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    w("REQ-HTR-001.md", "---\nid: REQ-HTR-001\ntype: Requirement\nname: Heat\nstatus: draft\n---\n\nThe heater shall heat.\n");
    w("TC-HTR-001.md", "---\nid: TC-HTR-001\ntype: TestCase\nname: Heats\nstatus: draft\ntestLevel: L4\nverifies: [REQ-HTR-001]\n---\n\nTest.\n");
    w("TC-HTR-002.md", "---\nid: TC-HTR-002\ntype: TestCase\nname: Heats more\nstatus: draft\ntestLevel: L4\nverifies: [REQ-HTR-001]\n---\n\nTest.\n");
    w("Features.md", "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - name: Heater\n    mandatory: true\n---\n");
    w("CONF-HTR-001.md", "---\ntype: Configuration\nid: CONF-HTR-001\nname: Hot\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Heater: true\n---\n");
    w("Rig.md", "---\ntype: TestEnvironment\nname: Rig\nstatus: active\n---\n\nA rig.\n");
    w("TP-HTR-001.md", "---\ntype: TestPlan\nid: TP-HTR-001\nname: Plan  # keep me\nstatus: draft\ntestCases: [TC-HTR-001]\n---\n\nPlan.\n");
    r
}

fn run(root: &Path, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join("TP-HTR-001.md")).unwrap()
}

#[test]
fn configurations_test_cases_and_runs_on_take_entries_of_their_type() {
    let r = model();
    for (op, v) in [("configurations.add", "CONF-HTR-001"), ("testCases.add", "TC-HTR-002"), ("runsOn.add", "Rig")] {
        let (o, c) = run(&r, &["set", "TP-HTR-001", op, v]);
        assert_eq!(c, 0, "{op}: {o}");
    }
    let t = read(&r);
    assert!(t.contains("configurations:\n  - CONF-HTR-001\n"), "{t}");
    assert!(t.contains("testCases:\n  - TC-HTR-001\n  - TC-HTR-002\n"), "{t}");
    assert!(t.contains("runsOn:\n  - Rig\n") && t.contains("name: Plan  # keep me"), "{t}");
    // A second add is a no-op.
    let (o, c) = run(&r, &["set", "TP-HTR-001", "configurations.add", "CONF-HTR-001"]);
    assert!(c == 0 && o.contains("nothing to do"), "{o}");
}

#[test]
fn an_entry_of_the_wrong_type_or_on_the_wrong_element_is_refused() {
    let r = model();
    let before = read(&r);
    let (o, c) = run(&r, &["set", "TP-HTR-001", "configurations.add", "REQ-HTR-001"]);
    assert!(c == 1 && o.contains("'REQ-HTR-001' is a Requirement, not a Configuration"), "{o}");
    let (o, c) = run(&r, &["set", "TP-HTR-001", "configurations.add", "CONF-NOPE-001"]);
    assert!(c == 1 && o.contains("does not resolve"), "{o}");
    let (o, c) = run(&r, &["set", "TP-HTR-001", "testCases.add", "CONF-HTR-001"]);
    assert!(c == 1 && o.contains("not a TestCase"), "{o}");
    let (o, c) = run(&r, &["set", "TC-HTR-001", "configurations.add", "CONF-HTR-001"]);
    assert!(c == 1 && o.contains("`configurations` is a field of TestPlan"), "{o}");
    assert_eq!(before, read(&r));
}

#[test]
fn remove_takes_an_entry_out_and_an_absent_one_is_a_no_op() {
    let r = model();
    run(&r, &["set", "TP-HTR-001", "testCases.add", "TC-HTR-002"]);
    let (o, c) = run(&r, &["set", "TP-HTR-001", "testCases.remove", "TC-HTR-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(read(&r).contains("testCases:\n  - TC-HTR-002\n"), "{}", read(&r));
    let (o, c) = run(&r, &["set", "TP-HTR-001", "testCases.remove", "TC-HTR-001"]);
    assert!(c == 0 && o.contains("nothing to do"), "{o}");
    run(&r, &["set", "TP-HTR-001", "configurations.add", "CONF-HTR-001"]);
    let (o, c) = run(&r, &["set", "TP-HTR-001", "configurations.remove", "CONF-HTR-001"]);
    assert_eq!(c, 0, "{o}");
    assert!(read(&r).contains("configurations: []\n"), "{}", read(&r));
    // `.remove` works on the older list fields too.
    let (o, c) = run(&r, &["set", "TC-HTR-002", "tags.add", "x"]);
    assert_eq!(c, 0, "{o}");
    let (o, c) = run(&r, &["set", "TC-HTR-002", "tags.remove", "x"]);
    assert_eq!(c, 0, "{o}");
}

#[test]
fn commit_records_the_actor_and_reason() {
    let r = model();
    let git = |args: &[&str]| Command::new("git").current_dir(&r).args(args).output().unwrap();
    git(&["init", "-q"]);
    // CI has no global identity: the commit `set --commit` makes needs a committer.
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "t"]);
    git(&["config", "commit.gpgsign", "false"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "init"]);
    let (o, c) = run(&r, &["set", "TP-HTR-001", "configurations.add", "CONF-HTR-001", "--by", "agent-x", "--reason", "start confirmation", "--commit"]);
    assert_eq!(c, 0, "{o}");
    let log = String::from_utf8_lossy(&git(&["log", "-1", "--format=%an%n%B"]).stdout).into_owned();
    assert!(log.starts_with("agent-x\n") && log.contains("Syscribe-Actor: agent-x") && log.contains("Syscribe-Reason: start confirmation"), "{log}");
}
