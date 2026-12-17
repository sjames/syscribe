//! GH #485 (`ADR-SYS-HARNESS-001` decision 3, `REQ-TRS-HARNESS-003`, `TC-TRS-HARNESS-003`): a claim lasts
//! `[agents] claim_ttl` (default 24h) from `claimedAt`. An expired claim no longer holds the item for `next`, no
//! longer counts as active work for `W311`, and is taken over by another agent's `claim`.
//!
//! Time is controlled through the lease, not the clock: claims are dated 2026-01-01, which is long past under the
//! default 24h and still live under `claim_ttl = "36500d"`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

const OLD: &str = "2026-01-01T00:00:00Z";
const LONG: &str = "[agents]\nclaim_ttl = \"36500d\"\n";

fn model(toml: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!("syscribe-lease-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    w(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    w(&root, "Req/REQ-LS-001.md", "---\ntype: Requirement\nid: REQ-LS-001\nname: R\nstatus: draft\nreqDomain: software\nreqClass: system\n---\nThe tool shall do it.\n");
    if !toml.is_empty() {
        w(&root, ".syscribe.toml", toml);
    }
    root
}

fn w(root: &Path, rel: &str, c: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, c).unwrap();
}

fn pi(root: &Path, id: &str, extra: &str) {
    w(root, &format!("Plan/{id}.md"), &format!("---\ntype: PlanningItem\nid: {id}\nname: {id}\nitemType: task\nachieves: [REQ-LS-001]\n{extra}---\n"));
}

fn claimed(root: &Path, id: &str, by: &str) {
    pi(root, id, &format!("status: todo\nclaimedBy: {by}\nclaimedAt: \"{OLD}\"\n"));
}

fn run(root: &Path, args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn read(root: &Path, id: &str) -> String {
    std::fs::read_to_string(root.join(format!("Plan/{id}.md"))).unwrap()
}

#[test]
fn another_agents_claim_takes_over_an_expired_claim_and_says_so() {
    let m = model("");
    claimed(&m, "PI-LS-001", "agent-1");
    let (out, err, code) = run(&m, &["claim", "PI-LS-001", "--by", "agent-2"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("took over PI-LS-001's expired claim by agent-1 (claimed {OLD})")), "{out}");
    let after = read(&m, "PI-LS-001");
    assert!(after.contains("claimedBy: agent-2"), "{after}");
    assert!(!after.contains(OLD), "claimedAt is refreshed: {after}");
}

#[test]
fn a_dry_run_takeover_says_what_it_would_do_and_writes_nothing() {
    let m = model("");
    claimed(&m, "PI-LS-001", "agent-1");
    let before = read(&m, "PI-LS-001");
    let (out, err, code) = run(&m, &["claim", "PI-LS-001", "--by", "agent-2", "--dry-run"]);
    assert_eq!(code, 0, "{err}");
    assert!(format!("{out}{err}").contains("Would take over PI-LS-001's expired claim by agent-1"), "{out}{err}");
    assert_eq!(read(&m, "PI-LS-001"), before);
}

#[test]
fn a_live_claim_still_refuses_another_agent_and_says_when_it_expires() {
    let m = model(LONG);
    claimed(&m, "PI-LS-001", "agent-1");
    let before = read(&m, "PI-LS-001");
    let (_, err, code) = run(&m, &["claim", "PI-LS-001", "--by", "agent-2"]);
    assert_eq!(code, 1);
    assert!(err.contains("already claimed by 'agent-1'") && err.contains("claim_ttl 36500d"), "{err}");
    assert_eq!(read(&m, "PI-LS-001"), before);
}

#[test]
fn the_same_claimant_refreshes_whether_or_not_the_claim_expired() {
    for toml in ["", LONG] {
        let m = model(toml);
        claimed(&m, "PI-LS-001", "agent-1");
        let (out, err, code) = run(&m, &["claim", "PI-LS-001", "--by", "agent-1"]);
        assert_eq!(code, 0, "{err}");
        assert!(!out.contains("took over"), "{out}");
        assert!(!read(&m, "PI-LS-001").contains(OLD), "claimedAt refreshed");
    }
}

#[test]
fn a_tiny_ttl_expires_a_fresh_claim() {
    let m = model("[agents]\nclaim_ttl = \"1s\"\n");
    pi(&m, "PI-LS-001", "status: todo\n");
    assert_eq!(run(&m, &["claim", "PI-LS-001", "--by", "agent-1"]).2, 0);
    assert_eq!(run(&m, &["claim", "PI-LS-001", "--by", "agent-2"]).2, 1, "still live right after claiming");
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let (out, err, code) = run(&m, &["claim", "PI-LS-001", "--by", "agent-2"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("took over PI-LS-001's expired claim by agent-1"), "{out}");
}

fn next_json(m: &Path) -> Value {
    let (out, err, _) = run(m, &["next", "--json", "--limit", "20"]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"))
}

#[test]
fn next_offers_an_item_whose_claim_expired_and_marks_it() {
    let m = model("");
    claimed(&m, "PI-LS-001", "agent-1");
    let v = next_json(&m);
    let c = v["candidates"].as_array().unwrap().iter().find(|c| c["id"] == "PI-LS-001").unwrap_or_else(|| panic!("offered: {v}"));
    assert_eq!(c["expiredClaim"]["by"], "agent-1");
    assert_eq!(c["expiredClaim"]["at"], OLD);
    assert!(c["hazards"].to_string().contains("expired claim by agent-1"), "{c}");

    let m = model(LONG);
    claimed(&m, "PI-LS-001", "agent-1");
    let v = next_json(&m);
    assert!(v["skipped"].as_array().unwrap().iter().any(|s| s["id"] == "PI-LS-001" && s["reason"] == "claimed by agent-1"), "{v}");
}

fn w311(m: &Path) -> usize {
    let (out, _, _) = run(m, &["validate", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    v.as_array().unwrap().iter().filter(|f| f["code"] == "W311").count()
}

#[test]
fn an_expired_claim_is_not_active_work_for_w311() {
    let m = model("");
    claimed(&m, "PI-LS-001", "agent-1");
    pi(&m, "PI-LS-002", "status: in_progress\n");
    assert_eq!(w311(&m), 0);
    let m = model(LONG);
    claimed(&m, "PI-LS-001", "agent-1");
    pi(&m, "PI-LS-002", "status: in_progress\n");
    assert_eq!(w311(&m), 1);
}

#[test]
fn show_and_list_json_mark_an_expired_claim() {
    let m = model("");
    claimed(&m, "PI-LS-001", "agent-1");
    let (out, _, _) = run(&m, &["show", "PI-LS-001"]);
    assert!(out.contains(&format!("| **claimedAt** | {OLD} (expired")), "{out}");
    let (out, _, _) = run(&m, &["list", "PlanningItem", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["claimExpired"], true, "{v}");

    let m = model(LONG);
    claimed(&m, "PI-LS-001", "agent-1");
    let (out, _, _) = run(&m, &["show", "PI-LS-001"]);
    assert!(out.contains(&format!("| **claimedAt** | {OLD} |")), "{out}");
    let (out, _, _) = run(&m, &["list", "PlanningItem", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["claimExpired"], false, "{v}");
}

#[test]
fn a_malformed_claim_ttl_is_a_w762_and_the_default_applies() {
    let m = model("[agents]\nclaim_ttl = \"forever\"\n");
    claimed(&m, "PI-LS-001", "agent-1");
    let (out, _, _) = run(&m, &["validate", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    let f = v.as_array().unwrap().iter().find(|f| f["code"] == "W762").unwrap_or_else(|| panic!("W762: {v}"));
    assert!(f["message"].as_str().unwrap().contains("claim_ttl"), "{f}");
    // The default 24h applies, so the 2026-01-01 claim has expired.
    assert_eq!(run(&m, &["claim", "PI-LS-001", "--by", "agent-2"]).2, 0);
    let (out, _, _) = run(&m, &["policy", "--json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["claimTtl"], "1d");
}
