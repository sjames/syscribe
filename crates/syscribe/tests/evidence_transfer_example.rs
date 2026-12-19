//! TC-TRS-EVXFER-007 / REQ-TRS-EVXFER-001 — evidence transfer end to end over the worked product-line example
//! `examples/evidence-transfer/` (ADR-SYS-EVXFER-001): ingest on one product, read on the other through every
//! reader, then break the slice and record a divergence.

use std::path::{Path, PathBuf};
use std::process::Command;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let p = e.path();
        if p.file_name().is_some_and(|n| n == ".syscribe") {
            continue;
        }
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

fn example() -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/evidence-transfer");
    let dst = std::env::temp_dir().join(format!("syscribe-evxfer-example-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dst);
    copy_dir(&src, &dst);
    dst
}

fn sy(dir: &Path, args: &[&str]) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).current_dir(dir).arg("-m").arg("model").args(args).output().expect("spawn syscribe");
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

/// Give `Architecture::BrakeController` an inline feature only the camera product has, or take it away.
fn gate_brake(d: &Path, gated: bool) {
    let f = if gated { "features:\n  - name: frameSync\n    type: ScalarValues::Boolean\n    appliesWhen: Features::Camera\n" } else { "" };
    std::fs::write(
        d.join("model/Architecture/BrakeController.md"),
        format!("---\ntype: PartDef\nname: BrakeController\ndomain: software\nsatisfies: [REQ-ET-001]\n{f}---\n\nForwards brake requests to the actuator.\n"),
    )
    .unwrap();
}

#[test]
fn the_worked_example_transfers_marks_refuses_and_reports_divergence() {
    let d = example();
    // the example validates clean of errors before any results
    let (o, code) = sy(&d, &["validate"]);
    assert_eq!(code, 0, "{o}");

    let (o, code) = sy(&d, &["ingest-results", "--format", "records", "--config", "CONF-ET-CAM", "cam.json"]);
    assert_eq!(code, 0, "{o}");

    // the base product reads the camera product's brake result, marked
    let (o, _) = sy(&d, &["trace", "REQ-ET-001", "--config", "CONF-ET-BASE"]);
    assert!(o.contains("TC-ET-001 [pass, transferred from CONF-ET-CAM]"), "{o}");
    let (o, _) = sy(&d, &["results", "transfer", "--config", "CONF-ET-BASE"]);
    assert!(o.contains("TC-ET-001 / Request reaches the actuator in time @ TE-ET-HIL-001  [pass] from CONF-ET-CAM  transferred"), "{o}");
    assert!(o.contains("refused: TC-ET-002 is not in CONF-ET-BASE's projection"), "{o}");
    let (o, _) = sy(&d, &["matrix"]);
    assert!(o.contains("| REQ-ET-001 | ✓* | ✓ |"), "{o}");
    assert!(o.contains("REQ-ET-001 @ CONF-ET-BASE: transferred from CONF-ET-CAM"), "{o}");
    let (o, _) = sy(&d, &["show", "TC-ET-001"]);
    assert!(o.contains("CONF-ET-BASE: pass (transferred from CONF-ET-CAM)"), "{o}");
    let (o, _) = sy(&d, &["requirement-coverage", "--config", "CONF-ET-BASE"]);
    assert!(o.contains("recorded  TC-ET-001 [pass, transferred from CONF-ET-CAM]"), "{o}");

    // report: shown, not credited
    std::fs::write(d.join("model/.syscribe.toml"), "[results]\ntransfer = \"report\"\n").unwrap();
    let (o, _) = sy(&d, &["trace", "REQ-ET-001", "--config", "CONF-ET-BASE"]);
    assert!(o.contains("TC-ET-001 [unknown, transferred pass from CONF-ET-CAM not credited"), "{o}");
    std::fs::write(d.join("model/.syscribe.toml"), "[results]\ntransfer = \"credit\"\n").unwrap();

    // gate the brake controller on the camera: the slices differ and the transfer is refused, naming it
    gate_brake(&d, true);
    let (o, _) = sy(&d, &["results", "transfer", "--config", "CONF-ET-BASE", "--test", "TC-ET-001"]);
    assert!(o.contains("refused: slice differs: Architecture::BrakeController differs"), "{o}");
    let (o, _) = sy(&d, &["trace", "REQ-ET-001", "--config", "CONF-ET-BASE"]);
    assert!(o.contains("TC-ET-001 [unknown]"), "nothing stale is left: {o}");
    gate_brake(&d, false);

    // a direct failure on the base product with an identical slice is a divergence
    let fail = d.join("base.json");
    std::fs::write(
        &fail,
        r#"[{"testCase":"TC-ET-001","scenario":"Request reaches the actuator in time","verdict":"fail","provenance":{"environment":"TE-ET-HIL-001","build":{"commit":"4f1c2e9"}}}]"#,
    )
    .unwrap();
    let (o, code) = sy(&d, &["ingest-results", "--format", "records", "--config", "CONF-ET-BASE", "base.json"]);
    assert_eq!(code, 0, "{o}");
    let (o, _) = sy(&d, &["validate"]);
    assert!(o.contains("W618"), "{o}");
    let (_, code) = sy(&d, &["validate", "--deny", "W618"]);
    assert_ne!(code, 0, "W618 is gateable");

    // gate the brake controller on the camera: the slices differ, the divergence is gone
    gate_brake(&d, true);
    let (o, _) = sy(&d, &["validate"]);
    assert!(!o.contains("W618"), "{o}");
    let _ = std::fs::remove_dir_all(&d);
}
