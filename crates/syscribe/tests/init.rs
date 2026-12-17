//! `syscribe init` (GH #576, REQ-TRS-INIT-001; TC-TRS-INIT-001).
//!
//! Drives the real binary in fresh directories under the system temp dir, with no `-m` and no
//! `SYSCRIBE_MODEL`, the way a new user runs it.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn tempdir(tag: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-init-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p.canonicalize().unwrap()
}

/// `syscribe <args>` run in `cwd`, with no model selected from the environment.
fn run_in(cwd: &Path, args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .current_dir(cwd)
        .env_remove("SYSCRIBE_MODEL")
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir().canonicalize().unwrap())
        .args(args)
        .output()
        .expect("spawn syscribe");
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

/// Every file under `root`, relative, sorted.
fn files(root: &Path) -> Vec<String> {
    fn walk(base: &Path, d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.push(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn assert_clean(cwd: &Path, args: &[&str]) {
    let (out, err, code) = run_in(cwd, args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    assert!(out.contains("0 errors, 0 warnings"), "{args:?}: {out}{err}");
}

fn root_name(model: &Path) -> String {
    let text = std::fs::read_to_string(model.join("_index.md")).unwrap();
    text.lines().find_map(|l| l.strip_prefix("name: ")).unwrap().to_string()
}

#[test]
fn an_empty_directory_gets_a_clean_model() {
    let dir = tempdir("empty");
    let (out, err, code) = run_in(&dir, &["init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(files(&dir), vec!["model/.syscribe.toml", "model/_index.md"]);
    let index = std::fs::read_to_string(dir.join("model/_index.md")).unwrap();
    assert!(index.starts_with("---\ntype: Package\n"), "{index}");
    let toml = std::fs::read_to_string(dir.join("model/.syscribe.toml")).unwrap();
    assert!(toml::from_str::<toml::Value>(&toml).is_ok(), "{toml}");
    assert!(!toml.lines().any(|l| l.trim() == "[agents]"), "no policy without --agent-policy:\n{toml}");

    // Clean from the project directory (the `model/` default) and from inside the model (discovery).
    assert_clean(&dir, &["validate"]);
    assert_clean(&dir.join("model"), &["validate"]);
    assert_clean(&dir, &["-m", "model", "validate"]);

    // The next steps: the MCP registration with absolute paths, the policy hint, and nothing run.
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_syscribe")).canonicalize().unwrap();
    let model_abs = dir.join("model");
    let line = out.lines().find(|l| l.contains("claude mcp add")).unwrap_or_else(|| panic!("no mcp line: {out}"));
    assert!(line.contains(&exe.display().to_string()), "{line}");
    assert!(line.contains(&format!("-m {} mcp", model_abs.display())), "{line}");
    assert!(out.contains("--agent-policy"), "the policy is mentioned: {out}");
    assert!(out.contains("validate"), "{out}");
}

#[test]
fn mcp_starts_on_the_result() {
    let dir = tempdir("mcp");
    let (_, err, code) = run_in(&dir, &["init"]);
    assert_eq!(code, 0, "{err}");
    let mut mcp = common::Mcp::start(&dir.join("model"));
    let init = mcp.initialize();
    assert!(init.to_string().contains("serverInfo"), "{init}");
    let tools = mcp.tools_list();
    assert!(tools.to_string().contains("validate"), "{tools}");
    assert!(mcp.is_alive());
}

#[test]
fn name_is_taken_from_the_option() {
    let dir = tempdir("name");
    let (out, err, code) = run_in(&dir, &["init", "--name", "RateLimiter"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(root_name(&dir.join("model")), "RateLimiter");
    assert_clean(&dir, &["validate"]);
}

#[test]
fn a_hyphenated_directory_name_becomes_a_basic_name() {
    let base = tempdir("hyphen");
    for (dirname, want) in [("my-project", "MyProject"), ("2024 plan", "_2024Plan"), ("already_Basic1", "already_Basic1")] {
        let dir = base.join(dirname);
        std::fs::create_dir_all(&dir).unwrap();
        let (out, err, code) = run_in(&dir, &["init"]);
        assert_eq!(code, 0, "{out}{err}");
        assert_eq!(root_name(&dir.join("model")), want, "{dirname}");
        let (vout, verr, vcode) = run_in(&dir, &["validate"]);
        assert_eq!(vcode, 0, "{vout}{verr}");
        assert!(vout.contains("0 errors, 0 warnings"), "{dirname}: {vout}");
    }
}

#[test]
fn an_existing_model_is_refused_and_nothing_is_written() {
    let dir = tempdir("twice");
    let (_, err, code) = run_in(&dir, &["init", "--name", "First"]);
    assert_eq!(code, 0, "{err}");
    let before: Vec<(String, String)> = files(&dir).into_iter().map(|f| (f.clone(), std::fs::read_to_string(dir.join(&f)).unwrap())).collect();

    // Twice: refused, exit 1, nothing changed (not even with other options).
    let (out, err, code) = run_in(&dir, &["init", "--name", "Second", "--agent-policy", "--agent-guide", "AGENTS.md"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("already"), "{err}");
    let after: Vec<(String, String)> = files(&dir).into_iter().map(|f| (f.clone(), std::fs::read_to_string(dir.join(&f)).unwrap())).collect();
    assert_eq!(before, after);

    // Inside an existing model tree: refused too.
    let sub = dir.join("model/Sub");
    std::fs::create_dir_all(&sub).unwrap();
    let (out, err, code) = run_in(&sub, &["init"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!sub.join("model").exists());

    // A non-empty model directory that is not (yet) a model: refused, nothing added.
    let other = tempdir("nonempty");
    std::fs::create_dir_all(other.join("model")).unwrap();
    std::fs::write(other.join("model/notes.md"), "notes\n").unwrap();
    let (out, err, code) = run_in(&other, &["init"]);
    assert_eq!(code, 1, "{out}{err}");
    assert_eq!(files(&other), vec!["model/notes.md"]);
}

#[test]
fn dry_run_writes_nothing() {
    let dir = tempdir("dry");
    let (out, err, code) = run_in(&dir, &["init", "--agent-policy", "--agent-guide", "AGENTS.md", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(files(&dir).is_empty(), "{:?}", files(&dir));
    assert!(!dir.join("model").exists());
    let all = format!("{out}{err}");
    for f in ["_index.md", ".syscribe.toml", "AGENTS.md"] {
        assert!(all.contains(f), "{f} is listed: {all}");
    }
    // A target directory that does not exist yet is not created either.
    let (out, err, code) = run_in(&dir, &["init", "newproj", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!dir.join("newproj").exists());
}

#[test]
fn agent_policy_is_read_with_no_ignored_entries_and_validate_stays_clean() {
    let dir = tempdir("policy");
    let (out, err, code) = run_in(&dir, &["init", "--agent-policy"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("--agent-policy"), "no hint once the policy is written: {out}");
    let toml: toml::Value = toml::from_str(&std::fs::read_to_string(dir.join("model/.syscribe.toml")).unwrap()).unwrap();
    let agents = &toml["agents"];
    assert_eq!(agents["require_by"].as_bool(), Some(true));
    assert_eq!(agents["require_before_done"].as_array().unwrap().len(), 2);
    assert_eq!(agents["human_only_status"]["Requirement"][0].as_str(), Some("approved"));
    assert_eq!(agents["human_only_status"]["ADR"][0].as_str(), Some("accepted"));

    let (pout, perr, pcode) = run_in(&dir, &["-m", "model", "policy", "--json"]);
    assert_eq!(pcode, 0, "{pout}{perr}");
    let p: serde_json::Value = serde_json::from_str(&pout).unwrap();
    assert_eq!(p["configured"], true, "{p}");
    assert_eq!(p["requireBy"], true, "{p}");
    assert_eq!(p["humanOnlyAnswers"], true, "{p}");
    assert_eq!(p["problems"].as_array().map(Vec::len), Some(0), "no ignored entries: {p}");
    let (tout, _, _) = run_in(&dir, &["-m", "model", "policy"]);
    assert!(!tout.to_lowercase().contains("ignored"), "{tout}");

    assert_clean(&dir, &["validate"]);
    assert_clean(&dir.join("model"), &["validate"]);
}

#[test]
fn agent_guide_writes_the_region_of_the_named_file() {
    let dir = tempdir("guide");
    std::fs::write(dir.join("AGENTS.md"), "# Our project\n\nHand-written notes.\n").unwrap();
    let (out, err, code) = run_in(&dir, &["init", "--agent-guide", "AGENTS.md"]);
    assert_eq!(code, 0, "{out}{err}");
    let text = std::fs::read_to_string(dir.join("AGENTS.md")).unwrap();
    assert!(text.starts_with("# Our project\n\nHand-written notes.\n"), "{text}");
    assert!(text.contains("<!-- syscribe:agent-guide -->"), "{text}");
    // The same block `agent-guide --write` produces: `--check` agrees.
    let (cout, cerr, ccode) = run_in(&dir, &["-m", "model", "agent-guide", "--check", "AGENTS.md"]);
    assert_eq!(ccode, 0, "{cout}{cerr}");

    // A file with damaged markers is refused before anything is written.
    let bad = tempdir("guide-bad");
    std::fs::write(bad.join("CLAUDE.md"), "<!-- syscribe:agent-guide -->\nno end marker\n").unwrap();
    let (out, err, code) = run_in(&bad, &["init", "--agent-guide", "CLAUDE.md"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!bad.join("model").exists());
}

#[test]
fn an_explicit_directory_is_created_and_used() {
    let base = tempdir("dir");
    let (out, err, code) = run_in(&base, &["init", "new-proj", "--agent-guide", "AGENTS.md"]);
    assert_eq!(code, 0, "{out}{err}");
    let dir = base.join("new-proj");
    assert_eq!(files(&dir), vec!["AGENTS.md", "model/.syscribe.toml", "model/_index.md"]);
    assert_eq!(root_name(&dir.join("model")), "NewProj");
    assert!(!base.join("model").exists() && !base.join("AGENTS.md").exists());
    assert_clean(&dir, &["validate"]);
    let line = out.lines().find(|l| l.contains("claude mcp add")).unwrap();
    assert!(line.contains(&format!("-m {} mcp", dir.join("model").display())), "{line}");

    // `-m <path>` names the model directory itself; with a <dir> as well it is a usage error.
    let (out, err, code) = run_in(&base, &["-m", "elsewhere/m", "init"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(base.join("elsewhere/m/_index.md").is_file());
    assert_eq!(root_name(&base.join("elsewhere/m")), "m");
    let (out, err, code) = run_in(&base, &["-m", "x", "init", "y"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(!base.join("x").exists() && !base.join("y").exists());
}

#[test]
fn usage_errors_exit_one() {
    let dir = tempdir("usage");
    for args in [&["init", "--bogus"][..], &["init", "--name"], &["init", "a", "b"], &["init", "--name", "  "], &["init", "--commit"]] {
        let (out, err, code) = run_in(&dir, args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
    }
    assert!(files(&dir).is_empty());
}
