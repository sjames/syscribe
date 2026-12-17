//! TC-TRS-FMT-004 (REQ-TRS-FMT-004) and TC-TRS-FMT-005 (REQ-TRS-FMT-005), through the CLI: `show`
//! marks an inherited type, `export-sysml` writes `:>>`, and `validate` reports W069 and W066.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(model: &Path, args: &[&str]) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_syscribe")).arg("-m").arg(model).args(args).output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.code().unwrap_or(-1))
}

fn model(tag: &str, lfp_features: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe-redef-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let w = |rel: &str, c: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, c).unwrap();
    };
    w("_index.md", "---\ntype: Package\nname: Root\n---\n");
    w("P/_index.md", "---\ntype: Package\nname: P\n---\n");
    w("P/Cell.md", "---\ntype: PartDef\nname: Cell\nfeatures:\n  - {name: capacity, typedBy: ScalarValues::Real, unit: Ah}\n---\n");
    w("P/LfpCell.md", &format!("---\ntype: PartDef\nname: LfpCell\nsupertype: Cell\nfeatures:\n{lfp_features}---\n"));
    root
}

#[test]
fn show_and_export_display_an_implicit_redefinition() {
    let m = model("show", "  - {name: capacity, value: 100, unit: Ah}\n  - {name: chemistry, value: 2}\n");
    let (o, e, c) = run(&m, &["show", "P::LfpCell"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("| capacity | — | ScalarValues::Real (inherited from P::Cell::capacity) |"), "{o}");
    assert!(o.contains("| chemistry | — | ScalarValues::Integer (inferred) |"), "{o}");
    let (o, e, c) = run(&m, &["export-sysml"]);
    assert_eq!(c, 0, "{e}");
    assert!(o.contains("attribute :>> capacity = 100 [Ah];"), "{o}");
    let (o, _, _) = run(&m, &["validate"]);
    assert!(!o.contains("W069") && !o.contains("W066"), "{o}");
}

#[test]
fn validate_reports_a_conflicting_type_and_a_type_in_type() {
    let m = model("conflict", "  - {name: capacity, typedBy: ISQ::MassValue, value: 100}\n  - {name: chemistry, type: ScalarValues::String}\n");
    let (o, _, _) = run(&m, &["validate"]);
    assert!(o.contains("W069") && o.contains("P::Cell::capacity"), "{o}");
    assert!(o.contains("W066") && o.contains("typedBy: ScalarValues::String"), "{o}");
}
