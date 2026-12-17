//! `next-id --reserve` (GH #432, REQ-TRS-IDRESERVE-001; TC-TRS-IDRESERVE-001).
//!
//! Reserved ids are recorded in `<git common dir>/syscribe/reserved-ids.json` (outside git:
//! `<model>/.syscribe/reserved-ids.json`), keyed by the model root's path in the repository, and
//! skipped by every later `next-id`. Drives the real binary, several processes at once for the
//! concurrency check.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

/// A fresh directory under the system temp dir. `GIT_CEILING_DIRECTORIES` (set on every spawned
/// process) keeps git from finding a repository above it.
fn tempdir(tag: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-idres-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p.canonicalize().unwrap()
}

fn ceiling() -> String {
    std::env::temp_dir().canonicalize().unwrap().display().to_string()
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn cmd(model: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_syscribe"));
    c.env("GIT_CEILING_DIRECTORIES", ceiling()).arg("-m").arg(model).args(args);
    c
}

fn out3(o: Output) -> (String, String, i32) {
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn run(model: &Path, args: &[&str]) -> (String, String, i32) {
    out3(cmd(model, args).output().expect("spawn syscribe"))
}

fn ok(model: &Path, args: &[&str]) -> String {
    let (out, err, code) = run(model, args);
    assert_eq!(code, 0, "{args:?}\nstdout: {out}\nstderr: {err}");
    out
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git")
        .env("GIT_CEILING_DIRECTORIES", ceiling())
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

fn requirement(id: &str) -> String {
    format!("---\ntype: Requirement\nid: {id}\nname: \"Requirement {id}\"\nstatus: draft\nreqDomain: software\nreqClass: system\n---\n\nThe system shall do {id}.\n")
}

/// A model with `REQ-AA-001` and `REQ-AA-002`, at `<dir>/<sub>` (or `dir` itself when `sub` is empty).
fn model_at(dir: &Path, sub: &str) -> PathBuf {
    let m = if sub.is_empty() { dir.to_path_buf() } else { dir.join(sub) };
    write(&m, "_index.md", "---\ntype: Package\nname: Fx\n---\n\nRoot.\n");
    for id in ["REQ-AA-001", "REQ-AA-002"] {
        write(&m, &format!("Requirements/{id}.md"), &requirement(id));
    }
    m
}

/// A git repository holding a model under `model/`, committed.
fn repo(tag: &str) -> (PathBuf, PathBuf) {
    let dir = tempdir(tag);
    let m = model_at(&dir, "model");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "init"]);
    (dir, m)
}

fn lines(s: &str) -> Vec<String> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn listed(model: &Path) -> Vec<Value> {
    let v: Value = serde_json::from_str(&ok(model, &["next-id", "--list-reserved", "--json"])).unwrap();
    v.as_array().cloned().unwrap_or_else(|| panic!("not an array: {v}"))
}

#[test]
fn concurrent_reservations_never_return_the_same_id() {
    let (_dir, m) = repo("conc");
    let children: Vec<_> = (0..8)
        .map(|i| cmd(&m, &["next-id", "REQ-AA", "--reserve", "--count", "2", "--by", &format!("agent-{i}")]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap())
        .collect();
    let mut all: Vec<String> = Vec::new();
    for c in children {
        let (out, err, code) = out3(c.wait_with_output().unwrap());
        assert_eq!(code, 0, "{out}\n{err}");
        let got = lines(&out);
        assert_eq!(got.len(), 2, "{out}");
        all.extend(got);
    }
    let unique: BTreeSet<&String> = all.iter().collect();
    assert_eq!(unique.len(), 16, "duplicate ids handed out: {all:?}");
    let want: BTreeSet<String> = (3..=18).map(|n| format!("REQ-AA-{n:03}")).collect();
    assert_eq!(unique.into_iter().cloned().collect::<BTreeSet<_>>(), want);
    assert_eq!(listed(&m).len(), 16);
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-019"]);
}

#[test]
fn a_reserved_id_is_not_offered_again() {
    let (dir, m) = repo("skip");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve", "--by", "agent-1"])), ["REQ-AA-003"]);
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-004"], "a plain next-id skips it");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve"])), ["REQ-AA-004"]);
    let l = listed(&m);
    assert_eq!(l.len(), 2, "{l:?}");
    assert_eq!(l[0]["id"], "REQ-AA-003");
    assert_eq!(l[0]["by"], "agent-1");
    let at = l[0]["at"].as_str().unwrap();
    assert!(at.len() == 20 && at.ends_with('Z') && at.as_bytes()[10] == b'T', "RFC 3339 UTC: {at}");
    assert!(l[0]["expiresAt"].as_str().is_some(), "{l:?}");
    assert!(l[1]["by"].is_null(), "{l:?}");
    // Another prefix is not affected.
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-BB"])), ["REQ-BB-001"]);
    // The text listing names id and owner.
    let text = ok(&m, &["next-id", "--list-reserved"]);
    assert!(text.contains("REQ-AA-003") && text.contains("agent-1"), "{text}");
    // The store is in the git common dir and nothing in the work tree changed.
    let store: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".git/syscribe/reserved-ids.json")).unwrap()).unwrap();
    assert!(store.to_string().contains("REQ-AA-003"), "{store}");
    assert!(store["models"]["model"].is_array(), "keyed by the model root's path in the repository: {store}");
    let st = Command::new("git").arg("-C").arg(&dir).args(["status", "--porcelain"]).output().unwrap();
    assert!(st.stdout.is_empty(), "work tree changed: {}", String::from_utf8_lossy(&st.stdout));
}

#[test]
fn a_reservation_ends_when_its_element_exists() {
    let (dir, m) = repo("exists");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve", "--count", "2"])), ["REQ-AA-003", "REQ-AA-004"]);
    write(&m, "Requirements/REQ-AA-003.md", &requirement("REQ-AA-003"));
    // Pruned by the next run, reserving or not.
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-005"]);
    let ids: Vec<Value> = listed(&m).iter().map(|r| r["id"].clone()).collect();
    assert_eq!(ids, [json!("REQ-AA-004")]);
    let store = std::fs::read_to_string(dir.join(".git/syscribe/reserved-ids.json")).unwrap();
    assert!(!store.contains("REQ-AA-003"), "{store}");
}

#[test]
fn release_frees_a_reservation() {
    let (_dir, m) = repo("release");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve"])), ["REQ-AA-003"]);
    let out = ok(&m, &["next-id", "--release", "REQ-AA-003"]);
    assert!(out.contains("REQ-AA-003"), "{out}");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-003"]);
    assert!(listed(&m).is_empty());
    let (out, err, code) = run(&m, &["next-id", "--release", "REQ-AA-003"]);
    assert_eq!(code, 1, "releasing an id that is not reserved: {out}{err}");
    assert!(err.contains("not reserved"), "{err}");
}

#[test]
fn a_reservation_expires_after_the_ttl() {
    let (_dir, m) = repo("ttl");
    write(&m, ".syscribe.toml", "[ids]\nreservation_ttl = \"3s\"\n");
    let ttl = std::time::Duration::from_secs(3);
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve"])), ["REQ-AA-003"]);
    let reserved = std::time::Instant::now();
    let (out, _, _) = run(&m, &["validate"]);
    // Only meaningful if validate finished inside the TTL (a loaded test run can be slow).
    if reserved.elapsed() < ttl {
        assert!(!out.contains("I012"), "not expired yet:\n{out}");
    }
    let wait = (ttl + std::time::Duration::from_millis(1100)).saturating_sub(reserved.elapsed());
    std::thread::sleep(wait);
    // `validate` reports the expired reservation with no element (info, exit unaffected).
    let (out, _, _) = run(&m, &["validate"]);
    assert!(out.lines().any(|l| l.contains("I012") && l.contains("REQ-AA-003")), "{out}");
    // `next-id` prunes it and offers the id again.
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-003"]);
    assert!(listed(&m).is_empty());
    let (out, _, _) = run(&m, &["validate"]);
    assert!(!out.contains("I012"), "{out}");
}

#[test]
fn a_malformed_ttl_is_a_config_warning_and_the_default_applies() {
    let (_dir, m) = repo("badttl");
    write(&m, ".syscribe.toml", "[ids]\nreservation_ttl = \"soon\"\n");
    let (out, _, _) = run(&m, &["validate"]);
    assert!(out.lines().any(|l| l.contains("W046") && l.contains("reservation_ttl")), "{out}");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve"])), ["REQ-AA-003"]);
    let l = listed(&m);
    assert_eq!(l.len(), 1, "the 24 h default keeps it: {l:?}");
}

#[test]
fn worktrees_of_one_clone_share_the_reservations() {
    let (dir, m) = repo("wt");
    let wt = dir.parent().unwrap().join(format!("{}-wt", dir.file_name().unwrap().to_string_lossy()));
    let _ = std::fs::remove_dir_all(&wt);
    git(&dir, &["worktree", "add", "-q", wt.to_str().unwrap()]);
    let m2 = wt.join("model");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve", "--by", "main"])), ["REQ-AA-003"]);
    assert_eq!(lines(&ok(&m2, &["next-id", "REQ-AA", "--reserve", "--by", "wt"])), ["REQ-AA-004"]);
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-005"]);
    assert_eq!(listed(&m2).len(), 2);
    assert!(!wt.join(".git/syscribe").exists() && !m2.join(".syscribe").exists());
    let _ = std::fs::remove_dir_all(&wt);
}

#[test]
fn two_model_roots_in_one_repository_keep_their_own_reservations() {
    let dir = tempdir("tworoots");
    let a = model_at(&dir, "a");
    let b = model_at(&dir, "b");
    git(&dir, &["init", "-q"]);
    assert_eq!(lines(&ok(&a, &["next-id", "REQ-AA", "--reserve"])), ["REQ-AA-003"]);
    assert_eq!(lines(&ok(&b, &["next-id", "REQ-AA"])), ["REQ-AA-003"], "b numbers its own ids");
    assert!(listed(&b).is_empty());
    assert_eq!(listed(&a).len(), 1);
}

#[test]
fn outside_git_the_store_is_under_the_model() {
    let dir = tempdir("nogit");
    let m = model_at(&dir, "");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA", "--reserve", "--count", "3"])), ["REQ-AA-003", "REQ-AA-004", "REQ-AA-005"]);
    let store = std::fs::read_to_string(m.join(".syscribe/reserved-ids.json")).expect("fallback store");
    assert!(store.contains("REQ-AA-005"), "{store}");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-006"]);
    // The store directory is not walked as part of the model.
    let (out, _, code) = run(&m, &["validate"]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_plain_next_id_creates_no_store() {
    let dir = tempdir("nostore");
    let m = model_at(&dir, "");
    assert_eq!(lines(&ok(&m, &["next-id", "REQ-AA"])), ["REQ-AA-003"]);
    assert!(!m.join(".syscribe").exists());
}

#[test]
fn usage_errors_exit_one() {
    let dir = tempdir("usage");
    let m = model_at(&dir, "");
    for args in [&["next-id", "REQ-AA", "--reserve", "--count", "0"][..], &["next-id", "REQ-AA", "--reserve", "--count", "x"], &["next-id", "REQ-AA", "--count", "2"], &["next-id", "--release"]] {
        let (out, err, code) = run(&m, args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
    }
}

#[test]
fn mcp_next_id_reserves() {
    let dir = tempdir("mcp");
    let m = model_at(&dir, "");
    let mut mcp = common::Mcp::start(&m);
    mcp.initialize();
    let r = mcp.call_tool("next_id", json!({"prefix": "REQ-AA", "reserve": true, "count": 2, "by": "agent-9"}));
    assert_eq!(r["ids"], json!(["REQ-AA-003", "REQ-AA-004"]), "{r}");
    assert_eq!(r["id"], "REQ-AA-003", "{r}");
    let r = mcp.call_tool("next_id", json!({"prefix": "REQ-AA"}));
    assert_eq!(r["id"], "REQ-AA-005", "{r}");
    let l = listed(&m);
    assert_eq!(l.len(), 2);
    assert_eq!(l[0]["by"], "agent-9");
}
