//! TC-TRS-TRACECODE-005 (GH #589, `REQ-TRS-TRACECODE-005`): code in another git repository. A
//! `[traceCode]` root outside the repository root is a configuration problem (exit 1 / `W328`) that
//! names the root and points to `repo_root`, never a list of untraceable units; a root with `..` that
//! stays inside is accepted; `owners` on an outside path points to `repo_root`; and the two working
//! layouts — a sibling checkout with `repo_root` set to the common parent, and a git submodule
//! without it — give correct results. Real git repositories throughout.

mod common;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn scratch() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let d = std::env::temp_dir().join(format!("syscribe-tc-other-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Ws {
    root: PathBuf,
}

impl Drop for Ws {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?} in {}: {}", dir.display(), String::from_utf8_lossy(&o.stderr));
}

fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.email", "dev@example.com"]);
    git(dir, &["config", "user.name", "Dev"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

fn commit_all(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", msg]);
}

impl Ws {
    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn model(&self) -> PathBuf {
        self.root.join("sys/model")
    }
    fn sy(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(self.root.join("sys")).arg("-m").arg(self.model()).args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }
    fn codes(&self) -> Vec<(String, String)> {
        let (out, err, _) = self.sy(&["validate", "--json"]);
        let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out} / {err}"));
        v.as_array().unwrap().iter().map(|f| (f["code"].as_str().unwrap().to_string(), f["message"].as_str().unwrap_or("").to_string())).collect()
    }
}

/// `ws/sys` (git; the model at `sys/model`) and `ws/code` (git; `src/brake.c`, `src/extra.c`), side by
/// side. `Brake` names `brake.c` through `implementedBy` (written `brake_ref`); nothing names `extra.c`.
fn sibling(toml: &str, brake_ref: &str) -> Ws {
    let ws = Ws { root: scratch() };
    init_repo(&ws.root.join("sys"));
    init_repo(&ws.root.join("code"));
    ws.write("code/src/brake.c", "void brake(void) {}\n");
    ws.write("code/src/extra.c", "void extra(void) {}\n");
    commit_all(&ws.root.join("code"), "code");
    ws.write("sys/model/.syscribe.toml", toml);
    ws.write("sys/model/_index.md", "---\ntype: Package\nname: Root\n---\n");
    ws.write("sys/model/Brake.md", &format!("---\ntype: PartDef\nname: Brake\ndomain: software\nimplementedBy: [{brake_ref}]\n---\n\nThe brake controller.\n"));
    commit_all(&ws.root.join("sys"), "model");
    ws
}

const UNITS: &str = "units = [{ kind = \"file\", extensions = [\"c\"] }]\n";

#[test]
fn a_root_outside_the_repository_is_a_configuration_error_naming_repo_root() {
    let ws = sibling(&format!("[traceCode]\nroots = [\"../code/src\"]\n{UNITS}"), "repo:../code/src/brake.c");
    let (out, err, code) = ws.sy(&["trace-code"]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("'../code/src'") && err.contains("outside the repository root") && err.contains("repo_root"), "{err}");
    assert!(!out.contains("brake.c") && !out.contains("extra.c") && !err.contains("NEW"), "no file is listed as untraced: {out}\n{err}");

    // --write-baseline records nothing from such a root: it refuses, and writes no file.
    let (out, err, code) = ws.sy(&["trace-code", "--write-baseline"]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(!ws.model().join("trace-code-baseline.toml").exists(), "no baseline is written");
}

#[test]
fn with_validate_on_the_outside_root_is_w328_and_raises_no_false_w326() {
    let ws = sibling(&format!("[traceCode]\nroots = [\"../code/src\"]\nvalidate = true\n{UNITS}"), "repo:../code/src/brake.c");
    let fs = ws.codes();
    let w328: Vec<&str> = fs.iter().filter(|(c, _)| c == "W328").map(|(_, m)| m.as_str()).collect();
    assert_eq!(w328.len(), 1, "{fs:?}");
    assert!(w328[0].contains("'../code/src'") && w328[0].contains("repo_root"), "{}", w328[0]);
    assert!(fs.iter().all(|(c, _)| c != "W326"), "no W326 for files of an outside root: {fs:?}");
}

#[test]
fn a_root_with_dotdot_that_stays_inside_is_accepted_and_matched() {
    let ws = Ws { root: scratch() };
    init_repo(&ws.root.join("sys"));
    ws.write("sys/src/a.c", "int a;\n");
    ws.write("sys/src/b.c", "int b;\n");
    ws.write("sys/model/.syscribe.toml", &format!("[traceCode]\nroots = [\"model/../src\"]\nvalidate = true\n{UNITS}"));
    ws.write("sys/model/_index.md", "---\ntype: Package\nname: Root\n---\n");
    ws.write("sys/model/A.md", "---\ntype: PartDef\nname: A\ndomain: software\nimplementedBy: [repo:src/a.c]\n---\n\nA.\n");
    let (out, err, code) = ws.sy(&["trace-code", "--json"]);
    assert_eq!(code, 2, "{out}\n{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let untraced: Vec<&str> = v["untraced"].as_array().unwrap().iter().map(|u| u["path"].as_str().unwrap()).collect();
    assert_eq!(untraced, ["src/b.c"], "units are named by their resolved path: {out}");
    let fs = ws.codes();
    assert!(fs.iter().all(|(c, _)| c != "W328"), "{fs:?}");
    assert_eq!(fs.iter().filter(|(c, _)| c == "W326").count(), 1, "{fs:?}");
}

#[test]
fn owners_on_an_outside_path_points_to_repo_root_and_exits_1() {
    let ws = sibling("", "repo:../code/src/brake.c");
    let outside = ws.root.join("code/src/brake.c");
    let (out, err, code) = ws.sy(&["owners", outside.to_str().unwrap()]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("outside the repository") && err.contains("repo_root"), "{err}");

    let mut mcp = common::Mcp::start(&ws.model());
    mcp.initialize();
    let r = mcp.call_tool_raw("owners", json!({"path": outside.to_str().unwrap()}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("repo_root"), "{r}");
}

#[test]
fn a_sibling_checkout_works_with_repo_root_set_to_the_common_parent() {
    let ws = sibling(&format!("repo_root = \"../..\"\n\n[traceCode]\nroots = [\"code/src\"]\n{UNITS}"), "repo:code/src/brake.c");
    let (out, err, code) = ws.sy(&["owners", "repo:code/src/brake.c", "--json"]);
    assert_eq!(code, 0, "{out}\n{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let des: Vec<&str> = v["results"][0]["designElements"].as_array().unwrap().iter().map(|d| d["qualifiedName"].as_str().unwrap()).collect();
    assert_eq!(des, ["Brake"], "{out}");

    let (out, err, code) = ws.sy(&["trace-code", "--json"]);
    assert_eq!(code, 2, "{out}\n{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let untraced: Vec<&str> = v["untraced"].as_array().unwrap().iter().map(|u| u["path"].as_str().unwrap()).collect();
    assert_eq!(untraced, ["code/src/extra.c"], "only the file nothing names: {out}");
}

#[test]
fn a_git_submodule_works_without_repo_root() {
    let ws = Ws { root: scratch() };
    // The code repository, then the model repository with it as the submodule `code`.
    let upstream = ws.root.join("upstream-code");
    init_repo(&upstream);
    std::fs::create_dir_all(upstream.join("src")).unwrap();
    std::fs::write(upstream.join("src/brake.c"), "void brake(void) {}\n").unwrap();
    std::fs::write(upstream.join("src/extra.c"), "void extra(void) {}\n").unwrap();
    commit_all(&upstream, "code");
    let sys = ws.root.join("sys");
    init_repo(&sys);
    git(&sys, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", upstream.to_str().unwrap(), "code"]);
    ws.write("sys/model/.syscribe.toml", &format!("[traceCode]\nroots = [\"code/src\"]\n{UNITS}"));
    ws.write("sys/model/_index.md", "---\ntype: Package\nname: Root\n---\n");
    ws.write("sys/model/Brake.md", "---\ntype: PartDef\nname: Brake\ndomain: software\nimplementedBy: [repo:code/src/brake.c]\n---\n\nThe brake controller.\n");
    commit_all(&sys, "model with the code submodule");
    assert!(sys.join("code/.git").exists(), "a real submodule");

    let (out, err, code) = ws.sy(&["owners", "code/src/brake.c", "--json"]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("\"Brake\""), "{out}");
    let (out, err, code) = ws.sy(&["trace-code", "--json"]);
    assert_eq!(code, 2, "{out}\n{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let untraced: Vec<&str> = v["untraced"].as_array().unwrap().iter().map(|u| u["path"].as_str().unwrap()).collect();
    assert_eq!(untraced, ["code/src/extra.c"], "{out}");
}

#[test]
fn the_documentation_is_reachable_from_help() {
    for topic in ["trace-code", "owners"] {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).args(["help", topic]).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout);
        assert!(text.contains("repo_root") && text.contains("code-in-other-repositories"), "help {topic}: {text}");
    }
    let doc = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/model-guide/code-in-other-repositories.md")).unwrap();
    assert!(doc.contains("submodule") && doc.contains("repo_root"), "{doc}");
}
