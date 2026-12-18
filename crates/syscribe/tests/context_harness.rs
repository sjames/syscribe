//! TC-TRS-HARNESS-007 (GH #485, `REQ-TRS-HARNESS-007`): `context` for a PlanningItem carries the achieved
//! requirements' text and ancestry, the satisfying design and its code, and the hazards, each within its budget.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

mod common;

struct Repo {
    root: PathBuf,
}

impl Repo {
    fn new(leaf_text: &str) -> Repo {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-ctxh-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let r = Repo { root };
        assert!(Command::new("git").arg("-C").arg(&r.root).args(["init", "-q", "-b", "main"]).output().unwrap().status.success());
        r.w("model/.syscribe.toml", "[agents]\nprotected_paths = [\"src/safety/**\"]\n");
        r.w("model/_index.md", "---\ntype: Package\nname: Root\n---\n");
        r.w("src/pump.rs", "fn pump() {}\n");
        r.w("src/safety/valve.rs", "fn valve() {}\n");
        r.w("model/ADR-HX-001.md", "---\nid: ADR-HX-001\ntype: ADR\nname: Split the pumping need\nstatus: accepted\n---\n\nDecision.\n");
        r.w("model/REQ-HX-001.md", "---\nid: REQ-HX-001\ntype: Requirement\nname: Pump water\nstatus: approved\nreqDomain: system\nreqClass: stakeholder\n---\n\nThe system shall pump water out of the basement.\n");
        r.w("model/REQ-HX-002.md", "---\nid: REQ-HX-002\ntype: Requirement\nname: Flow rate\nstatus: approved\nreqDomain: system\nreqClass: system\nderivedFrom: [REQ-HX-001]\nbreakdownAdr: ADR-HX-001\n---\n\nThe pump shall deliver at least 5 l/min.\n");
        r.w(
            "model/REQ-HX-003.md",
            &format!("---\nid: REQ-HX-003\ntype: Requirement\nname: Pump control\nstatus: approved\nreqDomain: software\nreqClass: derived\nderivedFrom: [REQ-HX-002]\nbreakdownAdr: ADR-HX-001\n---\n\n{leaf_text}\n"),
        );
        // A satisfying part whose baseline of REQ-HX-003 no longer matches: a suspect link.
        r.w(
            "model/Pump.md",
            "---\ntype: PartDef\nname: Pump\ndomain: software\nsatisfies: [REQ-HX-003]\nimplementedBy:\n  - repo:src/pump.rs\n  - repo:src/safety/valve.rs\ntraceBaselines:\n  REQ-HX-003: \"blake3:0000000000000000000000000000000000000000000000000000000000000000\"\n---\n\nThe pump controller.\n",
        );
        r.w("model/TC-HX-001.md", "---\nid: TC-HX-001\ntype: TestCase\nname: Pump control test\nstatus: active\ntestLevel: L2\nverifies: [REQ-HX-003]\n---\n\n```gherkin\nFeature: f\n  Scenario: s\n    Then ok\n```\n");
        r.w(
            "model/PI-HX-001.md",
            "---\nid: PI-HX-001\ntype: PlanningItem\nname: Implement pump control\nstatus: in_progress\nitemType: task\nachieves: [REQ-HX-003]\nclaimedBy: agent-1\nclaimedAt: \"2020-01-01T00:00:00Z\"\n---\n\nDo it.\n",
        );
        r
    }
    fn w(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }
    fn run(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(&self.root).arg("-m").arg(self.root.join("model")).arg("context").args(args).output().unwrap();
        (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
    }
    fn json(&self, args: &[&str]) -> Value {
        let (out, err, code) = self.run(args);
        assert_eq!(code, 0, "{err}");
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const TEXT: &str = "The controller shall start the pump when the water level exceeds the high mark.";

#[test]
fn a_planning_item_brief_carries_requirements_design_and_hazards() {
    let r = Repo::new(TEXT);
    let v = r.json(&["PI-HX-001", "--json"]);
    assert_eq!(v["schemaVersion"], "1.0");
    let req = &v["requirements"][0];
    assert_eq!(req["id"], "REQ-HX-003");
    assert_eq!(req["name"], "Pump control");
    assert_eq!(req["status"], "approved");
    assert_eq!(req["text"], TEXT);
    assert_eq!(req["breakdownAdr"]["id"], "ADR-HX-001");
    assert_eq!(req["breakdownAdr"]["status"], "accepted");
    let ancestors: Vec<&str> = req["ancestors"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ancestors, ["REQ-HX-002", "REQ-HX-001"], "nearest first");
    assert_eq!(req["ancestors"][0]["name"], "Flow rate");
    let texts: Vec<(&str, &str)> = v["ancestors"].as_array().unwrap().iter().map(|a| (a["id"].as_str().unwrap(), a["text"].as_str().unwrap())).collect();
    assert_eq!(texts, [("REQ-HX-002", "The pump shall deliver at least 5 l/min."), ("REQ-HX-001", "The system shall pump water out of the basement.")]);

    let design = v["design"].as_array().unwrap();
    assert_eq!(design.len(), 1, "{design:?}");
    assert_eq!(design[0]["id"], "Pump");
    assert_eq!(design[0]["satisfies"], json!(["REQ-HX-003"]));
    assert_eq!(design[0]["implementedBy"], json!(["repo:src/pump.rs", "repo:src/safety/valve.rs"]));

    let hazards = v["hazards"].as_array().unwrap();
    let of = |role: &str| hazards.iter().filter(|h| h["role"] == role).collect::<Vec<_>>();
    let suspect = of("suspectLink");
    assert_eq!(suspect.len(), 1, "{hazards:?}");
    assert_eq!((suspect[0]["source"].as_str(), suspect[0]["target"].as_str(), suspect[0]["link"].as_str()), (Some("Pump"), Some("REQ-HX-003"), Some("satisfies")));
    let protected = of("protectedPath");
    assert_eq!(protected.len(), 1, "{hazards:?}");
    assert_eq!(protected[0]["path"], "repo:src/safety/valve.rs");
    assert_eq!(protected[0]["pattern"], "src/safety/**");
    assert_eq!(protected[0]["element"], "Pump");
    let lease = of("claimLease");
    assert_eq!(lease.len(), 1);
    assert_eq!(lease[0]["state"], "expired");
    assert_eq!(lease[0]["by"], "agent-1");
    assert_eq!(lease[0]["expiresAt"], "2020-01-02T00:00:00Z");
    assert!(v.get("truncated").is_none(), "{v}");
}

#[test]
fn markdown_shows_the_requirement_text_and_the_hazards() {
    let r = Repo::new(TEXT);
    let (out, err, code) = r.run(&["PI-HX-001"]);
    assert_eq!(code, 0, "{err}");
    for want in [
        "## Requirements",
        TEXT,
        "ADR-HX-001",
        "REQ-HX-002",
        "## Ancestor requirements",
        "The pump shall deliver at least 5 l/min.",
        "## Design",
        "repo:src/safety/valve.rs",
        "## Hazards",
        "suspectLink",
        "src/safety/**",
        "expired",
    ] {
        assert!(out.contains(want), "{want}:\n{out}");
    }
}

#[test]
fn each_section_keeps_to_its_budget_and_the_notice_names_what_was_dropped() {
    let long = "The controller shall do one more careful thing. ".repeat(200);
    let r = Repo::new(&long);
    for fmt in ["json", "markdown"] {
        let (out, err, code) = r.run(&["PI-HX-001", "--format", fmt, "--max-bytes", "4000"]);
        assert_eq!(code, 0, "{err}");
        assert!(out.len() <= 4000, "{fmt}: {} bytes", out.len());
        if fmt == "json" {
            let v: Value = serde_json::from_str(&out).unwrap();
            let req = &v["requirements"][0];
            assert_eq!(req["textTruncated"], true, "{v}");
            let text = req["text"].as_str().unwrap();
            assert!(!text.is_empty() && text.len() <= 1200, "within the requirements' 30 % share: {}", text.len());
            assert!(v["truncated"]["message"].as_str().unwrap().contains("requirement text"), "{}", v["truncated"]);
            // The design and hazards are still there: the long text did not crowd them out.
            assert_eq!(v["design"][0]["id"], "Pump");
            assert!(v["hazards"].as_array().is_some_and(|h| !h.is_empty()));
        } else {
            assert!(out.contains("Truncated") && out.contains("requirement text"), "{out}");
        }
    }
    // At the minimum bound, the JSON is still valid and names the sections it dropped.
    let (out, _e, code) = r.run(&["PI-HX-001", "--json", "--max-bytes", "1024"]);
    assert_eq!(code, 0);
    assert!(out.len() <= 1024);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert!(v.get("truncated").is_some(), "{v}");
}

#[test]
fn other_elements_are_briefed_as_before() {
    let r = Repo::new(TEXT);
    let v = r.json(&["REQ-HX-003", "--json"]);
    for k in ["requirements", "ancestors", "design", "hazards"] {
        assert!(v.get(k).is_none(), "{k} only for a PlanningItem: {v}");
    }
    let (out, _e, _c) = r.run(&["REQ-HX-003"]);
    assert!(!out.contains("## Hazards") && !out.contains("## Requirements"), "{out}");
}

#[test]
fn the_mcp_tool_returns_the_same_sections() {
    let r = Repo::new(TEXT);
    let cli = r.json(&["PI-HX-001", "--json"]);
    let mut mcp = common::Mcp::start(&r.root.join("model"));
    mcp.initialize();
    let v = mcp.call_tool("context", json!({"element": "PI-HX-001"}));
    for k in ["requirements", "ancestors", "design", "hazards"] {
        assert_eq!(v[k], cli[k], "{k}");
    }
}
