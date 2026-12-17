//! TC-TRS-BUD-007 / REQ-TRS-BUD-007 (GH #565), CLI half: `requirement-coverage` (with and without `--config`),
//! `trace`, `show` and `budgets --json` for a requirement with `budgetChecks:`.
//!
//! Written before the implementation.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// `Hw::Mcu` (100 kB RAM, margin 80), `Sw::App` using `app_ram`, `Sw::Extra` (40 kB, only under `FEAT-EXTRA`), and
/// the approved requirements `REQ-001` (analysis, checks RAM) and `REQ-002` (test, checks RAM).
fn model(app_ram: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let r = std::env::temp_dir().join(format!("syscribe-budchkcli-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model");
    let w = |rel: &str, c: &str| {
        let p = r.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    for p in ["Hw", "Sw", "Reqs", "Features", "Configs"] {
        w(&format!("{p}/_index.md"), &format!("---\ntype: Package\nname: {p}\n---\n"));
    }
    w("Hw/Mcu.md", "---\ntype: PartDef\nname: Mcu\ndomain: hardware\nramCapacity: \"100 kB\"\nmargin: 80\n---\n\nM.\n");
    w("Sw/App.md", &format!("---\ntype: PartDef\nname: App\ndomain: software\nallocatedTo: [Hw::Mcu]\nram: \"{app_ram}\"\n---\n\nA.\n"));
    w("Sw/Extra.md", "---\ntype: PartDef\nname: Extra\ndomain: software\nallocatedTo: [Hw::Mcu]\nram: \"40 kB\"\nappliesWhen: FEAT-EXTRA\n---\n\nE.\n");
    w("Features/Extra.md", "---\ntype: FeatureDef\nid: FEAT-EXTRA\nname: Extra\n---\n\nExtra.\n");
    w("Configs/CONF-SMALL.md", "---\ntype: Configuration\nid: CONF-SMALL\nname: Small\nfeatures:\n  FEAT-EXTRA: false\n---\n\nSmall.\n");
    w("Configs/CONF-BIG.md", "---\ntype: Configuration\nid: CONF-BIG\nname: Big\nfeatures:\n  FEAT-EXTRA: true\n---\n\nBig.\n");
    let req = |id: &str, vm: &str| {
        format!("---\ntype: Requirement\nid: {id}\nname: Margin\nstatus: approved\nreqDomain: software\nverificationMethod: {vm}\nbudgetChecks:\n  - element: Hw::Mcu\n    resource: ram\n---\n\nThe firmware shall use at most 80 % of RAM.\n")
    };
    w("Reqs/REQ-001.md", &req("REQ-001", "analysis"));
    w("Reqs/REQ-002.md", &req("REQ-002", "test"));
    r
}

fn run(root: &PathBuf, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

fn coverage(root: &PathBuf, extra: &[&str]) -> serde_json::Value {
    let mut args = vec!["requirement-coverage", "--json"];
    args.extend_from_slice(extra);
    let (o, c) = run(root, &args);
    assert_eq!(c, 0, "{o}");
    serde_json::from_str(&o).unwrap_or_else(|e| panic!("{e}: {o}"))
}

fn req<'a>(v: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    v["requirements"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("{id} in {v}"))
}

#[test]
fn requirement_coverage_shows_a_budget_verdict_for_an_analysis_requirement() {
    // 30 kB App + 40 kB Extra = 70 % of 100 kB: within the 80 % margin
    let r = model("30 kB");
    let v = coverage(&r, &[]);
    let one = req(&v, "REQ-001");
    assert_eq!(one["verdict"], "budget-pass", "{one}");
    let checks = one["budgetChecks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!((checks[0]["element"].as_str(), checks[0]["resource"].as_str(), checks[0]["outcome"].as_str()), (Some("Hw::Mcu"), Some("ram"), Some("pass")));
    assert!((checks[0]["utilisationPercent"].as_f64().unwrap() - 70.0).abs() < 1e-6, "{one}");
    assert_eq!(v["summary"]["budgetPass"], 1, "{v}");
    // another verificationMethod: the checks are shown, the verdict is not the budget's
    let two = req(&v, "REQ-002");
    assert_ne!(two["verdict"], "budget-pass", "{two}");
    assert_eq!(two["budgetChecks"].as_array().unwrap().len(), 1, "{two}");

    let (text, c) = run(&r, &["requirement-coverage"]);
    assert_eq!(c, 0, "{text}");
    let line = text.lines().find(|l| l.starts_with("REQ-001")).unwrap();
    assert!(line.contains("budget-pass"), "{text}");
    assert!(text.contains("budget analysis"), "labelled as budget analysis, not a TestCase: {text}");
}

#[test]
fn requirement_coverage_fails_and_respects_configuration_projection() {
    // 50 kB App + 40 kB Extra = 90 %: over; without Extra, 50 %: within
    let r = model("50 kB");
    let all = coverage(&r, &[]);
    assert_eq!(req(&all, "REQ-001")["verdict"], "budget-fail", "{all}");
    let small = coverage(&r, &["--config", "CONF-SMALL"]);
    assert_eq!(req(&small, "REQ-001")["verdict"], "budget-pass", "{small}");
    let big = coverage(&r, &["--config", "CONF-BIG"]);
    assert_eq!(req(&big, "REQ-001")["verdict"], "budget-fail", "{big}");
    let (text, _) = run(&r, &["requirement-coverage", "REQ-001"]);
    assert!(text.contains("budget-fail") && text.contains("Hw::Mcu ram 90.0% > 80.0%"), "{text}");
}

#[test]
fn trace_and_show_list_the_checks_and_their_result() {
    let r = model("30 kB");
    let (t, c) = run(&r, &["trace", "REQ-001"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("## Budget checks"), "{t}");
    assert!(t.contains("| Hw::Mcu | ram | 70.0% | 80.0% (the part's margin) | pass |"), "{t}");
    assert!(t.contains("verified by the budget roll-up"), "{t}");
    let (s, c) = run(&r, &["show", "REQ-001"]);
    assert_eq!(c, 0, "{s}");
    assert!(s.contains("**budgetChecks**") && s.contains("Hw::Mcu ram 70.0% <= 80.0%"), "{s}");
    let (s2, _) = run(&r, &["show", "REQ-002"]);
    assert!(s2.contains("do not stand in for a TestCase"), "{s2}");
}

#[test]
fn validate_drops_w002_only_for_the_analysis_requirement() {
    let r = model("30 kB");
    let (o, _) = run(&r, &["validate"]);
    assert!(!o.lines().any(|l| l.contains("W002") && l.contains("REQ-001")), "{o}");
    assert!(o.lines().any(|l| l.contains("W002") && l.contains("REQ-002")), "{o}");
}

#[test]
fn budgets_json_names_the_requirements_that_check_each_row() {
    let r = model("30 kB");
    let (o, c) = run(&r, &["budgets", "--json"]);
    assert_eq!(c, 0, "{o}");
    let v: serde_json::Value = serde_json::from_str(&o).unwrap_or_else(|e| panic!("{e}: {o}"));
    let ram = v["budgets"].as_array().unwrap().iter().find(|r| r["resource"] == "ram").unwrap();
    let by: Vec<&str> = ram["checkedBy"].as_array().unwrap().iter().map(|c| c["requirement"].as_str().unwrap()).collect();
    assert_eq!(by, ["REQ-001", "REQ-002"], "{ram}");
}

// ── GH #570: health, matrix and who-verifies apply the same rule ─────────────

fn json_of(root: &PathBuf, args: &[&str]) -> serde_json::Value {
    let (o, c) = run(root, args);
    assert_eq!(c, 0, "{o}");
    serde_json::from_str(&o).unwrap_or_else(|e| panic!("{e}: {o}"))
}

#[test]
fn health_counts_a_budget_verified_requirement_as_verified() {
    let r = model("30 kB");
    let v = json_of(&r, &["health", "--json"]);
    // REQ-002 (verificationMethod: test, no TestCase) is the only unverified one
    assert_eq!(v["requirements"]["unverified"], 1, "{v}");
    assert_eq!(v["requirements"]["budgetVerified"], 1, "{v}");
    let (t, c) = run(&r, &["health"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("1 unverified") && t.contains("1 verified by budget analysis"), "{t}");
}

#[test]
fn matrix_marks_a_budget_verified_cell_per_configuration() {
    let row = |v: &serde_json::Value, id: &str| v["rows"].as_array().unwrap().iter().find(|r| r["id"] == id).cloned().unwrap_or_else(|| panic!("{id} in {v}"));
    // 30 kB: within the margin in both configurations
    let v = json_of(&model("30 kB"), &["matrix", "--json"]);
    let one = row(&v, "REQ-001");
    assert_eq!((one["cells"]["CONF-SMALL"].as_str(), one["cells"]["CONF-BIG"].as_str()), (Some("budget"), Some("budget")), "{v}");
    assert_eq!(row(&v, "REQ-002")["cells"]["CONF-SMALL"], "gap", "{v}");
    assert_eq!(v["coverage"]["overall"]["covered"], 2, "a budget cell is covered: {v}");
    assert!(!v["gaps"].as_array().unwrap().iter().any(|g| g["requirement"] == "REQ-001"), "{v}");
    // 50 kB: 50 % without Extra passes, 90 % with it fails — the roll-up is evaluated per configuration
    let r = model("50 kB");
    let v = json_of(&r, &["matrix", "--json"]);
    let one = row(&v, "REQ-001");
    assert_eq!((one["cells"]["CONF-SMALL"].as_str(), one["cells"]["CONF-BIG"].as_str()), (Some("budget"), Some("gap")), "{v}");
    let (t, c) = run(&r, &["matrix"]);
    assert_eq!(c, 0, "{t}");
    let line = t.lines().find(|l| l.starts_with("| REQ-001")).unwrap_or_else(|| panic!("{t}"));
    assert!(line.contains("budget"), "{t}");
    assert!(t.contains("budget analysis"), "the legend says what a budget cell is: {t}");
}

#[test]
fn flat_matrix_marks_a_budget_verified_row() {
    let r = model("30 kB");
    std::fs::remove_dir_all(r.join("Features")).unwrap();
    std::fs::remove_dir_all(r.join("Configs")).unwrap();
    std::fs::remove_file(r.join("Sw/Extra.md")).unwrap();
    let v = json_of(&r, &["matrix", "--json"]);
    let one = v["rows"].as_array().unwrap().iter().find(|x| x["id"] == "REQ-001").unwrap();
    assert_eq!((one["verified"].as_bool(), one["verifiedBy"].as_str()), (Some(true), Some("budget")), "{v}");
    assert_eq!(v["coverage"]["overall"]["covered"], 1, "{v}");
    let (t, _) = run(&r, &["matrix"]);
    assert!(t.lines().any(|l| l.starts_with("| REQ-001") && l.contains("budget")), "{t}");
    // health on the flat model agrees
    assert_eq!(json_of(&r, &["health", "--json"])["requirements"]["unverified"], 1);
}

#[test]
fn who_verifies_shows_the_budget_analysis() {
    let r = model("30 kB");
    let (t, c) = run(&r, &["who-verifies", "REQ-001"]);
    assert_eq!(c, 0, "{t}");
    assert!(t.contains("verified by the budget roll-up (budget analysis, not a TestCase)"), "{t}");
    assert!(t.contains("Hw::Mcu ram 70.0% <= 80.0% (the part's margin): pass"), "{t}");
    let (t2, _) = run(&r, &["who-verifies", "REQ-002"]);
    assert!(t2.contains("do not stand in for a TestCase") && t2.contains("No test cases verify this requirement."), "{t2}");
}
