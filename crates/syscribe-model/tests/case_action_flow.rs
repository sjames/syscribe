//! GH #581 (`REQ-TRS-FMT-007`): a case, analysis, verification or use case definition or usage may
//! carry the `ActionDef` action-flow fields (`subActions:`, `controlNodes:`, `successionConnections:`,
//! §8.7). They are checked as on an `ActionDef` -- sub-action and control-node kinds (`E117`), unknown
//! sub-action keys (`W938`), unresolved types (`E115`), succession endpoints (`E116`) -- raise no
//! `W047`, and are never executable (no `E883`/`E884`/`E887`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::RawElement;
use syscribe_model::validator::validate;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("syscribe-case-flow-581-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// A model with an element `C` of type `ty` carrying `body` as frontmatter, an `ActionDef` `Drive`
/// and a child `Action` `C::board`.
fn case(ty: &str, body: &str) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "Drive.md", "---\ntype: ActionDef\nname: Drive\n---\n");
    write(&root, "C/_index.md", &format!("---\ntype: {ty}\nname: C\n{body}---\n"));
    write(&root, "C/board.md", "---\ntype: Action\nname: board\n---\n");
    walk_model(&root).unwrap()
}

fn messages(els: &[RawElement], code: &str) -> Vec<String> {
    validate(els).findings.into_iter().filter(|f| f.code == code).map(|f| f.message).collect()
}

const FLOW: &str = "subActions:
  - {name: drive, kind: PerformAction, typedBy: Drive}
  - name: refuel
    kind: LoopAction
    loopKind: while
    condition: low
    body:
      - {name: pump, kind: PerformAction, typedBy: Drive}
  - {name: count, kind: AssignmentAction, target: n, value: n + 1}
controlNodes:
  - {name: split, kind: ForkNode}
  - {name: rejoin, kind: JoinNode}
successionConnections:
  - {after: start, before: board}
  - {after: board, before: split}
  - {after: split, before: drive}
  - {after: split, before: refuel}
  - {after: drive, before: rejoin}
  - {after: refuel, before: rejoin}
  - {after: rejoin, before: count}
  - {after: count, before: done}
";

const CASE_TYPES: [&str; 8] = [
    "CaseDef",
    "Case",
    "AnalysisCaseDef",
    "AnalysisCase",
    "VerificationCaseDef",
    "VerificationCase",
    "UseCaseDef",
    "UseCase",
];

#[test]
fn the_action_flow_fields_validate_clean_on_every_case_type() {
    for ty in CASE_TYPES {
        let els = case(ty, FLOW);
        for code in ["W047", "E115", "E116", "E117", "W938"] {
            assert!(messages(&els, code).is_empty(), "{ty} {code}: {:?}", messages(&els, code));
        }
    }
}

#[test]
fn a_case_flow_is_not_executable() {
    // An `AssignmentAction` makes an `ActionDef` executable; on a case it is not checked as one.
    for ty in CASE_TYPES {
        let els = case(ty, &format!("{FLOW}variables:\n  - {{name: n, value: 0}}\n"));
        for code in ["E883", "E884", "E887", "W935"] {
            assert!(messages(&els, code).is_empty(), "{ty} {code}: {:?}", messages(&els, code));
        }
    }
}

#[test]
fn a_succession_endpoint_must_name_a_step_node_or_child() {
    let els = case("UseCaseDef", &format!("{FLOW}  - {{after: drive, before: nowhere}}\n"));
    let m = messages(&els, "E116");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("nowhere"), "{m:?}");
}

#[test]
fn an_unknown_step_kind_is_e117() {
    let els = case("AnalysisCaseDef", "subActions:\n  - {name: x, kind: Teleport}\n");
    let m = messages(&els, "E117");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("Teleport"), "{m:?}");
}

#[test]
fn an_unknown_control_node_kind_is_e117() {
    let els = case("VerificationCase", "controlNodes:\n  - {name: x, kind: SpinNode}\n");
    let m = messages(&els, "E117");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("SpinNode"), "{m:?}");
}

#[test]
fn a_key_the_step_kind_does_not_define_is_w938() {
    let els = case("CaseDef", "subActions:\n  - {name: drive, kind: PerformAction, typedBy: Drive, guard: ok}\n");
    let m = messages(&els, "W938");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("guard"), "{m:?}");
}

#[test]
fn an_unresolved_step_type_is_e115() {
    let els = case("UseCase", "subActions:\n  - {name: drive, kind: PerformAction, typedBy: Nowhere}\n");
    let m = messages(&els, "E115");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(m[0].contains("Nowhere"), "{m:?}");
}

#[test]
fn a_reference_attribute_raises_no_w047_or_e123() {
    // `REQ-TRS-SYSMLV2-113`: an `Attribute` with `isReference: true` is a kindless SysML `ref`.
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, "B.md", "---\ntype: PartDef\nname: B\n---\n");
    write(&root, "A/_index.md", "---\ntype: PartDef\nname: A\n---\n");
    write(&root, "A/z.md", "---\ntype: Attribute\nname: z\nisReference: true\ntypedBy: B\ndirection: in\n---\n");
    let els = walk_model(&root).unwrap();
    let bad: Vec<_> = validate(&els).findings.into_iter().filter(|f| f.code == "W047" || f.code.starts_with('E')).collect();
    assert!(bad.is_empty(), "{bad:?}");
}
