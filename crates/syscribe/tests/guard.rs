//! GH #485 (`ADR-SYS-HARNESS-001` decisions 1–2): `syscribe guard <path>…` (`REQ-TRS-HARNESS-001`,
//! `TC-TRS-HARNESS-001`) and its Claude Code `PreToolUse` adapter `guard --hook claude-code`
//! (`REQ-TRS-HARNESS-002`, `TC-TRS-HARNESS-002`).
//!
//! Each test builds a small git repository holding a model and drives the binary. The hook payloads are recorded
//! shapes of Claude Code's documented `PreToolUse` input (code.claude.com/docs/en/hooks).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

const POLICY: &str = "[agents]\nprotected_paths = [\"model/Safety/**\", \"**/secret.md\"]\n";

/// A repository at `<tmp>/repo` with the model at `repo/model`. `toml` is its `.syscribe.toml` (none when empty).
fn repo(toml: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-guard-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("repo");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("model/Safety")).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join("model/_index.md"), "---\ntype: Package\nname: Root\n---\n").unwrap();
    if !toml.is_empty() {
        std::fs::write(root.join("model/.syscribe.toml"), toml).unwrap();
    }
    root
}

fn run(repo: &Path, args: &[&str], stdin: Option<&str>) -> (String, String, i32) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_syscribe"))
        .current_dir(repo)
        .arg("-m")
        .arg(repo.join("model"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut si = child.stdin.take().unwrap();
        if let Some(s) = stdin {
            si.write_all(s.as_bytes()).unwrap();
        }
    }
    let o = child.wait_with_output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

// ── guard <path>… ────────────────────────────────────────────────────────────

#[test]
fn guard_allows_unprotected_paths_and_refuses_protected_ones_with_the_write_guard_wording() {
    let r = repo(POLICY);
    let (out, _, code) = run(&r, &["guard", "model/Other.md", "crates/x/src/lib.rs"], None);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("allowed  model/Other.md"), "{out}");

    let (out, err, code) = run(&r, &["guard", "model/Safety/HZ-1.md", "model/Other.md", "docs/secret.md"], None);
    assert_eq!(code, 1);
    assert!(out.contains("refused  model/Safety/HZ-1.md") && out.contains("allowed  model/Other.md"), "{out}");
    // One reason per refused path, in the words the guarded-write engine uses.
    assert_eq!(err.matches("Refusing: refused by [agents] protected_paths:").count(), 2, "{err}");
    assert!(err.contains("`model/Safety/HZ-1.md` is protected (`model/Safety/**`)"), "{err}");
    assert!(err.contains("(`**/secret.md`)"), "{err}");
}

#[test]
fn guard_matches_the_model_relative_spelling_too() {
    // A glob written relative to the model root protects the same file as the repository-relative one.
    let r = repo("[agents]\nprotected_paths = [\"Safety/**\"]\n");
    let (_, err, code) = run(&r, &["guard", "model/Safety/HZ-1.md"], None);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("(`Safety/**`)"), "{err}");
    let (_, _, code) = run(&r, &["guard", &r.join("model/Safety/HZ-1.md").to_string_lossy()], None);
    assert_eq!(code, 1, "an absolute path is matched the same way");
}

#[test]
fn guard_json_and_outside_paths() {
    let r = repo(POLICY);
    let (out, _, code) = run(&r, &["guard", "model/Safety/A.md", "/etc/hosts", "--json"], None);
    assert_eq!(code, 1);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["configured"], true);
    assert_eq!(v["allowed"], false);
    assert_eq!(v["paths"][0]["allowed"], false);
    assert_eq!(v["paths"][0]["rule"], "protected_paths");
    assert_eq!(v["paths"][0]["pattern"], "model/Safety/**");
    assert!(v["paths"][0]["reason"].as_str().unwrap().contains("is protected"));
    assert_eq!(v["paths"][1]["allowed"], true, "a path outside the repository is allowed");
    assert_eq!(v["paths"][1]["outsideRepository"], true);
}

#[test]
fn guard_without_an_agents_table_allows_everything() {
    for toml in ["", "[ids]\nmax_digits = 6\n"] {
        let r = repo(toml);
        let (out, _, code) = run(&r, &["guard", "model/Safety/HZ-1.md", "--json"], None);
        assert_eq!(code, 0, "{out}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["configured"], false);
        assert_eq!(v["allowed"], true);
    }
}

#[test]
fn guard_usage_errors_exit_1() {
    let r = repo(POLICY);
    assert_eq!(run(&r, &["guard"], None).2, 1);
    assert_eq!(run(&r, &["guard", "x.md", "--bogus"], None).2, 1);
}

// ── guard --hook claude-code ─────────────────────────────────────────────────

fn payload(repo: &Path, tool: &str, input: Value) -> String {
    json!({
        "session_id": "abc123",
        "transcript_path": "/home/u/.claude/projects/p/abc123.jsonl",
        "cwd": repo.to_string_lossy(),
        "permission_mode": "default",
        "hook_event_name": "PreToolUse",
        "tool_name": tool,
        "tool_input": input,
        "tool_use_id": "toolu_01ABC",
        "some_future_field": {"ignored": true}
    })
    .to_string()
}

fn hook(repo: &Path, stdin: &str) -> (String, String, i32) {
    run(repo, &["guard", "--hook", "claude-code"], Some(stdin))
}

fn assert_denied(out: &str, code: i32, glob: &str) {
    assert_eq!(code, 0, "a deny is exit 0 with the decision on stdout: {out}");
    let v: Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let h = &v["hookSpecificOutput"];
    assert_eq!(h["hookEventName"], "PreToolUse");
    assert_eq!(h["permissionDecision"], "deny");
    let reason = h["permissionDecisionReason"].as_str().unwrap();
    assert!(reason.contains("protected_paths") && reason.contains(glob), "{reason}");
    assert!(reason.contains("syscribe guard"), "{reason}");
}

#[test]
fn hook_denies_a_write_edit_or_multiedit_of_a_protected_path() {
    let r = repo(POLICY);
    let target = r.join("model/Safety/HZ-1.md").to_string_lossy().into_owned();
    let w = payload(&r, "Write", json!({"file_path": target, "content": "---\ntype: Package\n---\n"}));
    let (out, _, code) = hook(&r, &w);
    assert_denied(&out, code, "model/Safety/**");
    let e = payload(&r, "Edit", json!({"file_path": target, "old_string": "a", "new_string": "b", "replace_all": false}));
    let (out, _, code) = hook(&r, &e);
    assert_denied(&out, code, "model/Safety/**");
    let m = payload(&r, "MultiEdit", json!({"file_path": target, "edits": [{"old_string": "a", "new_string": "b"}]}));
    let (out, _, code) = hook(&r, &m);
    assert_denied(&out, code, "model/Safety/**");
}

#[test]
fn hook_allows_an_unprotected_path_silently() {
    let r = repo(POLICY);
    let p = payload(&r, "Write", json!({"file_path": r.join("model/Other.md").to_string_lossy(), "content": "x"}));
    let (out, err, code) = hook(&r, &p);
    assert_eq!((out.as_str(), code), ("", 0), "allow prints nothing (never an explicit allow): {err}");
    // A path outside the repository is not the policy's business.
    let p = payload(&r, "Edit", json!({"file_path": "/tmp/elsewhere/secret.md", "old_string": "a", "new_string": "b"}));
    let (out, _, code) = hook(&r, &p);
    assert_eq!((out.as_str(), code), ("", 0));
}

#[test]
fn hook_reads_notebook_path_else_file_path_for_notebook_edit() {
    let r = repo("[agents]\nprotected_paths = [\"model/Safety/**\", \"**/*.ipynb\"]\n");
    let nb = r.join("analysis/a.ipynb").to_string_lossy().into_owned();
    let p = payload(&r, "NotebookEdit", json!({"notebook_path": nb, "new_source": "x", "cell_id": "c1", "edit_mode": "replace"}));
    let (out, _, code) = hook(&r, &p);
    assert_denied(&out, code, "**/*.ipynb");
    let p = payload(&r, "NotebookEdit", json!({"file_path": nb, "new_source": "x"}));
    let (out, _, code) = hook(&r, &p);
    assert_denied(&out, code, "**/*.ipynb");
}

#[test]
fn hook_lets_any_other_tool_through_at_once() {
    // Even with a configuration that would fail the guard: a non-write tool is never judged.
    let r = repo("[agents\nbroken");
    for (tool, input) in [
        ("Bash", json!({"command": "echo x > model/Safety/HZ-1.md", "description": "write"})),
        ("Read", json!({"file_path": r.join("model/Safety/HZ-1.md").to_string_lossy()})),
        ("mcp__syscribe__set", json!({"element": "X"})),
    ] {
        let (out, err, code) = hook(&r, &payload(&r, tool, input));
        assert_eq!((out.as_str(), code), ("", 0), "{tool}: {err}");
    }
}

#[test]
fn hook_fails_closed_on_garbage_and_on_an_unreadable_configuration() {
    let r = repo(POLICY);
    for bad in ["", "not json", "[1,2]", "{\"tool_input\":{}}", &payload(&r, "Write", json!({"content": "no path"}))] {
        let (out, err, code) = hook(&r, bad);
        assert_eq!(code, 2, "{bad:?} must block: out={out} err={err}");
        assert!(out.is_empty(), "{out}");
        assert!(err.starts_with("guard:"), "{err}");
    }
    let broken = repo("[agents\nprotected_paths = [");
    let p = payload(&broken, "Write", json!({"file_path": broken.join("model/Other.md").to_string_lossy(), "content": "x"}));
    let (_, err, code) = hook(&broken, &p);
    assert_eq!(code, 2, "an unparseable .syscribe.toml blocks: {err}");
    assert!(err.contains(".syscribe.toml"), "{err}");
    assert_eq!(run(&r, &["guard", "--hook", "cursor"], Some(&p)).2, 2, "an unknown harness blocks");
    assert_eq!(run(&r, &["guard", "--hook"], Some(&p)).2, 2, "a missing harness blocks");
}

#[test]
fn hook_normalises_windows_style_and_relative_paths() {
    let r = repo(POLICY);
    // A relative path with backslashes, read against the payload's cwd.
    let p = payload(&r, "Write", json!({"file_path": "model\\Safety\\HZ-1.md", "content": "x"}));
    let (out, _, code) = hook(&r, &p);
    assert_denied(&out, code, "model/Safety/**");
    // An absolute path written with backslash separators.
    let mixed = format!("{}\\model\\Safety\\HZ-2.md", r.to_string_lossy());
    let p = payload(&r, "Edit", json!({"file_path": mixed, "old_string": "a", "new_string": "b"}));
    let (out, _, code) = hook(&r, &p);
    assert_denied(&out, code, "model/Safety/**");
    // A drive-letter path cannot be inside this repository on a non-Windows host.
    let p = payload(&r, "Write", json!({"file_path": "C:\\Users\\u\\repo\\model\\Safety\\HZ.md", "content": "x"}));
    let (out, _, code) = hook(&r, &p);
    if cfg!(windows) {
        assert_eq!(code, 0);
    } else {
        assert_eq!((out.as_str(), code), ("", 0));
    }
}
