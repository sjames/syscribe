//! `REQ-TRS-BT-041` edges of [`syscribe_model::late_bound::breakable`]: a group under an abstract
//! parent, the parent rule, a derived parameter computed from an open one (qualified and sibling
//! references), and an expression the interval evaluator cannot read. The CLI paths are in
//! `crates/syscribe/tests/params_validity.rs`.

use std::path::{Path, PathBuf};

use syscribe_model::late_bound::{breakable, BreakStatus, Breakable, ExampleValue};
use syscribe_model::walker::walk_model;

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

fn model(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("syscribe_late_bound_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n\nFixture.\n");
    write(
        &root,
        "Features/_index.md",
        r#"---
type: Package
name: Features
parameterConstraints:
  - id: PC-DERIVED
    expression: "Features::Tune.out <= 20"
  - id: PC-SIBLING
    expression: "Features::Tune.twice <= 15"
  - id: PC-FUNC
    expression: "max(Features::Tune.gain, 2) <= 8"
---

Features.
"#,
    );
    write(&root, "Features/Product.md", "---\ntype: FeatureDef\nid: FEAT-P\nname: Product\nmandatory: true\n---\n\nP.\n");
    let late = "bindingTime: load\nlatestBindingTime: runtime\n";
    let feat = |name: &str, id: &str, extra: &str| {
        write(&root, &format!("Features/{name}.md"), &format!("---\ntype: FeatureDef\nid: {id}\nname: {name}\nparentFeature: Features::Product\n{extra}---\n\n{name}.\n"));
    };
    feat("Link", "FEAT-LINK", "isAbstract: true\ngroupKind: alternative\n");
    write(&root, "Features/LinkA.md", &format!("---\ntype: FeatureDef\nid: FEAT-LINK-A\nname: LinkA\nparentFeature: Features::Link\n{late}---\n\nA.\n"));
    write(&root, "Features/LinkB.md", &format!("---\ntype: FeatureDef\nid: FEAT-LINK-B\nname: LinkB\nparentFeature: Features::Link\n{late}---\n\nB.\n"));
    feat("Opt", "FEAT-OPT", late);
    write(&root, "Features/Sub.md", &format!("---\ntype: FeatureDef\nid: FEAT-SUB\nname: Sub\nparentFeature: Features::Opt\n{late}---\n\nSub.\n"));
    feat(
        "Tune",
        "FEAT-TUNE",
        r#"mandatory: true
parameters:
  - name: gain
    type: ScalarValues::Real
    range: "1..10"
    default: 2
    bindingTime: load
    latestBindingTime: runtime
  - name: out
    type: ScalarValues::Real
    derivedFrom: "Features::Tune.gain * 3"
  - name: twice
    type: ScalarValues::Real
    derivedFrom: "gain * 2"
"#,
    );
    write(
        &root,
        "Configurations/CONF-LBX-BUILD.md",
        "---\ntype: Configuration\nid: CONF-LBX-BUILD\nname: Build\nstatus: approved\nfeatureModel: Features\nbindingStage: compile\nfeatures:\n  FEAT-P: true\n---\n\nBuild.\n",
    );
    root
}

fn load(tag: &str) -> Vec<Breakable> {
    let els = walk_model(&model(tag)).unwrap();
    let i = els.iter().position(|e| e.frontmatter.id.as_deref() == Some("CONF-LBX-BUILD")).unwrap();
    breakable(&els, i)
}

fn find<'a>(b: &'a [Breakable], kind: &str, needle: &str) -> Option<&'a Breakable> {
    b.iter().find(|x| x.kind == kind && (x.label.contains(needle) || x.id.as_deref() == Some(needle)))
}

fn value(b: &Breakable, item: &str) -> Option<ExampleValue> {
    b.example.iter().find(|(k, _)| k == item).map(|(_, v)| v.clone())
}

#[test]
fn group_under_an_abstract_parent_and_the_parent_rule() {
    let b = load("rules");
    // Link is abstract: it is selected exactly when a child is, so only "both" breaks 1..1.
    let g = find(&b, "group", "Features::Link").unwrap_or_else(|| panic!("{b:#?}"));
    assert_eq!(g.status, BreakStatus::Breakable);
    assert_eq!(value(g, "Features::LinkA"), Some(ExampleValue::Bool(true)), "{g:?}");
    assert_eq!(value(g, "Features::LinkB"), Some(ExampleValue::Bool(true)), "{g:?}");
    // An open child under an open parent.
    let p = find(&b, "parent", "Features::Sub").unwrap_or_else(|| panic!("{b:#?}"));
    assert_eq!((value(p, "Features::Sub"), value(p, "Features::Opt")), (Some(ExampleValue::Bool(true)), Some(ExampleValue::Bool(false))));
    // Under the fixed mandatory root nothing is listed for Opt itself, nor for the abstract Link.
    let owns = |q: &str| b.iter().any(|x| x.kind == "parent" && x.label.starts_with(&format!("'{q}'")));
    assert!(!owns("Features::Opt") && !owns("Features::Link"), "{b:#?}");
    // Deterministic.
    assert_eq!(b, load("rules2"));
}

#[test]
fn derived_parameters_follow_their_open_inputs() {
    let b = load("derived");
    let c = find(&b, "parameterConstraint", "PC-DERIVED").unwrap_or_else(|| panic!("{b:#?}"));
    assert_eq!(c.status, BreakStatus::Breakable, "{c:?}");
    assert_eq!(value(c, "Features::Tune.gain"), Some(ExampleValue::Num(10.0)), "{c:?}");
    // A sibling reference by bare name (`gain * 2`) is a parameter of the same feature (§9.7) and is
    // evaluated per corner like the dotted form (GH #634).
    let s = find(&b, "parameterConstraint", "PC-SIBLING").unwrap_or_else(|| panic!("{b:#?}"));
    assert_eq!(s.status, BreakStatus::Breakable, "{s:?}");
    assert_eq!(value(s, "Features::Tune.gain"), Some(ExampleValue::Num(10.0)), "{s:?}");
}

#[test]
fn an_expression_intervals_cannot_read_is_still_tried_at_the_corners() {
    let b = load("func");
    let c = find(&b, "parameterConstraint", "PC-FUNC").unwrap_or_else(|| panic!("{b:#?}"));
    assert_eq!(c.status, BreakStatus::Breakable, "{c:?}");
    assert_eq!(value(c, "Features::Tune.gain"), Some(ExampleValue::Num(10.0)));
}
