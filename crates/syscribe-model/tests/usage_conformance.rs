//! TC-TRS-USAGE-001..005 (REQ-TRS-USAGE-002..006, GH #599, `ADR-SYS-USAGE-001` rules 1–5, part A): a value is
//! checked against its feature's effective type — its own type resolved like `E111`, else the type of the feature
//! it redefines or subsets — for range and pattern (`E682`), enumeration membership (`E684`), references (`E685`,
//! `W684`), the number of values (`E686`) and a `range:`/`pattern:` written on the `features:` entry itself.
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
    let p = std::env::temp_dir().join(format!("syscribe-usage-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// The AUTOSAR-shaped base of GH #599: types in `Types`, a `PduDef` whose features the usages redefine.
const BASE: &[(&str, &str)] = &[
    ("_index.md", "---\ntype: Package\nname: Root\n---\n\nRoot.\n"),
    ("Types/_index.md", "---\ntype: Package\nname: Types\n---\n\nTypes.\n"),
    ("Types/Int0To255.md", "---\ntype: AttributeDef\nname: Int0To255\nrange: \"0..255\"\n---\n\nA byte.\n"),
    ("Types/Name8.md", "---\ntype: AttributeDef\nname: Name8\npattern: \"[A-Z]{1,8}\"\n---\n\nA short name.\n"),
    ("Types/Crc16Mode.md", "---\ntype: EnumerationDef\nname: Crc16Mode\nvalues: [{name: CRC_16_TABLE}, {name: CRC_16_RUNTIME}]\n---\n\nCRC16.\n"),
    ("Types/Crc8Mode.md", "---\ntype: EnumerationDef\nname: Crc8Mode\nvalues: [{name: CRC_8_TABLE}, {name: CRC_8_RUNTIME}]\n---\n\nCRC8.\n"),
    ("Ecu/_index.md", "---\ntype: Package\nname: Ecu\n---\n\nThe ECU.\n"),
    ("Ecu/Sub/_index.md", "---\ntype: Package\nname: Sub\n---\n\nSub.\n"),
    ("Ecu/Sub/Small.md", "---\ntype: AttributeDef\nname: Small\nrange: \"0..9\"\n---\n\nSmall.\n"),
    ("Ecu/CanController.md", "---\ntype: PartDef\nname: CanController\n---\n\nA controller.\n"),
    ("Ecu/FastController.md", "---\ntype: PartDef\nname: FastController\nsupertype: CanController\n---\n\nA faster controller.\n"),
    ("Ecu/Ctrl1.md", "---\ntype: Part\nname: Ctrl1\ntypedBy: CanController\n---\n\nA controller.\n"),
    ("Ecu/Fast1.md", "---\ntype: Part\nname: Fast1\ntypedBy: FastController\n---\n\nA fast controller.\n"),
    (
        "Ecu/Board.md",
        "---\ntype: Part\nname: Board\ntypedBy: CanController\nfeatures:\n  - {name: slotA, type: Part, typedBy: Ecu::CanController}\n  - {name: alias, type: Part, isReference: true, typedBy: Ecu::CanController, value: slotA}\n  - name: bank\n    type: Part\n    features:\n      - {name: deep, type: Part, typedBy: Ecu::FastController}\n---\n\nA board with slots.\n",
    ),
    (
        "Ecu/PduDef.md",
        "---\ntype: PartDef\nname: PduDef\nfeatures:\n  - {name: controllerRef, type: Attribute, isReference: true, typedBy: Ecu::CanController}\n  - {name: length, type: Attribute, typedBy: Types::Int0To255}\n  - {name: label, type: Attribute, typedBy: Types::Name8}\n  - {name: crc, type: Attribute, typedBy: Types::Crc16Mode}\n  - {name: pair, type: Attribute, typedBy: Types::Int0To255, multiplicity: \"2..3\"}\n  - {name: open, type: Attribute, typedBy: Types::Int0To255, multiplicity: \"0..n\"}\n  - {name: bounded, type: Attribute, range: \"0..10\"}\n  - {name: ctrl, type: Part, isReference: true, typedBy: Ecu::CanController}\n  - {name: controllers, type: Part, isReference: true, typedBy: Ecu::CanController, multiplicity: \"0..*\"}\n---\n\nA PDU definition.\n",
    ),
    // An untyped redefinition in between: the type is found transitively.
    ("Ecu/ExtPduDef.md", "---\ntype: PartDef\nname: ExtPduDef\nsupertype: PduDef\nfeatures:\n  - {name: length, value: 7}\n---\n\nAn extended PDU.\n"),
];

fn model(extra: &[(&str, &str)]) -> Vec<RawElement> {
    let r = tempdir();
    for (p, c) in BASE.iter().chain(extra) {
        write(&r, p, c);
    }
    walk_model(&r).unwrap()
}

/// `(file name, message)` of every finding with `code`.
fn found(els: &[RawElement], code: &str) -> Vec<(String, String)> {
    validate(els)
        .findings
        .iter()
        .filter(|f| f.code == code)
        .map(|f| (Path::new(&f.file).file_name().unwrap().to_string_lossy().to_string(), f.message.clone()))
        .collect()
}

fn in_file<'a>(v: &'a [(String, String)], file: &str) -> Vec<&'a str> {
    v.iter().filter(|(f, _)| f == file).map(|(_, m)| m.as_str()).collect()
}

/// A part usage `Ecu::<name>` typed by `PduDef` with the given `features:` entries (YAML flow lines).
fn pdu(name: &str, entries: &[&str]) -> (String, String) {
    let feats: String = entries.iter().map(|e| format!("  - {e}\n")).collect();
    (format!("Ecu/{name}.md"), format!("---\ntype: Part\nname: {name}\ntypedBy: Ecu::PduDef\nfeatures:\n{feats}---\n\nA PDU.\n"))
}

fn with(files: &[(String, String)]) -> Vec<RawElement> {
    let v: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    model(&v)
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-001 — REQ-TRS-USAGE-002: the effective type
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_base_model_is_clean() {
    let els = model(&[]);
    for code in ["E682", "E684", "E685", "E686", "W684", "E123", "E680", "E683"] {
        assert!(found(&els, code).is_empty(), "{code}: {:?}", found(&els, code));
    }
}

#[test]
fn a_type_named_relative_to_the_owners_package_is_applied() {
    let els = with(&[(
        "Ecu/MyPdu4.md".into(),
        "---\ntype: PartDef\nname: MyPdu4\nfeatures:\n  - {name: a, type: Attribute, typedBy: Sub::Small, value: 50}\n  - {name: b, type: Attribute, typedBy: Small, value: 50}\n  - {name: c, type: Attribute, typedBy: Ecu::Sub::Small, value: 50}\n  - {name: ok, type: Attribute, typedBy: Sub::Small, value: 5}\n---\n\nScoped types.\n".into(),
    )]);
    let e = found(&els, "E682");
    let m = in_file(&e, "MyPdu4.md");
    assert_eq!(m.len(), 3, "{e:?}");
    assert!(m.iter().any(|x| x.contains("'a'") && x.contains("Ecu::Sub::Small")), "{m:?}");
}

#[test]
fn a_value_takes_the_type_of_the_feature_it_redefines_explicitly_or_by_name() {
    let els = with(&[
        pdu("Explicit", &["{name: length, redefines: PduDef::length, value: 300}"]),
        pdu("Implicit", &["{name: length, value: 301}", "{name: label, value: \"toolongname\"}"]),
        pdu("Fine", &["{name: length, value: 255}", "{name: label, value: \"OK\"}"]),
    ]);
    let e = found(&els, "E682");
    let explicit = in_file(&e, "Explicit.md");
    assert_eq!(explicit.len(), 1, "{e:?}");
    assert!(explicit[0].contains("300") && explicit[0].contains("0..255") && explicit[0].contains("Types::Int0To255"), "{explicit:?}");
    assert!(explicit[0].contains("Ecu::PduDef::length"), "names the feature the type comes from: {explicit:?}");
    let implicit = in_file(&e, "Implicit.md");
    assert_eq!(implicit.len(), 2, "{e:?}");
    assert!(implicit.iter().any(|m| m.contains("pattern")), "{implicit:?}");
    assert!(in_file(&e, "Fine.md").is_empty(), "{e:?}");
}

#[test]
fn the_inherited_type_is_found_transitively_and_through_subsets() {
    let els = with(&[
        ("Ecu/Ext1.md".into(), "---\ntype: Part\nname: Ext1\ntypedBy: Ecu::ExtPduDef\nfeatures:\n  - {name: length, value: 999}\n---\n\nExt.\n".into()),
        pdu("Subsetting", &["{name: len2, type: Attribute, subsets: [PduDef::length], value: 256}"]),
    ]);
    let e = found(&els, "E682");
    assert_eq!(in_file(&e, "Ext1.md").len(), 1, "transitive through ExtPduDef's untyped length: {e:?}");
    assert_eq!(in_file(&e, "Subsetting.md").len(), 1, "subsets: {e:?}");
}

#[test]
fn a_usage_element_redefining_an_inherited_feature_is_checked() {
    let els = with(&[
        ("Ecu/MyPdu3.md".into(), "---\ntype: Part\nname: MyPdu3\ntypedBy: Ecu::PduDef\n---\n\nU.\n".into()),
        ("Ecu/MyPdu3/length.md".into(), "---\ntype: Attribute\nname: length\nredefines: [PduDef::length]\nvalue: 400\n---\n\nExplicit.\n".into()),
        ("Ecu/MyPdu5.md".into(), "---\ntype: Part\nname: MyPdu5\ntypedBy: Ecu::PduDef\n---\n\nU.\n".into()),
        ("Ecu/MyPdu5/length.md".into(), "---\ntype: Attribute\nname: length\nvalue: 401\n---\n\nBy name.\n".into()),
    ]);
    let e = found(&els, "E682");
    assert_eq!(in_file(&e, "length.md").len(), 2, "{e:?}");
}

#[test]
fn a_nested_entry_is_checked() {
    let els = with(&[(
        "Ecu/Nest.md".into(),
        "---\ntype: Part\nname: Nest\ntypedBy: Ecu::PduDef\nfeatures:\n  - name: nest\n    type: Part\n    typedBy: Ecu::CanController\n    features:\n      - {name: inner, type: Attribute, typedBy: Types::Int0To255, value: 999}\n---\n\nNested.\n"
            .into(),
    )]);
    let e = found(&els, "E682");
    let m = in_file(&e, "Nest.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("nest.inner"), "named by its path: {m:?}");
}

#[test]
fn a_list_value_is_checked_member_by_member() {
    let els = with(&[pdu("Many", &["{name: open2, type: Attribute, typedBy: Types::Int0To255, multiplicity: \"*\", value: [1, 300, 3]}"])]);
    let e = found(&els, "E682");
    let m = in_file(&e, "Many.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("300"), "names the member: {m:?}");
    assert!(!m[0].contains("bound to ,"), "not garbled: {m:?}");
    assert!(!m[0].contains("not a number"), "{m:?}");
}

#[test]
fn an_unresolved_type_or_redefinition_is_not_checked() {
    let els = with(&[pdu(
        "Unres",
        &["{name: x, type: Attribute, typedBy: Types::Nope, value: 999}", "{name: y, redefines: PduDef::nope, value: 999}"],
    )]);
    assert!(in_file(&found(&els, "E682"), "Unres.md").is_empty());
    assert!(!in_file(&found(&els, "E111"), "Unres.md").is_empty());
    assert!(!in_file(&found(&els, "E113"), "Unres.md").is_empty());
}

#[test]
fn a_bound_value_is_skipped_on_the_base_model() {
    let els = with(&[pdu("Bound", &["{name: length, value: \"{{Features::Inv.limitV}}\"}", "{name: crc, value: \"{{Features::Inv.mode}}\"}"])]);
    for code in ["E682", "E684", "E686"] {
        assert!(in_file(&found(&els, code), "Bound.md").is_empty(), "{code}");
    }
}

/// A gated alternative group in the definition: an inherited type is used only when every alternative agrees.
#[test]
fn gated_alternatives_are_checked_each_on_their_own_and_agree_for_an_inherited_type() {
    let fm = "---\ntype: FeatureModel\nname: Features\nfeatureTree:\n  - {name: Grid, mandatory: true, groupKind: alternative, isAbstract: true}\n  - {name: Grid.EU, groupKind: optional}\n  - {name: Grid.US, groupKind: optional}\n---\n\nFeatures.\n";
    let def = "---\ntype: PartDef\nname: GDef\nfeatures:\n  - {name: v, type: Attribute, typedBy: Types::Int0To255, appliesWhen: Features::Grid::EU}\n  - {name: v, type: Attribute, typedBy: Ecu::Sub::Small, appliesWhen: Features::Grid::US}\n  - {name: w, type: Attribute, typedBy: Ecu::Sub::Small, appliesWhen: Features::Grid::EU}\n  - {name: w, type: Attribute, typedBy: Ecu::Sub::Small, appliesWhen: Features::Grid::US}\n  - {name: own, type: Attribute, typedBy: Ecu::Sub::Small, value: 50, appliesWhen: Features::Grid::EU}\n  - {name: own, type: Attribute, typedBy: Ecu::Sub::Small, value: 5, appliesWhen: Features::Grid::US}\n---\n\nGated.\n";
    let usage = "---\ntype: Part\nname: GUse\ntypedBy: Ecu::GDef\nfeatures:\n  - {name: v, value: 50}\n  - {name: w, value: 50}\n---\n\nUse.\n";
    let els = with(&[("Features/_index.md".into(), fm.into()), ("Ecu/GDef.md".into(), def.into()), ("Ecu/GUse.md".into(), usage.into())]);
    let e = found(&els, "E682");
    let u = in_file(&e, "GUse.md");
    assert_eq!(u.len(), 1, "only w, whose alternatives agree: {e:?}");
    assert!(u[0].contains("'w'"), "{u:?}");
    let d = in_file(&e, "GDef.md");
    assert_eq!(d.len(), 1, "each alternative's own value on its own: {e:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-002 — REQ-TRS-USAGE-003: enumeration values (E684)
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_literal_of_another_enumeration_is_e684_naming_both() {
    let els = with(&[pdu("Crc", &["{name: crc, value: \"Types::Crc8Mode::CRC_8_TABLE\"}"])]);
    let e = found(&els, "E684");
    let m = in_file(&e, "Crc.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("Crc8Mode") && m[0].contains("Crc16Mode"), "{m:?}");
}

#[test]
fn a_bare_unknown_name_is_e684_listing_the_literals_closest_first() {
    let els = with(&[pdu("Bare", &["{name: crc, value: CRC_16_RUNTIM}"])]);
    let e = found(&els, "E684");
    let m = in_file(&e, "Bare.md");
    assert_eq!(m.len(), 1, "{e:?}");
    let (a, b) = (m[0].find("CRC_16_RUNTIME").unwrap(), m[0].find("CRC_16_TABLE").unwrap());
    assert!(a < b, "closest first: {m:?}");
}

#[test]
fn a_literal_of_the_features_enumeration_is_quiet_in_either_form() {
    let els = with(&[
        pdu("Good", &["{name: crc, value: CRC_16_TABLE}"]),
        pdu("Good2", &["{name: crc, value: \"Types::Crc16Mode::CRC_16_RUNTIME\"}"]),
        pdu("Good3", &["{name: crc, value: \"Crc16Mode::CRC_16_RUNTIME\"}"]),
    ]);
    assert!(found(&els, "E684").is_empty(), "{:?}", found(&els, "E684"));
    assert!(found(&els, "E124").is_empty(), "{:?}", found(&els, "E124"));
}

#[test]
fn a_missing_literal_of_the_same_enumeration_stays_e124() {
    let els = with(&[pdu("Nope", &["{name: crc, value: \"Types::Crc16Mode::CRC_16_NOPE\"}"])]);
    assert_eq!(in_file(&found(&els, "E124"), "Nope.md").len(), 1);
    assert!(in_file(&found(&els, "E684"), "Nope.md").is_empty(), "{:?}", found(&els, "E684"));
}

#[test]
fn an_enumeration_value_on_a_usage_element_and_in_a_list_is_checked() {
    let els = with(&[
        ("Ecu/P6.md".into(), "---\ntype: Part\nname: P6\ntypedBy: Ecu::PduDef\n---\n\nU.\n".into()),
        ("Ecu/P6/crc.md".into(), "---\ntype: Attribute\nname: crc\nvalue: CRC_8_TABLE\n---\n\nWrong literal.\n".into()),
        pdu("Modes", &["{name: modes, type: Attribute, typedBy: Types::Crc16Mode, multiplicity: \"*\", value: [CRC_16_TABLE, BOGUS]}"]),
    ]);
    let e = found(&els, "E684");
    assert_eq!(in_file(&e, "crc.md").len(), 1, "{e:?}");
    let m = in_file(&e, "Modes.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("BOGUS"), "{m:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-003 — REQ-TRS-USAGE-004: reference values (E685, W684)
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn an_unresolved_reference_is_e685() {
    let els = with(&[pdu("R1", &["{name: ctrl, value: Ecu::DoesNotExist}", "{name: controllerRef, value: Nowhere}"])]);
    let e = found(&els, "E685");
    assert_eq!(in_file(&e, "R1.md").len(), 2, "{e:?}");
}

#[test]
fn a_reference_does_not_resolve_by_display_name_alone() {
    // `Fast1` is a unique basic name, but a reference value names a qualified name or an id (owner decision 4).
    let els = with(&[(
        "Other/_index.md".into(),
        "---\ntype: Package\nname: Other\n---\n\nOther.\n".into(),
    ), (
        "Other/R2.md".into(),
        "---\ntype: Part\nname: R2\ntypedBy: Ecu::PduDef\nfeatures:\n  - {name: ctrl, value: Fast1}\n  - {name: controllerRef, value: Ecu::Fast1}\n---\n\nR2.\n".into(),
    )]);
    let e = found(&els, "E685");
    let m = in_file(&e, "R2.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("Fast1"), "{m:?}");
}

#[test]
fn a_reference_of_the_wrong_type_is_w684_and_a_specialization_is_quiet() {
    let els = with(&[
        pdu("R3", &["{name: ctrl, value: Ecu::Ctrl1}", "{name: controllerRef, value: Ecu::Fast1}", "{name: controllers, value: [Ecu::Ctrl1, Ecu::Fast1]}"]),
        pdu("R4", &["{name: ctrl, value: Ecu::R3}"]),
        pdu("R5", &["{name: controllerRef, redefines: PduDef::controllerRef, value: Ecu::PduDef}"]),
    ]);
    let w = found(&els, "W684");
    assert!(in_file(&w, "R3.md").is_empty(), "{w:?}");
    assert_eq!(in_file(&w, "R4.md").len(), 1, "a PduDef usage is no CanController: {w:?}");
    assert!(in_file(&w, "R4.md")[0].contains("CanController"), "{w:?}");
    assert_eq!(in_file(&w, "R5.md").len(), 1, "{w:?}");
    assert!(found(&els, "E685").is_empty(), "{:?}", found(&els, "E685"));
}

#[test]
fn a_reference_on_a_usage_element_is_checked() {
    let els = with(&[
        ("Ecu/MyPdu3.md".into(), "---\ntype: Part\nname: MyPdu3\ntypedBy: Ecu::PduDef\n---\n\nU.\n".into()),
        (
            "Ecu/MyPdu3/controllerRef.md".into(),
            "---\ntype: Attribute\nname: controllerRef\nisReference: true\nredefines: [PduDef::controllerRef]\ntypedBy: Ecu::CanController\nvalue: Ecu::MyPdu3\n---\n\nBound to a PDU.\n".into(),
        ),
        ("Ecu/MyPdu3/ctrl.md".into(), "---\ntype: Part\nname: ctrl\nvalue: Ecu::Gone\n---\n\nUnresolved.\n".into()),
    ]);
    assert_eq!(in_file(&found(&els, "W684"), "controllerRef.md").len(), 1, "{:?}", found(&els, "W684"));
    assert_eq!(in_file(&found(&els, "E685"), "ctrl.md").len(), 1, "{:?}", found(&els, "E685"));
}

#[test]
fn a_reference_may_name_a_feature_chain_into_inline_features() {
    let els = with(&[pdu(
        "R6",
        &[
            "{name: ctrl, value: \"Ecu::Board::slotA\"}",
            "{name: controllerRef, value: \"Ecu::Board.bank.deep\"}",
            "{name: controllers, value: [\"Ecu::Board.nope\"]}",
        ],
    )]);
    let e = found(&els, "E685");
    let m = in_file(&e, "R6.md");
    assert_eq!(m.len(), 1, "only the missing chain: {e:?}");
    assert!(m[0].contains("Ecu::Board.nope"), "{m:?}");
    assert!(in_file(&found(&els, "W684"), "R6.md").is_empty(), "{:?}", found(&els, "W684"));
}

#[test]
fn a_reference_may_name_a_feature_of_an_enclosing_namespace() {
    // `Board`'s own `alias: slotA` (in BASE) resolves to its sibling feature; a missing one does not.
    let els = with(&[(
        "Ecu/Board2.md".into(),
        "---\ntype: Part\nname: Board2\ntypedBy: CanController\nfeatures:\n  - {name: slotB, type: Part, typedBy: Ecu::CanController}\n  - {name: alias, type: Part, isReference: true, typedBy: Ecu::CanController, value: slotZ}\n  - {name: alias2, type: Part, isReference: true, typedBy: Ecu::PduDef, value: slotB}\n---\n\nB2.\n".into(),
    )]);
    assert!(in_file(&found(&els, "E685"), "Board.md").is_empty(), "{:?}", found(&els, "E685"));
    let e = in_file(&found(&els, "E685"), "Board2.md").len();
    assert_eq!(e, 1, "{:?}", found(&els, "E685"));
    assert_eq!(in_file(&found(&els, "W684"), "Board2.md").len(), 1, "slotB is no PduDef: {:?}", found(&els, "W684"));
}

#[test]
fn a_reference_by_id_resolves() {
    let els = with(&[
        ("Reqs/_index.md".into(), "---\ntype: Package\nname: Reqs\n---\n\nReqs.\n".into()),
        ("Reqs/REQ-PDU-001.md".into(), "---\ntype: Requirement\nid: REQ-PDU-001\nname: A requirement\nstatus: draft\n---\n\nThe PDU shall be.\n".into()),
        (
            "Ecu/Trace.md".into(),
            "---\ntype: PartDef\nname: Trace\nfeatures:\n  - {name: req, type: Attribute, isReference: true, value: REQ-PDU-001}\n  - {name: req2, type: Attribute, isReference: true, value: REQ-PDU-999}\n---\n\nT.\n".into(),
        ),
    ]);
    let e = found(&els, "E685");
    let m = in_file(&e, "Trace.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("REQ-PDU-999"), "{m:?}");
}

#[test]
fn a_subsetting_usage_of_an_unrelated_type_is_w684() {
    let els = with(&[
        pdu("S1", &["{name: ctrl2, type: Part, typedBy: Ecu::PduDef, subsets: [PduDef::ctrl]}", "{name: ctrl3, type: Part, typedBy: Ecu::FastController, subsets: [PduDef::ctrl]}"]),
        ("Ecu/S2.md".into(), "---\ntype: Part\nname: S2\ntypedBy: Ecu::PduDef\n---\n\nU.\n".into()),
        ("Ecu/S2/w1.md".into(), "---\ntype: Part\nname: w1\ntypedBy: Ecu::PduDef\nsubsets: [PduDef::ctrl]\n---\n\nUnrelated.\n".into()),
    ]);
    let w = found(&els, "W684");
    let m = in_file(&w, "S1.md");
    assert_eq!(m.len(), 1, "{w:?}");
    assert!(m[0].contains("ctrl2"), "{m:?}");
    assert_eq!(in_file(&w, "w1.md").len(), 1, "{w:?}");
}

#[test]
fn an_inline_reference_attribute_may_be_typed_by_any_definition() {
    let els = with(&[(
        "Ecu/Refs.md".into(),
        "---\ntype: PartDef\nname: Refs\nfeatures:\n  - {name: r, type: Attribute, isReference: true, typedBy: Ecu::CanController}\n  - {name: notRef, type: Attribute, typedBy: Ecu::CanController}\n---\n\nRefs.\n".into(),
    )]);
    let e = found(&els, "E123");
    let m = in_file(&e, "Refs.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("notRef"), "{m:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-004 — REQ-TRS-USAGE-005: the number of values (E686)
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn too_many_values_for_the_own_multiplicity_is_e686() {
    let els = with(&[pdu("M1", &["{name: multi, type: Attribute, typedBy: Types::Int0To255, multiplicity: \"1\", value: [1, 2, 3]}"])]);
    let e = found(&els, "E686");
    let m = in_file(&e, "M1.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains('3') && m[0].contains("multiplicity"), "names the count and the multiplicity: {m:?}");
    assert!(in_file(&found(&els, "E682"), "M1.md").is_empty(), "each member is in range");
}

#[test]
fn the_multiplicity_is_inherited_through_redefinition() {
    let els = with(&[
        pdu("M2", &["{name: pair, value: [1, 2, 3, 4]}"]),
        pdu("M3", &["{name: pair, value: [1]}"]),
        pdu("M4", &["{name: pair, value: [1, 2]}", "{name: controllers, value: [Ecu::Ctrl1, Ecu::Fast1]}"]),
    ]);
    let e = found(&els, "E686");
    assert_eq!(in_file(&e, "M2.md").len(), 1, "{e:?}");
    assert_eq!(in_file(&e, "M3.md").len(), 1, "{e:?}");
    assert!(in_file(&e, "M4.md").is_empty(), "{e:?}");
}

#[test]
fn the_default_multiplicity_is_one_for_an_attribute_of_a_definition() {
    let els = with(&[(
        "Ecu/Defaults.md".into(),
        "---\ntype: PartDef\nname: Defaults\nfeatures:\n  - {name: a, type: Attribute, value: [1, 2]}\n  - {name: b, type: Attribute, value: 1}\n---\n\nDefaults.\n".into(),
    )]);
    let e = found(&els, "E686");
    let m = in_file(&e, "Defaults.md");
    assert_eq!(m.len(), 1, "{e:?}");
    assert!(m[0].contains("'a'"), "{m:?}");
}

#[test]
fn a_named_bound_is_not_compared() {
    let els = with(&[pdu("M5", &["{name: open, value: [1, 2, 3, 4, 5]}"])]);
    assert!(in_file(&found(&els, "E686"), "M5.md").is_empty(), "{:?}", found(&els, "E686"));
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-005 — REQ-TRS-USAGE-006: range and pattern on a features entry
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn an_entry_range_constrains_its_value_and_every_redefinition() {
    let els = with(&[
        ("Ecu/Ranged.md".into(), "---\ntype: PartDef\nname: Ranged\nfeatures:\n  - {name: rangedHere, type: Attribute, range: \"0..10\", value: 20}\n  - {name: p, type: Attribute, pattern: \"[a-z]+\", value: \"ABC\"}\n  - {name: fine, type: Attribute, range: \"0..10\", value: 3}\n---\n\nR.\n".into()),
        pdu("Bounded", &["{name: bounded, value: 11}"]),
    ]);
    let e = found(&els, "E682");
    assert_eq!(in_file(&e, "Ranged.md").len(), 2, "{e:?}");
    assert_eq!(in_file(&e, "Bounded.md").len(), 1, "inherited by redefinition: {e:?}");
    // `pattern:` is a known entry key
    assert!(in_file(&found(&els, "W047"), "Ranged.md").is_empty(), "{:?}", found(&els, "W047"));
}

#[test]
fn an_entry_range_must_narrow_the_type_and_the_redefined_feature() {
    let els = with(&[
        ("Ecu/Wide.md".into(), "---\ntype: PartDef\nname: Wide\nfeatures:\n  - {name: x, type: Attribute, typedBy: Types::Int0To255, range: \"0..300\"}\n  - {name: y, type: Attribute, typedBy: Types::Int0To255, range: \"0..100\"}\n  - {name: z, type: Attribute, typedBy: Types::Name8, pattern: \"[a-z]+\"}\n---\n\nW.\n".into()),
        pdu("Widen", &["{name: bounded, range: \"0..20\"}", "{name: length, range: \"10..20\", value: 15}"]),
    ]);
    let e = found(&els, "E683");
    assert_eq!(in_file(&e, "Wide.md").len(), 2, "x and z: {e:?}");
    assert_eq!(in_file(&e, "Widen.md").len(), 1, "bounded widened: {e:?}");
    assert!(in_file(&found(&els, "E682"), "Widen.md").is_empty(), "{:?}", found(&els, "E682"));
}

#[test]
fn a_malformed_entry_range_or_pattern_is_e680() {
    let els = with(&[(
        "Ecu/Bad.md".into(),
        "---\ntype: PartDef\nname: Bad\nfeatures:\n  - {name: x, type: Attribute, range: \"ten..twenty\"}\n  - {name: y, type: Attribute, pattern: \"[\"}\n---\n\nB.\n".into(),
    )]);
    assert_eq!(in_file(&found(&els, "E680"), "Bad.md").len(), 2, "{:?}", found(&els, "E680"));
}

#[test]
fn metadata_and_feature_definitions_keep_their_entry_range() {
    let els = with(&[
        ("Meta/_index.md".into(), "---\ntype: Package\nname: Meta\n---\n\nMeta.\n".into()),
        ("Meta/Safety.md".into(), "---\ntype: MetadataDef\nname: Safety\nfeatures:\n  - {name: level, type: Attribute, typedBy: ScalarValues::Integer, range: \"0..3\", default: 9}\n---\n\nS.\n".into()),
    ]);
    assert!(in_file(&found(&els, "E682"), "Safety.md").is_empty());
    assert!(in_file(&found(&els, "E680"), "Safety.md").is_empty());
}
