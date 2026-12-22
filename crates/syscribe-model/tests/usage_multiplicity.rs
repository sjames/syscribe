//! TC-TRS-USAGE-011..013 (REQ-TRS-USAGE-010..013, GH #627, `ADR-SYS-USAGE-002`): a usage counted complete names a
//! target for every mandatory reference and has enough usages for every mandatory part, item and port it inherits
//! (`W685`); a usage counts for a feature only when it subsets, redefines or is named after it, and contributes its
//! effective lower bound; more usages or targets than a feature's upper bound is `W686`, complete or not.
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
    let p = std::env::temp_dir().join(format!("syscribe-usage-mult-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// The definitions every test shares.
const DEFS: &[(&str, &str)] = &[
    ("Defs/_index.md", "---\ntype: Package\nname: Defs\n---\n\nDefinitions.\n"),
    ("Defs/Supply.md", "---\ntype: PartDef\nname: Supply\n---\n\nA supply.\n"),
    ("Defs/Filter.md", "---\ntype: PartDef\nname: Filter\n---\n\nA filter.\n"),
    ("Defs/MeshFilter.md", "---\ntype: PartDef\nname: MeshFilter\nsupertype: Defs::Filter\nfeatures:\n  - {name: mesh, typedBy: ScalarValues::Integer}\n---\n\nA filter with a mesh size.\n"),
    // The issue's example (GH #627).
    (
        "Defs/Pump.md",
        "---\ntype: PartDef\nname: Pump\nfeatures:\n  - {name: address, type: Attribute, typedBy: ScalarValues::Integer, multiplicity: \"1\"}\n  - {name: supply, type: Part, isReference: true, typedBy: Defs::Supply, multiplicity: \"1\"}\n  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: \"1..2\"}\n---\n\nA pump.\n",
    ),
    // A pump whose supply is bound (value) or defaulted by its definition.
    ("Defs/FedPump.md", "---\ntype: PartDef\nname: FedPump\nsupertype: Defs::Pump\nfeatures:\n  - {name: supply, value: Site::s1}\n---\n\nFed by s1.\n"),
    ("Defs/DefaultPump.md", "---\ntype: PartDef\nname: DefaultPump\nsupertype: Defs::Pump\nfeatures:\n  - {name: supply, default: Site::s1}\n---\n\nFed by s1 unless told otherwise.\n"),
    // Two supplies; a derived one; a cross feature.
    ("Defs/TwinPump.md", "---\ntype: PartDef\nname: TwinPump\nfeatures:\n  - {name: supply, type: Part, isReference: true, typedBy: Defs::Supply, multiplicity: \"2\"}\n---\n\nTwo supplies.\n"),
    ("Defs/DerivedPump.md", "---\ntype: PartDef\nname: DerivedPump\nfeatures:\n  - {name: supply, type: Part, isReference: true, isDerived: true, typedBy: Defs::Supply, multiplicity: \"1\"}\n---\n\nIts supply is computed.\n"),
    ("Defs/Line.md", "---\ntype: PartDef\nname: Line\nfeatures:\n  - {name: src, type: Part, isReference: true, typedBy: Defs::Supply, multiplicity: \"0..*\"}\n---\n\nA line.\n"),
    ("Defs/CrossPump.md", "---\ntype: PartDef\nname: CrossPump\nfeatures:\n  - {name: inlet, type: Part, isReference: true, typedBy: Defs::Supply, multiplicity: \"1\", crosses: [Defs::Line::src]}\n---\n\nIts inlet comes from a connection.\n"),
    // One filter exactly; a mesh filter (mandatory attribute).
    ("Defs/Solo.md", "---\ntype: PartDef\nname: Solo\nfeatures:\n  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: \"1\"}\n---\n\nOne filter.\n"),
    ("Defs/MeshPump.md", "---\ntype: PartDef\nname: MeshPump\nfeatures:\n  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: \"1..2\"}\n---\n\nFilters.\n"),
    // Wheels: 4..8 (open), 4 (fixed, closed type), 4 of an open type, an engine with a mandatory attribute.
    ("Defs/Wheel.md", "---\ntype: PartDef\nname: Wheel\n---\n\nA wheel.\n"),
    ("Defs/Tyre.md", "---\ntype: PartDef\nname: Tyre\nfeatures:\n  - {name: pressure, typedBy: ScalarValues::Real}\n---\n\nA tyre.\n"),
    ("Defs/Engine.md", "---\ntype: PartDef\nname: Engine\nfeatures:\n  - {name: power, typedBy: ScalarValues::Real}\n---\n\nAn engine.\n"),
    ("Defs/Truck.md", "---\ntype: PartDef\nname: Truck\nfeatures:\n  - {name: wheels, type: Part, typedBy: Defs::Wheel, multiplicity: \"4..8\"}\n---\n\nA truck.\n"),
    ("Defs/Cart.md", "---\ntype: PartDef\nname: Cart\nfeatures:\n  - {name: wheels, type: Part, typedBy: Defs::Wheel, multiplicity: \"4\"}\n---\n\nA cart.\n"),
    (
        "Defs/Car.md",
        "---\ntype: PartDef\nname: Car\nfeatures:\n  - {name: wheels, type: Part, typedBy: Defs::Wheel, multiplicity: \"4\"}\n  - {name: spares, type: Part, typedBy: Defs::Tyre, multiplicity: \"4\"}\n  - {name: engine, type: Part, typedBy: Defs::Engine}\n---\n\nA car.\n",
    ),
    // Supplies to point at.
    ("Site/_index.md", "---\ntype: Package\nname: Site\nisComplete: true\n---\n\nA configured site: every usage here is complete.\n"),
    ("Site/s1.md", "---\ntype: Part\nname: s1\ntypedBy: Defs::Supply\n---\n\nSupply one.\n"),
    ("Site/s2.md", "---\ntype: Part\nname: s2\ntypedBy: Defs::Supply\n---\n\nSupply two.\n"),
    ("Proto/_index.md", "---\ntype: Package\nname: Proto\n---\n\nNot marked complete.\n"),
];

fn model(files: &[(&str, &str)]) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n\nRoot.\n");
    for (p, c) in DEFS.iter().chain(files) {
        write(&r, p, c);
    }
    walk_model(&r).unwrap()
}

/// `(file path relative to the model root, message)` of every finding with `code`.
fn found(els: &[RawElement], code: &str) -> Vec<(String, String)> {
    let root = els.iter().find(|e| e.qualified_name.is_empty()).map(|e| Path::new(&e.file_path).parent().unwrap().to_path_buf()).unwrap();
    validate(els)
        .findings
        .iter()
        .filter(|f| f.code == code)
        .map(|f| (Path::new(&f.file).strip_prefix(&root).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| f.file.clone()), f.message.clone()))
        .collect()
}

fn in_file<'a>(v: &'a [(String, String)], file: &str) -> Vec<&'a str> {
    v.iter().filter(|(f, _)| f == file).map(|(_, m)| m.as_str()).collect()
}

fn part(name: &str, body: &str) -> String {
    format!("---\ntype: Part\nname: {name}\n{body}---\n\nA usage.\n")
}

/// A pump usage at `Site/<name>.md` with its address and one filter given; `extra` is more frontmatter.
fn pump(name: &str, ty: &str, features: &str, extra: &str) -> (String, String) {
    (format!("Site/{name}.md"), part(name, &format!("typedBy: {ty}\n{extra}features:\n  - {{name: address, value: 3}}\n{features}")))
}

fn owned(v: &[(String, String)]) -> Vec<(&str, &str)> {
    v.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-011 — references (REQ-TRS-USAGE-010)
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_issue_example_lists_the_missing_supply_and_filters() {
    let els = model(&[("Site/pump1.md", &part("pump1", "typedBy: Defs::Pump\nfeatures:\n  - {name: address, value: 3}\n"))]);
    let w = found(&els, "W685");
    let m = in_file(&w, "Site/pump1.md");
    assert_eq!(m.len(), 1, "one W685 for the usage: {w:?}");
    assert!(m[0].contains("'supply' of 'Defs::Pump' (reference: 0 of 1 targets)"), "{}", m[0]);
    assert!(m[0].contains("'filter' of 'Defs::Pump' (1..2: 0 usages)"), "{}", m[0]);
    assert!(!m[0].contains("'address'"), "address is given: {}", m[0]);
    assert!(found(&els, "W686").is_empty());
}

#[test]
fn a_reference_target_is_a_value_references_an_outside_subsets_or_inherited() {
    let filt = "  - {name: filter}\n";
    let cases: Vec<(String, String)> = vec![
        pump("byValue", "Defs::Pump", &format!("{filt}  - {{name: supply, value: Site::s1}}\n"), ""),
        pump("byReferences", "Defs::Pump", &format!("{filt}  - {{name: supply, references: [Site::s1]}}\n"), ""),
        pump("bySubsets", "Defs::Pump", &format!("{filt}  - {{name: supply, subsets: [Site::s1]}}\n"), ""),
        pump("byRedefines", "Defs::Pump", &format!("{filt}  - {{name: feed, redefines: supply, value: Site::s2}}\n"), ""),
        pump("byDefValue", "Defs::FedPump", filt, ""),
        pump("byDefDefault", "Defs::DefaultPump", filt, ""),
        ("Site/byChild.md".into(), part("byChild", "typedBy: Defs::Pump\nfeatures:\n  - {name: address, value: 3}\n  - {name: filter}\n")),
        ("Site/byChild/supply.md".into(), part("supply", "isReference: true\nvalue: Site::s1\n")),
        // Inherited along the usage's own subsets: chain from a usage outside the complete package.
        ("Proto/base.md".into(), part("base", "typedBy: Defs::Pump\nfeatures:\n  - {name: supply, value: Site::s2}\n")),
        ("Site/bySubsetsChain.md".into(), part("bySubsetsChain", "typedBy: Defs::Pump\nsubsets: [Proto::base]\nfeatures:\n  - {name: address, value: 3}\n  - {name: filter}\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W685");
    assert!(w.is_empty(), "every supply has a target: {w:?}");
}

#[test]
fn a_reference_with_too_few_distinct_targets_is_listed() {
    let filt = "  - {name: filter}\n";
    let cases: Vec<(String, String)> = vec![
        pump("unresolved", "Defs::Pump", &format!("{filt}  - {{name: supply, value: Site::nothere}}\n"), ""),
        ("Site/twin.md".into(), part("twin", "typedBy: Defs::TwinPump\nfeatures:\n  - {name: supply, value: [Site::s1, Site::s1]}\n")),
        ("Site/twinOk.md".into(), part("twinOk", "typedBy: Defs::TwinPump\nfeatures:\n  - {name: supply, value: [Site::s1, Site::s2]}\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W685");
    let u = in_file(&w, "Site/unresolved.md");
    assert_eq!(u.len(), 1, "{w:?}");
    assert!(u[0].contains("'supply' of 'Defs::Pump' (reference: 0 of 1 targets)"), "{}", u[0]);
    assert!(!found(&els, "E685").is_empty(), "the unresolved value is E685");
    let t = in_file(&w, "Site/twin.md");
    assert_eq!(t.len(), 1, "{w:?}");
    assert!(t[0].contains("'supply' of 'Defs::TwinPump' (reference: 1 of 2 targets)"), "the same target counts once: {}", t[0]);
    assert!(in_file(&w, "Site/twinOk.md").is_empty(), "{w:?}");
}

#[test]
fn derived_cross_and_not_complete_references_are_exempt() {
    let cases: Vec<(String, String)> = vec![
        ("Site/derived.md".into(), part("derived", "typedBy: Defs::DerivedPump\n")),
        ("Site/cross.md".into(), part("cross", "typedBy: Defs::CrossPump\n")),
        ("Site/optedOut.md".into(), part("optedOut", "typedBy: Defs::Pump\nisComplete: false\n")),
        ("Proto/open.md".into(), part("open", "typedBy: Defs::Pump\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W685");
    assert!(w.is_empty(), "{w:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-012 — part, item and port counts (REQ-TRS-USAGE-011, -012)
// ---------------------------------------------------------------------------------------------------------------

const SUPPLY: &str = "  - {name: supply, value: Site::s1}\n";

#[test]
fn a_usage_counts_for_the_feature_it_subsets_redefines_or_is_named_after() {
    let cases: Vec<(String, String)> = vec![
        pump("bare", "Defs::Pump", SUPPLY, ""),
        ("Site/bare/f1.md".into(), part("f1", "typedBy: Defs::Filter\nsubsets: [filter]\n")),
        pump("qualified", "Defs::Pump", SUPPLY, ""),
        ("Site/qualified/f1.md".into(), part("f1", "typedBy: Defs::Filter\nsubsets: [Defs::Pump::filter]\n")),
        pump("named", "Defs::Pump", SUPPLY, ""),
        ("Site/named/filter.md".into(), part("filter", "typedBy: Defs::Filter\n")),
        pump("redefining", "Defs::Pump", SUPPLY, ""),
        ("Site/redefining/main.md".into(), part("main", "redefines: filter\n")),
        pump("inline", "Defs::Pump", &format!("{SUPPLY}  - {{name: f1, type: Part, typedBy: Defs::Filter, subsets: [filter]}}\n"), ""),
        // Inherited through the usage's own subsets: chain (a usage outside the complete package owns the filter).
        ("Proto/base.md".into(), part("base", "typedBy: Defs::Pump\n")),
        ("Proto/base/f1.md".into(), part("f1", "typedBy: Defs::Filter\nsubsets: [filter]\n")),
        ("Site/inherited.md".into(), part("inherited", "typedBy: Defs::Pump\nsubsets: [Proto::base]\nfeatures:\n  - {name: address, value: 3}\n  - {name: supply, value: Site::s1}\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W685");
    assert!(w.is_empty(), "each pump has a filter: {w:?}");
    assert!(found(&els, "W686").is_empty());
}

#[test]
fn a_type_only_child_counts_for_nothing_and_the_finding_names_the_line_to_add() {
    let cases: Vec<(String, String)> = vec![pump("p", "Defs::Pump", SUPPLY, ""), ("Site/p/f3.md".into(), part("f3", "typedBy: Defs::Filter\n"))];
    let els = model(&owned(&cases));
    let w = found(&els, "W685");
    let m = in_file(&w, "Site/p.md");
    assert_eq!(m.len(), 1, "{w:?}");
    assert!(m[0].contains("'filter' of 'Defs::Pump' (1..2: 0 usages)"), "{}", m[0]);
    assert!(m[0].contains("Site::p::f3"), "names the type-only usage: {}", m[0]);
    assert!(m[0].contains("subsets: [filter]"), "names the line to add: {}", m[0]);
}

#[test]
fn a_usage_counts_its_effective_lower_bound() {
    let cases: Vec<(String, String)> = vec![
        // `w :> wheels` with no multiplicity of its own has wheels' 4..8: it counts 4.
        ("Site/t1.md".into(), part("t1", "typedBy: Defs::Truck\n")),
        ("Site/t1/w.md".into(), part("w", "subsets: [wheels]\n")),
        // Three wheels of multiplicity 1 count 3.
        ("Site/t2.md".into(), part("t2", "typedBy: Defs::Truck\n")),
        ("Site/t2/w1.md".into(), part("w1", "subsets: [wheels]\nmultiplicity: \"1\"\n")),
        ("Site/t2/w2.md".into(), part("w2", "subsets: [wheels]\nmultiplicity: \"1\"\n")),
        ("Site/t2/w3.md".into(), part("w3", "subsets: [wheels]\nmultiplicity: \"1\"\n")),
        // A redefinition stands for the whole feature.
        ("Site/t3.md".into(), part("t3", "typedBy: Defs::Truck\nfeatures:\n  - {name: wheels, multiplicity: \"6\"}\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W685");
    assert!(in_file(&w, "Site/t1.md").is_empty(), "{w:?}");
    assert!(in_file(&w, "Site/t3.md").is_empty(), "{w:?}");
    let m = in_file(&w, "Site/t2.md");
    assert_eq!(m.len(), 1, "{w:?}");
    assert!(m[0].contains("'wheels' of 'Defs::Truck' (4..8: 3 usages)"), "{}", m[0]);
}

#[test]
fn a_feature_the_definition_fixes_needs_no_usage() {
    let els = model(&[("Site/car.md", &part("car", "typedBy: Defs::Car\n"))]);
    let w = found(&els, "W685");
    let m = in_file(&w, "Site/car.md");
    assert_eq!(m.len(), 1, "{w:?}");
    assert!(!m[0].contains("'wheels'"), "wheels [4] of a type with nothing to set is fixed: {}", m[0]);
    assert!(m[0].contains("'spares' of 'Defs::Car' (4: 0 usages)"), "a tyre has a pressure to set: {}", m[0]);
    assert!(m[0].contains("'engine' of 'Defs::Car' (1: 0 usages)"), "an engine has a power to set: {}", m[0]);
}

#[test]
fn the_child_files_of_a_complete_usage_are_complete() {
    let cases: Vec<(String, String)> = vec![
        ("Proto/mp.md".into(), part("mp", "typedBy: Defs::MeshPump\nisComplete: true\nfeatures:\n  - {name: inl, type: Part, typedBy: Defs::MeshFilter, subsets: [filter]}\n")),
        ("Proto/mp/f1.md".into(), part("f1", "typedBy: Defs::MeshFilter\nsubsets: [filter]\n")),
        ("Proto/mp/f2.md".into(), part("f2", "typedBy: Defs::MeshFilter\nsubsets: [filter]\nmultiplicity: \"0..1\"\nisComplete: false\n")),
        // Not complete: its child is not either.
        ("Proto/open.md".into(), part("open", "typedBy: Defs::MeshPump\n")),
        ("Proto/open/f1.md".into(), part("f1", "typedBy: Defs::MeshFilter\nsubsets: [filter]\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W685");
    let f1 = in_file(&w, "Proto/mp/f1.md");
    assert_eq!(f1.len(), 1, "{w:?}");
    assert!(f1[0].contains("'mesh' of 'Defs::MeshFilter'"), "{}", f1[0]);
    assert!(f1[0].contains("Proto::mp"), "names the complete owner: {}", f1[0]);
    let mp = in_file(&w, "Proto/mp.md");
    assert_eq!(mp.len(), 1, "the inline entry is checked as before: {w:?}");
    assert!(mp[0].contains("inl.mesh"), "{}", mp[0]);
    assert!(in_file(&w, "Proto/mp/f2.md").is_empty(), "{w:?}");
    assert!(in_file(&w, "Proto/open/f1.md").is_empty(), "{w:?}");
    assert!(in_file(&w, "Proto/open.md").is_empty(), "{w:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-013 — excess (REQ-TRS-USAGE-013)
// ---------------------------------------------------------------------------------------------------------------

fn three_filters(dir: &str, extra: &str) -> Vec<(String, String)> {
    vec![
        (format!("{dir}/p.md"), part("p", &format!("typedBy: Defs::Pump\n{extra}features:\n  - {{name: address, value: 3}}\n  - {{name: supply, value: Site::s1}}\n"))),
        (format!("{dir}/p/f1.md"), part("f1", "typedBy: Defs::Filter\nsubsets: [filter]\n")),
        (format!("{dir}/p/f2.md"), part("f2", "typedBy: Defs::Filter\nsubsets: [filter]\n")),
        (format!("{dir}/p/f3.md"), part("f3", "typedBy: Defs::Filter\nsubsets: [filter]\nmultiplicity: \"1\"\n")),
    ]
}

#[test]
fn more_usages_than_the_upper_bound_is_w686_with_or_without_is_complete() {
    for (dir, extra) in [("Proto", ""), ("Site", ""), ("Proto", "isComplete: true\n")] {
        let els = model(&owned(&three_filters(dir, extra)));
        let w = found(&els, "W686");
        let m = in_file(&w, &format!("{dir}/p.md"));
        assert_eq!(m.len(), 1, "{dir} {extra}: {w:?}");
        assert!(m[0].contains("'filter' of 'Defs::Pump'"), "{}", m[0]);
        assert!(m[0].contains("1..2"), "{}", m[0]);
        for u in ["f1", "f2", "f3"] {
            assert!(m[0].contains(&format!("{dir}::p::{u}")), "lists {u}: {}", m[0]);
        }
        assert!(m[0].contains("multiplicity: \"1\""), "suggests a multiplicity: {}", m[0]);
        assert!(found(&els, "W685").iter().all(|(_, m)| !m.contains("'filter'")), "no shortfall");
    }
}

#[test]
fn usages_inheriting_a_large_multiplicity_are_named() {
    let cases: Vec<(String, String)> = vec![
        ("Proto/c.md".into(), part("c", "typedBy: Defs::Cart\n")),
        ("Proto/c/front.md".into(), part("front", "subsets: [wheels]\n")),
        ("Proto/c/rear.md".into(), part("rear", "subsets: [wheels]\n")),
        // Four wheels of one each are exactly four.
        ("Proto/ok.md".into(), part("ok", "typedBy: Defs::Cart\n")),
        ("Proto/ok/a.md".into(), part("a", "subsets: [wheels]\nmultiplicity: \"1\"\n")),
        ("Proto/ok/b.md".into(), part("b", "subsets: [wheels]\nmultiplicity: \"1\"\n")),
        ("Proto/ok/c.md".into(), part("c", "subsets: [wheels]\nmultiplicity: \"1\"\n")),
        ("Proto/ok/d.md".into(), part("d", "subsets: [wheels]\nmultiplicity: \"1\"\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W686");
    let m = in_file(&w, "Proto/c.md");
    assert_eq!(m.len(), 1, "{w:?}");
    assert!(m[0].contains("Proto::c::front") && m[0].contains("Proto::c::rear"), "{}", m[0]);
    assert!(m[0].contains("8"), "they add up to 8: {}", m[0]);
    assert!(in_file(&w, "Proto/ok.md").is_empty(), "{w:?}");
}

#[test]
fn a_usage_subsetting_a_counted_usage_is_not_counted_again() {
    let cases: Vec<(String, String)> = vec![
        ("Proto/s.md".into(), part("s", "typedBy: Defs::Solo\n")),
        ("Proto/s/f1.md".into(), part("f1", "typedBy: Defs::Filter\nsubsets: [filter]\n")),
        ("Proto/s/g.md".into(), part("g", "typedBy: Defs::Filter\nsubsets: [f1]\n")),
    ];
    let els = model(&owned(&cases));
    assert!(found(&els, "W686").is_empty(), "{:?}", found(&els, "W686"));
}

#[test]
fn reference_excess_counts_distinct_targets() {
    let cases: Vec<(String, String)> = vec![
        ("Proto/two.md".into(), part("two", "typedBy: Defs::Pump\nfeatures:\n  - {name: supply, value: Site::s1}\n  - {name: backup, subsets: [supply], value: Site::s2}\n")),
        ("Proto/same.md".into(), part("same", "typedBy: Defs::Pump\nfeatures:\n  - {name: supply, value: Site::s1}\n  - {name: backup, subsets: [supply], value: Site::s1}\n")),
    ];
    let els = model(&owned(&cases));
    let w = found(&els, "W686");
    let m = in_file(&w, "Proto/two.md");
    assert_eq!(m.len(), 1, "{w:?}");
    assert!(m[0].contains("'supply' of 'Defs::Pump'") && m[0].contains("Site::s1") && m[0].contains("Site::s2"), "{}", m[0]);
    assert!(in_file(&w, "Proto/same.md").is_empty(), "{w:?}");
}

#[test]
fn a_count_w068_or_e686_reports_is_not_repeated() {
    let cases: Vec<(String, String)> = vec![
        ("Proto/wide.md".into(), part("wide", "typedBy: Defs::Pump\nfeatures:\n  - {name: filter, multiplicity: \"3\"}\n")),
        ("Proto/many.md".into(), part("many", "typedBy: Defs::Pump\nfeatures:\n  - {name: supply, value: [Site::s1, Site::s2]}\n")),
    ];
    let els = model(&owned(&cases));
    assert_eq!(in_file(&found(&els, "W068"), "Proto/wide.md").len(), 1);
    assert_eq!(in_file(&found(&els, "E686"), "Proto/many.md").len(), 1);
    assert!(found(&els, "W686").is_empty(), "{:?}", found(&els, "W686"));
}

#[test]
fn a_feature_whose_gated_alternatives_disagree_is_not_counted_in_the_base_model() {
    let cases: Vec<(String, String)> = vec![
        (
            "Defs/GatedPump.md".into(),
            "---\ntype: PartDef\nname: GatedPump\nfeatures:\n  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: \"1\", appliesWhen: Features::Small}\n  - {name: filter, type: Part, typedBy: Defs::Filter, multiplicity: \"3\", appliesWhen: Features::Large}\n---\n\nOne or three filters.\n".into(),
        ),
        ("Proto/g.md".into(), part("g", "typedBy: Defs::GatedPump\n")),
        ("Proto/g/f1.md".into(), part("f1", "subsets: [filter]\nmultiplicity: \"1\"\n")),
        ("Proto/g/f2.md".into(), part("f2", "subsets: [filter]\nmultiplicity: \"1\"\n")),
        ("Site/h.md".into(), part("h", "typedBy: Defs::GatedPump\n")),
    ];
    let els = model(&owned(&cases));
    assert!(found(&els, "W686").is_empty(), "{:?}", found(&els, "W686"));
    assert!(in_file(&found(&els, "W685"), "Site/h.md").is_empty(), "{:?}", found(&els, "W685"));
}
