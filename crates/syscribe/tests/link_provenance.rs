//! TC-TRS-EVCODE-002..006 (GH #552, ADR-SYS-LINKPROV-001): evidence codes on trace links — the
//! `linkProvenance:` field, the opt-in coverage discount, reviews reserved to a person, and the
//! export / ingest round trip.

#[allow(dead_code)]
mod common;

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const REQUIRE: &str = "[traceability]\nrequire_reviewed_links = true\n";

struct Fx {
    root: PathBuf,
}

impl Drop for Fx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Fx {
    /// One approved leaf requirement, satisfied by `Arch::Brake` and verified by `TC-LP-001`, each with the given
    /// provenance entry for it (empty: none).
    fn new(config: &str, part: &str, tc: &str) -> Fx {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-linkprov-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let fx = Fx { root };
        let prov = |e: &str| if e.is_empty() { String::new() } else { format!("linkProvenance:\n  REQ-LP-001: {e}\n") };
        fx.write(".syscribe.toml", config);
        fx.write("_index.md", "---\ntype: Package\nname: Root\n---\n");
        fx.write("Reqs/REQ-LP-001.md", "---\ntype: Requirement\nid: REQ-LP-001\nname: Brake\nstatus: approved\nreqDomain: software\n---\n\nThe brake shall engage.\n");
        fx.write("Arch/Brake.md", &format!("---\ntype: PartDef\nname: Brake\nstatus: approved\ndomain: software\nsatisfies:\n  - REQ-LP-001\n{}---\n\nBrake.\n", prov(part)));
        fx.write(
            "Tests/TC-LP-001.md",
            &format!("---\ntype: TestCase\nid: TC-LP-001\nname: Brake test\nstatus: active\ntestLevel: L2\nverifies: [REQ-LP-001]\n{}---\n\n```gherkin\nFeature: F\n  Scenario: S\n    Given a\n    When b\n    Then c\n```\n", prov(tc)),
        );
        fx
    }
    fn write(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root.join(rel)).unwrap()
    }
    fn run(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&self.root).arg("-m").arg(&self.root).args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }
    fn ok(&self, args: &[&str]) -> String {
        let (out, err, code) = self.run(args);
        assert_eq!(code, 0, "{args:?}\n{out}\n{err}");
        out
    }
    fn findings(&self, code: &str) -> Vec<String> {
        let (out, _, _) = self.run(&["validate"]);
        out.lines().filter(|l| l.starts_with(&format!("| {code} |"))).map(String::from).collect()
    }
    fn json(&self, args: &[&str]) -> serde_json::Value {
        serde_json::from_str(&self.ok(args)).unwrap()
    }
}

const AGENT: &str = "{method: agent, by: agent-7}";

// ── REQ-TRS-EVCODE-002: the field ───────────────────────────────────────────

#[test]
fn a_well_formed_entry_raises_nothing_and_a_malformed_one_is_e332() {
    let fx = Fx::new("", AGENT, "");
    for c in ["E332", "W330", "W331", "W332", "W047"] {
        assert!(fx.findings(c).is_empty(), "{c}: {:?}", fx.findings(c));
    }
    for (bad, says) in [("{method: guess}", "guess"), ("{by: x}", "missing"), ("{method: agent, who: x}", "who"), ("x", "mapping"), ("{method: agent, check: {by: c, verdict: fine}}", "fine")] {
        let e = Fx::new("", bad, "").findings("E332");
        assert!(e.len() == 1 && e[0].contains(says) && e[0].contains("REQ-LP-001"), "{bad}: {e:?}");
    }
}

#[test]
fn an_entry_for_a_target_that_is_not_linked_is_w330() {
    let fx = Fx::new("", "", "");
    let p = fx.read("Arch/Brake.md").replace("---\n\nBrake", "linkProvenance:\n  REQ-LP-009: {method: manual}\n---\n\nBrake");
    fx.write("Arch/Brake.md", &p);
    assert_eq!(fx.findings("W330").len(), 1);
}

#[test]
fn recording_provenance_does_not_make_links_to_the_element_suspect() {
    let fx = Fx::new("", "", "");
    fx.write("Arch/Sub.md", "---\ntype: PartDef\nname: Sub\nsupertype: Arch::Brake\n---\n\nS.\n");
    fx.ok(&["suspect", "accept", "Arch::Sub", "Arch::Brake"]);
    fx.ok(&["link-review", "record", "Arch::Brake", "REQ-LP-001"]);
    assert!(fx.findings("W090").is_empty());
}

// ── REQ-TRS-EVCODE-003: the coverage discount ───────────────────────────────

#[test]
fn unreviewed_links_count_unless_the_project_asks_for_review() {
    let fx = Fx::new("", AGENT, AGENT);
    assert!(fx.findings("W002").is_empty() && fx.findings("W300").is_empty());
    let fx = Fx::new(REQUIRE, AGENT, AGENT);
    let (tc, part) = (fx.findings("W002"), fx.findings("W300"));
    assert!(tc.len() == 1 && tc[0].contains("TC-LP-001") && tc[0].contains("review"), "{tc:?}");
    assert!(part.len() == 1 && part[0].contains("Arch::Brake"), "{part:?}");
}

#[test]
fn reviewed_manual_and_unattributed_links_count() {
    for e in ["", "{method: manual}", "{method: imported}", "{method: agent, by: agent-7, reviewedBy: alice, reviewedAt: 2026-12-17}"] {
        let fx = Fx::new(REQUIRE, e, e);
        assert!(fx.findings("W002").is_empty() && fx.findings("W300").is_empty(), "{e}");
    }
    let strict = format!("{REQUIRE}unattributed_links = \"uncounted\"\n");
    let fx = Fx::new(&strict, "", "{method: manual}");
    assert_eq!((fx.findings("W300").len(), fx.findings("W002").len()), (1, 0));
}

#[test]
fn a_confirmation_is_no_review_and_a_rejection_withholds_credit() {
    let fx = Fx::new(REQUIRE, "{method: agent, check: {by: c, verdict: confirmed}}", "{method: manual, check: {by: c, verdict: rejected, rationale: wrong brake}}");
    assert_eq!((fx.findings("W300").len(), fx.findings("W002").len()), (1, 1));
    let w = fx.findings("W332");
    assert!(w.len() == 1 && w[0].contains("wrong brake"), "{w:?}");
}

#[test]
fn a_second_trusted_link_is_enough() {
    let fx = Fx::new(REQUIRE, AGENT, "");
    fx.write("Arch/Other.md", "---\ntype: PartDef\nname: Other\ndomain: software\nsatisfies: [REQ-LP-001]\n---\n\nO.\n");
    assert!(fx.findings("W300").is_empty());
}

#[test]
fn a_done_item_and_a_parent_requirement_follow_the_same_rule() {
    let fx = Fx::new(REQUIRE, "", AGENT);
    fx.write("Plan/PI-LP-001.md", "---\ntype: PlanningItem\nid: PI-LP-001\nname: P\nstatus: done\nachieves: [REQ-LP-001]\nevidence:\n  - ref: TC-LP-001\n---\n\nP.\n");
    let w = fx.findings("W310");
    assert!(w.len() == 1 && w[0].contains("TC-LP-001"), "{w:?}");
    let parent = Fx::new(REQUIRE, "", "");
    parent.write("Dec/ADR-LP-001.md", "---\ntype: ADR\nid: ADR-LP-001\nname: D\nstatus: accepted\n---\n\nD.\n");
    parent.write("Reqs/REQ-LP-000.md", "---\ntype: Requirement\nid: REQ-LP-000\nname: Top\nstatus: approved\n---\n\nThe system shall brake.\n");
    let leaf = parent.read("Reqs/REQ-LP-001.md").replace("reqDomain", "derivedFrom: [REQ-LP-000]\nbreakdownAdr: ADR-LP-001\nreqDomain");
    parent.write("Reqs/REQ-LP-001.md", &leaf);
    let tc = parent.read("Tests/TC-LP-001.md").replace("TC-LP-001", "TC-LP-002").replace("L2", "L4").replace("[REQ-LP-001]", "[REQ-LP-000]");
    parent.write("Tests/TC-LP-002.md", &tc);
    assert!(parent.findings("W305").is_empty());
    parent.write("Tests/TC-LP-002.md", &tc.replace("[REQ-LP-000]\n", "[REQ-LP-000]\nlinkProvenance:\n  REQ-LP-000: {method: inferred}\n"));
    let w = parent.findings("W305");
    assert!(w.len() == 1 && w[0].contains("TC-LP-002"), "{w:?}");
}

#[test]
fn a_high_integrity_requirement_names_its_unreviewed_satisfier() {
    let fx = Fx::new(REQUIRE, AGENT, "");
    fx.write("Reqs/REQ-LP-001.md", &fx.read("Reqs/REQ-LP-001.md").replace("reqDomain", "silLevel: 4\nreqDomain"));
    let w = fx.findings("W306");
    assert!(w.len() == 1 && w[0].contains("Arch::Brake"), "{w:?}");
    fx.write(".syscribe.toml", "");
    assert!(fx.findings("W306").is_empty());
}

#[test]
fn malformed_settings_are_w632() {
    let fx = Fx::new("[traceability]\nrequire_reviewed_links = \"yes\"\nunattributed_links = true\n", "", "");
    assert_eq!(fx.findings("W632").len(), 2);
    let alone = Fx::new("[traceability]\nunattributed_links = \"uncounted\"\n", "", "");
    assert_eq!(alone.findings("W632").len(), 1);
}

// ── REQ-TRS-EVCODE-004: a review is a person's ──────────────────────────────

#[test]
fn a_person_accepts_and_the_target_is_baselined() {
    let fx = Fx::new(REQUIRE, AGENT, "");
    let before = fx.read("Arch/Brake.md");
    fx.ok(&["link-review", "accept", "Arch::Brake", "REQ-LP-001", "--by", "alice", "--as-human", "--dry-run"]);
    assert_eq!(fx.read("Arch/Brake.md"), before);
    fx.ok(&["link-review", "accept", "Arch::Brake", "REQ-LP-001", "--by", "alice", "--as-human"]);
    let after = fx.read("Arch/Brake.md");
    assert!(after.contains("reviewedBy: alice") && after.contains("by: agent-7") && after.contains("traceBaselines:"), "{after}");
    assert!(fx.findings("W300").is_empty());
    fx.write("Reqs/REQ-LP-001.md", &fx.read("Reqs/REQ-LP-001.md").replace("shall engage", "shall release"));
    assert_eq!(fx.findings("W090").len(), 1);
}

#[test]
fn an_agent_cannot_review_by_command_or_reviewer_name() {
    let fx = Fx::new(&format!("{REQUIRE}[agents]\nactors = [\"agent-*\"]\n"), "{method: agent, by: bob}", "{method: agent, reviewedBy: agent-9}");
    let before = fx.read("Arch/Brake.md");
    for args in [
        &["link-review", "accept", "Arch::Brake", "REQ-LP-001"][..],
        &["link-review", "accept", "Arch::Brake", "REQ-LP-001", "--by", "alice"],
        &["link-review", "accept", "Arch::Brake", "REQ-LP-001", "--by", "agent-3", "--as-human"],
        &["link-review", "accept", "Arch::Brake", "REQ-LP-001", "--by", "bob", "--as-human"],
        &["link-review", "record", "Arch::Brake", "REQ-LP-001", "--method", "manual", "--by", "agent-3"],
        &["link-review", "record", "Arch::Brake", "REQ-LP-001", "--method", "manual", "--by", "agent-3", "--dry-run"],
    ] {
        let (_, err, code) = fx.run(args);
        assert_eq!(code, 1, "{args:?}: {err}");
    }
    assert_eq!(fx.read("Arch/Brake.md"), before);
    assert_eq!(fx.findings("W331").len(), 1);
    assert_eq!(fx.findings("W002").len(), 1, "an agent's review does not count");
}

#[test]
fn mcp_refuses_a_review_and_still_moves_a_reviewed_element() {
    let reviewed = "{method: agent, by: agent-7, reviewedBy: alice, reviewedAt: 2026-12-17}";
    let fx = Fx::new(REQUIRE, reviewed, AGENT);
    let mut mcp = common::Mcp::start(&fx.root);
    mcp.initialize();
    let listed = mcp.call_tool("link_review_list", serde_json::json!({}));
    assert!(listed.to_string().contains("TC-LP-001") && !listed.to_string().contains("Arch::Brake"), "{listed}");
    for entry in [serde_json::json!({"method": "agent", "reviewedBy": "alice"}), serde_json::json!({"method": "manual"})] {
        let r = mcp.call_tool("update_element", serde_json::json!({"ref": "TC-LP-001", "fields": {"linkProvenance": {"REQ-LP-001": entry}}, "dry_run": false}));
        assert!(r.to_string().contains("link review"), "{r}");
    }
    assert!(fx.read("Tests/TC-LP-001.md").contains(AGENT));
    let r = mcp.call_tool("move_element", serde_json::json!({"ref": "Arch::Brake", "dest": "Arch::Stopper", "dry_run": false}));
    assert!(fx.root.join("Arch/Stopper.md").exists(), "{r}");
    assert!(fx.read("Arch/Stopper.md").contains("reviewedBy: alice"));
}

#[test]
fn move_keeps_reviews_and_renames_the_key_of_a_moved_target() {
    let fx = Fx::new("", "", "");
    fx.write("Arch/Sub.md", "---\ntype: PartDef\nname: Sub\nsupertype: Arch::Brake\nlinkProvenance:\n  Arch::Brake:\n    method: agent\n    reviewedBy: alice\n---\n\nS.\n");
    fx.ok(&["move", "Arch::Sub", "Arch::Sub2", "--by", "agent-3"]);
    fx.ok(&["move", "Arch::Brake", "Arch::Stopper", "--by", "agent-3"]);
    assert!(fx.read("Arch/Sub2.md").contains("reviewedBy: alice"));
    assert!(fx.findings("W330").is_empty(), "{}", fx.read("Arch/Sub2.md"));
}

// ── REQ-TRS-EVCODE-005: export and ingest ───────────────────────────────────

fn verdict(link: &serde_json::Value, verdict: &str) -> serde_json::Value {
    serde_json::json!({
        "source": link["source"]["ref"], "target": link["targetRef"], "verdict": verdict, "by": "checker",
        "sourceHash": link["source"]["hash"], "targetHash": link["target"]["hash"], "confidence": 0.9, "rationale": "because: \"x\""
    })
}

#[test]
fn verdicts_round_trip_through_export_and_ingest() {
    let fx = Fx::new(REQUIRE, AGENT, "{method: manual}");
    let out = fx.json(&["link-review", "export"]);
    let links = out["links"].as_array().unwrap();
    assert_eq!(links.len(), 1, "a manual link needs no check: {out}");
    assert_eq!(links[0]["target"]["text"], "The brake shall engage.");
    assert_eq!(fx.json(&["link-review", "export", "--all"])["links"].as_array().unwrap().len(), 2);
    assert_eq!(fx.json(&["link-review", "export", "--all", "--kind", "verifies"])["links"].as_array().unwrap().len(), 1);

    fx.write("v.json", &serde_json::json!([verdict(&links[0], "rejected")]).to_string());
    let file = fx.root.join("v.json");
    fx.ok(&["link-review", "ingest", file.to_str().unwrap(), "--by", "pipeline"]);
    let part = fx.read("Arch/Brake.md");
    assert!(part.contains("verdict: rejected") && part.contains("by: agent-7") && part.contains("confidence: 0.9"), "{part}");
    assert!(fx.findings("E332").is_empty());
    assert_eq!(fx.findings("W332").len(), 1);
    // Checking a link does not change the hashes, so the same file can be read again.
    fx.ok(&["link-review", "ingest", file.to_str().unwrap()]);
    fx.ok(&["link-review", "accept", "Arch::Brake", "REQ-LP-001", "--by", "alice", "--as-human"]);
    assert!(fx.findings("W332").is_empty() && fx.findings("W300").is_empty());
}

#[test]
fn one_bad_verdict_rejects_the_file() {
    let fx = Fx::new("", AGENT, AGENT);
    let out = fx.json(&["link-review", "export"]);
    let links = out["links"].as_array().unwrap();
    let good = verdict(&links[0], "confirmed");
    let edit = |k: &str, v: serde_json::Value| {
        let mut b = verdict(&links[1], "confirmed");
        b[k] = v;
        b
    };
    let before = (fx.read("Arch/Brake.md"), fx.read("Tests/TC-LP-001.md"));
    for (bad, says) in [
        (edit("verdict", "ok".into()), "verdict"),
        (edit("targetHash", "blake3:0".into()), "changed"),
        (edit("target", "REQ-LP-404".into()), "no trace link"),
        (edit("confidence", 7.into()), "confidence"),
        (edit("extra", 1.into()), "extra"),
        (good.clone(), "second verdict"),
    ] {
        fx.write("v.json", &serde_json::json!([good, bad]).to_string());
        let (_, err, code) = fx.run(&["link-review", "ingest", fx.root.join("v.json").to_str().unwrap()]);
        assert!(code == 1 && err.contains(says), "{says}: {err}");
    }
    assert_eq!(before, (fx.read("Arch/Brake.md"), fx.read("Tests/TC-LP-001.md")));
}

// ── REQ-TRS-EVCODE-006: recording and display ───────────────────────────────

#[test]
fn set_records_an_agents_link_and_drops_the_entry_with_the_link() {
    let fx = Fx::new(REQUIRE, "", "");
    fx.write("Arch/New.md", "---\ntype: PartDef\nname: New\ndomain: software\n---\n\nN.\n");
    fx.ok(&["set", "Arch::New", "satisfies.add", "REQ-LP-001", "--by", "agent-3"]);
    let new = fx.read("Arch/New.md");
    assert!(new.contains("method: agent") && new.contains("by: agent-3"), "{new}");
    fx.ok(&["set", "Arch::New", "satisfies.remove", "REQ-LP-001", "--by", "agent-3"]);
    assert!(!fx.read("Arch/New.md").contains("linkProvenance"));
    fx.ok(&["set", "Arch::New", "satisfies.add", "REQ-LP-001"]);
    assert!(!fx.read("Arch/New.md").contains("linkProvenance"), "a person's link is not stamped");
}

#[test]
fn list_show_trace_and_html_show_the_state() {
    let fx = Fx::new("", AGENT, "{method: manual, check: {by: c, verdict: rejected}}");
    let v = fx.json(&["link-review", "list", "--json"]);
    assert_eq!(v["links"].as_array().unwrap().len(), 2);
    assert_eq!((v["counts"]["unreviewed"].as_u64(), v["counts"]["rejected"].as_u64()), (Some(1), Some(1)));
    assert!(fx.ok(&["link-review", "list", "--state", "unreviewed"]).contains("agent by agent-7"));
    assert_eq!(fx.run(&["link-review", "list", "--state", "nope"]).2, 1);
    assert!(fx.ok(&["show", "Arch::Brake"]).contains("## Link provenance"));
    let trace = fx.ok(&["trace", "REQ-LP-001"]);
    assert!(trace.contains("Arch::Brake [unreviewed]") && trace.contains("TC-LP-001 [rejected]"), "{trace}");
    let out = fx.root.join("../").join(format!("{}-html", fx.root.file_name().unwrap().to_str().unwrap()));
    fx.ok(&["export-html", "--out", out.to_str().unwrap()]);
    let page = walk(&out).into_iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains("Brake"))).unwrap();
    assert!(std::fs::read_to_string(page).unwrap().contains("link-provenance"));
    std::fs::remove_dir_all(out).unwrap();
}

fn walk(d: &std::path::Path) -> Vec<PathBuf> {
    std::fs::read_dir(d).unwrap().flatten().flat_map(|e| if e.path().is_dir() { walk(&e.path()) } else { vec![e.path()] }).collect()
}

#[test]
fn the_agent_guide_states_the_rule_when_it_is_on() {
    assert!(Fx::new(REQUIRE, "", "").ok(&["agent-guide"]).contains("require_reviewed_links"));
    assert!(!Fx::new("", "", "").ok(&["agent-guide"]).contains("require_reviewed_links"));
}
