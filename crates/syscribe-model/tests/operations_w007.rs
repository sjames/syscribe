//! TC-TRS-OPS-004 / REQ-TRS-OPS-004 (GH #574): a type definition named by an operation signature — a parameter's
//! `typedBy:`/`type:`, the `returnType:` or an `errors:` entry — is used, so `W007` is not raised for it.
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
    let p = std::env::temp_dir().join(format!("syscribe-opsw007-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// `Ops::Owner` (of type `owner_type`) declares `operations` (YAML list items, already indented). `Ops::Payload`,
/// `Ops::Fault` and `Ops::Spare` are ItemDefs, `Ops::Mode` an EnumerationDef; nothing else names them.
fn model(owner_type: &str, operations: &str) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "Ops/_index.md", "---\ntype: Package\nname: Ops\n---\n");
    for (n, t) in [("Payload", "ItemDef"), ("Fault", "ItemDef"), ("Spare", "ItemDef"), ("Mode", "EnumerationDef")] {
        write(&r, &format!("Ops/{n}.md"), &format!("---\ntype: {t}\nname: {n}\n---\n\n{n}.\n"));
    }
    write(&r, "Ops/Owner.md", &format!("---\ntype: {owner_type}\nname: Owner\noperations:\n{operations}---\n\nO.\n"));
    walk_model(&r).unwrap()
}

/// The qualified names `W007` reports as unused.
fn unused(els: &[RawElement]) -> Vec<String> {
    validate(els)
        .findings
        .iter()
        .filter(|f| f.code == "W007")
        .filter_map(|f| f.message.split('\'').nth(1).map(str::to_string))
        .collect()
}

#[test]
fn a_parameter_type_is_a_use() {
    for key in ["typedBy", "type"] {
        let els = model("InterfaceDef", &format!("  - name: put\n    parameters:\n      - {{name: p, {key}: Ops::Payload, direction: in}}\n"));
        let u = unused(&els);
        assert!(!u.contains(&"Ops::Payload".to_string()), "{key}: {u:?}");
        assert!(u.contains(&"Ops::Spare".to_string()), "{key}: an unused definition stays W007: {u:?}");
    }
}

#[test]
fn a_return_type_is_a_use() {
    let els = model("InterfaceDef", "  - name: get\n    returnType: Ops::Payload\n");
    let u = unused(&els);
    assert!(!u.contains(&"Ops::Payload".to_string()), "{u:?}");
    assert!(u.contains(&"Ops::Spare".to_string()), "{u:?}");
}

#[test]
fn an_error_type_is_a_use() {
    let one = model("InterfaceDef", "  - name: get\n    returnType: Ops::Payload\n    errors: Ops::Fault\n");
    assert!(!unused(&one).contains(&"Ops::Fault".to_string()), "{:?}", unused(&one));
    let list = model("InterfaceDef", "  - name: get\n    errors: [Ops::Fault, Ops::Mode]\n");
    let u = unused(&list);
    assert!(!u.contains(&"Ops::Fault".to_string()) && !u.contains(&"Ops::Mode".to_string()), "{u:?}");
    assert!(u.contains(&"Ops::Spare".to_string()), "{u:?}");
}

#[test]
fn every_owner_counts_the_same_way() {
    for owner in ["PortDef", "ConnectionDef", "PartDef"] {
        let els = model(
            owner,
            "  - name: call\n    parameters:\n      - {name: p, typedBy: Ops::Payload}\n    returnType: Ops::Mode\n    errors: [Ops::Fault]\n",
        );
        let u = unused(&els);
        for q in ["Ops::Payload", "Ops::Mode", "Ops::Fault"] {
            assert!(!u.contains(&q.to_string()), "{owner}: {q} in {u:?}");
        }
        assert!(u.contains(&"Ops::Spare".to_string()), "{owner}: {u:?}");
    }
}
