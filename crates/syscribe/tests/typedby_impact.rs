//! TC-TRS-NAV-002 (GH #605, REQ-TRS-NAV-002): a `typedBy:` reference — element-level or on an inline
//! `features:` entry — is an `impact` edge (upstream `typedBy`, downstream `typedUsages`, `--kinds
//! typedBy`), shared by `impact --files` and `check-staged`, and `follow typedBy`/`typedUsages` walk it.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn write(root: &Path, rel: &str, c: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, c).unwrap();
}

fn fresh(tag: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-tbimp-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// A definition typed three ways: element-level (fully qualified), element-level relative to the
/// enclosing package, and by an inline `features:` entry.
fn populate(model: &Path) {
    write(model, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(model, "Lib/_index.md", "---\ntype: Package\nname: Lib\n---\n");
    write(model, "Lib/MotorDef.md", "---\ntype: PartDef\nname: MotorDef\n---\nA motor.\n");
    write(model, "Lib/Pump.md", "---\ntype: Part\nname: Pump\ntypedBy: MotorDef\n---\nA pump motor.\n");
    write(model, "Sys/_index.md", "---\ntype: Package\nname: Sys\n---\n");
    write(model, "Sys/Motor.md", "---\ntype: Part\nname: Motor\ntypedBy: Lib::MotorDef\n---\nThe motor.\n");
    write(model, "Sys/Vehicle.md", "---\ntype: PartDef\nname: Vehicle\nfeatures:\n  - name: drive\n    typedBy: Lib::MotorDef\n---\nA vehicle.\n");
}

fn model() -> PathBuf {
    let m = fresh("m").join("model");
    populate(&m);
    m
}

fn run(root: &Path, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn json_of(root: &Path, args: &[&str]) -> Value {
    let (out, _) = run(root, args);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn reached(v: &Value) -> Vec<(String, String)> {
    let mut r: Vec<(String, String)> =
        v["nodes"].as_array().unwrap().iter().map(|n| (n["qname"].as_str().unwrap().to_string(), n["via"].as_str().unwrap().to_string())).collect();
    r.sort();
    r
}

#[test]
fn typedby_model_validates_clean() {
    let m = model();
    let (out, code) = run(&m, &["validate"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn impact_walks_element_level_and_inline_typed_by() {
    let m = model();
    let v = json_of(&m, &["impact", "Lib::MotorDef", "--format", "json"]);
    assert_eq!(
        reached(&v),
        [("Lib::Pump".to_string(), "typedUsages".to_string()), ("Sys::Motor".into(), "typedUsages".into()), ("Sys::Vehicle".into(), "typedUsages".into())],
        "{v}"
    );
    // --kinds typedBy selects these edges; another kind leaves them out.
    let v = json_of(&m, &["impact", "Lib::MotorDef", "--kinds", "typedBy", "--format", "json"]);
    assert_eq!(reached(&v).len(), 3, "{v}");
    let v = json_of(&m, &["impact", "Lib::MotorDef", "--kinds", "supertype", "--format", "json"]);
    assert!(v["nodes"].as_array().unwrap().is_empty(), "{v}");
    // Upstream: the inline entry's type, and a relative element-level typedBy resolved in scope.
    let v = json_of(&m, &["impact", "Sys::Vehicle", "--direction", "upstream", "--kinds", "typedBy", "--format", "json"]);
    assert_eq!(reached(&v), [("Lib::MotorDef".to_string(), "typedBy".to_string())], "{v}");
    let v = json_of(&m, &["impact", "Lib::Pump", "--direction", "upstream", "--format", "json"]);
    assert_eq!(reached(&v), [("Lib::MotorDef".to_string(), "typedBy".to_string())], "{v}");
    // The text tree names the edge too.
    let (text, _) = run(&m, &["impact", "Lib::MotorDef"]);
    assert!(text.contains("Sys::Vehicle [PartDef] via typedUsages"), "{text}");
}

#[test]
fn follow_walks_typed_by_and_typed_usages() {
    let m = model();
    let f = json_of(&m, &["follow", "Lib::MotorDef", "typedUsages", "--format", "json"]);
    let mut from: Vec<&str> = f["results"].as_array().unwrap().iter().map(|r| r["qname"].as_str().unwrap()).collect();
    from.sort();
    assert_eq!(from, ["Lib::Pump", "Sys::Motor", "Sys::Vehicle"], "{f}");
    let f = json_of(&m, &["follow", "Sys::Vehicle", "typedBy", "--format", "json"]);
    let to: Vec<&str> = f["results"].as_array().unwrap().iter().map(|r| r["qname"].as_str().unwrap()).collect();
    assert_eq!(to, ["Lib::MotorDef"], "{f}");
    let f = json_of(&m, &["follow", "Lib::MotorDef", "typedBy", "--reverse", "--format", "json"]);
    assert_eq!(f["results"].as_array().unwrap().len(), 3, "{f}");
}

#[test]
fn typed_usages_is_a_reserved_link_name() {
    let m = model();
    write(&m, ".syscribe.toml", "[linkTypes.drives]\ninverse = \"typedUsages\"\n");
    let (out, _) = run(&m, &["validate"]);
    assert!(out.contains("W630") && out.contains("typedUsages"), "{out}");
}

struct Repo {
    root: PathBuf,
}
impl Repo {
    fn new() -> Repo {
        let r = Repo { root: fresh("git") };
        for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@example.com"], &["config", "user.name", "T"], &["config", "commit.gpgsign", "false"]] {
            r.git(args);
        }
        populate(&r.root.join("model"));
        r.git(&["add", "-A"]);
        r.git(&["commit", "-q", "-m", "base"]);
        r
    }
    fn git(&self, args: &[&str]) {
        let o = Command::new("git").arg("-C").arg(&self.root).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&self.root).arg("-m").arg(self.root.join("model")).args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), o.status.code().unwrap_or(-1))
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn impact_files_and_check_staged_share_typed_by() {
    let r = Repo::new();
    let (out, code) = r.run(&["impact", "--files", "model/Lib/MotorDef.md", "--direction", "downstream", "--format", "json"]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let hit: Vec<(&str, &str)> =
        v["report"]["affected"].as_array().unwrap().iter().map(|a| (a["qualifiedName"].as_str().unwrap(), a["via"].as_str().unwrap())).collect();
    for q in ["Lib::Pump", "Sys::Motor", "Sys::Vehicle"] {
        assert!(hit.contains(&(q, "typedUsages")), "{q} not in {hit:?}");
    }

    write(&r.root, "model/Lib/MotorDef.md", "---\ntype: PartDef\nname: MotorDef\n---\nA bigger motor.\n");
    r.git(&["add", "model/Lib/MotorDef.md"]);
    let (out, _) = r.run(&["check-staged", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let checked: Vec<&str> = v["checked"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
    for q in ["Lib::Pump", "Sys::Motor", "Sys::Vehicle"] {
        assert!(checked.contains(&q), "{q} not checked: {checked:?}");
    }
}
