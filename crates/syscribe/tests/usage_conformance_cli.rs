//! TC-TRS-USAGE-006 (REQ-TRS-USAGE-001 items variants, origins; GH #599, `ADR-SYS-USAGE-001` rules 1–5 and 10):
//! the value checks run on the base model and, through the projection, per Configuration — a value bound to a
//! feature parameter and a value whose inherited type differs between gated alternatives are checked per product
//! only — and on elements of every origin; `explain`, `help` and the spec document the new codes.
//!
//! Written before the implementation.

mod varval;

use varval::{rows, Model, FEATURES};

const TYPES: &[(&str, &str)] = &[
    ("Types/_index.md", "---\ntype: Package\nname: Types\n---\n\nTypes.\n"),
    ("Types/Byte.md", "---\ntype: AttributeDef\nname: Byte\nrange: \"0..255\"\n---\n\nA byte.\n"),
    ("Types/Small.md", "---\ntype: AttributeDef\nname: Small\nrange: \"0..9\"\n---\n\nSmall.\n"),
    ("Types/Mode.md", "---\ntype: EnumerationDef\nname: Mode\nvalues: [{name: FAST}, {name: SLOW}]\n---\n\nA mode.\n"),
];

fn with_types(tag: &str) -> Model {
    let m = Model::new(tag);
    for (p, c) in TYPES {
        m.write(p, c);
    }
    m
}

fn in_file<'a>(rows: &[&'a str], file: &str) -> Vec<&'a str> {
    rows.iter().copied().filter(|l| l.contains(file)).collect()
}

#[test]
fn an_inherited_type_that_differs_between_gated_alternatives_is_checked_per_configuration() {
    let m = with_types("gated");
    m.write(
        "Arch/GDef.md",
        "---\ntype: PartDef\nname: GDef\nfeatures:\n  - {name: v, type: Attribute, typedBy: Types::Byte, appliesWhen: Features::Grid::EU}\n  - {name: v, type: Attribute, typedBy: Types::Small, appliesWhen: Features::Grid::US}\n---\n\nGated types.\n",
    );
    m.write("Arch/GUse.md", "---\ntype: Part\nname: GUse\ntypedBy: Arch::GDef\nfeatures:\n  - {name: v, value: 50}\n---\n\nA use.\n");
    let (out, _) = m.run(&["validate"]);
    assert!(in_file(&rows(&out, "E682"), "GUse.md").is_empty(), "base model: alternatives disagree: {out}");
    let (out, code) = m.run(&["validate", "--config", "CONF-US"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(in_file(&rows(&out, "E682"), "GUse.md").len(), 1, "US: Small: {out}");
    let (out, _) = m.run(&["validate", "--config", "CONF-EU"]);
    assert!(in_file(&rows(&out, "E682"), "GUse.md").is_empty(), "EU: Byte: {out}");
}

#[test]
fn a_bound_enumeration_value_is_checked_per_configuration() {
    let m = with_types("bound");
    // Inv gains a string parameter; CONF-US binds it to a literal the enumeration lacks.
    m.write(
        "Features/_index.md",
        &FEATURES.replace(
            "      - {name: holdMs, type: ScalarValues::Integer, unit: ms, default: 50}\n",
            "      - {name: holdMs, type: ScalarValues::Integer, unit: ms, default: 50}\n      - {name: mode, type: ScalarValues::String, default: FAST}\n",
        ),
    );
    let us = std::fs::read_to_string(m.root.join("Configurations/CONF-US.md")).unwrap();
    m.write("Configurations/CONF-US.md", &us.replace("  Features::Inv.req: 5\n", "  Features::Inv.req: 5\n  Features::Inv.mode: BOGUS\n"));
    m.write(
        "Arch/Drive.md",
        "---\ntype: PartDef\nname: Drive\nfeatures:\n  - {name: mode, type: Attribute, typedBy: Types::Mode, value: \"{{Features::Inv.mode}}\"}\n---\n\nA drive.\n",
    );
    // GH #625: the base model checks the value of each stored Configuration and names the one that gives BOGUS
    let (out, _) = m.run(&["validate"]);
    let e = in_file(&rows(&out, "E684"), "Drive.md");
    assert_eq!(e.len(), 1, "{out}");
    assert!(e[0].contains("{{Features::Inv.mode}}, which is 'BOGUS' in CONF-US,") && !e[0].contains("CONF-EU"), "{out}");
    let (out, _) = m.run(&["validate", "--config", "CONF-EU"]);
    assert!(in_file(&rows(&out, "E684"), "Drive.md").is_empty(), "EU binds the default FAST: {out}");
    let (out, code) = m.run(&["validate", "--config", "CONF-US"]);
    assert_eq!(code, 1, "{out}");
    let e = in_file(&rows(&out, "E684"), "Drive.md");
    assert_eq!(e.len(), 1, "{out}");
    assert!(e[0].contains("BOGUS") && e[0].contains("CONF-US"), "{out}");
}

#[test]
fn an_annotated_source_element_is_checked() {
    let m = with_types("origin");
    m.write(
        "Fw/_index.md",
        "---\ntype: Package\nname: Fw\nannotationFormat: c-linecomment\nmarker: '//\\s*@syscribe\\b'\ninclude: [\"**/*.c\"]\n---\n\nFirmware.\n",
    );
    m.write(
        "Fw/ctl.c",
        "// @syscribe\n// type: PartDef\n// name: Ctl\n// features:\n//   - {name: gain, type: Attribute, typedBy: Types::Small, value: 50}\n//   - {name: mode, type: Attribute, typedBy: Types::Mode, value: MEDIUM}\n//   - {name: pair, type: Attribute, typedBy: Types::Byte, value: [1, 2]}\n\nint ctl(void) { return 0; }\n",
    );
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 1, "{out}");
    for code in ["E682", "E684", "E686"] {
        assert_eq!(in_file(&rows(&out, code), "ctl.c").len(), 1, "{code}: {out}");
    }
}

#[test]
fn the_new_codes_are_documented() {
    let m = Model::new("docs");
    for (code, word) in [("E684", "enumeration"), ("E685", "reference"), ("E686", "multiplicity"), ("W684", "reference")] {
        let (explain, ec) = m.run(&["explain", code]);
        assert_eq!(ec, 0, "{code}: {explain}");
        assert!(explain.to_lowercase().contains(word), "{code}: {explain}");
    }
    let (e682, _) = m.run(&["explain", "E682"]);
    assert!(e682.contains("redefin"), "E682 covers inherited types: {e682}");
    let (help, _) = m.run(&["help", "Part"]);
    for code in ["E684", "E685", "E686"] {
        assert!(help.contains(code), "help Part mentions {code}: {help}");
    }
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/markdown-sysml-format.md")).unwrap();
    for code in ["E684", "E685", "E686", "W684"] {
        assert!(spec.contains(code), "spec documents {code}");
    }
    assert!(spec.contains("effective type"), "spec describes the effective type");
}
