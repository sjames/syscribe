//! The requirement quality lint end to end (GH #586, `ADR-SYS-REQLINT-001`): the worked example
//! `examples/requirement-lint/`, and the findings on the bundled models the ADR measured. Realises
//! TC-TRS-REQLINT-011.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn run(model: &str, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(repo()).arg("-m").arg(model).args(args).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
}

fn rows(model: &str, args: &[&str]) -> Vec<Value> {
    let mut a = vec!["req-lint", "--json"];
    a.extend_from_slice(args);
    let (code, out) = run(model, &a);
    assert_eq!(code, 0, "{out}");
    serde_json::from_str::<Value>(&out).unwrap().as_array().cloned().unwrap()
}

/// `(id, code, matched)` of each row, sorted.
fn triples(rows: &[Value]) -> Vec<(String, String, String)> {
    let mut v: Vec<_> = rows
        .iter()
        .map(|r| (r["id"].as_str().unwrap().to_string(), r["code"].as_str().unwrap().to_string(), r["matched"].as_str().unwrap_or("").to_string()))
        .collect();
    v.sort();
    v
}

fn t(id: &str, code: &str, m: &str) -> (String, String, String) {
    (id.to_string(), code.to_string(), m.to_string())
}

const EX: &str = "examples/requirement-lint/model";

#[test]
fn the_worked_example_end_to_end() {
    let before = Command::new("git").current_dir(repo()).args(["status", "--porcelain", "--", EX]).output().unwrap().stdout;
    // Every finding req-lint reports, drafts included.
    let all = rows(EX, &[]);
    assert_eq!(
        triples(&all),
        vec![
            t("REQ-PV-005", "W110", "quickly"),
            t("REQ-PV-005", "W116", "LCD"),
            t("REQ-PV-006", "W110", "user-friendly"),
            t("REQ-PV-006", "W111", "etc."),
            t("REQ-PV-006", "W112", "TBD"),
            t("REQ-PV-006", "W113", "must"),
            t("REQ-PV-006", "W113", "should"),
            t("REQ-PV-006", "W115", "within 30"),
            t("REQ-PV-006", "W117", "nominal range"),
        ]
    );
    // The waiver on REQ-PV-004, with its reason.
    let waived: Vec<_> = rows(EX, &["--show-waived"]).into_iter().filter(|r| r["waived"] == true).collect();
    assert_eq!(waived.len(), 1);
    assert_eq!(waived[0]["id"], "REQ-PV-004");
    assert!(waived[0]["waiverReason"].as_str().unwrap().contains("UL 6703"));
    // validate: the requirement in review only, as warnings; the glossary is well formed.
    let (code, out) = run(EX, &["validate", "--json"]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let mut lint: Vec<String> = v
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["code"].as_str().unwrap().starts_with("W11") || f["code"].as_str().unwrap().starts_with("E13"))
        .map(|f| format!("{} {}", f["code"].as_str().unwrap(), &f["message"].as_str().unwrap()[..10]))
        .collect();
    lint.sort();
    assert_eq!(lint, vec!["W110 REQ-PV-005", "W116 REQ-PV-005"], "{out}");
    assert_eq!(run(EX, &["validate", "--deny", "W110"]).0, 2);
    // EARS: the declared patterns hold.
    let (_, out) = run(EX, &["req-lint", "--ears", "--json"]);
    let e: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(e["earsCounts"]["state"], 1);
    assert_eq!(e["earsCounts"]["event"], 1);
    assert!(!e["findings"].as_array().unwrap().iter().any(|r| r["code"] == "W118"));
    // The glossary: one per-file Term and a sheet of seven.
    let (_, out) = run(EX, &["glossary", "list", "--json"]);
    let g: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(g.as_array().unwrap().len(), 8);
    let (_, out) = run(EX, &["glossary", "candidates", "--json"]);
    let c: Value = serde_json::from_str(&out).unwrap();
    let words = |k: &str| c[k].as_array().unwrap().iter().map(|w| w["word"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(words("acronyms"), vec!["LCD"]);
    assert_eq!(words("vagueWords").len(), 2);
    // Read-only.
    let after = Command::new("git").current_dir(repo()).args(["status", "--porcelain", "--", EX]).output().unwrap().stdout;
    assert_eq!(before, after);
}

#[test]
fn the_measured_models() {
    // ADR-SYS-REQLINT-001 "Measurements": past draft, the default rules find nothing in model/,
    // three requirements in model_gti and two in model_auto.
    let past_draft = ["--status", "review,approved,implemented,verified"];
    assert!(rows("model/", &past_draft).is_empty(), "this repository's own approved requirements");
    assert_eq!(
        triples(&rows("model_gti/", &past_draft)),
        vec![
            t("REQ-GTI-STK-002", "W113", "must"),
            t("REQ-GTI-STK-002", "W113", "must"),
            t("REQ-GTI-STK-008", "W110", "clear"),
            t("REQ-GTI-SYS-004", "W112", "to be confirmed"),
        ]
    );
    assert_eq!(triples(&rows("model_auto/", &past_draft)), vec![t("REQ-ENG-SAFE-000", "W110", "sufficient"), t("REQ-ENG-SYS-000", "W110", "efficient")]);
}
