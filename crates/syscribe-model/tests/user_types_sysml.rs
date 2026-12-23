//! ADR-SYS-USERTYPE-001 D7 (REQ-TRS-USERTYPE-008, TC-TRS-USERTYPE-008): the SysML v2 export of a
//! model with declared element types is valid SysML v2 text — one `metadata def <Name> :>
//! SemanticMetadata` per used type, each element `#<Name> <kind> '<id>' { attribute … }`.

use std::path::Path;

use syscribe_model::config::ValidateConfig;
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

#[test]
fn the_life_example_exports_to_parseable_sysml() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/life/model");
    // Installs the type registry the export reads.
    let _cfg = ValidateConfig::with_model_root(&root);
    let elements = walk_model(&root).unwrap();
    let export = export_sysml(&elements, None).unwrap();
    let text = &export.text;
    if let Err(e) = sysml_v2_parser::parse(text) {
        panic!("export does not parse: {e:?}\n{text}");
    }
    assert!(text.contains("metadata def Habit :> SemanticMetadata"), "{text}");
    assert!(text.contains(":>> baseType = occurrences meta SysML::Usage;"), "{text}");
    assert!(text.contains("#Habit occurrence 'HAB-001'"), "{text}");
    assert!(text.contains("attribute target = 30 [min];"), "{text}");
    assert!(text.contains("#Possession item 'POS-002'"), "{text}");
    assert!(text.contains("attribute price = 4500 [EUR];"), "{text}");
    assert!(text.contains("#Person item Ana"), "{text}");
    assert_eq!(export.report.skipped.get("Habit"), None, "{:?}", export.report.skipped);
}
