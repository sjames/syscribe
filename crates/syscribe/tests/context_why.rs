//! TC-TRS-HARNESS-008 (GH #643, `REQ-TRS-HARNESS-008`): `context` for a PlanningItem says why its requirements
//! exist — the safety and cybersecurity goals, the hazardous events and threats behind them, and the decision.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Model {
    root: PathBuf,
}

impl Model {
    /// The garage door of GH #643: `REQ-GD-001` is derived from `REQ-GD-000`, which names the safety goal; it names
    /// the cybersecurity goal and the decision itself.
    fn new(decision: &str) -> Model {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!("syscribe-ctxwhy-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let m = Model { root };
        m.w("_index.md", "---\ntype: Package\nname: Spec\n---\n");
        m.w(
            "HE-GD-001.md",
            "---\ntype: HazardousEvent\nid: HE-GD-001\nname: Door closes on a person\nstatus: approved\nseverity: S2\nexposure: E4\ncontrollability: C2\noperationalSituation: A person stands in the doorway\n---\n\n# Event\n\nThe closing door traps a person.\nSecond line.\n",
        );
        m.w(
            "SG-GD-001.md",
            "---\ntype: SafetyGoal\nid: SG-GD-001\nname: Nobody is trapped\nstatus: approved\nasilLevel: B\nsafeState: Door open\nftti: \"500ms\"\nhazardousEvents: [HE-GD-001]\n---\n\nThe door shall not trap a person.\n",
        );
        m.w("TS-GD-001.md", "---\ntype: ThreatScenario\nid: TS-GD-001\nname: Replayed radio command\nstatus: approved\nattackFeasibility: high\nattackVector: adjacent\n---\n\nAn attacker replays a recorded open command.\n");
        m.w(
            "CG-GD-001.md",
            "---\ntype: CybersecurityGoal\nid: CG-GD-001\nname: Only the owner opens the door\nstatus: approved\ncalLevel: CAL2\nsecurityProperty: authenticity\nthreatScenarios: [TS-GD-001]\n---\n\nA command shall be accepted only from a paired remote.\n",
        );
        m.w("ADR-GD-001.md", &format!("---\ntype: ADR\nid: ADR-GD-001\nname: Open the door again\nstatus: accepted\n---\n\n## Context\n\nA stopped door still holds the person.\n\n{decision}\n\n## Consequences\n\nNeeds an edge sensor.\n"));
        m.w("REQ-GD-000.md", "---\ntype: Requirement\nid: REQ-GD-000\nname: Safe closing\nstatus: draft\nreqDomain: system\nderivedFromSafetyGoal: SG-GD-001\n---\n\nThe door shall close without trapping a person.\n");
        m.w(
            "REQ-GD-001.md",
            "---\ntype: Requirement\nid: REQ-GD-001\nname: Open again when something is in the way\nstatus: draft\nreqDomain: software\nderivedFrom: [REQ-GD-000]\nbreakdownAdr: ADR-GD-001\nderivedFromCybersecurityGoal: CG-GD-001\n---\n\nThe controller shall reverse the door within 500 ms.\n",
        );
        m.w("REQ-GD-002.md", "---\ntype: Requirement\nid: REQ-GD-002\nname: Lamp\nstatus: draft\nreqDomain: software\nderivedFrom: [REQ-GD-000]\nbreakdownAdr: ADR-GD-001\n---\n\nThe lamp shall flash while the door moves.\n");
        m.w("PI-GD-001.md", "---\ntype: PlanningItem\nid: PI-GD-001\nname: Implement reversal\nstatus: todo\nitemType: task\nachieves: [REQ-GD-001, REQ-GD-002]\n---\n\nDo it.\n");
        m.w("PI-GD-002.md", "---\ntype: PlanningItem\nid: PI-GD-002\nname: Nothing behind it\nstatus: todo\nitemType: task\nachieves: [REQ-GD-003]\n---\n\nDo it.\n");
        m.w("REQ-GD-003.md", "---\ntype: Requirement\nid: REQ-GD-003\nname: Colour\nstatus: draft\nreqDomain: system\n---\n\nThe door shall be white.\n");
        m
    }
    fn w(&self, rel: &str, c: &str) {
        std::fs::write(self.root.join(rel), c).unwrap();
    }
    fn run(&self, args: &[&str]) -> String {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).arg("context").args(args).output().unwrap();
        assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into()
    }
    fn json(&self, args: &[&str]) -> Value {
        let mut a = args.to_vec();
        a.push("--json");
        serde_json::from_str(&self.run(&a)).unwrap()
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const DECISION: &str = "## Decision\n\nThe door reverses to fully open, because stopping alone leaves the person trapped.\n\n### Detail\n\nWithin the FTTI.";

fn roles(why: &Value) -> Vec<(String, String)> {
    why.as_array().unwrap().iter().map(|v| (v["role"].as_str().unwrap().to_string(), v["id"].as_str().unwrap().to_string())).collect()
}

#[test]
fn why_lists_the_goals_their_hazards_and_threats_and_the_decision() {
    let m = Model::new(DECISION);
    let v = m.json(&["PI-GD-001"]);
    let why = &v["why"];
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    // Goals in the order met, each followed by what is behind it; the decision last and once for two requirements.
    assert_eq!(
        roles(why),
        [pair("cybersecurityGoal", "CG-GD-001"), pair("threatScenario", "TS-GD-001"), pair("safetyGoal", "SG-GD-001"), pair("hazardousEvent", "HE-GD-001"), pair("decision", "ADR-GD-001")]
    );
    let by = |id: &str| why.as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
    let sg = by("SG-GD-001");
    assert_eq!((sg["level"].clone(), sg["safeState"].clone(), sg["ftti"].clone()), (json!("ASIL B"), json!("Door open"), json!("500ms")));
    assert_eq!(sg["text"], "The door shall not trap a person.");
    // Named by the ancestor, so it explains both achieved requirements, through that ancestor.
    assert_eq!((sg["of"].clone(), sg["via"].clone()), (json!(["REQ-GD-001", "REQ-GD-002"]), json!("REQ-GD-000")));
    let cg = by("CG-GD-001");
    assert_eq!((cg["level"].clone(), cg["of"].clone(), cg.get("via").cloned()), (json!("CAL2"), json!(["REQ-GD-001"]), None));
    // One line each: the rating, the situation and the first prose line of the body.
    let he = by("HE-GD-001");
    assert_eq!((he["of"].clone(), he["rating"].clone()), (json!("SG-GD-001"), json!("S2 E4 C2")));
    assert_eq!(he["summary"], "A person stands in the doorway — The closing door traps a person.");
    assert_eq!(by("TS-GD-001")["rating"], "high adjacent");
    // The Decision section only, its sub-headings included, not Context or Consequences.
    let d = by("ADR-GD-001");
    assert_eq!(d["of"], json!(["REQ-GD-001", "REQ-GD-002"]));
    let text = d["text"].as_str().unwrap();
    assert!(text.starts_with("The door reverses") && text.contains("Within the FTTI.") && !text.contains("still holds") && !text.contains("edge sensor"), "{text}");
}

#[test]
fn markdown_has_a_why_section_after_the_requirements() {
    let m = Model::new(DECISION);
    let out = m.run(&["PI-GD-001"]);
    let (req, why, anc) = (out.find("## Requirements (achieves)").unwrap(), out.find("## Why (").unwrap(), out.find("## Ancestor requirements").unwrap());
    assert!(req < why && why < anc, "{out}");
    assert!(out.contains("### SG-GD-001 — Nobody is trapped · safety goal · ASIL B · approved (behind REQ-GD-001, REQ-GD-002, through REQ-GD-000)"), "{out}");
    assert!(out.contains("safe state: Door open · FTTI: 500ms"), "{out}");
    assert!(out.contains("- hazardous event **HE-GD-001** — Door closes on a person · S2 E4 C2 · approved — A person stands in the doorway"), "{out}");
    assert!(out.contains("- threat **TS-GD-001** — Replayed radio command · high adjacent"), "{out}");
    assert!(out.contains("### ADR-GD-001 — Open the door again · decision · accepted (breaks down REQ-GD-001, REQ-GD-002)"), "{out}");
    assert!(out.contains("because stopping alone leaves the person trapped"), "{out}");
}

#[test]
fn an_adr_without_a_decision_heading_gives_its_body_and_nothing_behind_gives_no_section() {
    let m = Model::new("We reverse the door.");
    let v = m.json(&["PI-GD-001"]);
    let d = v["why"].as_array().unwrap().iter().find(|x| x["role"] == "decision").unwrap().clone();
    let text = d["text"].as_str().unwrap();
    assert!(text.contains("We reverse the door.") && text.contains("still holds"), "{text}");
    // A requirement with no goal and no decision: no `why`, in JSON or in text; another element is briefed as before.
    assert!(m.json(&["PI-GD-002"]).get("why").is_none());
    assert!(!m.run(&["PI-GD-002"]).contains("## Why"));
    assert!(m.json(&["REQ-GD-001"]).get("why").is_none());
}

#[test]
fn why_keeps_to_its_share_and_the_decision_goes_first() {
    let long = format!("## Decision\n\n{}", "The door reverses to fully open. ".repeat(400));
    let m = Model::new(&long);
    let max = 8000;
    let out = m.run(&["PI-GD-001", "--max-bytes", "8000", "--json"]);
    assert!(out.len() <= max, "{} bytes", out.len());
    let v: Value = serde_json::from_str(&out).unwrap();
    let why = v["why"].as_array().unwrap();
    let size: usize = why.iter().map(|x| serde_json::to_string(x).unwrap().len() + 8).sum();
    assert!(size <= max * 15 / 100, "why is {size} bytes of {max}");
    // The goals and what is behind them stay whole; the decision gives way first: its text is cut and marked.
    for id in ["SG-GD-001", "HE-GD-001", "CG-GD-001", "TS-GD-001"] {
        let x = why.iter().find(|x| x["id"] == id).unwrap_or_else(|| panic!("{id} was dropped: {why:?}"));
        assert!(x.get("textTruncated").is_none(), "{x}");
    }
    let d = why.iter().find(|x| x["role"] == "decision").expect("the decision is cut, not dropped");
    assert_eq!(d["textTruncated"], true);
    let t = &v["truncated"];
    assert_eq!(t["whyTextsCut"], 1, "{t}");
    assert!(t["message"].as_str().unwrap().contains("goal or decision text"), "{t}");
    // Under a bound too small for the goals, items go from the end and the notice counts them.
    let small: Value = serde_json::from_str(&m.run(&["PI-GD-001", "--max-bytes", "3000", "--json"])).unwrap();
    assert!(small["truncated"]["omitted"]["why"].as_u64().unwrap_or(0) > 0, "{}", small["truncated"]);
    assert!(small["why"].as_array().unwrap().iter().all(|x| x["role"] != "decision"), "{}", small["why"]);
}

/// GH #648: `trace` leaves the integrity level out when the safety goal has none, and prints the one it has.
#[test]
fn trace_prints_no_empty_integrity_level() {
    let trace = |m: &Model| {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&m.root).args(["trace", "REQ-GD-000"]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).to_string()
    };
    let m = Model::new("Because.");
    assert!(trace(&m).contains("- **SG-GD-001** — Nobody is trapped (`B`)"), "{}", trace(&m));
    let goal = |level: &str| format!("---\ntype: SafetyGoal\nid: SG-GD-001\nname: Nobody is trapped\nstatus: draft\n{level}safeState: Door open\n---\n\nThe door shall not trap a person.\n");
    m.w("SG-GD-001.md", &goal(""));
    let t = trace(&m);
    assert!(t.lines().any(|l| l == "- **SG-GD-001** — Nobody is trapped"), "{t}");
    assert!(!t.contains("(``)"), "{t}");
    m.w("SG-GD-001.md", &goal("silLevel: 2\n"));
    assert!(trace(&m).contains("- **SG-GD-001** — Nobody is trapped (`SIL 2`)"), "{}", trace(&m));
}
