//! TC-TRS-HARNESS-006 (GH #485, `REQ-TRS-HARNESS-006`): `agent-guide --harness claude-code|agents-md|cursor`
//! generates, merges and checks each harness's configuration.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const BEGIN: &str = "<!-- syscribe:agent-guide -->";
const GUARD_CMD: &str = "syscribe -m \"$CLAUDE_PROJECT_DIR/model/\" guard --hook claude-code";

struct Project {
    root: PathBuf,
}

impl Project {
    fn new(toml: &str) -> Project {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-harness-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("model")).unwrap();
        let p = Project { root };
        p.write("model/_index.md", "---\ntype: Package\nname: Root\n---\n");
        p.write("model/.syscribe.toml", toml);
        let o = Command::new("git").arg("-C").arg(&p.root).args(["init", "-q", "-b", "main"]).output().unwrap();
        assert!(o.status.success());
        p
    }
    fn write(&self, rel: &str, c: &str) {
        let f = self.root.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, c).unwrap();
    }
    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }
    fn exists(&self, rel: &str) -> bool {
        self.root.join(rel).exists()
    }
    /// `syscribe [global…] -m model agent-guide <args>` run from the project directory.
    fn run_with(&self, global: &[&str], args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&self.root).args(global).arg("-m").arg("model").arg("agent-guide").args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }
    fn run(&self, args: &[&str]) -> (String, String, i32) {
        self.run_with(&[], args)
    }
    fn settings(&self) -> Value {
        serde_json::from_str(&self.read(".claude/settings.json")).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Every command of every hook registered for `event`.
fn commands(settings: &Value, event: &str) -> Vec<String> {
    settings["hooks"][event].as_array().into_iter().flatten().flat_map(|g| g["hooks"].as_array().into_iter().flatten()).filter_map(|h| h["command"].as_str().map(String::from)).collect()
}

#[test]
fn claude_code_writes_the_guide_and_the_hooks_and_checks_them() {
    let p = Project::new("[agents]\nprotected_paths = [\"model/Safety/**\"]\n");
    let (out, err, code) = p.run(&["--harness", "claude-code", "--write"]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(p.read("CLAUDE.md").contains(BEGIN), "the guide region");
    let s = p.settings();
    let pre = &s["hooks"]["PreToolUse"][0];
    assert_eq!(pre["matcher"], "Edit|Write|NotebookEdit");
    assert_eq!(pre["hooks"][0]["type"], "command");
    assert_eq!(pre["hooks"][0]["command"], GUARD_CMD);
    assert!(pre["hooks"][0]["timeout"].as_u64().is_some_and(|t| t > 0 && t <= 30), "a short timeout: {pre}");
    let start = commands(&s, "SessionStart");
    assert_eq!(start.len(), 1, "{s}");
    assert!(start[0].contains("agent-guide --harness claude-code --check"), "the drift gate runs at session start: {start:?}");

    let (out, err, code) = p.run(&["--harness", "claude-code", "--check"]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("CLAUDE.md") && out.contains(".claude/settings.json"), "{out}");
    // A change to what the guide says makes CLAUDE.md stale, and only it.
    p.write("model/.syscribe.toml", "[agents]\nprotected_paths = [\"model/Safety/**\"]\n\n[ids.prefixes]\nRequirement = [\"STK\"]\n");
    let (out, err, code) = p.run(&["--harness", "claude-code", "--check"]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("CLAUDE.md") && !err.contains("settings.json"), "{err}");
    assert_eq!(p.run(&["--harness", "claude-code", "--write"]).2, 0);
    assert_eq!(p.run(&["--harness", "claude-code", "--check"]).2, 0);

    // The generated hook command works: run it as Claude Code would, with the project directory set.
    let bin = Path::new(env!("CARGO_BIN_EXE_syscribe")).parent().unwrap().to_path_buf();
    let hook = |file: &str| {
        let input = serde_json::json!({"tool_name": "Write", "tool_input": {"file_path": p.root.join(file)}, "cwd": p.root}).to_string();
        let mut c = Command::new("sh")
            .arg("-c")
            .arg(GUARD_CMD)
            .env("CLAUDE_PROJECT_DIR", &p.root)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write;
        c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let (code, out) = hook("model/Safety/X.md");
    assert_eq!(code, Some(0));
    assert!(out.contains("\"deny\""), "{out}");
    assert_eq!(hook("model/Other.md"), (Some(0), String::new()));
}

#[test]
fn settings_json_is_merged_keeping_everything_else() {
    let p = Project::new("");
    let before = r#"{
  "zeta": 1,
  "permissions": {"allow": ["Bash(ls:*)"], "deny": []},
  "hooks": {
    "PreToolUse": [
      {"matcher": "Bash", "hooks": [{"type": "command", "command": "my-own-check"}]},
      {"matcher": "Write", "hooks": [{"type": "command", "command": "syscribe -m old/ guard --hook claude-code"}]}
    ],
    "Stop": [{"hooks": [{"type": "command", "command": "notify-me"}]}]
  },
  "alpha": {"nested": [3, 2, 1]}
}
"#;
    p.write(".claude/settings.json", before);
    let (out, err, code) = p.run(&["--write", ".claude/settings.json"]);
    assert_eq!(code, 0, "{out}\n{err}");
    let text = p.read(".claude/settings.json");
    let s: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(s["permissions"]["allow"][0], "Bash(ls:*)");
    assert_eq!(s["alpha"]["nested"], serde_json::json!([3, 2, 1]));
    assert_eq!(commands(&s, "Stop"), ["notify-me"]);
    let pre = commands(&s, "PreToolUse");
    assert_eq!(pre, ["my-own-check", GUARD_CMD], "the user's hook kept, syscribe's old entry replaced in place: {text}");
    assert_eq!(commands(&s, "SessionStart").len(), 1);
    // Key order is the user's: zeta before permissions before hooks before alpha.
    let pos = |k: &str| text.find(&format!("\"{k}\"")).unwrap();
    assert!(pos("zeta") < pos("permissions") && pos("permissions") < pos("hooks") && pos("hooks") < pos("alpha"), "{text}");
    // Idempotent: a second write changes nothing.
    let (out, _e, code) = p.run(&["--write", ".claude/settings.json"]);
    assert_eq!(code, 0);
    assert!(out.contains("up to date"), "{out}");
    assert_eq!(p.read(".claude/settings.json"), text);
    assert_eq!(p.run(&["--check", ".claude/settings.json"]).2, 0);
    // syscribe's hook placed inside a group with the user's own hook: only syscribe's command moves.
    p.write(".claude/settings.json", r#"{"hooks": {"PreToolUse": [{"matcher": "Write|Edit", "hooks": [{"type": "command", "command": "lint"}, {"type": "command", "command": "syscribe guard --hook claude-code"}]}]}}"#);
    assert_eq!(p.run(&["--check", ".claude/settings.json"]).2, 1, "an outdated syscribe entry is stale");
    assert_eq!(p.run(&["--write", ".claude/settings.json"]).2, 0);
    let s = p.settings();
    assert_eq!(s["hooks"]["PreToolUse"][0]["hooks"], serde_json::json!([{"type": "command", "command": "lint"}]));
    assert_eq!(commands(&s, "PreToolUse"), ["lint", GUARD_CMD]);
}

#[test]
fn an_unparseable_or_misshapen_settings_json_is_refused_unchanged() {
    for bad in ["{ not json", "[1, 2]", r#"{"hooks": "none"}"#, r#"{"hooks": {"PreToolUse": {"matcher": "x"}}}"#, r#"{"hooks": {"PreToolUse": [{"matcher": "x", "hooks": 3}]}}"#] {
        let p = Project::new("");
        p.write(".claude/settings.json", bad);
        let (out, err, code) = p.run(&["--harness", "claude-code", "--write"]);
        assert_eq!(code, 1, "{bad}: {out}\n{err}");
        assert!(err.contains(".claude/settings.json"), "{bad}: {err}");
        assert_eq!(p.read(".claude/settings.json"), bad, "unchanged");
        assert!(!p.exists("CLAUDE.md"), "{bad}: nothing is written when one file is refused");
        assert_eq!(p.run(&["--check", ".claude/settings.json"]).2, 1);
    }
}

#[test]
fn agents_md_and_cursor_rule_are_generated_and_checked() {
    let p = Project::new("");
    p.write("AGENTS.md", "# Agents\n\nHand-written.\n");
    let (out, err, code) = p.run(&["--harness", "agents-md", "--write"]);
    assert_eq!(code, 0, "{out}\n{err}");
    let agents = p.read("AGENTS.md");
    assert!(agents.starts_with("# Agents\n\nHand-written.\n") && agents.contains(BEGIN), "{agents}");
    assert_eq!(p.run(&["--harness", "agents-md", "--check"]).2, 0);

    let (out, err, code) = p.run(&["--harness", "cursor", "--write"]);
    assert_eq!(code, 0, "{out}\n{err}");
    let rule = p.read(".cursor/rules/syscribe.mdc");
    assert!(rule.starts_with("---\ndescription: "), "{rule}");
    let front = rule.split("\n---\n").next().unwrap();
    assert!(front.contains("alwaysApply: true"), "{front}");
    assert!(rule.contains(BEGIN) && rule.contains("### Safe mutation"), "{rule}");
    assert_eq!(p.run(&["--harness", "cursor", "--check"]).2, 0);
    assert_eq!(p.run(&["--check", ".cursor/rules/syscribe.mdc"]).2, 0);
    p.write("model/.syscribe.toml", "[ids.prefixes]\nRequirement = [\"STK\"]\n");
    let (_o, err, code) = p.run(&["--harness", "cursor", "--check"]);
    assert_eq!(code, 1);
    assert!(err.contains("syscribe.mdc"), "{err}");
    assert_eq!(p.run(&["--harness", "agents-md", "--check"]).2, 1);
    assert_eq!(p.run(&["--write", ".cursor/rules/syscribe.mdc"]).2, 0);
    assert_eq!(p.run(&["--check", ".cursor/rules/syscribe.mdc"]).2, 0);
    // A missing file is stale too.
    std::fs::remove_file(p.root.join(".cursor/rules/syscribe.mdc")).unwrap();
    let (_o, err, code) = p.run(&["--harness", "cursor", "--check"]);
    assert_eq!(code, 1);
    assert!(err.contains("syscribe.mdc"), "{err}");
}

#[test]
fn a_foreign_cursor_rule_is_never_overwritten() {
    let p = Project::new("");
    p.write(".cursor/rules/syscribe.mdc", "---\ndescription: mine\n---\nmy rule\n");
    let (out, err, code) = p.run(&["--harness", "cursor", "--write"]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("not written by syscribe"), "{err}");
    assert_eq!(p.read(".cursor/rules/syscribe.mdc"), "---\ndescription: mine\n---\nmy rule\n");
}

#[test]
fn printing_writes_nothing_and_dry_run_writes_nothing() {
    let p = Project::new("");
    let (out, err, code) = p.run(&["--harness", "claude-code"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("CLAUDE.md") && out.contains(BEGIN) && out.contains(GUARD_CMD.replace('"', "\\\"").as_str()), "{out}");
    assert!(out.contains("check-staged --install-hook"), "points at the git backstop: {out}");
    assert!(!p.exists("CLAUDE.md") && !p.exists(".claude"));
    let (out, _e, code) = p.run(&["--harness", "cursor"]);
    assert_eq!(code, 0);
    assert!(out.contains("alwaysApply: true"), "{out}");
    let (out, err, code) = p.run_with(&["--dry-run"], &["--harness", "claude-code", "--write"]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(err.contains("would write") || out.contains("Would"), "{out}\n{err}");
    assert!(!p.exists("CLAUDE.md") && !p.exists(".claude/settings.json"));
}

#[test]
fn check_per_file_kind_and_usage_errors() {
    let p = Project::new("");
    assert_eq!(p.run(&["--harness", "claude-code", "--write"]).2, 0);
    for f in ["CLAUDE.md", ".claude/settings.json"] {
        let (out, err, code) = p.run(&["--check", f]);
        assert_eq!(code, 0, "{f}: {out}\n{err}");
    }
    let (_o, err, code) = p.run(&["--harness", "codex"]);
    assert_eq!(code, 1);
    assert!(err.contains("claude-code") && err.contains("agents-md") && err.contains("cursor"), "{err}");
    let (_o, err, code) = p.run(&["--harness", "cursor", "--format", "json"]);
    assert_eq!(code, 1, "{err}");
    let (_o, err, code) = p.run(&["--harness", "cursor", "--write", "x.mdc"]);
    assert_eq!(code, 1);
    assert!(err.contains("--harness"), "{err}");
    let (_o, err, code) = p.run(&["--harness"]);
    assert_eq!(code, 1, "{err}");
    let (_o, err, code) = p.run(&["--harness", "cursor", "--write", "--check"]);
    assert_eq!(code, 1, "{err}");
}

#[test]
fn writes_honour_protected_paths_for_an_agent() {
    let p = Project::new("[agents]\nprotected_paths = [\".claude/**\"]\n");
    let (out, err, code) = p.run_with(&["--by", "agent-1"], &["--harness", "claude-code", "--write"]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("protected"), "{err}");
    assert!(!p.exists(".claude/settings.json") && !p.exists("CLAUDE.md"), "refused before anything was written");
    // A person may.
    let (out, err, code) = p.run(&["--harness", "claude-code", "--write"]);
    assert_eq!(code, 0, "{out}\n{err}");
}

#[test]
fn init_passes_harness_through() {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("syscribe-harness-init-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("proj")).unwrap();
    // In a repository, so the guide names the model as `model/` whichever directory runs it.
    assert!(Command::new("git").arg("-C").arg(dir.join("proj")).args(["init", "-q"]).output().unwrap().status.success());
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&dir).args(["init", "proj", "--harness", "cursor", "--harness", "claude-code"]).output().unwrap();
    let (out, err) = (String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert_eq!(o.status.code(), Some(0), "{out}\n{err}");
    assert!(dir.join("proj/.cursor/rules/syscribe.mdc").exists(), "{out}");
    assert!(dir.join("proj/CLAUDE.md").exists() && dir.join("proj/.claude/settings.json").exists(), "{out}");
    let s: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("proj/.claude/settings.json")).unwrap()).unwrap();
    assert_eq!(commands(&s, "PreToolUse"), [GUARD_CMD]);
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(dir.join("proj")).args(["-m", "model", "agent-guide", "--harness", "claude-code", "--check"]).output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&dir).args(["init", "other", "--harness", "vim"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(!dir.join("other/model").exists(), "a bad harness is refused before anything is written");
    let _ = std::fs::remove_dir_all(&dir);
}
