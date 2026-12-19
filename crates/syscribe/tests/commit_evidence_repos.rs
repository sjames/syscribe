//! TC-TRS-PICOMMIT-002 (GH #588, `REQ-TRS-PICOMMIT-002`): a PlanningItem `evidence: - commit:`
//! entry names the git repository that holds the commit with `repo:` — a git submodule, or a sibling
//! checkout under `repo_root`. Real git repositories throughout.

mod common;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn scratch() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let d = std::env::temp_dir().join(format!("syscribe-ce-repos-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?} in {}: {}", dir.display(), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.email", "dev@example.com"]);
    git(dir, &["config", "user.name", "Dev"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

fn write(p: &Path, c: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, c).unwrap();
}

fn commit_all(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", msg]);
}

/// A code repository at `dir` with two commits: `add a` (`src/a.c`) then `add b` (`src/b.c`).
fn code_repo(dir: &Path) -> (String, String) {
    init_repo(dir);
    write(&dir.join("src/a.c"), "int a;\n");
    commit_all(dir, "add a");
    let c1 = git(dir, &["rev-parse", "HEAD"]);
    write(&dir.join("src/b.c"), "int b;\n");
    commit_all(dir, "add b");
    let c2 = git(dir, &["rev-parse", "HEAD"]);
    (c1, c2)
}

fn model_files(model: &Path, toml: &str) {
    if !toml.is_empty() {
        write(&model.join(".syscribe.toml"), toml);
    }
    write(&model.join("_index.md"), "---\ntype: Package\nname: Root\n---\n");
    write(&model.join("R/REQ-CR-001.md"), "---\nid: REQ-CR-001\ntype: Requirement\nname: R1\nstatus: draft\nreqDomain: software\nreqClass: system\n---\n\nThe tool shall work.\n");
}

struct Ws {
    root: PathBuf,
    /// The code repository's two commits.
    c1: String,
    c2: String,
}

impl Drop for Ws {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Ws {
    /// `ws/sys` (git; the model at `sys/model`, `repo_root = "../.."`) and `ws/code` (git), side by side.
    fn sibling(extra_toml: &str) -> Ws {
        let root = scratch();
        let (c1, c2) = code_repo(&root.join("code"));
        init_repo(&root.join("sys"));
        model_files(&root.join("sys/model"), &format!("repo_root = \"../..\"\n{extra_toml}"));
        commit_all(&root.join("sys"), "model");
        Ws { root, c1, c2 }
    }

    /// `ws/sys` (git; the model at `sys/model`, no `repo_root`) with the code as the submodule `sys/code`.
    fn submodule() -> Ws {
        let root = scratch();
        let (c1, c2) = code_repo(&root.join("upstream"));
        let sys = root.join("sys");
        init_repo(&sys);
        git(&sys, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", root.join("upstream").to_str().unwrap(), "code"]);
        model_files(&sys.join("model"), "");
        commit_all(&sys, "model with the code submodule");
        assert!(sys.join("code/.git").exists(), "a real submodule");
        Ws { root, c1, c2 }
    }

    fn model(&self) -> PathBuf {
        self.root.join("sys/model")
    }
    fn pi(&self, id: &str, status: &str, evidence: &str) {
        write(
            &self.model().join(format!("P/{id}.md")),
            &format!("---\nid: {id}\ntype: PlanningItem\nname: {id}\nstatus: {status}\nachieves: [REQ-CR-001]\nevidence:\n{evidence}---\n\nBody.\n"),
        );
    }
    fn read_pi(&self, id: &str) -> String {
        std::fs::read_to_string(self.model().join(format!("P/{id}.md"))).unwrap()
    }
    fn run_env(&self, args: &[&str], path_env: Option<&str>) -> (String, String, i32) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_syscribe"));
        cmd.current_dir(self.root.join("sys")).arg("-m").arg(self.model()).args(args);
        if let Some(p) = path_env {
            cmd.env("PATH", p);
        }
        let o = cmd.output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }
    fn run(&self, args: &[&str]) -> (String, String, i32) {
        self.run_env(args, None)
    }
    fn codes_env(&self, path_env: Option<&str>) -> Vec<(String, String)> {
        let (out, err, _) = self.run_env(&["validate", "--json"], path_env);
        let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out} / {err}"));
        v.as_array().unwrap().iter().map(|f| (f["code"].as_str().unwrap().to_string(), f["message"].as_str().unwrap_or("").to_string())).collect()
    }
    fn codes(&self) -> Vec<(String, String)> {
        self.codes_env(None)
    }
}

fn with<'a>(fs: &'a [(String, String)], code: &str) -> Vec<&'a str> {
    fs.iter().filter(|(c, _)| c == code).map(|(_, m)| m.as_str()).collect()
}

#[test]
fn a_submodule_commit_resolves_with_repo_and_not_without() {
    let ws = Ws::submodule();
    ws.pi("PI-CR-001", "done", &format!("  - commit: \"{}\"\n    repo: code\n", &ws.c1[..9]));
    let fs = ws.codes();
    assert!(with(&fs, "E728").is_empty(), "{fs:?}");
    assert!(with(&fs, "E719").is_empty(), "{fs:?}");

    // Without `repo:` it is checked against the model's repository, exactly as before.
    ws.pi("PI-CR-001", "done", &format!("  - commit: \"{}\"\n", &ws.c1[..9]));
    let fs = ws.codes();
    let e = with(&fs, "E728");
    assert_eq!(e.len(), 1, "{fs:?}");
    let sys = std::fs::canonicalize(ws.root.join("sys")).unwrap();
    assert!(e[0].contains("is unknown") && e[0].contains(&format!("repository at {}", sys.display())), "{}", e[0]);
}

#[test]
fn a_sibling_commit_resolves_under_repo_root_and_an_unknown_one_names_that_repository() {
    let ws = Ws::sibling("");
    let sys_head = git(&ws.root.join("sys"), &["rev-parse", "HEAD"]);
    ws.pi(
        "PI-CR-001",
        "done",
        &format!(
            "  - commit: \"{}\"\n    repo: code\n  - commit: \"{}\"\n  - commit: \"0123456789abcdef0123456789abcdef01234567\"\n    repo: ./code/\n",
            &ws.c2[..12],
            &sys_head[..10]
        ),
    );
    let fs = ws.codes();
    let e = with(&fs, "E728");
    assert_eq!(e.len(), 1, "only the unknown hash: {fs:?}");
    let code = std::fs::canonicalize(ws.root.join("code")).unwrap();
    assert!(e[0].contains("(repo: code) is unknown") && e[0].contains(&format!("repository at {}", code.display())), "{}", e[0]);
    assert!(with(&fs, "E719").is_empty(), "{fs:?}");
}

#[test]
fn the_same_hash_is_resolved_separately_per_repository() {
    let ws = Ws::sibling("");
    let other = ws.root.join("other");
    init_repo(&other);
    write(&other.join("README"), "another repository\n");
    commit_all(&other, "other");
    // `other` has its own history: the code repository's commit is not in it, nor in the model's.
    ws.pi(
        "PI-CR-001",
        "todo",
        &format!("  - commit: \"{h}\"\n    repo: code\n  - commit: \"{h}\"\n    repo: other\n  - commit: \"{h}\"\n", h = ws.c1),
    );
    let fs = ws.codes();
    let e = with(&fs, "E728");
    assert_eq!(e.len(), 2, "{fs:?}");
    assert!(e.iter().any(|m| m.contains("(repo: other) is unknown")), "{e:?}");
    assert!(e.iter().any(|m| m.contains("is unknown") && !m.contains("(repo:")), "{e:?}");
}

#[test]
fn an_unusable_repo_is_e728_naming_the_path() {
    // A `repo:` that does not exist is W334, not E728 (see `a_repo_not_checked_out_is_w334`); every
    // other problem with it stays an error.
    let ws = Ws::sibling("");
    write(&ws.root.join("afile.txt"), "x\n");
    write(&ws.root.join("sys/plain/readme.txt"), "a plain directory of the model's repository\n");
    let h = &ws.c1[..10];
    ws.pi(
        "PI-CR-001",
        "todo",
        &format!(
            "  - commit: \"{h}\"\n    repo: /abs/code\n  - commit: \"{h}\"\n    repo: ../code\n  - commit: \"{h}\"\n    repo: missing\n  - commit: \"{h}\"\n    repo: afile.txt\n  - commit: \"{h}\"\n    repo: sys/plain\n  - ref: REQ-CR-001\n    repo: code\n"
        ),
    );
    let fs = ws.codes();
    let e = with(&fs, "E728");
    assert_eq!(e.len(), 5, "{fs:?}");
    let has = |needle: &str| e.iter().any(|m| m.contains(needle));
    assert!(has("absolute path"), "{e:?}");
    assert!(has("contains `..`"), "{e:?}");
    let ws_root = std::fs::canonicalize(&ws.root).unwrap();
    assert!(!has("`missing`"), "a repository that is not checked out is not an error: {e:?}");
    assert_eq!(with(&fs, "W334").len(), 1, "{fs:?}");
    assert!(has(&format!("`afile.txt` at {} is not a directory", ws_root.join("afile.txt").display())), "{e:?}");
    assert!(
        has(&format!("`sys/plain` at {} is not a git repository of its own", ws_root.join("sys/plain").display())),
        "a plain directory must not fall back to the enclosing repository: {e:?}"
    );
    assert!(has("has `repo: code` but no `commit:`"), "{e:?}");
}

#[test]
fn a_repo_not_checked_out_is_w334() {
    // Owner decision 2026-12-19: a `repo:` directory that does not exist (a partial checkout) is a
    // warning naming the path; the commit cannot be checked and counts as evidence like an unchecked one.
    let ws = Ws::sibling("\n[planning]\nrequire_commit_evidence = true\n");
    ws.pi("PI-CR-001", "done", &format!("  - commit: \"{}\"\n    repo: missing/code\n", &ws.c1[..9]));
    let fs = ws.codes();
    assert!(with(&fs, "E728").is_empty(), "{fs:?}");
    let w = with(&fs, "W334");
    assert_eq!(w.len(), 1, "{fs:?}");
    let ws_root = std::fs::canonicalize(&ws.root).unwrap();
    assert!(
        w[0].contains("(repo: missing/code)") && w[0].contains(&format!("`missing/code` at {} does not exist — is it checked out?", ws_root.join("missing/code").display())),
        "{}",
        w[0]
    );
    assert!(with(&fs, "E719").is_empty(), "it counts as evidence: {fs:?}");
    assert!(with(&fs, "W321").is_empty(), "it counts as commit evidence: {fs:?}");

    // Gateable.
    let (_o, _e, c) = ws.run(&["validate"]);
    assert_eq!(c, 0, "a warning alone does not fail validate");
    let (o, e, c) = ws.run(&["validate", "--deny", "W334"]);
    assert_ne!(c, 0, "{o}{e}");

    // A waiving `rationale:` suppresses it, as it does E728.
    ws.pi("PI-CR-001", "todo", &format!("  - commit: \"{}\"\n    repo: missing/code\n    rationale: \"code repo not in this checkout\"\n", &ws.c1[..9]));
    assert!(with(&ws.codes(), "W334").is_empty());

    // Everything else about the entry stays E728: a malformed hash, and `..`.
    ws.pi("PI-CR-001", "todo", "  - commit: \"xyz\"\n    repo: missing/code\n  - commit: \"abcdef12\"\n    repo: ../missing\n");
    let fs = ws.codes();
    assert_eq!(with(&fs, "E728").len(), 2, "{fs:?}");
    assert!(with(&fs, "W334").is_empty(), "{fs:?}");

    // Once checked out, the commit is checked: an unknown hash is E728 again.
    ws.pi("PI-CR-001", "todo", "  - commit: \"0123456789abcdef\"\n    repo: code\n");
    let fs = ws.codes();
    assert_eq!(with(&fs, "E728").len(), 1, "{fs:?}");
    assert!(with(&fs, "W334").is_empty(), "{fs:?}");
}

#[test]
fn w320_and_w321_use_the_entrys_own_repository() {
    let ws = Ws::sibling("\n[planning]\ncheck_commit_paths = true\nrequire_commit_evidence = true\n");
    // c1 added src/a.c, which the item names: no W320. c2 added only src/b.c: W320.
    ws.pi(
        "PI-CR-001",
        "done",
        &format!("  - path: repo:code/src/a.c\n  - commit: \"{}\"\n    repo: code\n  - commit: \"{}\"\n    repo: code\n", ws.c1, ws.c2),
    );
    let fs = ws.codes();
    let w320 = with(&fs, "W320");
    assert_eq!(w320.len(), 1, "{fs:?}");
    assert!(w320[0].contains(&ws.c2[..10]) && w320[0].contains("in the repository at") && w320[0].contains("src/a.c"), "{}", w320[0]);
    assert!(with(&fs, "W321").is_empty(), "a resolving commit of the named repository counts: {fs:?}");
    assert!(with(&fs, "E728").is_empty(), "{fs:?}");
}

#[test]
fn set_evidence_add_writes_repo_after_the_same_checks() {
    let ws = Ws::sibling("");
    ws.pi("PI-CR-001", "todo", "  - path: repo:code/src/a.c\n");
    let (o, e, c) = ws.run(&["set", "PI-CR-001", "evidence.add", &format!("commit={}", &ws.c1[..8]), "repo=code/"]);
    assert_eq!(c, 0, "{o}{e}");
    let text = ws.read_pi("PI-CR-001");
    // A hash that reads as a YAML number (e.g. `17756e59`) is quoted, in either style.
    let c = &ws.c1[..8];
    assert!(
        text.contains(&format!("commit: {c}"))
            || text.contains(&format!("commit: \"{c}\""))
            || text.contains(&format!("commit: '{c}'")),
        "{text}"
    );
    assert!(text.contains("repo: code\n"), "normalised: {text}");
    assert!(with(&ws.codes(), "E728").is_empty());

    let before = ws.read_pi("PI-CR-001");
    let (_o, e, c) = ws.run(&["set", "PI-CR-001", "evidence.add", &format!("commit={}", &ws.c2[..8]), "repo=missing"]);
    assert_eq!(c, 1);
    // `set` refuses a repository that is not checked out: it writes nothing it cannot check.
    assert!(e.contains("does not exist") && e.contains("missing") && e.contains("Check the repository out"), "{e}");
    let (_o, e, c) = ws.run(&["set", "PI-CR-001", "evidence.add", "commit=0123456789abcdef", "repo=code"]);
    assert_eq!(c, 1);
    assert!(e.contains("(repo: code) is unknown"), "{e}");
    let (_o, e, c) = ws.run(&["set", "PI-CR-001", "evidence.add", "ref=REQ-CR-001", "repo=code"]);
    assert_eq!(c, 1);
    assert!(e.contains("pass it with commit="), "{e}");
    assert_eq!(ws.read_pi("PI-CR-001"), before, "nothing written");

    // The same hash in another repository is another entry; the same hash and repository is a no-op.
    let (o, _e, c) = ws.run(&["set", "PI-CR-001", "evidence.add", &format!("commit={}", &ws.c1[..8]), "repo=code"]);
    assert_eq!(c, 0);
    assert!(o.contains("nothing to do"), "{o}");
}

#[test]
fn the_mcp_write_path_accepts_repo() {
    let ws = Ws::sibling("");
    ws.pi("PI-CR-001", "todo", "  - path: repo:code/src/a.c\n");
    let mut mcp = common::Mcp::start(&ws.model());
    mcp.initialize();
    let ev = json!([{"path": "repo:code/src/a.c"}, {"commit": &ws.c1[..10], "repo": "code"}]);
    let r = mcp.call_tool_raw("update_element", json!({"ref": "PI-CR-001", "fields": {"evidence": ev}, "dry_run": false}));
    assert_ne!(r["isError"], true, "{r}");
    let text = ws.read_pi("PI-CR-001");
    assert!(text.contains("repo: code"), "{text}");
    assert!(with(&ws.codes(), "E728").is_empty());
}

#[test]
fn steps_and_context_show_the_repository() {
    let ws = Ws::submodule();
    ws.pi("PI-CR-001", "done", &format!("  - commit: \"{}\"\n    repo: code\n", &ws.c1[..9]));
    let (out, e, c) = ws.run(&["steps", "PI-CR-001", "--json"]);
    assert_eq!(c, 0, "{e}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let commit = &v["tree"]["commits"][0];
    assert_eq!(commit["repo"], "code", "{out}");
    assert_eq!(commit["sha"], ws.c1.as_str(), "{out}");
    assert_eq!(commit["subject"], "add a", "{out}");
    assert_eq!(commit["status"], "resolved", "{out}");
    let (out, _e, _c) = ws.run(&["steps", "PI-CR-001"]);
    assert!(out.contains(&format!("commit {} in code", &ws.c1[..10])), "{out}");

    let (out, e, c) = ws.run(&["context", "PI-CR-001", "--format", "json"]);
    assert_eq!(c, 0, "{e}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let s = v.to_string();
    assert!(s.contains(&ws.c1) && s.contains("add a") && s.contains("\"repo\":\"code\""), "{out}");
    let (out, _e, _c) = ws.run(&["context", "PI-CR-001"]);
    assert!(out.contains(&format!("→ {} in repo code \"add a\"", ws.c1)), "{out}");

    // An unusable repository shows as such, with the reason.
    ws.pi("PI-CR-001", "done", &format!("  - commit: \"{}\"\n    repo: nothere\n", &ws.c1[..9]));
    let (out, _e, _c) = ws.run(&["steps", "PI-CR-001", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["tree"]["commits"][0]["status"], "repo-unavailable", "{out}");
    assert!(v["tree"]["commits"][0]["problem"].as_str().unwrap().contains("does not exist"), "{out}");
    let _ = ws.c2.len();
}

#[test]
fn without_git_a_repo_entry_is_unchecked() {
    let ws = Ws::sibling("");
    ws.pi("PI-CR-001", "done", &format!("  - commit: \"{}\"\n    repo: missing\n", &ws.c1[..9]));
    let empty = scratch();
    let fs = ws.codes_env(Some(empty.to_str().unwrap()));
    assert!(with(&fs, "E728").is_empty(), "{fs:?}");
    assert!(with(&fs, "E719").is_empty(), "a well-formed commit counts where git cannot be asked: {fs:?}");
    // A malformed `repo:` is still reported: it needs no git.
    ws.pi("PI-CR-001", "todo", &format!("  - commit: \"{}\"\n    repo: ../x\n", &ws.c1[..9]));
    let fs = ws.codes_env(Some(empty.to_str().unwrap()));
    assert_eq!(with(&fs, "E728").len(), 1, "{fs:?}");
    let _ = std::fs::remove_dir_all(&empty);
}
