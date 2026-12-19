//! GH #602: reading SysML v2 text lost attribute multiplicities, the members of attribute bodies,
//! enumeration literal values and the metadata of enumerations with no finding
//! (`REQ-TRS-SYSMLV2-116`); `export-sysml` wrote some string values bare (`Cdd_Gateway.h`) and
//! escaped others in a way the reader did not decode (`REQ-TRS-SYSMLV2-117`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syscribe_model::element::{ElementType, RawElement};
use syscribe_model::sysmlv2::export::export_sysml;
use syscribe_model::walker::walk_model;

fn tempdir() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!(
        "syscribe-sysmlv2-602-test-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// `sysml` ingested as the body of the `sysmlSubmodel` package `anchor`.
fn load_as(anchor: &str, sysml: &str) -> Vec<RawElement> {
    let root = tempdir();
    write(&root, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&root, &format!("{anchor}/_index.md"), &format!("---\ntype: Package\nname: {anchor}\nsysmlSubmodel: true\n---\n"));
    write(&root, &format!("{anchor}/a.sysml"), sysml);
    walk_model(&root).unwrap()
}

fn load(sysml: &str) -> Vec<RawElement> {
    load_as("S", sysml)
}

/// A native model: root package `M` plus the given `(path, content)` files.
fn native(files: &[(&str, &str)]) -> Vec<RawElement> {
    let r = tempdir();
    write(&r, "_index.md", "---\ntype: Package\nname: Root\n---\n");
    write(&r, "M/_index.md", "---\ntype: Package\nname: M\n---\n");
    for (p, c) in files {
        write(&r, p, c);
    }
    walk_model(&r).unwrap()
}

fn findings(els: &[RawElement], code: &str) -> Vec<String> {
    els.iter()
        .flat_map(|e| e.derive_findings.iter())
        .filter(|(c, _, _)| c == code)
        .map(|(_, _, m)| m.clone())
        .collect()
}

fn find<'a>(els: &'a [RawElement], q: &str) -> &'a RawElement {
    els.iter().find(|e| e.qualified_name == q).unwrap_or_else(|| {
        let all: Vec<&str> = els.iter().map(|e| e.qualified_name.as_str()).collect();
        panic!("missing {q}; have {all:?}")
    })
}

/// The `W543` kinds and counts.
fn unmapped(els: &[RawElement]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for m in findings(els, "W543") {
        let list = m.rsplit("ingested: ").next().unwrap();
        for part in list.split(", ") {
            let (k, n) = part.rsplit_once(" x").unwrap();
            *out.entry(k.to_string()).or_insert(0) += n.parse::<usize>().unwrap();
        }
    }
    out
}

/// Every element under `S` as YAML frontmatter, keyed by qualified name.
fn snapshot(els: &[RawElement], prefix: &str) -> BTreeMap<String, String> {
    els.iter()
        .filter(|e| e.qualified_name.starts_with(&format!("{prefix}S::")))
        .map(|e| {
            let q = e.qualified_name.trim_start_matches(prefix).to_string();
            let fm = serde_yaml::to_string(&e.frontmatter).unwrap().replace(&format!("{prefix}S::"), "S::");
            (q, format!("{fm}\n{}", e.doc))
        })
        .collect()
}

/// The export of `els` parses with no diagnostics at all (not only no hard error).
fn assert_clean_parse(text: &str) {
    let parsed = sysml_v2_parser::parse_for_editor(text);
    assert!(parsed.errors.is_empty(), "export has diagnostics: {:?}\n{text}", parsed.errors);
}

/// Ingest `sysml`, export the `S` subtree, ingest the export under another anchor: the same elements
/// with the same frontmatter and doc, no drop, and no `W541`/`W543`.
fn assert_round_trips(sysml: &str) -> Vec<RawElement> {
    let first = load(sysml);
    assert!(findings(&first, "W541").is_empty(), "{:?}", findings(&first, "W541"));
    assert!(unmapped(&first).is_empty(), "{:?}", unmapped(&first));
    let out = export_sysml(&first, Some("S")).unwrap();
    assert!(!out.text.contains("dropped:") && !out.text.contains("not exported"), "{}", out.text);
    assert_clean_parse(&out.text);
    let back = load_as("Imp", &out.text);
    assert!(findings(&back, "W541").is_empty(), "{:?}\n{}", findings(&back, "W541"), out.text);
    assert_eq!(snapshot(&first, ""), snapshot(&back, "Imp::"), "{}", out.text);
    assert!(unmapped(&back).is_empty(), "{:?}\n{}", unmapped(&back), out.text);
    first
}

fn mapping_str(v: &serde_yaml::Value, k: &str) -> Option<String> {
    v.get(k).map(|x| match x {
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_yaml::to_string(other).unwrap().trim().to_string(),
    })
}

fn value_entry<'a>(e: &'a RawElement, name: &str) -> &'a serde_yaml::Value {
    e.frontmatter
        .values
        .iter()
        .flatten()
        .find(|v| v.get("name").and_then(|n| n.as_str()) == Some(name))
        .unwrap_or_else(|| panic!("no literal {name} in {:?}", e.frontmatter.values))
}

// ── Reader: attribute multiplicities ─────────────────────────────────────────

#[test]
fn an_attribute_usage_keeps_its_multiplicity_and_ordering() {
    let els = assert_round_trips(
        "package P {
           part def Ecu {
             attribute ports : ScalarValues::Integer[1..4];
             attribute names : ScalarValues::String[0..*];
             attribute codes : ScalarValues::Integer[2] ordered nonunique;
             attribute mass : ScalarValues::Real = 12.5 [SI::kg];
           }
         }",
    );
    let fm = |q: &str| find(&els, q).frontmatter.clone();
    assert_eq!(fm("S::P::Ecu::ports").multiplicity.as_deref(), Some("1..4"));
    assert_eq!(fm("S::P::Ecu::names").multiplicity.as_deref(), Some("0..*"));
    let codes = fm("S::P::Ecu::codes");
    assert_eq!(codes.multiplicity.as_deref(), Some("2"));
    assert_eq!(codes.is_ordered, Some(true));
    assert_eq!(codes.is_nonunique, Some(true));
    // A bracket after a literal value is still its unit, not a multiplicity.
    let mass = fm("S::P::Ecu::mass");
    assert_eq!(mass.multiplicity, None);
    assert_eq!(mass.unit.as_deref(), Some("SI::kg"));
}

#[test]
#[test]
fn an_attribute_usage_keeps_its_prefix_keywords_and_short_name() {
    let els = assert_round_trips(
        "package P {
           part def Ecu {
             abstract attribute a : ScalarValues::Real;
             derived attribute d : ScalarValues::Real;
             constant attribute c : ScalarValues::Integer = 3;
             attribute <v> volts : ScalarValues::Real;
           }
         }",
    );
    let fm = |q: &str| find(&els, q).frontmatter.clone();
    assert_eq!(fm("S::P::Ecu::a").is_abstract, Some(true));
    assert_eq!(fm("S::P::Ecu::d").is_derived, Some(true));
    assert_eq!(fm("S::P::Ecu::c").is_constant, Some(true));
    assert_eq!(fm("S::P::Ecu::volts").short_name.as_deref(), Some("v"));
}

#[test]
fn an_end_attribute_is_counted() {
    let els = load("package P { connection def C { end attribute e : ScalarValues::Real; } }");
    assert_eq!(unmapped(&els).get("end feature"), Some(&1), "{:?}", unmapped(&els));
}

// `sysml-v2-parser` 0.62.0 drops the multiplicity of `enum modes : Mode[0..2];` (after the typing)
// with no diagnostic, so the test uses the equivalent `enum modes[0..2] : Mode;`.
fn an_enumeration_usage_keeps_its_multiplicity() {
    let els = assert_round_trips(
        "package P {
           enum def Mode { off; on; }
           part def Ecu { enum modes[0..2] : Mode; }
         }",
    );
    assert_eq!(find(&els, "S::P::Ecu::modes").frontmatter.multiplicity.as_deref(), Some("0..2"));
}

// ── Reader: attribute and item bodies ───────────────────────────────────────

#[test]
fn the_members_of_an_attribute_def_and_an_attribute_usage_are_children() {
    let els = assert_round_trips(
        "package P {
           enum def Mode { off; on; }
           attribute def Settings {
             attribute names : ScalarValues::String[0..*];
             attribute header : ScalarValues::String = \"Cdd_Gateway.h\";
             attribute mode : Mode = Mode::off;
           }
           part def Ecu {
             attribute cfg : Settings {
               attribute extra : ScalarValues::Integer = 3;
             }
             item pkt { attribute id : ScalarValues::Integer; }
           }
         }",
    );
    assert_eq!(find(&els, "S::P::Settings::names").frontmatter.element_type, Some(ElementType::Attribute));
    let header = find(&els, "S::P::Settings::header");
    assert_eq!(header.frontmatter.value.as_ref().and_then(|v| v.as_str()), Some("Cdd_Gateway.h"));
    // A reference to an enumeration literal is the native `Enum::literal` value (E124 checks it).
    let mode = find(&els, "S::P::Settings::mode");
    assert_eq!(mode.frontmatter.value.as_ref().and_then(|v| v.as_str()), Some("Mode::off"));
    assert_eq!(find(&els, "S::P::Ecu::cfg::extra").frontmatter.element_type, Some(ElementType::Attribute));
    assert_eq!(find(&els, "S::P::Ecu::pkt::id").frontmatter.element_type, Some(ElementType::Attribute));
}

#[test]
fn a_value_expression_is_its_text_and_a_bare_name_is_counted() {
    let els = load(
        "package P {
           part def Ecu {
             attribute tags : ScalarValues::String[0..*] = (\"a\", \"b\");
             attribute n : ScalarValues::Integer = 2;
             attribute m : ScalarValues::Integer = n * 2;
             attribute r : ScalarValues::Integer = n;
           }
         }",
    );
    // An expression reads as its text, like an authored expression `value:`.
    let value = |q: &str| find(&els, q).frontmatter.value.as_ref().and_then(|v| v.as_str()).map(str::to_string);
    assert_eq!(value("S::P::Ecu::m").as_deref(), Some("n * 2"));
    let tags = find(&els, "S::P::Ecu::tags");
    assert_eq!(tags.frontmatter.multiplicity.as_deref(), Some("0..*"));
    assert_eq!(value("S::P::Ecu::tags").as_deref(), Some("(\"a\", \"b\")"));
    // A bare name would be written back as a string literal: it is counted instead.
    assert_eq!(value("S::P::Ecu::r"), None);
    assert_eq!(unmapped(&els).get("value expression"), Some(&1), "{:?}", unmapped(&els));
}

#[test]
fn an_unmapped_member_of_an_attribute_body_is_counted() {
    let els = load(
        "package P {
           attribute def A {
             attribute x : ScalarValues::Integer;
             connect x to x;
           }
         }",
    );
    assert_eq!(find(&els, "S::P::A::x").frontmatter.element_type, Some(ElementType::Attribute));
    assert_eq!(unmapped(&els).get("connect"), Some(&1), "{:?}", unmapped(&els));
}

// ── Reader: enumeration values and metadata ─────────────────────────────────

#[test]
fn enumeration_literal_values_and_units_are_read() {
    let els = assert_round_trips(
        "package P {
           enum def Level { low = 0.25 [SI::m]; mid = 1; high; }
         }",
    );
    let level = find(&els, "S::P::Level");
    let low = value_entry(level, "low");
    assert_eq!(mapping_str(low, "value").as_deref(), Some("0.25"));
    assert_eq!(mapping_str(low, "unit").as_deref(), Some("SI::m"));
    assert_eq!(mapping_str(value_entry(level, "mid"), "value").as_deref(), Some("1"));
    assert_eq!(value_entry(level, "high").get("value"), None);
}

#[test]
fn the_doc_and_metadata_of_an_enumeration_and_its_literals_are_read() {
    let els = assert_round_trips(
        "package P {
           metadata def Tag { attribute note : ScalarValues::String; }
           #Tag enum def Mode {
             doc /* The operating modes. */
             @Tag { note = \"modes\"; }
             enum off = 0;
             #Tag on = 1;
             enum standby { @Tag { note = \"slow\"; } }
           }
         }",
    );
    let mode = find(&els, "S::P::Mode");
    assert_eq!(mode.doc.trim(), "The operating modes.");
    let meta = mode.frontmatter.metadata.as_deref().expect("metadata on the enumeration");
    assert_eq!(meta.len(), 2, "{meta:?}");
    assert!(meta.iter().any(|m| mapping_str(m, "note").as_deref() == Some("modes")), "{meta:?}");
    let on = value_entry(mode, "on");
    assert_eq!(mapping_str(on, "value").as_deref(), Some("1"));
    let on_meta = on.get("metadata").and_then(|m| m.as_sequence()).expect("metadata on literal on");
    assert_eq!(mapping_str(&on_meta[0], "type").as_deref(), Some("S::P::Tag"));
    let standby = value_entry(mode, "standby");
    let sb_meta = standby.get("metadata").and_then(|m| m.as_sequence()).expect("metadata on literal standby");
    assert_eq!(mapping_str(&sb_meta[0], "note").as_deref(), Some("slow"));
}

#[test]
fn an_enumeration_literal_member_with_no_target_is_counted() {
    let els = load(
        "package P {
           enum def Mode { enum off : ScalarValues::Integer { doc /* no field for this */ } }
         }",
    );
    let c = unmapped(&els);
    assert_eq!(c.get("enumeration literal member"), Some(&2), "{c:?}");
}

// ── Export: string literals ─────────────────────────────────────────────────

#[test]
fn a_string_value_that_only_looks_like_a_chain_or_a_path_is_quoted() {
    let els = native(&[(
        "M/Gw.md",
        "---\ntype: PartDef\nname: Gw\nfeatures:\n  - name: n\n    value: 3\n  - name: m\n    value: n * 2\n  - name: header\n    typedBy: ScalarValues::String\n    value: Cdd_Gateway.h\n  - name: path\n    typedBy: ScalarValues::String\n    value: include/Cdd_Gateway.h\n---\n",
    )]);
    let out = export_sysml(&els, None).unwrap();
    assert!(out.text.contains("attribute header : ScalarValues::String = \"Cdd_Gateway.h\";"), "{}", out.text);
    assert!(out.text.contains("attribute path : ScalarValues::String = \"include/Cdd_Gateway.h\";"), "{}", out.text);
    // An expression over the model's own features stays an expression.
    assert!(out.text.contains("attribute m = n * 2;"), "{}", out.text);
    assert_clean_parse(&out.text);
}

#[test]
fn string_values_with_quotes_backslashes_and_newlines_read_back_unchanged() {
    let tricky = [
        ("header", "Cdd_Gateway.h"),
        ("win", "C:\\tmp\\x"),
        ("quote", "say \"hi\""),
        ("multi", "line1\nline2\ttab"),
        ("apos", "it's"),
    ];
    let mut md = String::from("---\ntype: PartDef\nname: Gw\nfeatures:\n");
    for (n, v) in &tricky {
        md.push_str(&format!("  - name: {n}\n    typedBy: ScalarValues::String\n    value: {}\n", serde_json::to_string(v).unwrap()));
    }
    md.push_str("metadata:\n  - type: M::Tag\n    note: \"a\\\\b \\\"c\\\"\\nd\"\n---\n");
    let els = native(&[
        ("M/Gw.md", md.as_str()),
        ("M/Tag.md", "---\ntype: MetadataDef\nname: Tag\nfeatures:\n  - name: note\n    typedBy: ScalarValues::String\n---\n"),
        ("M/hdr.md", "---\ntype: Attribute\nname: hdr\ntypedBy: ScalarValues::String\nvalue: Cdd_Gateway.h\n---\n"),
        ("M/Lvl.md", "---\ntype: EnumerationDef\nname: Lvl\nvalues:\n  - name: a\n    value: x.y\n---\n"),
    ]);
    let out = export_sysml(&els, None).unwrap();
    assert_clean_parse(&out.text);
    let back = load_as("Imp", &out.text);
    assert!(findings(&back, "W541").is_empty(), "{:?}\n{}", findings(&back, "W541"), out.text);
    let feat = |n: &str| {
        find(&back, &format!("Imp::M::Gw::{n}")).frontmatter.value.as_ref().and_then(|v| v.as_str()).map(str::to_string)
    };
    for (n, v) in &tricky {
        assert_eq!(feat(n).as_deref(), Some(*v), "{n}\n{}", out.text);
    }
    assert_eq!(
        find(&back, "Imp::M::hdr").frontmatter.value.as_ref().and_then(|v| v.as_str()),
        Some("Cdd_Gateway.h"),
        "{}",
        out.text
    );
    let gw = find(&back, "Imp::M::Gw");
    let note = gw.frontmatter.metadata.iter().flatten().find_map(|m| mapping_str(m, "note"));
    assert_eq!(note.as_deref(), Some("a\\b \"c\"\nd"), "{}", out.text);
    let lvl = find(&back, "Imp::M::Lvl");
    assert_eq!(mapping_str(value_entry(lvl, "a"), "value").as_deref(), Some("x.y"), "{}", out.text);
}
