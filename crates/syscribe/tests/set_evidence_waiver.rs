//! TC-TRS-PIEV-002 (GH #593, `REQ-TRS-PLANITEM-010`): an evidence entry with a `rationale:` is a waiver, and
//! every place that adds or judges evidence says so — `set evidence.add … rationale=` reports a waived entry,
//! and the refusal of `status=done` (and `E719`) names the waived entries instead of saying there are none.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn model(policy: bool) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let m = std::env::temp_dir().join(format!("syscribe-evwaiver-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let w = |rel: &str, c: &str| {
        let p = m.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    if policy {
        w(".syscribe.toml", "[agents]\nrequire_before_done = [\"evidence\"]\n");
    }
    w("REQ-EW-001.md", "---\nid: REQ-EW-001\ntype: Requirement\nname: \"Waiver requirement\"\nstatus: draft\nreqDomain: software\nreqClass: system\n---\n\nThe system shall wait.\n");
    w("PI-EW-001.md", "---\nid: PI-EW-001\ntype: PlanningItem\nname: \"Do the work\"\nstatus: todo\nachieves: [REQ-EW-001]\n---\n\nWork.\n");
    m
}

fn run(root: &Path, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

#[test]
fn evidence_add_with_a_rationale_says_the_entry_is_waived() {
    let m = model(false);
    let (out, code) = run(&m, &["set", "PI-EW-001", "evidence.add", "ref=REQ-EW-001", "rationale=reviewed offline", "--as-human"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("waived"), "the waiver is reported: {out}");
    assert!(out.contains("does not count"), "and that it is no proof of done: {out}");
    // Without a rationale the entry is plain evidence and nothing is said about waivers.
    let (out, code) = run(&m, &["set", "PI-EW-001", "evidence.add", "path=REQ-EW-001.md", "--as-human"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("waived"), "{out}");
}

#[test]
fn done_with_only_waived_evidence_names_the_waived_entries() {
    let m = model(true);
    let (out, code) = run(&m, &["set", "PI-EW-001", "evidence.add", "ref=REQ-EW-001", "rationale=x", "--as-human"]);
    assert_eq!(code, 0, "{out}");
    let (out, code) = run(&m, &["set", "PI-EW-001", "status=done", "--by", "agent-x"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("require_before_done") && out.contains("waived") && out.contains("ref: REQ-EW-001"), "names the waived entry: {out}");
    assert!(!out.contains("has none"), "it does not claim there is no evidence: {out}");

    // `validate` says the same (E719).
    let (out, code) = run(&m, &["set", "PI-EW-001", "status=done", "--as-human"]);
    assert_eq!(code, 0, "{out}");
    let (out, _) = run(&m, &["validate"]);
    let e719 = out.lines().find(|l| l.contains("E719")).unwrap_or_default().to_string();
    assert!(e719.contains("waived") && e719.contains("REQ-EW-001"), "{out}");
}
