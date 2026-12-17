//! TC-TRS-ARCH-004 / GH #369 acceptance on the grid-tie model: the hardware-trip independence rule
//! `AR-GTI-001` passes today and fails, with the path, once the trip is wired to the firmware.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

fn gti_copy() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let dst = std::env::temp_dir().join(format!("syscribe-archgti-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))).join("model_gti");
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../model_gti"), &dst);
    dst
}

fn validate(root: &Path) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(root).arg("validate").output().unwrap();
    (format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)), o.status.code().unwrap_or(-1))
}

#[test]
fn the_hardware_trip_rule_passes_on_the_model_as_it_is() {
    let m = gti_copy();
    assert!(m.join("System/Rules/AR-GTI-001.md").exists());
    let (o, c) = validate(&m);
    assert_eq!(c, 0, "{o}");
    assert!(!o.contains("E660"), "{o}");
}

#[test]
fn it_fails_with_the_path_when_the_firmware_is_wired_into_the_trip() {
    let m = gti_copy();
    let fw = m.join("System/Software/Firmware.md");
    let s = std::fs::read_to_string(&fw).unwrap().replacen("features:\n", "features:\n  - {name: tripOut, type: Port, direction: out}\n", 1);
    std::fs::write(&fw, s).unwrap();
    let top = m.join("System/GridTieInverter.md");
    let s = std::fs::read_to_string(&top).unwrap().replacen("connections:\n", "connections:\n  - {from: firmware.tripOut, to: powerStage.hwDisable, flowKind: protection}\n", 1);
    std::fs::write(&top, s).unwrap();
    let (o, c) = validate(&m);
    assert_eq!(c, 1, "{o}");
    let hits: Vec<&str> = o.lines().filter(|l| l.contains("E660")).collect();
    assert_eq!(hits.len(), 1, "one wiring mistake is one finding, not one per contained component: {o}");
    assert!(hits[0].contains("System::Hardware::PowerStage → System::Software::Firmware") && hits[0].contains("AR-GTI-001"), "{}", hits[0]);
}

// ── TC-TRS-ARCH-009 / REQ-TRS-ARCH-009 (GH #566): performs and operation calls ──

fn edit(path: &Path, from: &str, to: &str) {
    let s = std::fs::read_to_string(path).unwrap();
    assert!(s.contains(from), "{} lacks {from:?}", path.display());
    std::fs::write(path, s.replacen(from, to, 1)).unwrap();
}

fn put(path: &Path, content: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// Widen `AR-GTI-001`'s `via:` to the three default sources plus `extra`.
fn widen_rule(m: &Path, extra: &str) {
    edit(&m.join("System/Rules/AR-GTI-001.md"), "severity: error\n", &format!("via: [connections, typedBy, allocations, {extra}]\nseverity: error\n"));
}

fn e660(o: &str) -> Vec<&str> {
    o.lines().filter(|l| l.contains("E660")).collect()
}

#[test]
fn the_control_board_performing_a_protection_manager_action_is_caught_through_performs() {
    let m = gti_copy();
    put(
        &m.join("System/Software/ProtectionManager/EvaluateTrip.md"),
        "---\ntype: ActionDef\nname: EvaluateTrip\n---\n\nThe firmware's trip evaluation.\n",
    );
    edit(&m.join("System/Hardware/ControlBoard.md"), "features:\n", "performs:\n  - System::Software::ProtectionManager::EvaluateTrip\nfeatures:\n");
    // the default via does not include performs: the rule's findings are unchanged
    let (o, c) = validate(&m);
    assert_eq!(c, 0, "{o}");
    assert!(e660(&o).is_empty(), "{o}");
    widen_rule(&m, "performs");
    let (o, c) = validate(&m);
    assert_eq!(c, 1, "{o}");
    let hits = e660(&o);
    assert!(!hits.is_empty(), "{o}");
    assert!(
        hits.iter().any(|h| h.contains("System::Hardware::ControlBoard → System::Software::ProtectionManager") && h.contains("AR-GTI-001")),
        "{hits:?}"
    );
}

#[test]
fn the_control_board_calling_a_protection_manager_operation_is_caught_through_operations() {
    let m = gti_copy();
    // ProtectionManager provides GridStatusPort (its unconjugated `trip` port); give the port an operation
    edit(
        &m.join("Interfaces/GridStatusPort.md"),
        "features:\n",
        "operations:\n  - {name: isGridGood, isQuery: true, returnType: ScalarValues::Boolean}\nfeatures:\n",
    );
    put(
        &m.join("Behavior/CheckGrid.md"),
        "---\ntype: ActionDef\nname: CheckGrid\nsubActions:\n  - {name: ask, kind: SendAction, operation: Interfaces::GridStatusPort::isGridGood}\n---\n\nAsk the protection function whether the grid is good.\n",
    );
    edit(&m.join("System/Hardware/ControlBoard.md"), "features:\n", "performs:\n  - Behavior::CheckGrid\nfeatures:\n");
    let (o, c) = validate(&m);
    assert_eq!(c, 0, "{o}");
    assert!(e660(&o).is_empty(), "{o}");
    // the called action is owned by no component, so performs alone does not see it
    widen_rule(&m, "performs");
    let (o, _) = validate(&m);
    assert!(e660(&o).is_empty(), "{o}");
    let m2 = gti_copy();
    for (p, from, to) in [
        ("Interfaces/GridStatusPort.md", "features:\n", "operations:\n  - {name: isGridGood, isQuery: true, returnType: ScalarValues::Boolean}\nfeatures:\n"),
        ("System/Hardware/ControlBoard.md", "features:\n", "performs:\n  - Behavior::CheckGrid\nfeatures:\n"),
    ] {
        edit(&m2.join(p), from, to);
    }
    put(&m2.join("Behavior/CheckGrid.md"), &std::fs::read_to_string(m.join("Behavior/CheckGrid.md")).unwrap());
    widen_rule(&m2, "operations");
    let (o, c) = validate(&m2);
    assert_eq!(c, 1, "{o}");
    let hits = e660(&o);
    assert!(
        hits.iter().any(|h| h.contains("System::Hardware::ControlBoard → System::Software::ProtectionManager") && h.contains("AR-GTI-001")),
        "{hits:?}"
    );
}
