//! `syscribe guard <path>…` and `syscribe guard --hook <harness>` (GH #485, `ADR-SYS-HARNESS-001` decisions 1
//! and 2, `REQ-TRS-HARNESS-001`, `REQ-TRS-HARNESS-002`).
//!
//! A harness's own file tools (Claude Code's Write/Edit, …) do not go through syscribe's guarded-write engine, so
//! `[agents] protected_paths` is not enforced on them. `guard` answers "may an agent write these files?" with the
//! exact rule the write guard applies: [`Policy::check_path`] on the path spelled relative to the repository and to
//! the model root ([`crate::policy_gate::path_candidates`]). A path outside both is allowed: the policy covers the
//! project only.
//!
//! `--hook claude-code` is the adapter for Claude Code's `PreToolUse` hook: it reads the hook input on stdin,
//! takes the file path of a Write/Edit/MultiEdit/NotebookEdit call, and answers in the hook's own format —
//! nothing at all to allow (never an explicit `allow`, which would bypass the user's permission prompts), and a
//! `permissionDecision: "deny"` object to block. Any internal error exits 2, which Claude Code treats as a block:
//! a broken guard fails closed. The hook parses `.syscribe.toml` only; it never loads the model.
//!
//! Shell commands are not parsed (decision 2): a protected file changed through a shell is caught at commit time.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use syscribe_model::agent_policy::{self, Policy};

pub const USAGE: &str = "Usage: syscribe [-m <root>] guard <path>... [--json]\n       syscribe [-m <root>] guard --hook claude-code    (reads the PreToolUse hook input on stdin)";

/// The harnesses `--hook` has an adapter for.
pub const HARNESSES: &[&str] = &["claude-code"];

/// Claude Code tools that write a file, and so are checked. `MultiEdit` is not documented any more but older
/// clients send it with a `file_path`.
const CLAUDE_WRITE_TOOLS: &[&str] = &["Write", "Edit", "MultiEdit", "NotebookEdit"];

/// The answer for one path.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// The policy does not protect it. `outside` when it lies outside the repository and the model.
    Allowed { outside: bool },
    /// A `protected_paths` glob covers it.
    Refused { pattern: String, reason: String },
}

/// What `guard` needs: the policy and the two roots, read from `.syscribe.toml` alone.
pub struct Guard {
    policy: Option<Policy>,
    model_root: PathBuf,
    git_root: Option<PathBuf>,
}

impl Guard {
    /// Read the policy of the model at `model_root`. `Err` when the model directory is missing or its
    /// `.syscribe.toml` exists but cannot be read or parsed — the guard must not guess then.
    pub fn load(model_root: &Path) -> Result<Guard, String> {
        if !model_root.is_dir() {
            return Err(format!("model path {} is not a directory (pass -m <model>)", model_root.display()));
        }
        let toml_path = model_root.join(".syscribe.toml");
        if toml_path.exists() {
            let text = std::fs::read_to_string(&toml_path).map_err(|e| format!("cannot read {}: {e}", toml_path.display()))?;
            text.parse::<toml::Table>().map_err(|e| format!("cannot parse {}: {e}", toml_path.display()))?;
        }
        let abs = std::fs::canonicalize(model_root).map_err(|e| format!("{}: {e}", model_root.display()))?;
        Ok(Guard { policy: agent_policy::load(model_root), git_root: syscribe_model::config::detect_git_root(&abs), model_root: abs })
    }

    /// Is an `[agents]` table configured?
    pub fn configured(&self) -> bool {
        self.policy.is_some()
    }

    /// May an agent write `path` (absolute, or relative to the working directory)?
    pub fn check(&self, path: &Path) -> Verdict {
        let Some(p) = self.policy.as_ref().filter(|p| !p.protected_paths.is_empty()) else { return Verdict::Allowed { outside: false } };
        let candidates = crate::policy_gate::path_candidates(&self.model_root, self.git_root.as_deref(), path);
        if candidates.is_empty() {
            return Verdict::Allowed { outside: true };
        }
        match p.check_path(&candidates) {
            Ok(()) => Verdict::Allowed { outside: false },
            Err(r) => Verdict::Refused { pattern: p.protecting_pattern(&candidates).unwrap_or_default().to_string(), reason: r.to_string() },
        }
    }
}

/// A path written with `\` separators (a Windows client) in `/` form, made absolute against `cwd` when relative.
/// A drive-letter path on a host that is not Windows cannot be inside this repository and is kept as it is.
pub fn normalise(raw: &str, cwd: Option<&Path>) -> PathBuf {
    let s = raw.replace('\\', "/");
    let p = PathBuf::from(&s);
    let drive = s.len() >= 3 && s.as_bytes()[0].is_ascii_alphabetic() && &s[1..3] == ":/";
    if p.is_absolute() || drive {
        return p;
    }
    match cwd {
        Some(c) => c.join(p),
        None => p,
    }
}

/// `guard` with the tokens after it. Returns the exit code.
pub fn cmd_guard(model_root: &Path, args: &[String]) -> i32 {
    let hook = args.iter().position(|a| a == "--hook");
    if let Some(i) = hook {
        // A hook that cannot even be parsed fails closed: exit 2 blocks the tool call.
        let Some(harness) = args.get(i + 1).filter(|h| !h.starts_with('-')) else {
            eprintln!("guard: --hook expects a harness ({})\n{USAGE}", HARNESSES.join(", "));
            return 2;
        };
        if let Some(extra) = args.iter().enumerate().find(|(k, _)| *k != i && *k != i + 1).map(|(_, a)| a) {
            eprintln!("guard: --hook reads the paths from stdin; unexpected argument '{extra}'\n{USAGE}");
            return 2;
        }
        let mut input = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut input) {
            eprintln!("guard: cannot read the hook input: {e}");
            return 2;
        }
        return match harness.as_str() {
            "claude-code" => claude_code_hook(model_root, &input),
            other => {
                eprintln!("guard: no hook adapter for '{other}' (supported: {})", HARNESSES.join(", "));
                2
            }
        };
    }

    if let Err(m) = crate::cliargs::check_known_options("guard", args) {
        eprintln!("{m}\n{USAGE}");
        return 1;
    }
    let json_out = args.iter().any(|a| a == "--json");
    let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    if paths.is_empty() {
        eprintln!("guard: name at least one path\n{USAGE}");
        return 1;
    }
    let guard = match Guard::load(model_root) {
        Ok(g) => g,
        Err(m) => {
            eprintln!("guard: {m}");
            return 1;
        }
    };
    let verdicts: Vec<(&String, Verdict)> = paths.iter().map(|p| (*p, guard.check(&normalise(p, None)))).collect();
    let refused = verdicts.iter().filter(|(_, v)| matches!(v, Verdict::Refused { .. })).count();
    if json_out {
        let entries: Vec<Value> = verdicts
            .iter()
            .map(|(p, v)| match v {
                Verdict::Allowed { outside } => json!({"path": p, "allowed": true, "outsideRepository": outside}),
                Verdict::Refused { pattern, reason } => json!({"path": p, "allowed": false, "rule": "protected_paths", "pattern": pattern, "reason": reason}),
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"schemaVersion": "1.0", "configured": guard.configured(), "allowed": refused == 0, "paths": entries})).unwrap_or_default()
        );
    } else {
        for (p, v) in &verdicts {
            match v {
                Verdict::Allowed { outside: true } => println!("allowed  {p}  (outside the repository)"),
                Verdict::Allowed { .. } => println!("allowed  {p}"),
                Verdict::Refused { reason, .. } => {
                    println!("refused  {p}");
                    eprintln!("Refusing: {reason}");
                }
            }
        }
    }
    if refused > 0 {
        1
    } else {
        0
    }
}

/// The path a Claude Code tool call writes, if the tool is one that writes a file. `Ok(None)` for any other tool.
/// `Err` for a write tool whose input names no path.
fn claude_code_target(tool: &str, tool_input: &Value) -> Result<Option<String>, String> {
    if !CLAUDE_WRITE_TOOLS.contains(&tool) {
        return Ok(None);
    }
    // NotebookEdit's path field is not documented: take `notebook_path`, else `file_path`.
    let keys: &[&str] = if tool == "NotebookEdit" { &["notebook_path", "file_path"] } else { &["file_path"] };
    keys.iter()
        .find_map(|k| tool_input.get(*k).and_then(Value::as_str).filter(|s| !s.trim().is_empty()))
        .map(|s| Some(s.to_string()))
        .ok_or_else(|| format!("{tool} call has no {} in tool_input", keys.join(" or ")))
}

/// Answer one Claude Code `PreToolUse` hook input. Returns the exit code; prints the decision on stdout.
pub fn claude_code_hook(model_root: &Path, input: &str) -> i32 {
    let payload: Value = match serde_json::from_str(input) {
        Ok(v @ Value::Object(_)) => v,
        Ok(_) => {
            eprintln!("guard: the hook input is not a JSON object");
            return 2;
        }
        Err(e) => {
            eprintln!("guard: cannot parse the hook input as JSON: {e}");
            return 2;
        }
    };
    let Some(tool) = payload.get("tool_name").and_then(Value::as_str) else {
        eprintln!("guard: the hook input has no tool_name");
        return 2;
    };
    let target = match claude_code_target(tool, payload.get("tool_input").unwrap_or(&Value::Null)) {
        Ok(Some(t)) => t,
        Ok(None) => return 0,
        Err(m) => {
            eprintln!("guard: {m}");
            return 2;
        }
    };
    let guard = match Guard::load(model_root) {
        Ok(g) => g,
        Err(m) => {
            eprintln!("guard: {m}");
            return 2;
        }
    };
    let cwd = payload.get("cwd").and_then(Value::as_str).map(PathBuf::from).or_else(|| std::env::current_dir().ok());
    match guard.check(&normalise(&target, cwd.as_deref())) {
        Verdict::Allowed { .. } => 0,
        Verdict::Refused { reason, .. } => {
            let reason = format!(
                "syscribe guard: {reason} Check a path before editing with `syscribe guard <path>`; `syscribe policy` lists the rules."
            );
            println!(
                "{}",
                json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}})
            );
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalise_turns_backslashes_and_joins_relative_paths() {
        assert_eq!(normalise("model\\Safety\\X.md", Some(Path::new("/repo"))), PathBuf::from("/repo/model/Safety/X.md"));
        assert_eq!(normalise("/abs/x.md", Some(Path::new("/repo"))), PathBuf::from("/abs/x.md"));
        assert_eq!(normalise("C:\\work\\x.md", Some(Path::new("/repo"))), PathBuf::from("C:/work/x.md"));
    }

    #[test]
    fn only_write_tools_name_a_target() {
        let input = json!({"file_path": "/r/a.md", "notebook_path": "/r/n.ipynb"});
        assert_eq!(claude_code_target("Read", &input), Ok(None));
        assert_eq!(claude_code_target("Bash", &json!({"command": "rm -rf x"})), Ok(None));
        assert_eq!(claude_code_target("Write", &input), Ok(Some("/r/a.md".into())));
        assert_eq!(claude_code_target("MultiEdit", &input), Ok(Some("/r/a.md".into())));
        assert_eq!(claude_code_target("NotebookEdit", &input), Ok(Some("/r/n.ipynb".into())));
        assert_eq!(claude_code_target("NotebookEdit", &json!({"file_path": "/r/n.ipynb"})), Ok(Some("/r/n.ipynb".into())));
        assert!(claude_code_target("Edit", &json!({})).is_err());
    }
}
