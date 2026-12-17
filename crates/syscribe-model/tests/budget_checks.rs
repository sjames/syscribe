//! TC-TRS-BUD-007 / REQ-TRS-BUD-007 (GH #565): a margin requirement verified by the budget roll-up through
//! `budgetChecks:`.
//!
//! Written before the implementation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-budchk-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// `Hw::Mcu` (100 kB RAM, 200 kB flash, plus `hw`), software `Sw::App` allocated to it (`sw`), and the approved leaf
/// requirement `REQ-001` (`req`, which carries `verificationMethod:` and `budgetChecks:`).
fn model(hw: &str, sw: &str, req: &str) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    for p in ["Hw", "Sw", "Reqs"] {
        write(&r, &format!("{p}/_index.md"), &format!("---\ntype: Package\nname: {p}\n---\n"));
    }
    write(&r, "Hw/Mcu.md", &format!("---\ntype: PartDef\nname: Mcu\ndomain: hardware\nramCapacity: \"100 kB\"\nflashCapacity: \"200 kB\"\n{hw}---\n\nMcu.\n"));
    write(&r, "Sw/App.md", &format!("---\ntype: PartDef\nname: App\ndomain: software\nallocatedTo: [Hw::Mcu]\n{sw}---\n\nApp.\n"));
    write(&r, "Reqs/REQ-001.md", &format!("---\ntype: Requirement\nid: REQ-001\nname: Margin\nstatus: approved\nreqDomain: software\n{req}---\n\nThe firmware shall use at most 80 % of RAM.\n"));
    walk_model(&r).unwrap()
}

fn codes(els: &[RawElement], code: &str) -> Vec<(String, String)> {
    validate(els).findings.iter().filter(|f| f.code == code).map(|f| (f.file.clone(), f.message.clone())).collect()
}

fn ram_check(extra: &str) -> String {
    format!("verificationMethod: analysis\nbudgetChecks:\n  - element: Hw::Mcu\n    resource: ram\n{extra}")
}

#[test]
fn a_passing_check_verifies_an_analysis_requirement() {
    let els = model("margin: 80\n", "ram: \"70 kB\"\n", &ram_check(""));
    let f = validate(&els).findings;
    assert!(!f.iter().any(|f| f.code == "W002"), "{f:?}");
    assert!(!f.iter().any(|f| f.code == "W694" || f.code == "E694"), "{f:?}");
}

#[test]
fn without_budget_checks_the_requirement_still_needs_a_testcase() {
    let els = model("margin: 80\n", "ram: \"70 kB\"\n", "verificationMethod: analysis\n");
    assert_eq!(codes(&els, "W002").len(), 1);
}

#[test]
fn a_failing_check_is_w694_naming_element_resource_utilisation_and_limit() {
    let els = model("margin: 80\n", "ram: \"85 kB\"\n", &ram_check(""));
    let w = codes(&els, "W694");
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].0.ends_with("REQ-001.md"), "{w:?}");
    let m = &w[0].1;
    assert!(m.contains("REQ-001") && m.contains("Hw::Mcu") && m.contains("ram") && m.contains("85") && m.contains("80"), "{m}");
    assert_eq!(codes(&els, "W002").len(), 1, "a failing check does not verify");
}

#[test]
fn max_utilisation_replaces_the_part_margin() {
    // 70 % used: within the part's 80 % margin, above a 60 % maxUtilisation
    let over = model("margin: 80\n", "ram: \"70 kB\"\n", &ram_check("    maxUtilisation: 60\n"));
    assert_eq!(codes(&over, "W694").len(), 1);
    assert_eq!(codes(&over, "W002").len(), 1);
    // 85 % used: above the part's 80 % margin (E690 on the part), within a 90 % maxUtilisation
    let within = model("margin: 80\n", "ram: \"85 kB\"\n", &ram_check("    maxUtilisation: 90\n"));
    assert!(codes(&within, "W694").is_empty());
    assert!(codes(&within, "W002").is_empty());
    assert_eq!(codes(&within, "E690").len(), 1, "the part's own budget still fails");
}

#[test]
fn without_max_utilisation_the_limit_is_the_part_margin_else_100() {
    // no margin on the part and no project config: 100 %
    let full = model("", "ram: \"95 kB\"\n", &ram_check(""));
    assert!(codes(&full, "W694").is_empty());
    assert!(codes(&full, "W002").is_empty());
    let tight = model("margin: 90\n", "ram: \"95 kB\"\n", &ram_check(""));
    assert_eq!(codes(&tight, "W694").len(), 1);
}

#[test]
fn equal_to_the_limit_passes() {
    let els = model("margin: 80\n", "ram: \"80 kB\"\n", &ram_check(""));
    assert!(codes(&els, "W694").is_empty());
    assert!(codes(&els, "W002").is_empty());
}

#[test]
fn cpu_is_checked_against_cpu_margin_or_max_utilisation() {
    let cpu = |extra: &str| format!("verificationMethod: analysis\nbudgetChecks:\n  - element: Hw::Mcu\n    resource: cpu\n{extra}");
    let task = "wcet: \"6 ms\"\nperiod: \"10 ms\"\n";
    let ok = model("cpuMargin: 70\n", task, &cpu(""));
    assert!(codes(&ok, "W694").is_empty());
    assert!(codes(&ok, "W002").is_empty());
    let over = model("cpuMargin: 50\n", task, &cpu(""));
    let w = codes(&over, "W694");
    assert_eq!(w.len(), 1);
    assert!(w[0].1.contains("cpu") && w[0].1.contains("60") && w[0].1.contains("50"), "{w:?}");
    let custom = model("cpuMargin: 70\n", task, &cpu("    maxUtilisation: 55\n"));
    assert_eq!(codes(&custom, "W694").len(), 1);
}

#[test]
fn a_check_with_nothing_to_count_does_not_verify() {
    let els = model("margin: 80\n", "", &ram_check(""));
    assert!(codes(&els, "W694").is_empty());
    assert_eq!(codes(&els, "W002").len(), 1, "a roll-up of nothing is no evidence");
}

#[test]
fn an_unresolved_element_is_e694() {
    let req = "verificationMethod: analysis\nbudgetChecks:\n  - element: Hw::Nope\n    resource: ram\n";
    let e = codes(&model("", "ram: \"1 kB\"\n", req), "E694");
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].1.contains("Hw::Nope"), "{e:?}");
}

#[test]
fn an_element_with_no_capacity_for_the_resource_is_e694() {
    let nvm = "verificationMethod: analysis\nbudgetChecks:\n  - element: Hw::Mcu\n    resource: nvm\n";
    let e = codes(&model("", "nvm: \"1 kB\"\n", nvm), "E694");
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].1.contains("nvmCapacity"), "{e:?}");
    let cpu = "verificationMethod: analysis\nbudgetChecks:\n  - element: Hw::Mcu\n    resource: cpu\n";
    let e = codes(&model("", "wcet: \"1 ms\"\nperiod: \"10 ms\"\n", cpu), "E694");
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].1.contains("cpuMargin"), "{e:?}");
    // a software part is no budget
    let sw = "verificationMethod: analysis\nbudgetChecks:\n  - element: Sw::App\n    resource: ram\n";
    assert_eq!(codes(&model("", "ram: \"1 kB\"\n", sw), "E694").len(), 1);
}

#[test]
fn malformed_entries_are_e694() {
    for bad in [
        "budgetChecks: Hw::Mcu\n",
        "budgetChecks:\n  - Hw::Mcu\n",
        "budgetChecks:\n  - resource: ram\n",
        "budgetChecks:\n  - element: Hw::Mcu\n",
        "budgetChecks:\n  - element: Hw::Mcu\n    resource: stack\n",
        "budgetChecks:\n  - element: Hw::Mcu\n    resource: ram\n    maxUtilisation: 120\n",
        "budgetChecks:\n  - element: Hw::Mcu\n    resource: ram\n    limit: 80\n",
    ] {
        let els = model("", "ram: \"1 kB\"\n", &format!("verificationMethod: analysis\n{bad}"));
        assert_eq!(codes(&els, "E694").len(), 1, "{bad}: {:?}", validate(&els).findings);
        assert!(codes(&els, "W047").is_empty(), "{bad}");
    }
}

#[test]
fn budget_checks_on_another_type_is_w047() {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "P.md", "---\ntype: PartDef\nname: P\nbudgetChecks:\n  - element: P\n    resource: ram\n---\n\nP.\n");
    let els = walk_model(&r).unwrap();
    let w = codes(&els, "W047");
    assert!(w.iter().any(|(_, m)| m.contains("budgetChecks")), "{w:?}");
    assert!(codes(&els, "E694").is_empty());
}

#[test]
fn another_verification_method_reports_but_does_not_stand_in_for_a_testcase() {
    let pass = model("margin: 80\n", "ram: \"70 kB\"\n", &ram_check("").replace("analysis", "test"));
    assert_eq!(codes(&pass, "W002").len(), 1, "only analysis is verified by the roll-up");
    let fail = model("margin: 80\n", "ram: \"85 kB\"\n", &ram_check("").replace("analysis", "test"));
    assert_eq!(codes(&fail, "W694").len(), 1, "still evaluated and reported");
}

#[test]
fn a_verified_requirement_needs_no_testcase_when_its_checks_pass() {
    let ok = model("margin: 80\n", "ram: \"70 kB\"\n", &ram_check("")).into_iter().map(|mut e| {
        if e.frontmatter.id.as_deref() == Some("REQ-001") {
            e.frontmatter.status = Some("verified".into());
        }
        e
    }).collect::<Vec<_>>();
    assert!(codes(&ok, "W003").is_empty());
}

#[test]
fn evaluation_api_reports_each_check() {
    let els = model("margin: 80\n", "ram: \"85 kB\"\n", &ram_check(""));
    let resolver = syscribe_model::resolver::Resolver::new(&els);
    let (reqs, problems) = syscribe_model::budgets::requirement_checks(&els, &resolver, 100.0);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(reqs.len(), 1);
    let r = &reqs[0];
    assert_eq!(r.requirement, "REQ-001");
    assert!(!r.verified_by_analysis());
    assert_eq!(r.checks.len(), 1);
    let c = &r.checks[0];
    assert_eq!((c.element.as_str(), c.resource), ("Hw::Mcu", "ram"));
    assert!((c.utilisation - 0.85).abs() < 1e-9 && (c.limit - 0.8).abs() < 1e-9, "{c:?}");
    assert_eq!(c.outcome, syscribe_model::budgets::Outcome::Fail);
}
