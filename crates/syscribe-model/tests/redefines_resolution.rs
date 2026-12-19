//! GH #598 (`REQ-TRS-FMT-008`): a `redefines:` reference resolves among the features the
//! redefining feature's owner inherits -- through its `supertype:`/`typedBy:`/`subsets:` -- and
//! never against the redefining feature itself or another feature its owner declares. A misspelt
//! redefined feature is `E113`, both on an inline `features:` entry and on an element-level
//! `redefines:` of a separate file.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-redefines-598-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// The AUTOSAR-shaped model of the issue: a definition `CanController` with the parameter
/// `CanControllerId`, plus `extra` files.
fn model(extra: &[(&str, &str)]) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "Configuration/_index.md", "---\ntype: Package\nname: Configuration\n---\n");
    write(&root, "Configuration/Types/_index.md", "---\ntype: Package\nname: Types\n---\n");
    write(
        &root,
        "Configuration/Types/Int0To255.md",
        "---\ntype: AttributeDef\nname: Int0To255\nsupertype: ScalarValues::Integer\n---\n",
    );
    write(&root, "Configuration/Definitions/_index.md", "---\ntype: Package\nname: Definitions\n---\n");
    write(&root, "Configuration/Definitions/Can/_index.md", "---\ntype: Package\nname: Can\n---\n");
    write(
        &root,
        "Configuration/Definitions/Can/CanController.md",
        "---\ntype: PartDef\nname: CanController\nfeatures:\n  - name: CanControllerId\n    typedBy: Configuration::Types::Int0To255\n---\n",
    );
    write(&root, "Configuration/Ecu/_index.md", "---\ntype: Package\nname: Ecu\n---\n");
    for (rel, content) in extra {
        write(&root, rel, content);
    }
    walk_model(&root).unwrap()
}

fn e113(els: &[RawElement]) -> Vec<String> {
    validate(els).findings.into_iter().filter(|f| f.code == "E113").map(|f| f.message).collect()
}

/// The issue's YAML, verbatim, with `redefines:` set to `redefines`.
fn controller(redefines: &str, name: &str) -> String {
    format!(
        "---\ntype: Part\nname: Controller0\ntypedBy: Configuration::Definitions::Can::CanController\nfeatures:\n  - name: {name}\n    redefines: {redefines}\n    typedBy: Configuration::Types::Int0To255\n    value: 0\n---\n"
    )
}

#[test]
fn the_issue_yaml_a_misspelt_parameter_redefining_itself_is_e113() {
    let els = model(&[(
        "Configuration/Ecu/Controller0.md",
        &controller("CanController::CanControllerIdTypo", "CanControllerIdTypo"),
    )]);
    let m = e113(&els);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("CanController::CanControllerIdTypo"), "{m:?}");
    // The message names the features the reference may name, so the misspelling is obvious.
    assert!(
        m[0].contains("; 'Configuration::Definitions::Can::CanController' has CanControllerId"),
        "{m:?}"
    );
}

#[test]
fn e113_lists_the_inherited_features_closest_first_capped_at_eight() {
    // A definition with ten parameters; the misspelt one is listed first, two are elided.
    let mut def = String::from("---\ntype: PartDef\nname: Big\nfeatures:\n");
    for n in ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "BaudRate"] {
        def.push_str(&format!("  - name: {n}\n"));
    }
    def.push_str("---\n");
    let els = model(&[
        ("Configuration/Definitions/Big.md", def.as_str()),
        (
            "Configuration/Ecu/Uart0.md",
            "---\ntype: Part\nname: Uart0\ntypedBy: Configuration::Definitions::Big\nfeatures:\n  - name: BaudRat\n    redefines: BaudRat\n    value: 9600\n---\n",
        ),
    ]);
    let m = e113(&els);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("; 'Configuration::Ecu::Uart0' inherits BaudRate, "), "{m:?}");
    assert!(m[0].ends_with(" and 2 more"), "{m:?}");
    assert!(!m[0].contains("BaudRat,") && !m[0].contains("inherits BaudRat "), "{m:?}");
}

#[test]
fn a_correctly_spelt_parameter_validates_clean() {
    let els = model(&[(
        "Configuration/Ecu/Controller0.md",
        &controller("CanController::CanControllerId", "CanControllerId"),
    )]);
    assert!(e113(&els).is_empty(), "{:?}", e113(&els));
}

#[test]
fn an_unqualified_misspelt_redefinition_is_e113() {
    let els = model(&[("Configuration/Ecu/Controller0.md", &controller("CanControllerIdTypo", "CanControllerIdTypo"))]);
    assert_eq!(e113(&els).len(), 1, "{:?}", e113(&els));
    let els = model(&[("Configuration/Ecu/Controller0.md", &controller("CanControllerId", "CanControllerId"))]);
    assert!(e113(&els).is_empty(), "{:?}", e113(&els));
}

#[test]
fn an_element_level_misspelt_redefinition_is_e113() {
    let els = model(&[
        (
            "Configuration/Ecu/Controller0/_index.md",
            "---\ntype: Part\nname: Controller0\ntypedBy: Configuration::Definitions::Can::CanController\n---\n",
        ),
        (
            "Configuration/Ecu/Controller0/CanControllerIdTypo.md",
            "---\ntype: Attribute\nname: CanControllerIdTypo\nredefines: CanController::CanControllerIdTypo\nvalue: 0\n---\n",
        ),
        (
            "Configuration/Ecu/Controller0/CanControllerId.md",
            "---\ntype: Attribute\nname: CanControllerId\nredefines: CanControllerId\nvalue: 1\n---\n",
        ),
    ]);
    let m = e113(&els);
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("CanControllerIdTypo"), "{m:?}");
    // The owner's own usages (the misspelt one included) are never offered.
    assert!(m[0].ends_with("; 'Configuration::Definitions::Can::CanController' has CanControllerId"), "{m:?}");
}
