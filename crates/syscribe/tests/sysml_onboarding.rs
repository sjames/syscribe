//! TC-TRS-SYSMLV2-119 (GH #646, `REQ-TRS-SYSMLV2-119`): a new project can start with its design in SysML v2
//! text (`init --sysml`), and the agent guide of a model with a SysML submodel says how to work in it.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

fn dir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let d = std::env::temp_dir().join(format!("syscribe-sysml-onb-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(cwd: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(cwd).args(args).output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn init_sysml_creates_a_submodel_that_validates() {
    let d = dir();
    let o = run(&d, &["init", "proj", "--sysml"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    let out = text(&o);
    let index = std::fs::read_to_string(d.join("proj/model/Design/_index.md")).unwrap();
    assert!(index.contains("type: Package") && index.contains("sysmlSubmodel: true"), "{index}");
    let sysml = std::fs::read_to_string(d.join("proj/model/Design/design.sysml")).unwrap();
    assert!(sysml.contains("part def System"), "{sysml}");
    // What was created is listed, and the next steps name the file and the help topic.
    assert!(out.contains("proj/model/Design/design.sysml") && out.contains("syscribe help sysml"), "{out}");
    // It validates: no error, and only the two warnings the first step announces.
    let v = run(&d, &["-m", "proj/model", "validate"]);
    assert_eq!(v.status.code(), Some(0), "{}", text(&v));
    let mut codes: Vec<String> = text(&v).lines().filter(|l| l.starts_with("| W") || l.starts_with("| E")).map(|l| l[2..6].to_string()).collect();
    codes.sort();
    assert_eq!(codes, ["W007", "W104"], "{}", text(&v));
    assert!(out.contains("W104 and W007"), "{out}");
    let shown = run(&d, &["-m", "proj/model", "show", "Design::System"]);
    assert_eq!(shown.status.code(), Some(0), "{}", text(&shown));
}

#[test]
fn the_package_is_named_previewed_and_checked() {
    let d = dir();
    let o = run(&d, &["init", "p", "--sysml-package", "Architecture"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(d.join("p/model/Architecture/architecture.sysml").is_file());
    // A dry run writes nothing.
    let o = run(&d, &["init", "q", "--sysml", "--dry-run"]);
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    assert!(text(&o).contains("q/model/Design/design.sysml") && !d.join("q").exists(), "{}", text(&o));
    // A name that is no basic name is refused before anything is written.
    let o = run(&d, &["init", "r", "--sysml-package", "9-bad"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o).contains("a package name is letters, digits and '_'") && !d.join("r").exists(), "{}", text(&o));
    // Without the option nothing of it is created, and the next steps say it exists.
    let o = run(&d, &["init", "plain"]);
    assert!(!d.join("plain/model/Design").exists());
    assert!(text(&o).contains("init --sysml"), "{}", text(&o));
}

#[test]
fn the_agent_guide_describes_a_sysml_submodel() {
    let d = dir();
    assert_eq!(run(&d, &["init", "proj", "--sysml", "--harness", "claude-code"]).status.code(), Some(0));
    let claude = std::fs::read_to_string(d.join("proj/CLAUDE.md")).unwrap();
    let rule = claude.lines().find(|l| l.contains("SysML v2 text")).unwrap_or_else(|| panic!("a SysML rule in:\n{claude}"));
    for needle in ["`Design`", "sysmlSubmodel: true", ".sysml", "never a `.md` file", "satisfy 'REQ-X';", "@SyscribeFeature { featureId = '<feature>'; }", "validate", "W541", "W543", "syscribe help sysml"] {
        assert!(rule.contains(needle), "{needle} in: {rule}");
    }
    // The JSON guide carries the same rule.
    let j: serde_json::Value = serde_json::from_slice(&run(&d, &["-m", "proj/model", "agent-guide", "--format", "json"]).stdout).unwrap();
    assert!(j["rules"].as_array().unwrap().iter().any(|r| r.as_str().unwrap().contains("SysML v2 text")), "{j}");
    // A model without a submodel says nothing about it.
    assert_eq!(run(&d, &["init", "plain"]).status.code(), Some(0));
    let plain = text(&run(&d, &["-m", "plain/model", "agent-guide"]));
    assert!(!plain.contains("SysML v2 text") && plain.contains("Safe mutation"), "{plain}");
    // What the rule says is true: an element of the submodel has no file of its own to write.
    let set = run(&d, &["-m", "proj/model", "set", "Design::System", "domain=software"]);
    assert_eq!(set.status.code(), Some(1));
    assert!(text(&set).contains("design.sysml"), "{}", text(&set));
}
