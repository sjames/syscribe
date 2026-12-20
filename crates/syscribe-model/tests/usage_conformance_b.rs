//! TC-TRS-USAGE-007..009 (REQ-TRS-USAGE-007..009, GH #599, `ADR-SYS-USAGE-001` rules 6–8, part B): a variation
//! holds only variants and a choice names one of them (`E687`, `E688`, inline `isVariation`), a stereotype applied
//! to a `features:` entry is checked like an element's (`E317`, `W045`, typed tagged values), and a usage marked
//! `isComplete: true` (or in a package marked so) gives a value for every mandatory attribute it inherits (`W685`).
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
    let p = std::env::temp_dir().join(format!("syscribe-usage-b-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn model(files: &[(&str, &str)]) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n\nRoot.\n");
    for (p, c) in files {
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

fn files(v: &[(String, String)]) -> Vec<&str> {
    let mut f: Vec<&str> = v.iter().map(|(f, _)| f.as_str()).collect();
    f.sort_unstable();
    f
}

fn part(name: &str, body: &str) -> String {
    format!("---\ntype: Part\nname: {name}\n{body}---\n\nA usage.\n")
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-007 — variations (REQ-TRS-USAGE-007)
// ---------------------------------------------------------------------------------------------------------------

/// Engines, a variation definition, and a `Vehicle` whose `engine` is a variation usage with variants v4 and v6.
const VARIATIONS: &[(&str, &str)] = &[
    ("Eng/_index.md", "---\ntype: Package\nname: Eng\n---\n\nEngines.\n"),
    ("Eng/Engine.md", "---\ntype: PartDef\nname: Engine\n---\n\nAn engine.\n"),
    ("Eng/V4Engine.md", "---\ntype: PartDef\nname: V4Engine\nsupertype: Engine\n---\n\nFour.\n"),
    ("Eng/V6Engine.md", "---\ntype: PartDef\nname: V6Engine\nsupertype: Engine\n---\n\nSix.\n"),
    // Unrelated to Engine: a variant typed by it is still no finding (REQ-TRS-USAGE-007 #implied).
    ("Eng/Electric.md", "---\ntype: PartDef\nname: Electric\n---\n\nElectric.\n"),
    ("Eng/Wankel.md", "---\ntype: PartDef\nname: Wankel\n---\n\nRotary.\n"),
    // A variation definition: its owned usages are variants, its features: entries implicitly so.
    (
        "Eng/EngineChoices/_index.md",
        "---\ntype: PartDef\nname: EngineChoices\nisVariation: true\nfeatures:\n  - {name: hybrid, type: Part, typedBy: Eng::Electric}\n---\n\nThe engines on offer.\n",
    ),
    ("Eng/EngineChoices/Four.md", "---\ntype: Part\nname: Four\nisVariant: true\ntypedBy: Eng::V4Engine\n---\n\nA variant.\n"),
    ("Eng/EngineChoices/Six.md", "---\ntype: Part\nname: Six\nisVariant: true\ntypedBy: Eng::Electric\n---\n\nA variant of an unrelated type.\n"),
    ("Eng/Vehicle/_index.md", "---\ntype: PartDef\nname: Vehicle\n---\n\nA vehicle.\n"),
    ("Eng/Vehicle/engine/_index.md", "---\ntype: Part\nname: engine\nisVariation: true\ntypedBy: Eng::Engine\n---\n\nThe engine choice.\n"),
    ("Eng/Vehicle/engine/v4.md", "---\ntype: Part\nname: v4\nisVariant: true\ntypedBy: Eng::V4Engine\n---\n\nV4.\n"),
    ("Eng/Vehicle/engine/v6.md", "---\ntype: Part\nname: v6\nisVariant: true\ntypedBy: Eng::V6Engine\n---\n\nV6.\n"),
    // An inline variation: the nested entries are its variants.
    (
        "Eng/Radio.md",
        "---\ntype: PartDef\nname: Radio\nfeatures:\n  - name: band\n    type: Part\n    isVariation: true\n    features:\n      - {name: lora, type: Part, typedBy: Eng::Electric}\n      - {name: cell, type: Part, typedBy: Eng::Wankel}\n---\n\nA radio with a band choice.\n",
    ),
];

fn variations(extra: &[(&str, &str)]) -> Vec<RawElement> {
    let all: Vec<(&str, &str)> = VARIATIONS.iter().chain(extra).copied().collect();
    model(&all)
}

#[test]
fn the_base_variation_model_is_clean() {
    let els = variations(&[]);
    for code in ["E687", "E688", "E121", "W047", "W685"] {
        assert!(found(&els, code).is_empty(), "{code}: {:?}", found(&els, code));
    }
}

#[test]
fn a_member_of_a_variation_that_is_not_a_variant_is_e687() {
    let els = variations(&[
        ("Eng/EngineChoices/Stray.md", "---\ntype: Part\nname: Stray\ntypedBy: Eng::V4Engine\n---\n\nNot a variant.\n"),
        ("Eng/Vehicle/engine/v8.md", "---\ntype: Part\nname: v8\ntypedBy: Eng::V6Engine\n---\n\nNot a variant either.\n"),
    ]);
    let e = found(&els, "E687");
    assert_eq!(files(&e), vec!["Stray.md", "v8.md"], "{e:?}");
    let m = in_file(&e, "Stray.md");
    assert!(m[0].contains("EngineChoices") && m[0].contains("isVariant"), "{m:?}");
}

#[test]
fn a_variation_that_specialises_a_variation_is_e687() {
    let els = variations(&[
        ("Eng/MoreChoices/_index.md", "---\ntype: PartDef\nname: MoreChoices\nisVariation: true\nsupertype: Eng::EngineChoices\n---\n\nA variation of a variation.\n"),
        // Not a variation: specialising one is fine.
        ("Eng/Plain.md", "---\ntype: PartDef\nname: Plain\nsupertype: Eng::EngineChoices\n---\n\nA plain definition.\n"),
    ]);
    let e = found(&els, "E687");
    assert_eq!(files(&e), vec!["_index.md"], "{e:?}");
    assert!(e[0].1.contains("MoreChoices") && e[0].1.contains("EngineChoices"), "{e:?}");
}

#[test]
fn a_redefinition_of_a_variation_usage_names_one_of_its_variants() {
    let els = variations(&[
        // By the type of a variant, by a value naming one, by subsets: — all fine.
        ("Eng/CarA.md", &part("CarA", "typedBy: Eng::Vehicle\nfeatures:\n  - {name: engine, typedBy: Eng::V6Engine}\n")),
        ("Eng/CarB.md", &part("CarB", "typedBy: Eng::Vehicle\nfeatures:\n  - {name: engine, value: v4}\n")),
        ("Eng/CarC.md", &part("CarC", "typedBy: Eng::Vehicle\nfeatures:\n  - {name: motor, redefines: engine, subsets: [Eng::Vehicle::engine::v6]}\n")),
        ("Eng/CarD.md", &part("CarD", "typedBy: Eng::Vehicle\nfeatures:\n  - {name: engine, value: Eng::Vehicle::engine::v6}\n")),
        // No choice: the choice stays open.
        ("Eng/CarE.md", &part("CarE", "typedBy: Eng::Vehicle\nfeatures:\n  - {name: engine, multiplicity: \"1\"}\n")),
        // Something that is none of the variants.
        ("Eng/CarX.md", &part("CarX", "typedBy: Eng::Vehicle\nfeatures:\n  - {name: engine, typedBy: Eng::Electric}\n")),
        ("Eng/CarY.md", &part("CarY", "typedBy: Eng::Vehicle\nfeatures:\n  - {name: engine, value: v8}\n")),
        // A usage element redefining it explicitly.
        ("Eng/CarZ/_index.md", &part("CarZ", "typedBy: Eng::Vehicle\n")),
        ("Eng/CarZ/engine.md", "---\ntype: Part\nname: engine\nredefines: Eng::Vehicle::engine\ntypedBy: Eng::Wankel\n---\n\nA wankel.\n"),
    ]);
    let e = found(&els, "E688");
    assert_eq!(files(&e), vec!["CarX.md", "CarY.md", "engine.md"], "{e:?}");
    for m in e.iter().map(|(_, m)| m) {
        assert!(m.contains("v4") && m.contains("v6"), "lists the variants: {m}");
        assert!(m.contains("Eng::Vehicle::engine"), "names the variation: {m}");
    }
}

#[test]
fn an_inline_variation_entry_holds_its_nested_entries_as_variants() {
    let els = variations(&[
        ("Eng/RadioA.md", &part("RadioA", "typedBy: Eng::Radio\nfeatures:\n  - {name: band, value: lora}\n")),
        ("Eng/RadioB.md", &part("RadioB", "typedBy: Eng::Radio\nfeatures:\n  - {name: band, typedBy: Eng::Wankel}\n")),
        ("Eng/RadioX.md", &part("RadioX", "typedBy: Eng::Radio\nfeatures:\n  - {name: band, value: wifi}\n")),
    ]);
    assert!(found(&els, "W047").is_empty(), "isVariation is an entry key: {:?}", found(&els, "W047"));
    let e = found(&els, "E688");
    assert_eq!(files(&e), vec!["RadioX.md"], "{e:?}");
    assert!(e[0].1.contains("lora") && e[0].1.contains("cell"), "{e:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-008 — metadata on a features: entry (REQ-TRS-USAGE-008)
// ---------------------------------------------------------------------------------------------------------------

const META: &[(&str, &str)] = &[
    ("Meta/_index.md", "---\ntype: Package\nname: Meta\n---\n\nStereotypes.\n"),
    (
        "Meta/Safety.md",
        "---\ntype: MetadataDef\nname: Safety\nfeatures:\n  - {name: level, typedBy: ScalarValues::Integer, range: \"0..4\"}\n---\n\nA safety level.\n",
    ),
];

#[test]
fn a_stereotype_on_a_feature_entry_is_checked_like_an_elements() {
    let mut all: Vec<(&str, &str)> = META.to_vec();
    let ok = part("Ok", "features:\n  - {name: a, metadata: [{type: Meta::Safety, level: 2}]}\n");
    let nope = part("Nope", "features:\n  - {name: a, metadata: [{type: Meta::Nope}]}\n");
    let undeclared = part("Undeclared", "features:\n  - {name: a, metadata: [{type: Meta::Safety, bogus: 1}]}\n");
    let typed = part("Typed", "features:\n  - name: outer\n    features:\n      - {name: inner, metadata: [{type: Meta::Safety, level: 9}]}\n");
    all.extend([("Ok.md", ok.as_str()), ("Nope.md", nope.as_str()), ("Undeclared.md", undeclared.as_str()), ("Typed.md", typed.as_str())]);
    let els = model(&all);
    let e317 = found(&els, "E317");
    assert_eq!(files(&e317), vec!["Nope.md"], "{e317:?}");
    assert!(e317[0].1.contains("Meta::Nope") && e317[0].1.contains("'a'"), "names the feature: {e317:?}");
    let w045 = found(&els, "W045");
    assert_eq!(files(&w045), vec!["Undeclared.md"], "{w045:?}");
    assert!(w045[0].1.contains("bogus") && w045[0].1.contains("'a'"), "{w045:?}");
    let e323 = found(&els, "E323");
    assert_eq!(files(&e323), vec!["Typed.md"], "a nested entry's typed tagged value: {e323:?}");
    assert!(e323[0].1.contains("outer.inner"), "names the entry by its path: {e323:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// TC-TRS-USAGE-009 — completeness (REQ-TRS-USAGE-009)
// ---------------------------------------------------------------------------------------------------------------

const COMPLETE: &[(&str, &str)] = &[
    ("Types/_index.md", "---\ntype: Package\nname: Types\n---\n\nTypes.\n"),
    ("Types/Byte.md", "---\ntype: AttributeDef\nname: Byte\nrange: \"0..255\"\n---\n\nA byte.\n"),
    ("Types/Retries.md", "---\ntype: AttributeDef\nname: Retries\nrange: \"0..5\"\ndefault: 3\n---\n\nWith a default.\n"),
    ("Cfg/_index.md", "---\ntype: Package\nname: Cfg\n---\n\nConfiguration.\n"),
    ("Cfg/Ctrl.md", "---\ntype: PartDef\nname: Ctrl\n---\n\nA controller.\n"),
    (
        "Cfg/PduDef/_index.md",
        "---\ntype: PartDef\nname: PduDef\nfeatures:\n  - {name: length, typedBy: Types::Byte}\n  - {name: id, typedBy: Types::Byte, multiplicity: \"1..*\"}\n  - {name: optional, typedBy: Types::Byte, multiplicity: \"0..1\"}\n  - {name: fixed, typedBy: Types::Byte, value: 8}\n  - {name: retries, typedBy: Types::Retries}\n  - {name: start, typedBy: Types::Byte, default: 0}\n  - {name: derived, typedBy: Types::Byte, isDerived: true}\n  - {name: ctrl, type: Part, typedBy: Cfg::Ctrl}\n---\n\nA PDU definition.\n",
    ),
    // A mandatory attribute declared as an owned usage element.
    ("Cfg/PduDef/crc.md", "---\ntype: Attribute\nname: crc\ntypedBy: Types::Byte\n---\n\nThe CRC.\n"),
    // A specialization that gives `crc` its value: its usages need not.
    ("Cfg/CrcPduDef.md", "---\ntype: PartDef\nname: CrcPduDef\nsupertype: PduDef\nfeatures:\n  - {name: crc, value: 7}\n---\n\nA PDU with a fixed CRC.\n"),
];

fn completeness(extra: &[(&str, &str)]) -> Vec<RawElement> {
    let all: Vec<(&str, &str)> = COMPLETE.iter().chain(extra).copied().collect();
    model(&all)
}

#[test]
fn a_complete_usage_gives_every_mandatory_attribute_it_inherits() {
    let els = completeness(&[
        ("Cfg/Full.md", &part("Full", "typedBy: Cfg::PduDef\nisComplete: true\nfeatures:\n  - {name: length, value: 8}\n  - {name: id, value: [1, 2]}\n  - {name: crc, value: 1}\n")),
        ("Cfg/Partial.md", &part("Partial", "typedBy: Cfg::PduDef\nisComplete: true\nfeatures:\n  - {name: length, value: 8}\n")),
        ("Cfg/Bare.md", &part("Bare", "typedBy: Cfg::PduDef\nisComplete: true\n")),
        ("Cfg/ViaSuper.md", &part("ViaSuper", "typedBy: Cfg::CrcPduDef\nisComplete: true\nfeatures:\n  - {name: length, value: 8}\n  - {name: id, value: 1}\n")),
        // Not marked complete: SysML v2 does not make an omitted feature an error.
        ("Cfg/Open.md", &part("Open", "typedBy: Cfg::PduDef\n")),
    ]);
    assert!(found(&els, "W047").is_empty(), "isComplete is a field: {:?}", found(&els, "W047"));
    let w = found(&els, "W685");
    assert_eq!(files(&w), vec!["Bare.md", "Partial.md"], "one warning per usage: {w:?}");
    let partial = in_file(&w, "Partial.md")[0];
    assert!(partial.contains("id") && partial.contains("crc"), "{partial}");
    for given in ["length", "optional", "fixed", "retries", "start", "derived", "ctrl"] {
        assert!(!partial.contains(&format!("'{given}'")), "{given} needs no value: {partial}");
    }
    let bare = in_file(&w, "Bare.md")[0];
    assert!(bare.contains("'length'") && bare.contains("'id'") && bare.contains("'crc'"), "{bare}");
}

#[test]
fn a_package_marked_complete_covers_every_usage_beneath_it() {
    let els = completeness(&[
        ("Cfg/Done/_index.md", "---\ntype: Package\nname: Done\nisComplete: true\n---\n\nEvery usage here is complete.\n"),
        ("Cfg/Done/Deep/_index.md", "---\ntype: Package\nname: Deep\n---\n\nNested.\n"),
        ("Cfg/Done/Deep/P1.md", &part("P1", "typedBy: Cfg::PduDef\nfeatures:\n  - {name: length, value: 8}\n  - {name: id, value: 1}\n")),
        // An explicit isComplete: false opts a usage out.
        ("Cfg/Done/P2.md", &part("P2", "typedBy: Cfg::PduDef\nisComplete: false\n")),
        // A definition in the package is not a usage.
        ("Cfg/Done/D1.md", "---\ntype: PartDef\nname: D1\nsupertype: Cfg::PduDef\n---\n\nA definition.\n"),
    ]);
    assert!(found(&els, "W047").is_empty(), "{:?}", found(&els, "W047"));
    let w = found(&els, "W685");
    assert_eq!(files(&w), vec!["P1.md"], "{w:?}");
    assert!(w[0].1.contains("'crc'") && !w[0].1.contains("'length'"), "{w:?}");
}

#[test]
fn is_complete_on_a_definition_is_w047() {
    let els = completeness(&[("Cfg/Def.md", "---\ntype: PartDef\nname: Def\nisComplete: true\n---\n\nA definition.\n")]);
    let w = found(&els, "W047");
    assert_eq!(files(&w), vec!["Def.md"], "{w:?}");
    assert!(w[0].1.contains("isComplete"), "{w:?}");
}

// GH #614 (REQ-TRS-USAGE-009 #entries): the inline part, item and port entries of a usage marked complete give a
// value for every mandatory attribute their type gives them, named by their path in the usage.

#[test]
fn the_inline_entries_of_a_complete_usage_give_every_mandatory_attribute() {
    let bus = "isComplete: true\nfeatures:\n  \
        - {name: tx, type: Part, typedBy: Cfg::PduDef, features: [{name: length, value: 8}, {name: id, value: 1}, {name: crc, value: 2}]}\n  \
        - {name: rx, type: Part, typedBy: Cfg::PduDef, features: [{name: length, value: 8}]}\n  \
        - {name: ack, type: Item, typedBy: Cfg::CrcPduDef, features: [{name: length, value: 8}, {name: id, value: 1}]}\n  \
        - {name: blob, typedBy: Types::Byte}\n  \
        - name: gw\n    type: Part\n    typedBy: Cfg::Ctrl\n    features:\n      - {name: inner, type: Port, typedBy: Cfg::PduDef, features: [{name: id, value: 3}, {name: crc, value: 4}]}\n";
    let els = completeness(&[
        ("Cfg/Bus.md", &part("Bus", bus)),
        // The same entries in a usage that is not marked complete: nothing.
        ("Cfg/OpenBus.md", &part("OpenBus", &bus.replace("isComplete: true\n", ""))),
    ]);
    let w = found(&els, "W685");
    assert_eq!(files(&w), vec!["Bus.md"], "one warning per usage: {w:?}");
    let m = &w[0].1;
    for missing in ["'rx.id'", "'rx.crc'", "'gw.inner.length'"] {
        assert!(m.contains(missing), "{missing} is missing: {m}");
    }
    for given in ["'tx.", "'ack.", "'rx.length'", "'rx.optional'", "'rx.retries'", "'rx.ctrl'", "'gw.inner.id'", "'blob"] {
        assert!(!m.contains(given), "{given} needs no value: {m}");
    }
    assert!(m.contains("of 'Cfg::PduDef'"), "names where the attribute is declared: {m}");
}

#[test]
fn an_inline_entry_redefining_a_part_takes_its_type() {
    let els = completeness(&[
        ("Cfg/Frame.md", "---\ntype: PartDef\nname: Frame\nfeatures:\n  - {name: pdu, type: Part, typedBy: Cfg::PduDef}\n---\n\nA frame.\n"),
        // `pdu` redefines Frame's `pdu` by name and so is typed by PduDef.
        ("Cfg/F1.md", &part("F1", "typedBy: Cfg::Frame\nisComplete: true\nfeatures:\n  - {name: pdu, features: [{name: length, value: 8}]}\n")),
        // `len` redefines `length` under another name.
        ("Cfg/F2.md", &part("F2", "typedBy: Cfg::Frame\nisComplete: true\nfeatures:\n  - {name: pdu, features: [{name: len, redefines: length, value: 8}, {name: id, value: 1}, {name: crc, value: 1}]}\n")),
    ]);
    let w = found(&els, "W685");
    assert_eq!(files(&w), vec!["F1.md"], "{w:?}");
    assert!(w[0].1.contains("'pdu.id'") && w[0].1.contains("'pdu.crc'") && !w[0].1.contains("'pdu.length'"), "{w:?}");
}

#[test]
fn a_package_marked_complete_covers_the_inline_entries_beneath_it() {
    let els = completeness(&[
        ("Cfg/Done/_index.md", "---\ntype: Package\nname: Done\nisComplete: true\n---\n\nEvery usage here is complete.\n"),
        ("Cfg/Done/Box.md", &part("Box", "features:\n  - {name: pdu, type: Part, typedBy: Cfg::PduDef, features: [{name: length, value: 8}, {name: crc, value: 1}]}\n")),
    ]);
    let w = found(&els, "W685");
    assert_eq!(files(&w), vec!["Box.md"], "{w:?}");
    assert!(w[0].1.contains("'pdu.id'") && w[0].1.contains("Cfg::Done"), "{w:?}");
}
