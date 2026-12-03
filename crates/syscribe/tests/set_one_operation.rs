//! TC-TRS-SETGEN-003 / GH #542 — `set` changes one field per call and refuses a call that
//! carries a second operation, writing nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn model() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let r = std::env::temp_dir().join(format!("syscribe-setone-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let w = |rel: &str, c: &str| {
        let p = r.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    w("REQ-HTR-001.md", "---\nid: REQ-HTR-001\ntype: Requirement\nname: Heat\nstatus: draft\n---\n\nThe heater shall heat.\n");
    w("REQ-HTR-002.md", "---\nid: REQ-HTR-002\ntype: Requirement\nname: Cool\nstatus: draft\n---\n\nThe heater shall cool.\n");
    w("PI-HTR-001.md", "---\ntype: PlanningItem\nid: PI-HTR-001\nname: Build it\nstatus: todo\nachieves: [REQ-HTR-001]\n---\n\nWork.\n");
    r
}

fn run(root: &Path, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join("PI-HTR-001.md")).unwrap()
}

#[test]
fn a_second_operation_after_a_scalar_is_refused_and_nothing_is_written() {
    let r = model();
    let before = read(&r);
    let (o, c) = run(&r, &["set", "PI-HTR-001", "status=in_progress", "evidence.add", "ref=REQ-HTR-001"]);
    assert_eq!(c, 1, "{o}");
    assert!(o.contains("evidence.add") && o.contains("one field per call"), "{o}");
    assert_eq!(before, read(&r));
    let (o, c) = run(&r, &["set", "PI-HTR-001", "name=Renamed", "status=done"]);
    assert!(c == 1 && o.contains("status=done"), "{o}");
    assert_eq!(before, read(&r));
}

#[test]
fn a_second_value_after_a_list_operation_is_refused() {
    let r = model();
    let before = read(&r);
    let (o, c) = run(&r, &["set", "PI-HTR-001", "achieves.add", "REQ-HTR-002", "REQ-HTR-001"]);
    assert!(c == 1 && o.contains("REQ-HTR-001") && o.contains("one field per call"), "{o}");
    let (o, c) = run(&r, &["set", "PI-HTR-001", "tags.add", "a", "b"]);
    assert!(c == 1 && o.contains("'b'"), "{o}");
    assert_eq!(before, read(&r));
}

#[test]
fn attribution_flags_and_dry_run_stay_accepted_with_one_operation() {
    let r = model();
    let before = read(&r);
    let (o, c) = run(&r, &["set", "PI-HTR-001", "status=in_progress", "--dry-run", "--json", "--by", "agent-x", "--reason", "start"]);
    assert_eq!(c, 0, "{o}");
    assert_eq!(before, read(&r));
}

#[test]
fn a_single_operation_still_applies() {
    let r = model();
    let (o, c) = run(&r, &["set", "PI-HTR-001", "status=in_progress"]);
    assert_eq!(c, 0, "{o}");
    assert!(read(&r).contains("status: in_progress"));
    let (o, c) = run(&r, &["set", "PI-HTR-001", "achieves.add", "REQ-HTR-002"]);
    assert_eq!(c, 0, "{o}");
    assert!(read(&r).contains("REQ-HTR-002"));
}
