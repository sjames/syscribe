//! Unrecognised keys inside a `features:` entry (REQ-TRS-SCHEMA-003, GH #553).
//!
//! `W047` (REQ-TRS-SCHEMA-001) covers the top-level frontmatter keys, which serde binds to
//! `RawFrontmatter` fields. A `features:` entry stays an untyped YAML map that each consumer
//! reads by key, so a misspelled or misplaced key inside one was dropped with no finding. This
//! module names those keys; the validator reports them as `W047`.

use crate::element::{ElementType, RawFrontmatter};
use serde_yaml::Value;

/// The keys a `features:` entry may carry: the §3.6.1 inline-feature schema plus the
/// extensions the format defines on an entry (each read by the module named).
pub const KEYS: &[&str] = &[
    // §3.6.1
    "name",
    "type",
    "typedBy",
    "multiplicity",
    "direction",
    "isAbstract",
    "isReadonly",
    "isDerived",
    "isReference",
    "isOrdered",
    "isNonunique",
    "value",
    "valueKind",
    "unit",
    "subsets",
    "redefines",
    "metadata",
    // A nested inline usage's own features (`outer.inner`, value_refs, §5.8).
    "features",
    // Usage modifiers the SysML v2 exporter reads (sysmlv2/export.rs).
    "type_",
    "isConstant",
    "isConjugated",
    "isEnd",
    "isComposite",
    "isPortion",
    "portionKind",
    "visibility",
    "bindingConnections",
    // AttributeDef data constraints and metadata attribute declarations (data_types, metadata).
    "default",
    "range",
    // An entry's own value constraint, narrowing its type in place (GH #599, REQ-TRS-USAGE-006).
    "pattern",
    // An inline variation: its nested entries are its variants (GH #599, REQ-TRS-USAGE-007).
    "isVariation",
    "enumValues",
    // Port and part usage roles (§8.16.9 flowKind, §12.11 role, portMap, appliesWhen).
    "role",
    "flowKind",
    "portMap",
    "appliesWhen",
    // The `Allocation` features-form edge (§12.9).
    "allocatedFrom",
    "allocatedTo",
    // Documentation of the feature (SysML `doc`): prose only, no semantics.
    "doc",
];

/// One unrecognised key: the entry's dotted path, the key, and whether it is a field of an
/// element (so it belongs at the top level of the owner, or in the usage's own file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unknown {
    pub entry: String,
    pub key: String,
    pub element_field: bool,
}

/// The unrecognised keys of every `features:` entry of an element, nested lists included,
/// in document order. A `Configuration`'s `features:` is a selection map and is skipped.
pub fn unknown(fm: &RawFrontmatter) -> Vec<Unknown> {
    if matches!(fm.element_type, Some(ElementType::Configuration)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(entries) = &fm.features {
        walk(entries, "", &mut out);
    }
    out
}

fn walk(entries: &[Value], prefix: &str, out: &mut Vec<Unknown>) {
    for (i, e) in entries.iter().enumerate() {
        let Value::Mapping(m) = e else { continue };
        let label = m
            .get(Value::from("name"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("#{}", i + 1));
        let path = if prefix.is_empty() { label } else { format!("{prefix}.{label}") };
        for (k, v) in m {
            let Some(key) = k.as_str() else { continue };
            if !KEYS.contains(&key) {
                out.push(Unknown { entry: path.clone(), key: key.to_string(), element_field: is_element_field(key, v) });
            }
        }
        if let Some(Value::Sequence(nested)) = m.get(Value::from("features")) {
            walk(nested, &path, out);
        }
    }
}

/// Whether `key` is a recognised top-level frontmatter field: deserialised alone, it binds to a
/// `RawFrontmatter` field (or fails on that field's shape) instead of landing in `extra`.
fn is_element_field(key: &str, value: &Value) -> bool {
    if key == "custom_fields" {
        return true;
    }
    let mut m = serde_yaml::Mapping::new();
    m.insert(Value::from(key), value.clone());
    match serde_yaml::from_value::<RawFrontmatter>(Value::Mapping(m)) {
        Ok(fm) => fm.extra.is_empty(),
        Err(_) => true,
    }
}

/// Whether `key` is a binding-time field, which only a `FeatureDef` and its parameters declare (ADR-SYS-BT-001 rule 3,
/// ADR-SYS-BT-002 decision 1).
pub fn is_binding_time_key(key: &str) -> bool {
    matches!(key, "bindingTime" | "latestBindingTime")
}

/// The `W047` message for `bindingTime:`/`latestBindingTime:` written at the top level of an `Attribute` or
/// `AttributeDef` (`type_label`) named `qname`: the same hint as on a `features:` entry.
pub fn attribute_binding_time_message(key: &str, type_label: &str, qname: &str) -> String {
    format!(
        "unrecognized frontmatter field '{key}' on {type_label} '{qname}' — an {type_label} takes no binding time of its \
         own: its value is decided when the parameter it is bound to is, and its presence when the features that gate \
         it are (ADR-SYS-BT-002); see the derived binding with `show --config <CONF> {qname}` and `refs`, and declare \
         a window on the FeatureDef or its parameter. '{key}' is ignored"
    )
}

/// The `W047` message for one unrecognised feature-entry key.
pub fn message(u: &Unknown) -> String {
    if u.key == "kind" {
        return format!(
            "unrecognized key 'kind' in features: entry '{}' — the usage kind of an entry is `type:` \
             (`type: Port`, `type: Part`, `type: Attribute`), so 'kind' is ignored",
            u.entry
        );
    }
    if u.key == "description" {
        return format!(
            "unrecognized key 'description' in features: entry '{}' — a feature's documentation is `doc:`, \
             so 'description' is ignored",
            u.entry
        );
    }
    if u.key == crate::realisation::FIELD {
        return crate::realisation::entry_message(&u.entry);
    }
    if is_binding_time_key(&u.key) {
        // GH #612 (ADR-SYS-BT-002 decision 1): an entry has no binding time of its own.
        return format!(
            "unrecognized key '{}' in features: entry '{}' — an entry takes no binding time of its own: its value \
             is decided when the parameter it is bound to is, and its presence when the features that gate it are \
             (ADR-SYS-BT-002); see the derived binding with `show --config <CONF> <Elem>` and `refs <Elem>.{}`, \
             and declare a window on the FeatureDef or its parameter. '{}' is ignored",
            u.key, u.entry, u.entry, u.key
        );
    }
    if u.element_field {
        format!(
            "unrecognized key '{}' in features: entry '{}' — '{}' is a field of an element, not of a \
             features: entry; move it to the top level of the owning element, or give the usage its \
             own file and put it there",
            u.key, u.entry, u.key
        )
    } else {
        format!(
            "unrecognized key '{}' in features: entry '{}' — not an inline-feature field (§3.6.1), so it \
             is ignored; check the spelling, or move author-defined data under the element's `custom_fields:`",
            u.key, u.entry
        )
    }
}

/// The usage kinds a `features:` entry's `type:` names (REQ-TRS-FMT-005, GH #561): the usage
/// element types, plus `Reference`. The definition or scalar type is written `typedBy:`.
pub const USAGE_KINDS: &[&str] = &[
    "Part", "Item", "Attribute", "Port", "Connection", "Interface", "Action", "Constraint",
    "Requirement", "Calculation", "State", "ExhibitState", "Flow", "UseCase", "View", "Metadata",
    "Allocation", "Concern", "Case", "AnalysisCase", "VerificationCase", "Occurrence",
    "EventOccurrence", "Individual", "Succession", "BindingConnector", "Enumeration", "Rendering",
    "Reference",
];

/// Whether `t` is a usage kind (REQ-TRS-FMT-005).
pub fn is_usage_kind(t: &str) -> bool {
    USAGE_KINDS.contains(&t.trim())
}

/// The `features:` entries (nested lists included, as `outer.inner` paths) whose `type:` names
/// something other than a usage kind, with that value: `W066` (REQ-TRS-FMT-005). A
/// `Configuration`'s `features:` is a selection map and is skipped.
pub fn type_not_kind(fm: &RawFrontmatter) -> Vec<(String, String)> {
    fn walk(entries: &[Value], prefix: &str, out: &mut Vec<(String, String)>) {
        for (i, e) in entries.iter().enumerate() {
            let Value::Mapping(m) = e else { continue };
            let label = m.get(Value::from("name")).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("#{}", i + 1));
            let path = if prefix.is_empty() { label } else { format!("{prefix}.{label}") };
            if let Some(t) = m.get(Value::from("type")).and_then(Value::as_str) {
                if !is_usage_kind(t) {
                    out.push((path.clone(), t.to_string()));
                }
            }
            if let Some(Value::Sequence(nested)) = m.get(Value::from("features")) {
                walk(nested, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    if matches!(fm.element_type, Some(ElementType::Configuration)) {
        return out;
    }
    if let Some(entries) = &fm.features {
        walk(entries, "", &mut out);
    }
    out
}

/// The `W066` message for one entry of [`type_not_kind`].
pub fn type_not_kind_message(entry: &str, t: &str) -> String {
    format!(
        "features: entry '{entry}' has `type: {t}`, but `type:` in a features: entry names the usage kind \
         (Part, Port, Attribute, Item, Action, …); write `typedBy: {t}` instead (it is read as `typedBy:` for now)"
    )
}

/// The type a valued feature has when it states none (REQ-TRS-FMT-001, GH #559): with a `unit:`,
/// `ScalarValues::Real`; otherwise by the YAML literal (`Integer`, `Real`, `Boolean`). A string
/// value is an expression or a string and is not typed by inference. `None` when a type is stated
/// (`typedBy:`, or a `type:` other than the `Attribute` kind) or there is no scalar value.
pub fn inferred_type(type_: Option<&str>, typed_by_set: bool, value: Option<&Value>, unit: Option<&str>) -> Option<&'static str> {
    if typed_by_set || type_.is_some_and(|t| t != "Attribute") {
        return None;
    }
    let has_unit = unit.is_some_and(|u| !u.trim().is_empty());
    match value? {
        Value::Number(n) if has_unit || n.is_f64() => Some("ScalarValues::Real"),
        Value::Number(_) => Some("ScalarValues::Integer"),
        Value::Bool(_) => Some("ScalarValues::Boolean"),
        _ => None,
    }
}

/// [`inferred_type`] of one `features:` entry.
pub fn inferred_type_of_entry(m: &serde_yaml::Mapping) -> Option<&'static str> {
    let s = |k: &str| m.get(Value::from(k)).and_then(Value::as_str);
    let typed = m.contains_key(Value::from("typedBy")) || m.contains_key(Value::from("type_"));
    let value = m.get(Value::from("value")).or_else(|| m.get(Value::from("default")));
    inferred_type(s("type"), typed, value, s("unit"))
}

#[cfg(test)]
mod tests {
    //! TC-TRS-SCHEMA-003 (REQ-TRS-SCHEMA-003).
    use super::*;
    use crate::validator::{validate, ValidationResult};

    fn elem(qname: &str, yaml: &str) -> crate::element::RawElement {
        crate::element::RawElement {
            qualified_name: qname.to_string(),
            file_path: format!("model/{}.md", qname.replace("::", "/")),
            frontmatter: serde_yaml::from_str(yaml).expect("yaml parse in test"),
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: vec![],
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    fn w047(res: &ValidationResult) -> Vec<String> {
        res.findings.iter().filter(|f| f.code == "W047").map(|f| f.message.clone()).collect()
    }

    #[test]
    fn unknown_key_in_feature_entry_is_w047() {
        let e = elem("M::Lamp", "type: PartDef\nname: Lamp\nfeatures:\n  - name: lamp\n    type: Part\n    bogusKey: 1\n");
        let w = w047(&validate(&[e]));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("'bogusKey'") && w[0].contains("'lamp'"), "{w:?}");
        assert!(!w[0].contains("top level"), "{w:?}");
    }

    #[test]
    fn element_field_in_feature_entry_says_where_it_belongs() {
        let e = elem(
            "M::Ctx",
            "type: PartDef\nname: Ctx\nfeatures:\n  - name: userToLamp\n    type: Connection\n    connections:\n      - from: a.p\n        to: b.q\n",
        );
        let w = w047(&validate(&[e]));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("'connections'") && w[0].contains("'userToLamp'") && w[0].contains("top level"), "{w:?}");
    }

    #[test]
    fn kind_points_to_type() {
        let e = elem("M::Hub", "type: PartDef\nname: Hub\nfeatures:\n  - name: command\n    kind: port\n");
        let w = w047(&validate(&[e]));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("`type:`") && !w[0].contains("top level"), "{w:?}");
    }

    #[test]
    fn doc_is_recognised_and_description_points_to_it() {
        let e = elem("M::T", "type: PartDef\nname: T\nfeatures:\n  - name: a\n    doc: The a.\n  - name: b\n    description: The b.\n");
        let w = w047(&validate(&[e]));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("'b'") && w[0].contains("`doc:`"), "{w:?}");
    }

    #[test]
    fn nested_entry_is_named_by_path() {
        let e = elem(
            "M::Car",
            "type: Part\nname: car\nfeatures:\n  - name: engine\n    type: Part\n    features:\n      - name: mass\n        value: 100\n        unit: kg\n        wibble: 3\n",
        );
        let w = w047(&validate(&[e]));
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("'wibble'") && w[0].contains("'engine.mass'"), "{w:?}");
    }

    #[test]
    fn recognised_feature_keys_are_clean() {
        let e = elem(
            "M::Tank",
            "type: PartDef\nname: Tank\nfeatures:\n  - name: outlet\n    type: Port\n    typedBy: M::FluidPort\n    direction: out\n    isConjugated: true\n    flowKind: data\n    multiplicity: \"1\"\n  - name: capacity\n    type: Attribute\n    typedBy: ScalarValues::Real\n    value: 200\n    unit: L\n    redefines: [M::Base::capacity]\n    isReadonly: true\n",
        );
        assert!(w047(&validate(&[e])).is_empty());
    }

    #[test]
    fn configuration_features_map_is_not_checked() {
        let fm: RawFrontmatter = serde_yaml::from_str("type: Configuration\nid: CONF-X\nname: x\nfeatures:\n  M::Abs: true\n").unwrap();
        assert!(unknown(&fm).is_empty());
    }

    #[test]
    fn every_key_is_unique() {
        let mut k = KEYS.to_vec();
        k.sort_unstable();
        k.dedup();
        assert_eq!(k.len(), KEYS.len());
    }

    // TC-TRS-FMT-001 (REQ-TRS-FMT-001)
    #[test]
    fn valued_feature_is_typed_by_its_value() {
        let e = |y: &str| -> Option<&'static str> {
            let v: Value = serde_yaml::from_str(y).unwrap();
            inferred_type_of_entry(v.as_mapping().unwrap())
        };
        assert_eq!(e("{name: t, value: 90, unit: s}"), Some("ScalarValues::Real"));
        assert_eq!(e("{name: n, value: 3}"), Some("ScalarValues::Integer"));
        assert_eq!(e("{name: g, value: 2.5}"), Some("ScalarValues::Real"));
        assert_eq!(e("{name: o, value: true}"), Some("ScalarValues::Boolean"));
        assert_eq!(e("{name: x, value: 'a * 2'}"), None);
        assert_eq!(e("{name: y, value: 3, typedBy: ISQ::MassValue}"), None);
        assert_eq!(e("{name: z, value: 3, type: Attribute}"), Some("ScalarValues::Integer"));
        assert_eq!(e("{name: p, value: 3, type: Port}"), None);
        assert_eq!(e("{name: q, type: Attribute}"), None);
    }

    // TC-TRS-FMT-005 (REQ-TRS-FMT-005)
    #[test]
    fn type_names_the_usage_kind_only() {
        let fm: RawFrontmatter = serde_yaml::from_str(
            "type: PartDef\nname: B\nfeatures:\n  - {name: p, type: Port, typedBy: PwrPort}\n  - {name: c, type: Part}\n  - {name: a, type: Attribute, value: 2}\n  - {name: m, type: ISQ::MassValue}\n  - name: o\n    type: Part\n    features:\n      - {name: r, type: ScalarValues::Real}",
        )
        .unwrap();
        let found = type_not_kind(&fm);
        assert_eq!(found, vec![("m".to_string(), "ISQ::MassValue".to_string()), ("o.r".to_string(), "ScalarValues::Real".to_string())]);
        assert!(type_not_kind_message("m", "ISQ::MassValue").contains("write `typedBy: ISQ::MassValue`"));
        let m: Value = serde_yaml::from_str("{name: m, type: ISQ::MassValue, value: 3}").unwrap();
        // Still read as the typing, so not typed by its value either.
        assert_eq!(crate::redefinition::stated_type_of_entry(m.as_mapping().unwrap()), Some("ISQ::MassValue"));
        assert_eq!(inferred_type_of_entry(m.as_mapping().unwrap()), None);
        let conf: RawFrontmatter = serde_yaml::from_str("type: Configuration\nid: CONF-X\nname: X\nfeatures:\n  FEAT-A: true").unwrap();
        assert!(type_not_kind(&conf).is_empty());
    }
}
