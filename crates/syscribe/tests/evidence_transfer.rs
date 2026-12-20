//! Evidence transfer across variants (ADR-SYS-EVXFER-001).
//!
//! TC-TRS-EVXFER-001 / REQ-TRS-EVXFER-002 — the slice is stamped at `ingest-results --config`.
//! TC-TRS-EVXFER-002 / REQ-TRS-EVXFER-003 — the transfer rule, the modes and the refusals.
//! TC-TRS-EVXFER-003 / REQ-TRS-EVXFER-004 — every reader marks a transferred verdict.
//! TC-TRS-EVXFER-004 / REQ-TRS-EVXFER-005 — `results transfer` and MCP `results_transfer`.
//! TC-TRS-EVXFER-005 / REQ-TRS-EVXFER-006 — `W618` divergence and `W619` malformed settings.
//! TC-TRS-EVXFER-006 / REQ-TRS-EVXFER-007 — baseline manifest disclosure and `--no-transferred`.
//! TC-TRS-EVXFER-008 / REQ-TRS-EVXFER-008 — a global pass counts only on an invariant slice (ADR-SYS-EVXFER-002).
//! TC-TRS-EVXFER-009 / REQ-TRS-EVXFER-009 — a withheld global verdict is marked, explained and raised as `W620`.
//! TC-TRS-EVXFER-010 / REQ-TRS-EVXFER-010 — the config-less ingest notice and MCP `ingest_results` `config`.
//! TC-TRS-EVXFER-011 / REQ-TRS-EVXFER-011 — `results attach`.

mod common;

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{json, Value};

static N: AtomicU64 = AtomicU64::new(0);

/// A two-feature product line: `Camera` (A and C have it, B does not). `REQ-XF-001` is satisfied by `Arch::Brake`,
/// the same in every product unless `brake_gated` gives it an inline usage that only the camera products have.
struct Line {
    root: PathBuf,
}

#[derive(Default)]
struct Opts<'a> {
    toml: &'a str,
    /// Extra frontmatter of `TC-XF-001`.
    tc_extra: &'a str,
    /// Extra frontmatter of `REQ-XF-001`.
    req_extra: &'a str,
    /// `Arch::Brake` has an inline usage gated by `Camera`, so its projection differs between A and B.
    brake_gated: bool,
    /// A staged Configuration `CONF-XS` (compile stage) that leaves `Radio` open.
    staged: bool,
    /// An approved plan over `CONF-XB` that runs on `TE-XF-001`.
    plan: bool,
    /// `status:` of `TC-XF-001` (default `active`).
    tc_status: &'a str,
    /// A second, invariant chain: `REQ-XF-002` satisfied by `Arch::Light`, verified by `TC-XF-002`, whose
    /// `testFunctions:` names `tests::shared`.
    second: bool,
}

impl Line {
    fn new(o: &Opts) -> Line {
        let root = std::env::temp_dir().join(format!("syscribe-evxfer-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
        let l = Line { root };
        l.w("_index.md", "---\ntype: Package\nname: Line\n---\n\nRoot.\n");
        l.w(".syscribe.toml", o.toml);
        l.w("Features/_index.md", "---\ntype: Package\nname: Features\n---\n\nF.\n");
        l.w("Features/Camera.md", "---\ntype: FeatureDef\nid: FEAT-XF-CAMERA\nname: Camera\ngroupKind: optional\n---\n\nC.\n");
        if o.staged {
            l.w("Features/Radio.md", "---\ntype: FeatureDef\nid: FEAT-XF-RADIO\nname: Radio\ngroupKind: optional\nbindingTime: compile\nlatestBindingTime: load\n---\n\nR.\n");
            l.w("Configurations/CONF-XS.md", "---\ntype: Configuration\nid: CONF-XS\nname: staged\nstatus: approved\nfeatureModel: Features\nbindingStage: compile\nfeatures:\n  Features::Camera: false\n---\n\nS.\n");
        }
        for (id, cam) in [("CONF-XA", true), ("CONF-XB", false), ("CONF-XC", true)] {
            l.w(&format!("Configurations/{id}.md"), &format!("---\ntype: Configuration\nid: {id}\nname: {id}\nstatus: approved\nfeatureModel: Features\nfeatures:\n  Features::Camera: {cam}\n---\n\nP.\n"));
        }
        l.w("REQ-XF-001.md", &format!("---\nid: REQ-XF-001\ntype: Requirement\nname: brake\nstatus: approved\nreqDomain: software\nreqClass: system\n{}---\n\nShall brake.\n", o.req_extra));
        let gated = if o.brake_gated { "features:\n  - name: frameSync\n    type: ScalarValues::Boolean\n    appliesWhen: Features::Camera\n" } else { "" };
        l.w("Arch/Brake.md", &format!("---\ntype: PartDef\nname: Brake\ndomain: software\nsatisfies: [REQ-XF-001]\n{gated}---\n\nBrakes.\n"));
        l.w(
            "TC-XF-001.md",
            &format!(
                "---\nid: TC-XF-001\ntype: TestCase\nname: t\nstatus: {}\ntestLevel: L2\nverifies: [REQ-XF-001]\n{}---\n\n```gherkin\nFeature: f\n  Scenario: S\n    Then ok\n```\n",
                if o.tc_status.is_empty() { "active" } else { o.tc_status },
                o.tc_extra
            ),
        );
        if o.second {
            l.w("REQ-XF-002.md", "---\nid: REQ-XF-002\ntype: Requirement\nname: light\nstatus: approved\nreqDomain: software\nreqClass: system\n---\n\nShall light.\n");
            l.w("Arch/Light.md", "---\ntype: PartDef\nname: Light\ndomain: software\nsatisfies: [REQ-XF-002]\n---\n\nLights.\n");
            l.w(
                "TC-XF-002.md",
                "---\nid: TC-XF-002\ntype: TestCase\nname: u\nstatus: active\ntestLevel: L2\nverifies: [REQ-XF-002]\ntestFunctions:\n  - function: tests::shared\n---\n\nLight test.\n",
            );
        }
        l.w("TE-XF-001.md", "---\nid: TE-XF-001\ntype: TestEnvironment\nname: rig\nstatus: available\nenvironmentKind: hil\n---\n\nRig.\n");
        if o.plan {
            l.w("TP-XF-001.md", "---\ntype: TestPlan\nid: TP-XF-001\nname: plan\nstatus: approved\nscope: hil\nconfigurations: [CONF-XB]\nrunsOn: [TE-XF-001]\ntestCases: [TC-XF-001]\n---\n\nPlan.\n");
        }
        l
    }

    fn w(&self, rel: &str, c: &str) {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    }

    fn sy(&self, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(&self.root).args(args).output().expect("spawn syscribe");
        (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
    }

    /// Ingest one record (`verdict`, with `prov` as its provenance JSON) for `config`.
    fn ingest(&self, config: Option<&str>, verdict: &str, prov: &str) {
        let extra = if verdict == "waived" { r#","rationale":"not applicable""# } else { "" };
        let prov = if prov.is_empty() { String::new() } else { format!(r#","provenance":{prov}"#) };
        self.ingest_raw(config, &format!(r#"[{{"testCase":"TC-XF-001","scenario":"S","verdict":"{verdict}"{extra}{prov}}}]"#));
    }

    fn ingest_raw(&self, config: Option<&str>, json: &str) {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let f = self.root.parent().unwrap().join(format!("r{n}.json"));
        std::fs::write(&f, json).unwrap();
        let mut a = vec!["ingest-results", "--format", "records"];
        if let Some(c) = config {
            a.extend(["--config", c]);
        }
        let fs = f.to_string_lossy().into_owned();
        a.push(&fs);
        let (o, e, c) = self.sy(&a);
        assert_eq!(c, 0, "{o}{e}");
    }

    /// Ingest `content` in `format` (with `--config` when given); returns (stdout, stderr, exit).
    fn ingest_fmt(&self, config: Option<&str>, format: &str, content: &str) -> (String, String, i32) {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let f = self.root.parent().unwrap().join(format!("r{n}.json"));
        std::fs::write(&f, content).unwrap();
        let fs = f.to_string_lossy().into_owned();
        let mut a = vec!["ingest-results", "--format", format];
        if let Some(c) = config {
            a.extend(["--config", c]);
        }
        a.push(&fs);
        self.sy(&a)
    }

    /// `trace <req> --config <config>`, the row of `tc`.
    fn trace_of(&self, req: &str, tc: &str, config: &str) -> String {
        let (o, _, _) = self.sy(&["trace", req, "--config", config]);
        o.lines().filter(|l| l.contains(tc)).collect::<Vec<_>>().join("\n")
    }

    fn sidecar_text(&self) -> String {
        std::fs::read_to_string(self.root.join(".syscribe/results.json")).unwrap()
    }

    fn sidecar(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.root.join(".syscribe/results.json")).unwrap()).unwrap()
    }

    fn trace(&self, config: &str) -> String {
        let (o, _, _) = self.sy(&["trace", "REQ-XF-001", "--config", config]);
        o.lines().filter(|l| l.contains("TC-XF-001")).collect::<Vec<_>>().join("\n")
    }

    fn transfer_json(&self, config: &str) -> Value {
        let (o, e, c) = self.sy(&["results", "transfer", "--config", config, "--json"]);
        assert_eq!(c, 0, "{o}{e}");
        serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}"))
    }

    fn reasons(&self, config: &str) -> Vec<String> {
        self.transfer_json(config)["candidates"].as_array().unwrap().iter().map(|c| format!("{}: {}", c["state"].as_str().unwrap(), c["reason"].as_str().unwrap_or(""))).collect()
    }

    fn findings(&self, code: &str) -> Vec<String> {
        self.sy(&["validate"]).0.lines().filter(|l| l.contains(code)).map(String::from).collect()
    }
}

const CREDIT: &str = "[results]\ntransfer = \"credit\"\n";
const REPORT: &str = "[results]\ntransfer = \"report\"\n";
const BUILD: &str = r#"{"build":{"commit":"abc123"}}"#;

// ── TC-TRS-EVXFER-001: the slice at ingest ───────────────────────────────────

#[test]
fn a_config_ingest_stamps_the_slice_hash_and_stores_its_members() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", r#"{"environment":"TE-XF-001"}"#);
    let s = l.sidecar();
    let rec = &s["by_config"]["CONF-XA"]["records"][0];
    let h = rec["sliceHash"].as_str().expect("sliceHash stamped");
    assert!(h.starts_with("blake3:"), "{h}");
    let members = &s["by_config"]["CONF-XA"]["slices"]["TC-XF-001"][h];
    for m in ["TC-XF-001", "REQ-XF-001", "Arch::Brake", "TE-XF-001", "@buildVariables"] {
        assert!(members.get(m).is_some(), "{m} is a member: {members}");
    }
}

#[test]
fn a_global_ingest_has_no_slice_and_a_supplied_slice_hash_is_discarded() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest_raw(None, r#"[{"testCase":"TC-XF-001","scenario":"S","verdict":"pass","sliceHash":"blake3:00"}]"#);
    let s = l.sidecar();
    assert!(s["records"][0].get("sliceHash").is_none(), "{s}");
    l.ingest_raw(Some("CONF-XA"), r#"[{"testCase":"TC-XF-001","scenario":"S","verdict":"pass","sliceHash":"blake3:00"}]"#);
    let s = l.sidecar();
    assert_ne!(s["by_config"]["CONF-XA"]["records"][0]["sliceHash"], "blake3:00", "{s}");
}

#[test]
fn a_superseded_record_takes_its_slice_with_it() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", "");
    l.w("Arch/Brake.md", "---\ntype: PartDef\nname: Brake\ndomain: software\nsatisfies: [REQ-XF-001]\n---\n\nBrakes, edited.\n");
    l.ingest(Some("CONF-XA"), "pass", "");
    let s = l.sidecar();
    let slices = s["by_config"]["CONF-XA"]["slices"]["TC-XF-001"].as_object().unwrap();
    assert_eq!(slices.len(), 1, "only the slice of the kept record remains: {s}");
}

#[test]
fn a_sidecar_from_before_transfer_loads_and_does_not_transfer() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    // strip what this feature adds, as a sidecar written by an older syscribe would look
    let mut s = l.sidecar();
    s["by_config"]["CONF-XA"].as_object_mut().unwrap().remove("slices");
    s["by_config"]["CONF-XA"]["records"][0].as_object_mut().unwrap().remove("sliceHash");
    std::fs::write(l.root.join(".syscribe/results.json"), s.to_string()).unwrap();
    let (_, _, code) = l.sy(&["validate"]);
    assert!(code == 0 || code == 2, "the old sidecar loads");
    assert!(l.reasons("CONF-XB")[0].starts_with("refused: no slice recorded"), "{:?}", l.reasons("CONF-XB"));
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [unknown] | t | L2 | 1 |");
}

// ── TC-TRS-EVXFER-002: the transfer rule ─────────────────────────────────────

#[test]
fn with_transfer_off_nothing_moves() {
    let l = Line::new(&Opts { toml: "", ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [unknown] | t | L2 | 1 |");
    assert_eq!(l.transfer_json("CONF-XB")["mode"], "off");
    let (o, _, _) = l.sy(&["results", "transfer", "--config", "CONF-XB"]);
    assert!(o.contains("Transfer is off"), "{o}");
}

#[test]
fn under_credit_a_slice_identical_pass_counts_and_is_marked() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [pass, transferred from CONF-XA] | t | L2 | 1 |");
    assert_eq!(l.trace("CONF-XA"), "| TC-XF-001 [pass] | t | L2 | 1 |", "the source is direct");
}

#[test]
fn under_report_a_pass_is_shown_without_credit_and_a_fail_counts() {
    let l = Line::new(&Opts { toml: REPORT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let t = l.trace("CONF-XB");
    assert!(t.contains("TC-XF-001 [unknown, transferred pass from CONF-XA not credited: [results] transfer = \"report\"]"), "{t}");
    l.ingest(Some("CONF-XA"), "fail", "");
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [fail, transferred from CONF-XA] | t | L2 | 1 |");
}

#[test]
fn under_credit_a_pass_without_a_build_commit_earns_no_credit() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", "");
    let t = l.trace("CONF-XB");
    assert!(t.contains("[unknown, transferred pass from CONF-XA not credited: no provenance.build.commit]"), "{t}");
}

#[test]
fn under_credit_a_plan_on_named_rigs_needs_the_records_environment() {
    let l = Line::new(&Opts { toml: CREDIT, plan: true, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert!(l.reasons("CONF-XB")[0].contains("no provenance.environment"), "{:?}", l.reasons("CONF-XB"));
    l.ingest(Some("CONF-XA"), "pass", r#"{"build":{"commit":"abc"},"environment":"TE-XF-001"}"#);
    assert!(l.reasons("CONF-XB").iter().any(|r| r == "transferred: "), "{:?}", l.reasons("CONF-XB"));
}

#[test]
fn blocked_not_run_and_waived_verdicts_never_transfer() {
    for v in ["blocked", "not-run", "waived"] {
        let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
        l.ingest(Some("CONF-XA"), v, BUILD);
        let r = l.reasons("CONF-XB");
        assert!(r[0].starts_with("refused: a "), "{v}: {r:?}");
        assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [unknown] | t | L2 | 1 |", "{v}");
    }
}

#[test]
fn a_direct_record_replaces_a_transferred_one() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    l.ingest(Some("CONF-XB"), "pass", BUILD);
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [pass] | t | L2 | 1 |");
    assert!(l.reasons("CONF-XB")[0].contains("has a direct record of its own"), "{:?}", l.reasons("CONF-XB"));
}

#[test]
fn a_test_case_can_opt_out_with_transferable_false() {
    let l = Line::new(&Opts { toml: CREDIT, tc_extra: "transferable: false\n", ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert!(l.reasons("CONF-XB")[0].contains("sets transferable: false"), "{:?}", l.reasons("CONF-XB"));
    assert!(l.findings("W047").is_empty(), "transferable: is a TestCase field");
}

#[test]
fn asil_d_is_refused_by_default_and_the_threshold_is_configurable() {
    let l = Line::new(&Opts { toml: CREDIT, req_extra: "asilLevel: D\n", ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let r = l.reasons("CONF-XB");
    assert!(r[0].contains("integrity: REQ-XF-001 is ASIL D, above transfer_max_asil = \"C\""), "{r:?}");
    l.w(".syscribe.toml", "[results]\ntransfer = \"credit\"\ntransfer_max_asil = \"D\"\n");
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [pass, transferred from CONF-XA] | t | L2 | 1 |");
    for (extra, limit) in [("silLevel: 4\n", "transfer_max_sil"), ("dalLevel: A\n", "transfer_max_dal")] {
        let l = Line::new(&Opts { toml: CREDIT, req_extra: extra, ..Default::default() });
        l.ingest(Some("CONF-XA"), "pass", BUILD);
        assert!(l.reasons("CONF-XB")[0].contains(limit), "{:?}", l.reasons("CONF-XB"));
    }
}

#[test]
fn a_different_slice_is_refused_naming_the_member_that_differs() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert_eq!(l.reasons("CONF-XB"), ["refused: slice differs: Arch::Brake differs"]);
    // C has the camera too: the same slice, so it transfers there
    assert_eq!(l.trace("CONF-XC"), "| TC-XF-001 [pass, transferred from CONF-XA] | t | L2 | 1 |");
}

#[test]
fn a_model_edit_that_breaks_the_slice_removes_the_transfer_on_the_next_read() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert!(l.trace("CONF-XB").contains("transferred from CONF-XA"));
    l.w("Arch/Brake.md", "---\ntype: PartDef\nname: Brake\ndomain: software\nsatisfies: [REQ-XF-001]\nfeatures:\n  - name: frameSync\n    type: ScalarValues::Boolean\n    appliesWhen: Features::Camera\n---\n\nBrakes.\n");
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [unknown] | t | L2 | 1 |", "nothing stale is left behind");
}

#[test]
fn several_sources_give_the_worst_verdict_and_list_every_source() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    l.ingest(Some("CONF-XC"), "fail", BUILD);
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [fail, transferred from CONF-XA, CONF-XC] | t | L2 | 1 |");
}

#[test]
fn a_staged_configuration_neither_gives_nor_receives() {
    let l = Line::new(&Opts { toml: CREDIT, staged: true, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert!(l.reasons("CONF-XS")[0].contains("CONF-XS is a staged Configuration with open features"), "{:?}", l.reasons("CONF-XS"));
}

#[test]
fn with_transfer_on_an_invariant_global_pass_counts_unmarked() {
    // ADR-SYS-EVXFER-002 rule 1: the slice of TC-XF-001 is the same in every product, so the global pass counts.
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [pass] | t | L2 | 1 |", "global counts for every Configuration, unmarked");
    assert!(l.transfer_json("CONF-XB")["candidates"].as_array().unwrap().is_empty());
}

// ── TC-TRS-EVXFER-003: readers ───────────────────────────────────────────────

#[test]
fn matrix_shows_passing_star_with_its_sources() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let (o, _, _) = l.sy(&["matrix"]);
    assert!(o.contains("| REQ-XF-001 | ✓ | ✓* |"), "{o}");
    assert!(o.contains("REQ-XF-001 @ CONF-XB: transferred from CONF-XA"), "{o}");
    let (o, _, _) = l.sy(&["matrix", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap();
    let row = &v["rows"][0];
    assert_eq!(row["cells"]["CONF-XB"], "passing*");
    assert_eq!(row["verdicts"]["CONF-XB"], json!({"direct": false, "transferredFrom": ["CONF-XA"]}));
    assert_eq!(row["verdicts"]["CONF-XA"]["direct"], true);
    assert_eq!(v["coverage"]["perConfig"]["CONF-XB"]["covered"], 1, "{}", v["coverage"]);
}

#[test]
fn matrix_json_is_unchanged_with_transfer_off() {
    let l = Line::new(&Opts { toml: "", ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let (o, _, _) = l.sy(&["matrix", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap();
    assert!(v["rows"][0].get("verdicts").is_none(), "{o}");
    assert_eq!(v["rows"][0]["cells"]["CONF-XB"], "covered");
}

#[test]
fn results_failures_names_a_transferred_failure_with_and_without_a_lens() {
    let l = Line::new(&Opts { toml: REPORT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "fail", "");
    let (o, _, _) = l.sy(&["results", "failures", "--config", "CONF-XB"]);
    assert!(o.contains("TC-XF-001 / S @ CONF-XB (transferred from CONF-XA)  fail"), "{o}");
    let (o, _, _) = l.sy(&["results", "failures"]);
    assert!(o.contains("TC-XF-001 / S @ CONF-XB (transferred from CONF-XA)  fail"), "{o}");
    assert!(o.contains("TC-XF-001 / S @ CONF-XC (transferred from CONF-XA)  fail"), "{o}");
}

#[test]
fn show_lists_the_verdict_per_configuration_and_transferable() {
    let l = Line::new(&Opts { toml: CREDIT, tc_extra: "transferable: true\n", ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let (o, _, _) = l.sy(&["show", "TC-XF-001"]);
    assert!(o.contains("| **transferable** | true |"), "{o}");
    assert!(o.contains("CONF-XA: pass · CONF-XB: pass (transferred from CONF-XA) · CONF-XC: pass (transferred from CONF-XA)"), "{o}");
}

#[test]
fn testplan_marks_transferred_members_and_w615_names_a_transferred_failure() {
    let l = Line::new(&Opts { toml: CREDIT, plan: true, ..Default::default() });
    l.ingest(Some("CONF-XA"), "fail", r#"{"environment":"TE-XF-001"}"#);
    let (o, _, _) = l.sy(&["testplan", "TP-XF-001", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap_or_else(|e| panic!("{e}: {o}"));
    let row = &v["verdictByConfiguration"][0];
    assert_eq!(row["configuration"], "CONF-XB");
    assert_eq!(row["verdict"], "fail");
    assert_eq!(row["transferred"][0]["testCase"], "TC-XF-001");
    assert_eq!(row["transferred"][0]["direct"], false);
    let w = l.findings("W615");
    assert!(w.iter().any(|f| f.contains("TC-XF-001 @ TE-XF-001 in CONF-XB (FAILED, transferred from CONF-XA)")), "{w:?}");
}

#[test]
fn requirement_coverage_lists_the_recorded_verdicts_that_rest_on_transfer() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let (o, _, _) = l.sy(&["requirement-coverage", "--config", "CONF-XB"]);
    assert!(o.contains("recorded  TC-XF-001 [pass, transferred from CONF-XA]"), "{o}");
    let (o, _, _) = l.sy(&["requirement-coverage", "--config", "CONF-XB", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["requirements"][0]["transferred"][0]["direct"], false, "{o}");
}

// ── TC-TRS-EVXFER-004: results transfer, CLI and MCP ─────────────────────────

#[test]
fn results_transfer_explains_every_candidate_and_filters_by_test() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let v = l.transfer_json("CONF-XB");
    assert_eq!(v["configuration"], "CONF-XB");
    assert_eq!(v["mode"], "credit");
    assert_eq!(v["thresholds"], "ASIL C, SIL 3, DAL B");
    let c = &v["candidates"][0];
    assert_eq!((c["state"].as_str(), c["credited"].as_bool(), c["transferredFrom"].as_str(), c["direct"].as_bool()), (Some("transferred"), Some(true), Some("CONF-XA"), Some(false)));
    assert_eq!(c["build"], "abc123");
    let (o, _, code) = l.sy(&["results", "transfer", "--config", "CONF-XB", "--test", "TC-XF-001"]);
    assert_eq!(code, 0);
    assert!(o.contains("TC-XF-001 / S  [pass] from CONF-XA  transferred"), "{o}");
    for bad in [&["results", "transfer"][..], &["results", "transfer", "--config", "CONF-NOPE"], &["results", "transfer", "--config", "CONF-XB", "--test", "TC-NOPE"]] {
        assert_eq!(l.sy(bad).2, 1, "{bad:?}");
    }
    // read-only: the sidecar is untouched
    let before = std::fs::read_to_string(l.root.join(".syscribe/results.json")).unwrap();
    l.sy(&["results", "transfer", "--config", "CONF-XB"]);
    assert_eq!(before, std::fs::read_to_string(l.root.join(".syscribe/results.json")).unwrap());
}

#[test]
fn mcp_results_transfer_returns_the_same_data() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let mut mcp = common::Mcp::start(&l.root);
    mcp.initialize();
    let res = mcp.call_tool("results_transfer", json!({"config": "CONF-XB"}));
    assert_eq!(res, l.transfer_json("CONF-XB"));
}

#[test]
fn evidence_transfer_is_discoverable() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    for kw in ["evidence transfer", "transferred", "variant evidence"] {
        let (o, _, _) = l.sy(&["help", "--search", kw]);
        assert!(o.contains("results transfer") || o.contains("evidence-transfer") || o.contains("transfer"), "{kw}: {o}");
    }
    let (o, _, _) = l.sy(&["help", "results"]);
    assert!(o.contains("results transfer"), "{o}");
    let (o, _, _) = l.sy(&["template", "TestCase"]);
    assert!(o.contains("transferable"), "{o}");
    let (o, _, _) = l.sy(&["help", "TestCase"]);
    assert!(o.contains("transferable"), "{o}");
}

// ── TC-TRS-EVXFER-005: W618 and W619 ─────────────────────────────────────────

#[test]
fn slice_identical_records_that_disagree_raise_w618() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    l.ingest(Some("CONF-XB"), "fail", BUILD);
    let w = l.findings("W618");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("TC-XF-001 / S") && w[0].contains("CONF-XA") && w[0].contains("CONF-XB"), "{w:?}");
    // off: never raised
    l.w(".syscribe.toml", "");
    assert!(l.findings("W618").is_empty());
}

#[test]
fn different_slices_or_an_opt_out_do_not_raise_w618() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    l.ingest(Some("CONF-XB"), "fail", BUILD);
    assert!(l.findings("W618").is_empty(), "the slices differ: the products may differ");
    let l = Line::new(&Opts { toml: CREDIT, tc_extra: "transferable: false\n", ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    l.ingest(Some("CONF-XB"), "fail", BUILD);
    assert!(l.findings("W618").is_empty());
}

#[test]
fn malformed_settings_and_a_non_boolean_transferable_raise_w619() {
    let l = Line::new(&Opts { toml: "[results]\ntransfer = \"on\"\ntransfer_max_sil = 9\n", tc_extra: "transferable: maybe\n", ..Default::default() });
    let w = l.findings("W619");
    assert_eq!(w.len(), 3, "{w:?}");
    assert!(w.iter().any(|f| f.contains(".syscribe.toml") && f.contains("transfer = \"on\"")), "{w:?}");
    assert!(w.iter().any(|f| f.contains("TC-XF-001.md") && f.contains("transferable")), "{w:?}");
    // on any other type, transferable: is an unrecognised field
    let l = Line::new(&Opts { toml: CREDIT, req_extra: "transferable: false\n", ..Default::default() });
    assert!(l.findings("W047").iter().any(|f| f.contains("transferable")));
    for c in ["W618", "W619"] {
        let (o, _, code) = l.sy(&["explain", c]);
        assert_eq!(code, 0, "{c}");
        assert!(o.contains("transfer"), "{c}: {o}");
    }
}

// ── TC-TRS-EVXFER-006: baselines ─────────────────────────────────────────────

fn manifest(l: &Line, extra: &[&str]) -> Value {
    let mut a = vec!["baseline", "create", "--tag", "REL-1", "--id", "BL-XF-REL", "--frozen-scope", "config=CONF-XB", "--allow-dirty"];
    a.extend_from_slice(extra);
    let (o, e, code) = l.sy(&a);
    assert_eq!(code, 0, "{o}{e}");
    let dir = l.root.parent().unwrap().join("baselines");
    let dir = if dir.exists() { dir } else { l.root.join("baselines") };
    let f = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}\n{o}{e}", dir.display())).next().unwrap().unwrap().path();
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

#[test]
fn a_baseline_manifest_discloses_transferred_evidence() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let m = manifest(&l, &[]);
    assert_eq!(m["readiness"]["evidenceTransfer"], json!({"mode": "credit", "excluded": false, "transferredVerdicts": 1, "sources": ["CONF-XA"]}), "{}", m["readiness"]);
}

#[test]
fn no_transferred_excludes_it_and_off_leaves_the_manifest_unchanged() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    let m = manifest(&l, &["--no-transferred"]);
    assert_eq!(m["readiness"]["evidenceTransfer"], json!({"mode": "credit", "excluded": true}));
    let l = Line::new(&Opts { toml: "", ..Default::default() });
    l.ingest(Some("CONF-XA"), "pass", BUILD);
    assert!(manifest(&l, &[])["readiness"].get("evidenceTransfer").is_none());
}


// ── TC-TRS-EVXFER-008: global evidence on an invariant slice only (ADR-SYS-EVXFER-002) ──

const WITHHELD: &str = "global pass withheld: slice varies (Arch::Brake)";

#[test]
fn a_global_pass_on_a_varying_slice_is_withheld_from_every_configuration() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    for c in ["CONF-XA", "CONF-XB", "CONF-XC"] {
        assert_eq!(l.trace(c), format!("| TC-XF-001 [unknown; {WITHHELD}] | t | L2 | 1 |"), "{c}");
    }
    // report mode withholds it too
    l.w(".syscribe.toml", REPORT);
    assert_eq!(l.trace("CONF-XB"), format!("| TC-XF-001 [unknown; {WITHHELD}] | t | L2 | 1 |"));
}

#[test]
fn a_global_failure_on_a_varying_slice_counts_everywhere() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(None, "fail", BUILD);
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [fail] | t | L2 | 1 |");
}

#[test]
fn with_transfer_off_a_global_pass_on_a_varying_slice_still_counts() {
    let l = Line::new(&Opts { toml: "", brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    assert_eq!(l.trace("CONF-XB"), "| TC-XF-001 [pass] | t | L2 | 1 |");
    assert!(l.findings("W620").is_empty());
}

#[test]
fn every_global_section_is_checked_and_a_shared_function_counts_for_the_invariant_test() {
    // function level: TC-XF-001 (varying) and TC-XF-002 (invariant) both name tests::shared
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, second: true, tc_extra: "testFunctions:\n  - function: tests::shared\n", ..Default::default() });
    let cargo = "{\"type\":\"test\",\"event\":\"ok\",\"name\":\"tests::shared\"}\n";
    let (o, e, c) = l.ingest_fmt(None, "cargo-json", cargo);
    assert_eq!(c, 0, "{o}{e}");
    assert_eq!(l.trace_of("REQ-XF-001", "TC-XF-001", "CONF-XB"), format!("| TC-XF-001 [unknown; {WITHHELD}] | t | L2 | 1 |"));
    assert_eq!(l.trace_of("REQ-XF-002", "TC-XF-002", "CONF-XB"), "| TC-XF-002 [pass] | u | L2 | 0 |");
    // session log
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    let (o, e, c) = l.ingest_fmt(None, "session-log", r#"[{"testCase":"TC-XF-001","scenario":"S","steps":["looked"],"result":"pass"}]"#);
    assert_eq!(c, 0, "{o}{e}");
    assert_eq!(l.trace("CONF-XB"), format!("| TC-XF-001 [unknown; {WITHHELD}] | t | L2 | 1 |"));
}

#[test]
fn a_withheld_global_pass_does_not_block_a_transfer() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    l.ingest_raw(Some("CONF-XA"), r#"[{"testCase":"TC-XF-001","scenario":"S","verdict":"pass","provenance":{"build":{"commit":"abc"}}}]"#);
    let t = l.trace("CONF-XC");
    assert!(t.starts_with("| TC-XF-001 [pass, transferred from CONF-XA"), "{t}");
    // a direct record of the Configuration replaces the global one
    assert!(l.trace("CONF-XA").starts_with("| TC-XF-001 [pass"), "{}", l.trace("CONF-XA"));
}

#[test]
fn a_staged_configuration_takes_an_invariant_global_pass_only() {
    let l = Line::new(&Opts { toml: CREDIT, staged: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    assert_eq!(l.trace("CONF-XS"), "| TC-XF-001 [pass] | t | L2 | 1 |");
    let l = Line::new(&Opts { toml: CREDIT, staged: true, brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    assert!(l.trace("CONF-XS").contains("[unknown; global pass withheld"), "{}", l.trace("CONF-XS"));
}

// ── TC-TRS-EVXFER-009: readers, results transfer, W620, W618 ──────────────────

#[test]
fn readers_mark_a_withheld_global_pass() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, plan: true, ..Default::default() });
    l.ingest(None, "pass", r#"{"build":{"commit":"abc"},"environment":"TE-XF-001"}"#);
    // testplan
    let (o, _, _) = l.sy(&["testplan", "TP-XF-001", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap_or_else(|e| panic!("{e}: {o}"));
    let row = &v["verdictByConfiguration"][0];
    assert_eq!(row["configuration"], "CONF-XB", "{o}");
    assert_eq!(row["verdict"], "incomplete", "{o}");
    assert_eq!(row["withheld"][0]["testCase"], "TC-XF-001", "{o}");
    assert_eq!(row["withheld"][0]["reason"], "slice varies (Arch::Brake)", "{o}");
    let w = l.findings("W615");
    assert!(w.iter().any(|f| f.contains(&format!("TC-XF-001 @ TE-XF-001 in CONF-XB (missing, {WITHHELD})"))), "{w:?}");
    // matrix --json
    let (o, _, _) = l.sy(&["matrix", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap();
    let row = &v["rows"][0];
    assert_eq!(row["cells"]["CONF-XB"], "covered", "{o}");
    assert_eq!(row["verdicts"]["CONF-XB"]["globalWithheld"], true, "{o}");
    // show
    let (o, _, _) = l.sy(&["show", "TC-XF-001"]);
    assert!(o.contains(&format!("CONF-XB: — ({WITHHELD})")), "{o}");
    // results failures, with and without a lens
    let (o, _, _) = l.sy(&["results", "failures", "--config", "CONF-XB"]);
    assert!(o.contains(&format!("TC-XF-001 @ CONF-XB  {WITHHELD}")), "{o}");
    let (o, _, _) = l.sy(&["results", "failures"]);
    assert!(o.contains(&format!("TC-XF-001 @ CONF-XA  {WITHHELD}")) && o.contains(&format!("TC-XF-001 @ CONF-XC  {WITHHELD}")), "{o}");
    let (o, _, _) = l.sy(&["results", "failures", "--json"]);
    let v: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["withheld"].as_array().map(Vec::len), Some(3), "{o}");
}

#[test]
fn results_transfer_lists_global_evidence_counted_or_withheld() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    let v = l.transfer_json("CONF-XB");
    let g = &v["global"][0];
    assert_eq!((g["testCase"].as_str(), g["source"].as_str(), g["state"].as_str()), (Some("TC-XF-001"), Some("global"), Some("withheld")), "{v}");
    assert_eq!(g["reason"], "slice varies (Arch::Brake)");
    let (o, _, _) = l.sy(&["results", "transfer", "--config", "CONF-XB"]);
    assert!(o.contains("TC-XF-001 / S  [pass] from global  withheld: slice varies (Arch::Brake)"), "{o}");
    let mut mcp = common::Mcp::start(&l.root);
    mcp.initialize();
    assert_eq!(mcp.call_tool("results_transfer", json!({"config": "CONF-XB"})), v);
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    assert_eq!(l.transfer_json("CONF-XB")["global"][0]["state"], "counted");
}

#[test]
fn w620_names_the_configurations_and_the_member() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    let w = l.findings("W620");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("TC-XF-001") && w[0].contains("CONF-XA, CONF-XB, CONF-XC") && w[0].contains("Arch::Brake"), "{w:?}");
    // a failure is never withheld
    l.ingest(None, "fail", BUILD);
    assert!(l.findings("W620").is_empty());
    // a draft TestCase is exempt
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, tc_status: "draft", ..Default::default() });
    l.ingest(None, "pass", BUILD);
    assert!(l.findings("W620").is_empty());
    let (o, _, _) = l.sy(&["explain", "W620"]);
    assert!(o.contains("withheld"), "{o}");
}

#[test]
fn w618_compares_a_counted_global_record_with_a_direct_one() {
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    l.ingest(Some("CONF-XB"), "fail", BUILD);
    let w = l.findings("W618");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("TC-XF-001 / S") && w[0].contains("global") && w[0].contains("CONF-XB"), "{w:?}");
    // a varying slice is not a divergence
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    l.ingest(Some("CONF-XB"), "fail", BUILD);
    assert!(l.findings("W618").is_empty());
}

// ── TC-TRS-EVXFER-010: the ingest notice and MCP `config` ─────────────────────

const ONE_RECORD: &str = r#"[{"testCase":"TC-XF-001","scenario":"S","verdict":"pass"}]"#;

#[test]
fn a_global_ingest_into_a_product_line_prints_one_notice() {
    let l = Line::new(&Opts { toml: "", brake_gated: true, ..Default::default() });
    let (o, e, c) = l.ingest_fmt(None, "records", ONE_RECORD);
    assert_eq!(c, 0, "{o}{e}");
    let notes: Vec<&str> = e.lines().filter(|x| x.starts_with("notice:")).collect();
    assert_eq!(notes.len(), 1, "{e}");
    assert!(notes[0].contains("1 of 1 matched TestCase") && notes[0].contains("--config"), "{e}");
    assert!(!o.contains("notice:"), "{o}");
    let (_, e, _) = l.ingest_fmt(Some("CONF-XA"), "records", ONE_RECORD);
    assert!(!e.contains("notice:"), "{e}");
    // an invariant slice: still one notice, naming none that varies
    let l = Line::new(&Opts { toml: "", ..Default::default() });
    let (_, e, _) = l.ingest_fmt(None, "records", ONE_RECORD);
    assert!(e.contains("notice:") && e.contains("0 of 1 matched TestCase"), "{e}");
    // fewer than two complete Configurations: not a product line
    let l = Line::new(&Opts { toml: "", ..Default::default() });
    std::fs::remove_file(l.root.join("Configurations/CONF-XB.md")).unwrap();
    std::fs::remove_file(l.root.join("Configurations/CONF-XC.md")).unwrap();
    let (_, e, c) = l.ingest_fmt(None, "records", ONE_RECORD);
    assert_eq!(c, 0);
    assert!(!e.contains("notice:"), "{e}");
}

#[test]
fn mcp_ingest_results_accepts_a_configuration_and_returns_the_notice() {
    let l = Line::new(&Opts { toml: "", brake_gated: true, tc_extra: "testFunctions:\n  - function: tests::brake_ok\n", ..Default::default() });
    let cargo = "{\"type\":\"test\",\"event\":\"ok\",\"name\":\"tests::brake_ok\"}\n";
    let mut mcp = common::Mcp::start(&l.root);
    mcp.initialize();
    let r = mcp.call_tool("ingest_results", json!({"content": cargo, "format": "cargo-json", "config": "CONF-XA", "dry_run": false}));
    assert!(r.get("notice").is_none(), "{r}");
    assert_eq!(l.sidecar()["by_config"]["CONF-XA"]["by_leaf"]["brake_ok"], "pass", "{r}");
    let bad = mcp.call_tool_raw("ingest_results", json!({"content": cargo, "format": "cargo-json", "config": "CONF-NOPE", "dry_run": false}));
    assert_eq!(bad["isError"], true, "{bad}");
    let r = mcp.call_tool("ingest_results", json!({"content": cargo, "format": "cargo-json", "dry_run": true}));
    assert!(r["notice"].as_str().is_some_and(|n| n.contains("1 of 1 matched TestCase") && n.contains("config")), "{r}");
}

// ── TC-TRS-EVXFER-011: results attach ──────────────────────────────────────────

#[test]
fn results_attach_moves_a_global_record_and_stamps_its_slice() {
    let l = Line::new(&Opts { toml: CREDIT, brake_gated: true, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    let before = l.sidecar_text();
    let (o, e, c) = l.sy(&["results", "attach", "--config", "CONF-XA", "--dry-run"]);
    assert_eq!(c, 0, "{o}{e}");
    assert!(o.contains("TC-XF-001"), "{o}");
    assert_eq!(before, l.sidecar_text(), "--dry-run writes nothing");
    let (o, e, c) = l.sy(&["results", "attach", "--config", "CONF-XA", "--json"]);
    assert_eq!(c, 0, "{o}{e}");
    let v: Value = serde_json::from_str(&o).unwrap_or_else(|x| panic!("{x}: {o}"));
    assert_eq!(v["moved"][0]["testCase"], "TC-XF-001", "{o}");
    let s = l.sidecar();
    assert!(s.get("records").is_none_or(|r| r.as_array().unwrap().is_empty()), "{s}");
    assert!(s["by_config"]["CONF-XA"]["records"][0]["sliceHash"].as_str().unwrap().starts_with("blake3:"), "{s}");
    assert_eq!(l.trace("CONF-XA"), "| TC-XF-001 [pass] | t | L2 | 1 |");
    assert!(l.findings("W620").is_empty());
}

#[test]
fn results_attach_refuses_stale_records_out_of_projection_and_shared_functions() {
    // stale (W091): the TestCase changed after the ingest
    let l = Line::new(&Opts { toml: CREDIT, ..Default::default() });
    l.ingest(None, "pass", BUILD);
    l.w("TC-XF-001.md", "---\nid: TC-XF-001\ntype: TestCase\nname: t\nstatus: active\ntestLevel: L2\nverifies: [REQ-XF-001]\n---\n\n```gherkin\nFeature: f\n  Scenario: S\n    Then something else\n```\n");
    let before = l.sidecar_text();
    let (o, e, c) = l.sy(&["results", "attach", "--config", "CONF-XA"]);
    assert_eq!(c, 1, "{o}{e}");
    assert!(format!("{o}{e}").contains("stale"), "{o}{e}");
    assert_eq!(before, l.sidecar_text());
    let (o, e, c) = l.sy(&["results", "attach", "--config", "CONF-XA", "--skip-refused"]);
    assert_eq!(c, 0, "{o}{e}");
    assert_eq!(l.sidecar()["records"].as_array().map(Vec::len), Some(1), "the refused record stays global");
    // not in the Configuration's projection
    let l = Line::new(&Opts { toml: CREDIT, tc_extra: "appliesWhen: Features::Camera\n", ..Default::default() });
    l.ingest(None, "pass", BUILD);
    let (o, e, c) = l.sy(&["results", "attach", "--config", "CONF-XB", "--test", "TC-XF-001"]);
    assert_eq!(c, 1, "{o}{e}");
    assert!(format!("{o}{e}").contains("not in CONF-XB's projection"), "{o}{e}");
    // a function another TestCase also names
    let l = Line::new(&Opts { toml: CREDIT, second: true, tc_extra: "testFunctions:\n  - function: tests::shared\n", ..Default::default() });
    let (_, _, c) = l.ingest_fmt(None, "cargo-json", "{\"type\":\"test\",\"event\":\"ok\",\"name\":\"tests::shared\"}\n");
    assert_eq!(c, 0);
    let (o, e, c) = l.sy(&["results", "attach", "--config", "CONF-XA", "--test", "TC-XF-001"]);
    assert_eq!(c, 1, "{o}{e}");
    assert!(format!("{o}{e}").contains("TC-XF-002"), "{o}{e}");
}

#[test]
fn results_attach_moves_function_level_and_session_log_evidence() {
    let l = Line::new(&Opts { toml: CREDIT, tc_extra: "testFunctions:\n  - function: tests::brake_ok\n", ..Default::default() });
    let (_, _, c) = l.ingest_fmt(None, "cargo-json", "{\"type\":\"test\",\"event\":\"ok\",\"name\":\"tests::brake_ok\"}\n");
    assert_eq!(c, 0);
    let (_, _, c) = l.ingest_fmt(None, "session-log", r#"[{"testCase":"TC-XF-001","scenario":"S","steps":["looked"],"result":"pass"}]"#);
    assert_eq!(c, 0);
    let (o, e, c) = l.sy(&["results", "attach", "--config", "CONF-XA", "--test", "TC-XF-001"]);
    assert_eq!(c, 0, "{o}{e}");
    let s = l.sidecar();
    assert!(s["by_leaf"].as_object().unwrap().is_empty(), "{s}");
    assert!(s["by_scenario"].as_object().unwrap().is_empty(), "{s}");
    assert_eq!(s["by_config"]["CONF-XA"]["by_leaf"]["brake_ok"], "pass", "{s}");
    assert_eq!(s["by_config"]["CONF-XA"]["by_scenario"]["TC-XF-001::S"], "pass", "{s}");
    let (o, _, _) = l.sy(&["help", "results"]);
    assert!(o.contains("results attach"), "{o}");
}
