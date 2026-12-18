//! TC-TRS-HARNESS-005 (GH #485, `REQ-TRS-HARNESS-005`): `check-staged --commit-msg <file>`, the commit-time backstop
//! for `[agents] protected_paths`, and its `commit-msg` hook, against throwaway git repositories.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const POLICY: &str = "[agents]\nprotected_paths = [\"model/Safety/**\"]\nactors = [\"agent-*\"]\n";
const PART: &str = "---\ntype: PartDef\nname: Hazard\n---\n\nA part.\n";

struct Repo {
    root: PathBuf,
}

impl Repo {
    fn new(policy: &str) -> Repo {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-cmsg-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let r = Repo { root };
        r.git(&["init", "-q", "-b", "main"]);
        r.git(&["config", "user.email", "person@example.com"]);
        r.git(&["config", "user.name", "Pat Person"]);
        r.git(&["config", "commit.gpgsign", "false"]);
        r.write("model/_index.md", "---\ntype: Package\nname: Root\n---\n");
        r.write("model/.syscribe.toml", policy);
        r.write("model/Safety/_index.md", "---\ntype: Package\nname: Safety\n---\n");
        r.write("model/Safety/Hazard.md", PART);
        r.write("model/Design/_index.md", "---\ntype: Package\nname: Design\n---\n");
        r.write("model/Design/Pump.md", "---\ntype: PartDef\nname: Pump\n---\n\nA pump.\n");
        r.write("README.md", "hello\n");
        r.git(&["add", "-A"]);
        r.git(&["commit", "-q", "-m", "base"]);
        r
    }
    fn model(&self) -> PathBuf {
        self.root.join("model")
    }
    fn git(&self, args: &[&str]) {
        let o = Command::new("git").arg("-C").arg(&self.root).args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn stage_edit(&self, rel: &str) {
        let p = self.root.join(rel);
        let old = std::fs::read_to_string(&p).unwrap_or_default();
        std::fs::write(&p, format!("{old}\nEdited.\n")).unwrap();
        self.git(&["add", rel]);
    }
    fn message(&self, text: &str) -> PathBuf {
        let p = self.root.join(".git").join("TEST_MSG");
        std::fs::write(&p, text).unwrap();
        p
    }
    /// `check-staged --commit-msg` with the author git would export to the hook.
    fn commit_msg(&self, msg: &str, author: Option<&str>) -> (String, String, i32) {
        let file = self.message(msg);
        let mut c = Command::new(env!("CARGO_BIN_EXE_syscribe"));
        c.current_dir(&self.root).arg("-m").arg(self.model()).arg("check-staged").arg("--commit-msg").arg(&file);
        if let Some(a) = author {
            c.env("GIT_AUTHOR_NAME", a).env("GIT_AUTHOR_EMAIL", format!("{a}@example.com"));
        }
        let o = c.output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }
    fn check(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&self.root).arg("-m").arg(self.model()).arg("check-staged").args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }
    fn head(&self) -> String {
        String::from_utf8_lossy(&Command::new("git").arg("-C").arg(&self.root).args(["rev-parse", "HEAD"]).output().unwrap().stdout).trim().to_string()
    }
    /// A real `git commit`, hooks and all, with the test binary on PATH.
    fn git_commit(&self, args: &[&str], author: Option<&str>) -> (i32, String) {
        let bin = Path::new(env!("CARGO_BIN_EXE_syscribe")).parent().unwrap().to_path_buf();
        let mut c = Command::new("git");
        c.arg("-C").arg(&self.root).arg("commit").arg("-q").args(args).env("PATH", format!("{}:/usr/bin:/bin", bin.display()));
        if let Some(a) = author {
            c.env("GIT_AUTHOR_NAME", a).env("GIT_AUTHOR_EMAIL", format!("{a}@example.com"));
        }
        let o = c.output().unwrap();
        (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const AGENT_MSG: &str = "Fix the hazard\n\nSyscribe-Actor: agent-7\n";

#[test]
fn an_agent_commit_by_trailer_touching_a_protected_path_is_refused() {
    let r = Repo::new(POLICY);
    r.stage_edit("model/Safety/Hazard.md");
    let (out, err, code) = r.commit_msg(AGENT_MSG, None);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("model/Safety/Hazard.md"), "names the path: {err}");
    assert!(err.contains("protected_paths") && err.contains("`model/Safety/**`"), "names the rule and the glob: {err}");
    assert!(err.contains("agent-7"), "names the agent: {err}");
    assert!(err.contains("Syscribe-As: human") && err.contains("person"), "says how a person commits it: {err}");
    // Comment lines and text below the scissors are not the message.
    let (_o, _e, code) = r.commit_msg("Fix\n# Syscribe-Actor: agent-7\n", None);
    assert_eq!(code, 0, "a commented trailer is not a trailer");
    let (_o, _e, code) = r.commit_msg("Fix\n# ------------------------ >8 ------------------------\ndiff\nSyscribe-Actor: agent-7\n", None);
    assert_eq!(code, 0, "below the scissors is the diff, not the message");
    // --json for scripts.
    let file = r.message(AGENT_MSG);
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&r.root).arg("-m").arg(r.model()).args(["check-staged", "--json", "--commit-msg"]).arg(&file).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&o.stdout)));
    assert_eq!(v["ok"], false);
    assert_eq!(v["agent"], "agent-7");
    assert_eq!(v["refused"][0]["path"], "model/Safety/Hazard.md");
    assert_eq!(v["refused"][0]["pattern"], "model/Safety/**");
}

#[test]
fn the_same_commit_by_a_person_is_accepted() {
    let r = Repo::new(POLICY);
    r.stage_edit("model/Safety/Hazard.md");
    let (out, err, code) = r.commit_msg("Fix the hazard\n", Some("Pat Person"));
    assert_eq!(code, 0, "{out}\n{err}");
    // A tool commit made with --as-human carries the actor and says so.
    let (out, err, code) = r.commit_msg("Fix\n\nSyscribe-Actor: pat\nSyscribe-As: human\n", None);
    assert_eq!(code, 0, "{out}\n{err}");
}

#[test]
fn an_author_matching_actors_is_refused_unless_the_message_says_human() {
    let r = Repo::new(POLICY);
    r.stage_edit("model/Safety/Hazard.md");
    let (out, err, code) = r.commit_msg("Fix the hazard\n", Some("agent-bot"));
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("agent-bot") && err.contains("[agents] actors"), "{err}");
    let (_o, _e, code) = r.commit_msg("Fix the hazard\n\nSyscribe-As: human\n", Some("agent-bot"));
    assert_eq!(code, 0, "the audit's rule: Syscribe-As: human wins");
    // A deletion is a change too.
    let r = Repo::new(POLICY);
    r.git(&["rm", "-q", "model/Safety/Hazard.md"]);
    assert_eq!(r.commit_msg("Remove\n", Some("agent-bot")).2, 1);
}

#[test]
fn an_unprotected_path_and_a_policy_without_protected_paths_are_fine() {
    let r = Repo::new(POLICY);
    r.stage_edit("model/Design/Pump.md");
    r.stage_edit("README.md");
    let (out, err, code) = r.commit_msg(AGENT_MSG, Some("agent-bot"));
    assert_eq!(code, 0, "{out}\n{err}");
    let r = Repo::new("[agents]\nactors = [\"agent-*\"]\n");
    r.stage_edit("model/Safety/Hazard.md");
    assert_eq!(r.commit_msg(AGENT_MSG, None).2, 0);
    let r = Repo::new("");
    r.stage_edit("model/Safety/Hazard.md");
    assert_eq!(r.commit_msg(AGENT_MSG, None).2, 0, "no [agents] table: nothing to enforce");
    // Nothing staged.
    let r = Repo::new(POLICY);
    assert_eq!(r.commit_msg(AGENT_MSG, None).2, 0);
    // The model-relative spelling of a glob is matched too.
    let r = Repo::new("[agents]\nprotected_paths = [\"Safety/**\"]\n");
    r.stage_edit("model/Safety/Hazard.md");
    assert_eq!(r.commit_msg(AGENT_MSG, None).2, 1);
    // A missing message file is a usage problem, not a silent pass.
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&r.root).arg("-m").arg(r.model()).args(["check-staged", "--commit-msg", "/nonexistent/msg"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("cannot read"), "{}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn the_sidecar_exemption_follows_the_audit() {
    let exempt = "[agents]\nprotected_paths = [\".syscribe/**\"]\nsidecar_writers = [\"ingest-results\"]\n";
    let r = Repo::new(exempt);
    r.write("model/.syscribe/results.json", "{}\n");
    r.git(&["add", "-f", "model/.syscribe/results.json"]);
    assert_eq!(r.commit_msg(AGENT_MSG, None).2, 0, "exempt (the default): never reported");
    let command = format!("{exempt}sidecar_audit = \"command\"\n");
    let r = Repo::new(&command);
    r.write("model/.syscribe/results.json", "{}\n");
    r.git(&["add", "-f", "model/.syscribe/results.json"]);
    assert_eq!(r.commit_msg(AGENT_MSG, None).2, 1, "a hand edit committed by an agent");
    assert_eq!(r.commit_msg("syscribe: ingest-results r.json\n\nSyscribe-Command: ingest-results r.json\nSyscribe-Actor: agent-7\n", None).2, 0, "the listed writer's own commit");
}

#[test]
fn the_installed_commit_msg_hook_refuses_an_agent_commit_and_passes_a_person() {
    let r = Repo::new(POLICY);
    let (out, err, code) = r.check(&["--install-hook"]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("pre-commit") && out.contains("commit-msg"), "{out}");
    let hook = r.root.join(".git/hooks/commit-msg");
    let script = std::fs::read_to_string(&hook).unwrap();
    assert!(script.contains("# syscribe:check-staged") && script.contains("--commit-msg"), "{script}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert!(std::fs::metadata(&hook).unwrap().permissions().mode() & 0o111 != 0);
    }
    let before = r.head();
    r.stage_edit("model/Safety/Hazard.md");
    let (code, out) = r.git_commit(&["-m", "Fix the hazard", "-m", "Syscribe-Actor: agent-7"], None);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("model/Safety/Hazard.md") && out.contains("model/Safety/**"), "{out}");
    assert_eq!(r.head(), before, "nothing was committed");
    let (code, out) = r.git_commit(&["-m", "Fix the hazard"], Some("agent-bot"));
    assert_ne!(code, 0, "{out}");
    assert_eq!(r.head(), before);
    let (code, out) = r.git_commit(&["-m", "Fix the hazard"], None);
    assert_eq!(code, 0, "a person commits it: {out}");
    assert_ne!(r.head(), before);
    // Reinstalling its own hooks is fine.
    assert_eq!(r.check(&["--install-hook"]).2, 0);
    // A hooks path is honoured for both hooks.
    let r = Repo::new(POLICY);
    r.git(&["config", "core.hooksPath", ".githooks"]);
    assert_eq!(r.check(&["--install-hook"]).2, 0);
    assert!(r.root.join(".githooks/commit-msg").exists() && r.root.join(".githooks/pre-commit").exists());
}

#[test]
fn install_hook_never_overwrites_a_foreign_commit_msg_hook() {
    let r = Repo::new(POLICY);
    let hook = r.root.join(".git/hooks/commit-msg");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\necho mine\n").unwrap();
    let (out, err, code) = r.check(&["--install-hook"]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("not installed by syscribe") && err.contains("check-staged --commit-msg"), "{err}");
    assert_eq!(std::fs::read_to_string(&hook).unwrap(), "#!/bin/sh\necho mine\n");
    assert!(r.root.join(".git/hooks/pre-commit").exists(), "the other hook is still installed");
}

#[test]
fn plain_check_staged_names_protected_paths_without_refusing() {
    let r = Repo::new(POLICY);
    r.stage_edit("model/Safety/Hazard.md");
    let (out, err, code) = r.check(&[]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("model/Safety/Hazard.md") && out.contains("protected"), "{out}");
    let (out, _e, code) = r.check(&["--json"]);
    assert_eq!(code, 0);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(v["protectedPaths"][0]["path"], "model/Safety/Hazard.md");
    // Outside the model too: the README is protected by a repository-relative glob.
    let r = Repo::new("[agents]\nprotected_paths = [\"README.md\"]\n");
    r.stage_edit("README.md");
    let (out, _e, code) = r.check(&[]);
    assert_eq!(code, 0);
    assert!(out.contains("README.md") && out.contains("protected"), "{out}");
}
