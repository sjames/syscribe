//! TC-TRS-KNOCKOUT-010 (REQ-TRS-KNOCKOUT-001, GH #585): the worked example `examples/knockout/` end to end —
//! every grade, record then validate, the readers, and that nothing in the model is written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/knockout/model")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == ".syscribe") {
                continue;
            }
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

fn scratch(tag: &str) -> PathBuf {
    let r = std::env::temp_dir().join(format!("syscribe-knockout-example-{tag}-{}", std::process::id())).join("model");
    let _ = std::fs::remove_dir_all(&r);
    copy_dir(&example(), &r);
    r
}

fn sy(root: &Path, args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).args(args).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(d: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, &mut out);
    out
}

fn w333(root: &Path) -> Vec<String> {
    let (o, _, _) = sy(root, &["validate"]);
    o.lines().filter(|l| l.contains("| W333 |")).map(str::to_string).collect()
}

#[test]
fn every_grade_appears_in_the_worked_example() {
    let root = example();
    let before = snapshot(&root);
    let (o, e, c) = sy(&root, &["knockout", "--config", "CONF-KO-US", "--json"]);
    assert_eq!(c, 0, "{e}");
    let v: Value = serde_json::from_str(&o).unwrap();
    let g = |k: &str| v["subjects"].as_array().unwrap().iter().find(|s| s["subject"] == k).unwrap_or_else(|| panic!("{k}"))["grade"].as_str().unwrap().to_string();
    assert_eq!(g("Architecture::Heatsink.maxTempC"), "killed");
    assert_eq!(g("Features::Grid.overVoltagePu"), "killed");
    assert_eq!(g("Features::Grid.reconnectDelayS"), "killed");
    assert_eq!(g("Architecture::Battery.capacityWh"), "loose");
    assert_eq!(g("Features::Grid.maxPowerW"), "exported");
    assert_eq!(g("Features::Grid.nominalFrequencyHz"), "mentioned-only");
    assert_eq!(g("Features::Grid.islandClearS"), "unnoticed");
    assert_eq!(g("Features::Mppt.scanPeriodS"), "unnoticed");
    let scan = v["subjects"].as_array().unwrap().iter().find(|s| s["subject"] == "Features::Mppt.scanPeriodS").unwrap();
    assert!(scan["indicators"]["copies"].as_array().unwrap().iter().any(|c| c["element"] == "Behavior::MpptTracker" && c["in"] == "machine"), "{scan:#}");
    assert!(v["baselineFailing"].as_array().unwrap().is_empty(), "{v:#}");
    // read-only: the example is unchanged and has no record
    assert_eq!(before, snapshot(&root));
    assert!(!root.join(".syscribe/knockout.json").exists());
}

#[test]
fn record_then_validate_leaves_only_the_values_nothing_checks() {
    let root = scratch("record");
    // before a recorded screen, validate's cheap checks cannot see the scenario that checks overVoltagePu
    assert!(w333(&root).iter().any(|l| l.contains("Features::Grid.overVoltagePu")));
    let (_, e, c) = sy(&root, &["knockout", "--all-configs", "--record"]);
    assert_eq!(c, 0, "{e}");
    let w = w333(&root);
    let mut found: Vec<(String, String)> = w
        .iter()
        .map(|l| {
            let subject = l.split("| ").nth(3).unwrap().split(' ').next().unwrap().to_string();
            let cfg = if l.contains("CONF-KO-US") { "US" } else { "IN" };
            (subject, cfg.to_string())
        })
        .collect();
    found.sort();
    let mut want: Vec<(String, String)> = ["Features::Grid.islandClearS", "Features::Grid.nominalFrequencyHz", "Features::Mppt.scanPeriodS"]
        .iter()
        .flat_map(|s| [(s.to_string(), "IN".to_string()), (s.to_string(), "US".to_string())])
        .collect();
    want.sort();
    assert_eq!(found, want, "{w:#?}");
    let (_, _, c) = sy(&root, &["validate", "--deny", "W333"]);
    assert_ne!(c, 0);
}

#[test]
fn readers_show_the_grades_and_no_verdict_changes() {
    let root = scratch("readers");
    sy(&root, &["knockout", "--all-configs", "--record"]);
    let (o, _, _) = sy(&root, &["refs", "Heatsink.maxTempC"]);
    assert!(o.contains("Knockout: killed"), "{o}");
    let (o, _, _) = sy(&root, &["trace", "REQ-KO-001"]);
    assert!(o.contains("| Architecture::Battery.capacityWh | base | loose |"), "{o}");
    let cov = |root: &Path| {
        let (o, _, _) = sy(root, &["requirement-coverage", "--json", "--config", "CONF-KO-US"]);
        serde_json::from_str::<Value>(&o).unwrap()
    };
    let v = cov(&root);
    let r3 = v["requirements"].as_array().unwrap().iter().find(|r| r["id"] == "REQ-KO-003").unwrap();
    assert_eq!(r3["knockout"][0]["grade"], "mentioned-only");
    let verdicts = |v: &Value| v["requirements"].as_array().unwrap().iter().map(|r| (r["id"].to_string(), r["verdict"].to_string())).collect::<Vec<_>>();
    let with = verdicts(&v);
    std::fs::remove_dir_all(root.join(".syscribe")).unwrap();
    std::fs::remove_file(root.join(".syscribe.toml")).unwrap();
    assert_eq!(with, verdicts(&cov(&root)));
}
