//! TC-TRS-USAGE-010 (REQ-TRS-USAGE-007..009, GH #599, `ADR-SYS-USAGE-001` rules 6–8 and owner decision 6, part B):
//! the variation checks (`E121`, `E122`, `E687`, `E688`) run on elements of every origin, `meta` counts and lists a
//! stereotype applied to a `features:` entry, and `explain`, `help` and the spec document the new codes and fields.
//!
//! Written before the implementation.

mod varval;

use varval::{rows, Model};

fn in_file<'a>(rows: &[&'a str], file: &str) -> Vec<&'a str> {
    rows.iter().copied().filter(|l| l.contains(file)).collect()
}

#[test]
fn the_variation_checks_run_on_annotated_source() {
    let m = Model::new("variations-origin");
    m.write("Eng/_index.md", "---\ntype: Package\nname: Eng\n---\n\nEngines.\n");
    m.write("Eng/Engine.md", "---\ntype: PartDef\nname: Engine\n---\n\nAn engine.\n");
    m.write("Eng/Choices/_index.md", "---\ntype: PartDef\nname: Choices\nisVariation: true\n---\n\nA variation.\n");
    m.write("Eng/Vehicle/_index.md", "---\ntype: PartDef\nname: Vehicle\n---\n\nA vehicle.\n");
    m.write("Eng/Vehicle/engine/_index.md", "---\ntype: Part\nname: engine\nisVariation: true\ntypedBy: Eng::Engine\n---\n\nThe choice.\n");
    m.write("Eng/Vehicle/engine/v4.md", "---\ntype: Part\nname: v4\nisVariant: true\ntypedBy: Eng::Engine\n---\n\nV4.\n");
    m.write(
        "Fw/_index.md",
        "---\ntype: Package\nname: Fw\nannotationFormat: c-linecomment\nmarker: '//\\s*@syscribe\\b'\ninclude: [\"**/*.c\"]\n---\n\nFirmware.\n",
    );
    m.write(
        "Fw/ctl.c",
        "// @syscribe\n// type: Part\n// name: Stray\n// isVariant: true\n\n\
         // @syscribe\n// type: EnumerationDef\n// name: Empty\n\n\
         // @syscribe\n// type: PartDef\n// name: More\n// isVariation: true\n// supertype: Eng::Choices\n\n\
         // @syscribe\n// type: Part\n// name: Car\n// typedBy: Eng::Vehicle\n// features:\n//   - {name: engine, value: v8}\n\n\
         int ctl(void) { return 0; }\n",
    );
    let (out, code) = m.run(&["validate"]);
    assert_eq!(code, 1, "{out}");
    for c in ["E121", "E122", "E687", "E688"] {
        assert_eq!(in_file(&rows(&out, c), "ctl.c").len(), 1, "{c}: {out}");
    }
}

#[test]
fn meta_counts_and_lists_a_stereotype_on_a_feature() {
    let m = Model::new("meta-feature");
    m.write("Meta/_index.md", "---\ntype: Package\nname: Meta\n---\n\nStereotypes.\n");
    m.write("Meta/Safety.md", "---\ntype: MetadataDef\nname: Safety\nfeatures:\n  - {name: level, typedBy: ScalarValues::Integer}\n---\n\nSafety.\n");
    m.write(
        "Arch/Pump.md",
        "---\ntype: PartDef\nname: Pump\nmetadata: [{type: Meta::Safety, level: 1}]\nfeatures:\n  - {name: flow, metadata: [{type: Meta::Safety, level: 2}]}\n---\n\nA pump.\n",
    );
    let (out, code) = m.run(&["meta"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("| Meta::Safety | 2 |"), "element and entry applications are counted: {out}");
    let (out, _) = m.run(&["meta", "--def", "Meta::Safety"]);
    assert!(out.contains("- Arch::Pump.flow"), "{out}");
    assert!(out.contains("- Arch::Pump\n"), "{out}");
    let j = m.json(&["meta", "--def", "Meta::Safety", "--json"]);
    assert_eq!(j["count"], 2, "{j}");
    let fa = j["featureApplications"].as_array().unwrap_or_else(|| panic!("{j}"));
    assert_eq!(fa.len(), 1, "{j}");
    assert_eq!(fa[0]["element"], "Arch::Pump", "{j}");
    assert_eq!(fa[0]["feature"], "flow", "{j}");
    let g = m.json(&["meta", "--def", "Meta::Safety", "--group-by", "level", "--json"]);
    let groups = g["groups"].as_array().unwrap();
    let two = groups.iter().find(|x| x["value"] == "2").unwrap_or_else(|| panic!("{g}"));
    assert_eq!(two["elements"][0], "Arch::Pump.flow", "{g}");
    assert_eq!(two["featureApplications"][0]["feature"], "flow", "{g}");
}

#[test]
fn the_new_codes_and_fields_are_documented() {
    let m = Model::new("docs-b");
    for (code, word) in [("E687", "variant"), ("E688", "variant"), ("W685", "isComplete")] {
        let (explain, ec) = m.run(&["explain", code]);
        assert_eq!(ec, 0, "{code}: {explain}");
        assert!(explain.contains(word), "{code}: {explain}");
    }
    let (e317, _) = m.run(&["explain", "E317"]);
    assert!(e317.contains("features:"), "E317 covers entry applications: {e317}");
    let (help, _) = m.run(&["help", "Part"]);
    for word in ["E687", "E688", "W685", "isComplete"] {
        assert!(help.contains(word), "help Part mentions {word}: {help}");
    }
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/markdown-sysml-format.md")).unwrap();
    for word in ["E687", "E688", "W685", "isComplete"] {
        assert!(spec.contains(word), "spec documents {word}");
    }
    let fields = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../prompts/spec/fields.md")).unwrap();
    assert!(fields.contains("isComplete"), "fields.md lists isComplete");
}
