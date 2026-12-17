//! GH #580 (`REQ-TRS-FMT-006`): `loopKind: loop` is an unconditional `LoopAction`. It validates
//! clean in an ordinary action flow, is `E117` with a `condition:`, is `E887` in an executable
//! `ActionDef` (it never ends), and round-trips through `export-sysml` and ingestion.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-loopkind-580-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// A model whose `ActionDef` `A` carries `body` as its frontmatter, beside an empty `ActionDef` `B`.
fn action(body: &str) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "A.md", &format!("---\ntype: ActionDef\nname: A\n{body}---\n"));
    write(&root, "B.md", "---\ntype: ActionDef\nname: B\n---\n");
    walk_model(&root).unwrap()
}

fn messages(els: &[RawElement], code: &str) -> Vec<String> {
    validate(els).findings.into_iter().filter(|f| f.code == code).map(|f| f.message).collect()
}

const LOOP: &str = "subActions:
  - name: poll
    kind: LoopAction
    loopKind: loop
    body:
      - {name: step, kind: PerformAction, typedBy: B}
";

#[test]
fn an_unconditional_loop_validates_clean() {
    let els = action(LOOP);
    for code in ["E117", "E887", "W047", "W938"] {
        assert!(messages(&els, code).is_empty(), "{code}: {:?}", messages(&els, code));
    }
}

#[test]
fn a_loop_with_a_condition_is_e117() {
    let els = action(&format!("{LOOP}    condition: \"x > 0\"\n"));
    let m = messages(&els, "E117");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("poll") && m[0].contains("condition"), "{m:?}");
}

#[test]
fn an_unknown_loop_kind_is_still_e117_and_names_loop() {
    let m = messages(&action(&LOOP.replace("loopKind: loop", "loopKind: forever")), "E117");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("while, until, for or loop"), "{m:?}");
}

#[test]
fn an_unconditional_loop_in_an_executable_action_is_e887() {
    let els = action(&format!("variables:\n  - {{name: i, value: \"0\"}}\n{LOOP}"));
    let m = messages(&els, "E887");
    assert!(m.iter().any(|m| m.contains("poll") && m.contains("never ends")), "{m:?}");
}

#[test]
fn an_unconditional_loop_round_trips_through_sysml() {
    let els = action(LOOP);
    let out = export_sysml(&els, None).unwrap();
    assert!(out.text.contains("loop {"), "{}", out.text);
    assert!(!out.text.contains("not exported") && !out.text.contains("dropped:"), "{}", out.text);
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "S/_index.md", "---\ntype: Package\nname: S\nsysmlSubmodel: true\n---\n");
    write(&root, "S/a.sysml", &out.text);
    let back = walk_model(&root).unwrap();
    let a = back.iter().find(|e| e.qualified_name.ends_with("::A")).unwrap_or_else(|| panic!("{}", out.text));
    let sub = a.frontmatter.sub_actions.as_ref().unwrap();
    let lp = sub[0].as_mapping().unwrap();
    let get = |k: &str| lp.get(serde_yaml::Value::String(k.into())).and_then(|v| v.as_str()).map(str::to_string);
    assert_eq!(get("kind").as_deref(), Some("LoopAction"));
    assert_eq!(get("loopKind").as_deref(), Some("loop"));
    assert_eq!(get("condition"), None);
    assert!(messages(&back, "E117").is_empty(), "{:?}", messages(&back, "E117"));
}
