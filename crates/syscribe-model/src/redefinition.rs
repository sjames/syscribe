//! Redefinition of inherited features (REQ-TRS-FMT-004, GH #560, `ADR-SYS-FMT-001` point 2).
//!
//! A `features:` entry whose name equals that of a feature its owner inherits — through
//! `supertype:`, `typedBy:` or `subsets:`, transitively, declared by a base as a `features:` entry
//! or as an owned usage element — redefines that feature, as SysML v2's `:>>` does. A redefining
//! entry that states no type has the redefined feature's type. An explicit `redefines:` is needed
//! only when the name changes.
//!
//! This module is the one inherited-member lookup the redefinition rules share: `W068`
//! (multiplicity narrowing) and `W069` (a conflicting restated type) in `structure_checks`,
//! `show`, and `export-sysml`.

use std::collections::HashSet;

use serde_yaml::{Mapping, Value};

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;

/// A feature declaration found on an owner: an owned usage element, or a `features:` entry.
#[derive(Clone, Copy, Debug)]
pub enum FeatureDecl<'a> {
    /// A child element file `owner::name`.
    Element(&'a RawElement),
    /// An entry of `owner`'s `features:`.
    Inline { owner: &'a RawElement, entry: &'a Mapping },
}

impl<'a> FeatureDecl<'a> {
    /// The feature's qualified name (`Owner::feat`).
    pub fn qualified_name(&self) -> String {
        match self {
            FeatureDecl::Element(e) => e.qualified_name.clone(),
            FeatureDecl::Inline { owner, entry } => {
                format!("{}::{}", owner.qualified_name, str_of(entry, "name").unwrap_or("?"))
            }
        }
    }

    /// The declared `multiplicity:`, if any.
    pub fn multiplicity(&self) -> Option<String> {
        match self {
            FeatureDecl::Element(e) => e.frontmatter.multiplicity.clone(),
            FeatureDecl::Inline { entry, .. } => str_of(entry, "multiplicity").map(str::to_string),
        }
    }

    /// The qualified name a type reference written on this declaration is resolved from.
    fn scope(&self) -> &'a str {
        match self {
            FeatureDecl::Element(e) => &e.qualified_name,
            FeatureDecl::Inline { owner, .. } => &owner.qualified_name,
        }
    }
}

/// The type of a redefining entry taken from the feature it redefines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InheritedType {
    /// The type reference as written on the declaration that states it.
    pub type_ref: String,
    /// The qualified name that reference is resolved from.
    pub scope: String,
    /// The qualified name of the redefined feature.
    pub from: String,
}

/// What a `features:` entry redefines.
#[derive(Clone, Copy, Debug)]
pub struct Redefinition<'a> {
    pub redefined: FeatureDecl<'a>,
    /// By name (no `redefines:` on the entry).
    pub implicit: bool,
}

fn str_of<'m>(m: &'m Mapping, k: &str) -> Option<&'m str> {
    m.get(Value::from(k)).and_then(Value::as_str)
}

fn strings(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        Value::Sequence(seq) => seq.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

/// The type a `features:` entry states: `typedBy:`, `type_`, or a `type:` that is not a usage
/// kind (still read as the typing, REQ-TRS-FMT-005).
pub fn stated_type_of_entry(m: &Mapping) -> Option<&str> {
    m.get(Value::from("typedBy"))
        .or_else(|| m.get(Value::from("type_")))
        .and_then(|v| strings(v).into_iter().next())
        .or_else(|| str_of(m, "type").filter(|t| !crate::feature_keys::is_usage_kind(t)))
}

/// The references an element inherits features through: `supertype:`, `typedBy:`, `subsets:`.
fn bases(e: &RawElement) -> impl Iterator<Item = &str> {
    let fm = &e.frontmatter;
    [fm.supertype.as_ref(), fm.typed_by.as_ref()]
        .into_iter()
        .flatten()
        .flat_map(strings)
        .chain(fm.subsets.iter().flatten().map(String::as_str))
}

/// The feature `name` of `owner`: declared by `owner` itself (only when `include_self`), as an
/// owned usage element or a `features:` entry, or inherited through its `supertype:`/`typedBy:`/
/// `subsets:`, transitively. The nearest declaration wins. Cycle-safe.
pub fn find_member<'a>(
    elements: &'a [RawElement],
    resolver: &Resolver,
    owner: &'a RawElement,
    name: &str,
    include_self: bool,
    seen: &mut HashSet<String>,
) -> Option<FeatureDecl<'a>> {
    if !seen.insert(owner.qualified_name.clone()) {
        return None;
    }
    if include_self {
        let child = if owner.qualified_name.is_empty() {
            name.to_string()
        } else {
            format!("{}::{}", owner.qualified_name, name)
        };
        if let Some(c) = resolver.get(elements, &child) {
            return Some(FeatureDecl::Element(c));
        }
        for f in owner.frontmatter.features.iter().flatten() {
            if let Value::Mapping(m) = f {
                if str_of(m, "name") == Some(name) {
                    return Some(FeatureDecl::Inline { owner, entry: m });
                }
            }
        }
    }
    for r in bases(owner) {
        if let Some(base) = resolver.resolve_scoped_ref(elements, &owner.qualified_name, r) {
            if let Some(found) = find_member(elements, resolver, base, name, true, seen) {
                return Some(found);
            }
        }
    }
    None
}

/// The feature a `redefines:` reference written in `scope` names: `Owner::feat`, or a bare
/// name `scope` inherits (or declares, when `include_scope_self`).
pub fn redefined_by_ref<'a>(
    elements: &'a [RawElement],
    resolver: &Resolver,
    scope: &'a RawElement,
    include_scope_self: bool,
    r: &str,
) -> Option<FeatureDecl<'a>> {
    let r = r.trim();
    if let Some((owner, feat)) = r.rsplit_once("::") {
        let o = resolver.resolve_scoped_ref(elements, &scope.qualified_name, owner)?;
        return find_member(elements, resolver, o, feat, true, &mut HashSet::new());
    }
    find_member(elements, resolver, scope, r, include_scope_self, &mut HashSet::new())
}

/// What the `features:` entry `entry` of `owner` redefines: the first `redefines:` reference,
/// or — with no `redefines:` — the inherited feature of the same name (REQ-TRS-FMT-004).
pub fn of_entry<'a>(
    elements: &'a [RawElement],
    resolver: &Resolver,
    owner: &'a RawElement,
    entry: &Mapping,
) -> Option<Redefinition<'a>> {
    if let Some(rv) = entry.get(Value::from("redefines")) {
        let r = strings(rv).into_iter().next()?;
        return redefined_by_ref(elements, resolver, owner, false, r)
            .map(|redefined| Redefinition { redefined, implicit: false });
    }
    let name = str_of(entry, "name")?;
    find_member(elements, resolver, owner, name, false, &mut HashSet::new())
        .map(|redefined| Redefinition { redefined, implicit: true })
}

/// The type of a feature declaration: the type it states, else the type of the feature it in
/// turn redefines, else the type inferred from its value (REQ-TRS-FMT-001).
pub fn type_of<'a>(
    elements: &'a [RawElement],
    resolver: &Resolver,
    decl: FeatureDecl<'a>,
) -> Option<InheritedType> {
    type_of_guarded(elements, resolver, decl, &mut HashSet::new())
}

fn type_of_guarded<'a>(
    elements: &'a [RawElement],
    resolver: &Resolver,
    decl: FeatureDecl<'a>,
    seen: &mut HashSet<String>,
) -> Option<InheritedType> {
    let from = decl.qualified_name();
    if !seen.insert(from.clone()) {
        return None;
    }
    let found = |type_ref: &str| InheritedType { type_ref: type_ref.to_string(), scope: decl.scope().to_string(), from: from.clone() };
    match decl {
        FeatureDecl::Element(e) => {
            let fm = &e.frontmatter;
            if let Some(t) = fm.typed_by.as_ref().and_then(|v| strings(v).into_iter().next()) {
                return Some(found(t));
            }
            let (owner, name) = e.qualified_name.rsplit_once("::")?;
            let next = fm
                .redefines
                .as_ref()
                .and_then(|v| strings(v).into_iter().next())
                .and_then(|r| {
                    let o = resolver.get(elements, owner)?;
                    redefined_by_ref(elements, resolver, o, false, r)
                })
                .or_else(|| {
                    let o = resolver.get(elements, owner)?;
                    find_member(elements, resolver, o, name, false, &mut HashSet::new())
                });
            if let Some(n) = next {
                if let Some(t) = type_of_guarded(elements, resolver, n, seen) {
                    return Some(t);
                }
            }
            if matches!(fm.element_type, Some(ElementType::Attribute)) {
                return crate::feature_keys::inferred_type(None, false, fm.value.as_ref(), fm.unit.as_deref()).map(found);
            }
            None
        }
        FeatureDecl::Inline { owner, entry } => {
            if let Some(t) = stated_type_of_entry(entry) {
                return Some(found(t));
            }
            if let Some(r) = of_entry(elements, resolver, owner, entry) {
                if let Some(t) = type_of_guarded(elements, resolver, r.redefined, seen) {
                    return Some(t);
                }
            }
            crate::feature_keys::inferred_type_of_entry(entry).map(found)
        }
    }
}

/// The type the `features:` entry `entry` of `owner` takes from the feature it redefines, when
/// it states none (REQ-TRS-FMT-004). This takes precedence over the type inferred from the
/// entry's value.
pub fn inherited_type_of_entry(
    elements: &[RawElement],
    resolver: &Resolver,
    owner: &RawElement,
    entry: &Mapping,
) -> Option<InheritedType> {
    if stated_type_of_entry(entry).is_some() {
        return None;
    }
    let r = of_entry(elements, resolver, owner, entry)?;
    type_of(elements, resolver, r.redefined)
}

/// The `ScalarValues` specialization tower: each type and its direct supertype.
const SCALAR_SUPERS: &[(&str, &str)] = &[
    ("Positive", "Natural"),
    ("Natural", "Integer"),
    ("Integer", "Rational"),
    ("Rational", "Real"),
    ("Real", "Complex"),
    ("Complex", "NumericalValue"),
    ("NumericalValue", "ScalarValue"),
    ("Boolean", "ScalarValue"),
    ("String", "ScalarValue"),
    ("ScalarValue", "DataValue"),
    ("DataValue", "Anything"),
];

fn scalar_name(t: &str) -> Option<&str> {
    let bare = t.strip_prefix("ScalarValues::").or_else(|| t.strip_prefix("Base::")).unwrap_or(t);
    (bare == "Anything" || SCALAR_SUPERS.iter().any(|(s, _)| *s == bare)).then_some(bare)
}

/// Whether the library type `a` is `b` or specializes it: `None` when the tool cannot tell.
fn library_specializes(a: &str, b: &str) -> Option<bool> {
    if a == b {
        return Some(true);
    }
    let (sa, sb) = (scalar_name(a), scalar_name(b));
    if let (Some(sa), Some(sb)) = (sa, sb) {
        let mut cur = sa;
        loop {
            if cur == sb {
                return Some(true);
            }
            match SCALAR_SUPERS.iter().find(|(s, _)| *s == cur) {
                Some((_, sup)) => cur = sup,
                None => return Some(false),
            }
        }
    }
    if sb == Some("Anything") {
        return Some(true);
    }
    let (qa, qb) = (crate::units::quantity_dimension(a), crate::units::quantity_dimension(b));
    // Two ISQ quantities of different dimensions never specialize one another.
    if let (Some(qa), Some(qb)) = (qa, qb) {
        return if qa != qb { Some(false) } else { None };
    }
    // A quantity value is not a number, nor a number a quantity value (below `NumericalValue`).
    let plain = |s: Option<&str>| s.is_some_and(|s| !matches!(s, "NumericalValue" | "ScalarValue" | "DataValue" | "Anything"));
    if (plain(sa) && qb.is_some()) || (qa.is_some() && plain(sb)) {
        return Some(false);
    }
    None
}

/// Whether `stated` (written in `stated_scope`) is `inherited` (written in `inherited_scope`)
/// or a specialization of it. `None` when the tool cannot tell (an unresolved reference, or
/// library types it does not know the relation of).
pub fn specializes(
    elements: &[RawElement],
    resolver: &Resolver,
    stated_scope: &str,
    stated: &str,
    inherited_scope: &str,
    inherited: &str,
) -> Option<bool> {
    let (stated, inherited) = (stated.trim(), inherited.trim());
    let base_elem = resolver.resolve_scoped_ref(elements, inherited_scope, inherited);
    let start = resolver.resolve_scoped_ref(elements, stated_scope, stated);
    let Some(start) = start else {
        if crate::structural_refs::is_library_type(stated) {
            // A library type never specializes a model definition.
            return match base_elem {
                Some(_) => Some(false),
                None => library_specializes(stated, inherited),
            };
        }
        return None;
    };
    // Walk the stated definition's `supertype:` chain; collect the library types it reaches.
    let mut seen = HashSet::new();
    let mut stack = vec![start];
    let mut library = Vec::new();
    while let Some(e) = stack.pop() {
        if !seen.insert(e.qualified_name.clone()) {
            continue;
        }
        if base_elem.is_some_and(|b| b.qualified_name == e.qualified_name) {
            return Some(true);
        }
        for r in e.frontmatter.supertype.iter().flat_map(strings) {
            match resolver.resolve_scoped_ref(elements, &e.qualified_name, r) {
                Some(s) => stack.push(s),
                None if crate::structural_refs::is_library_type(r) => library.push(r.to_string()),
                None => return None,
            }
        }
    }
    if base_elem.is_some() {
        return Some(false);
    }
    if !crate::structural_refs::is_library_type(inherited) {
        return None;
    }
    let mut verdict = Some(false);
    for l in &library {
        match library_specializes(l, inherited) {
            Some(true) => return Some(true),
            Some(false) => {}
            None => verdict = None,
        }
    }
    verdict
}

#[cfg(test)]
mod tests {
    //! TC-TRS-FMT-004 (REQ-TRS-FMT-004).
    use super::*;

    fn elem(qname: &str, yaml: &str) -> RawElement {
        RawElement {
            qualified_name: qname.to_string(),
            file_path: format!("{qname}.md"),
            frontmatter: serde_yaml::from_str(yaml).unwrap(),
            doc: String::new(),
            parse_issue: None,
            derived: Default::default(),
            derive_findings: vec![],
            locale_docs: Default::default(),
            about_notes: Default::default(),
            imported: None,
        }
    }

    fn model() -> Vec<RawElement> {
        vec![
            elem("P", "type: Package\nname: P"),
            elem("P::Cell", "type: PartDef\nname: Cell\nfeatures:\n  - {name: capacity, typedBy: ScalarValues::Real, unit: Ah}\n  - {name: chem, value: 3}"),
            elem("P::LfpCell", "type: PartDef\nname: LfpCell\nsupertype: Cell\nfeatures:\n  - {name: capacity, value: 100, unit: Ah}\n  - {name: chemistry, value: 2}\n  - {name: chem, redefines: chem, value: 4}"),
            elem("P::HighCap", "type: PartDef\nname: HighCap\nsupertype: P::LfpCell\nfeatures:\n  - {name: capacity, value: 120}"),
            elem("P::Pack", "type: PartDef\nname: Pack"),
            elem("P::Pack::cell", "type: Part\nname: cell\ntypedBy: Cell\nmultiplicity: \"2..4\""),
            elem("P::BigPack", "type: PartDef\nname: BigPack\nsupertype: Pack\nfeatures:\n  - {name: cell, multiplicity: \"4\"}"),
            elem("P::Mass", "type: AttributeDef\nname: Mass\nsupertype: ISQ::MassValue"),
            elem("P::DryMass", "type: AttributeDef\nname: DryMass\nsupertype: Mass"),
        ]
    }

    fn entry<'a>(els: &'a [RawElement], q: &str, name: &str) -> (&'a RawElement, &'a Mapping) {
        let e = els.iter().find(|e| e.qualified_name == q).unwrap();
        let m = e.frontmatter.features.iter().flatten().filter_map(Value::as_mapping).find(|m| str_of(m, "name") == Some(name)).unwrap();
        (e, m)
    }

    #[test]
    fn same_name_redefines_and_inherits_the_type_directly_and_transitively() {
        let els = model();
        let res = Resolver::new(&els);
        let (o, m) = entry(&els, "P::LfpCell", "capacity");
        let r = of_entry(&els, &res, o, m).unwrap();
        assert!(r.implicit);
        assert_eq!(r.redefined.qualified_name(), "P::Cell::capacity");
        let t = inherited_type_of_entry(&els, &res, o, m).unwrap();
        assert_eq!((t.type_ref.as_str(), t.from.as_str()), ("ScalarValues::Real", "P::Cell::capacity"));
        // Transitive: HighCap -> LfpCell (untyped) -> Cell.
        let (o, m) = entry(&els, "P::HighCap", "capacity");
        assert_eq!(of_entry(&els, &res, o, m).unwrap().redefined.qualified_name(), "P::LfpCell::capacity");
        assert_eq!(inherited_type_of_entry(&els, &res, o, m).unwrap().type_ref, "ScalarValues::Real");
    }

    #[test]
    fn an_owned_usage_element_is_inherited() {
        let els = model();
        let res = Resolver::new(&els);
        let (o, m) = entry(&els, "P::BigPack", "cell");
        let r = of_entry(&els, &res, o, m).unwrap();
        assert_eq!(r.redefined.qualified_name(), "P::Pack::cell");
        assert_eq!(r.redefined.multiplicity().as_deref(), Some("2..4"));
        assert_eq!(inherited_type_of_entry(&els, &res, o, m).unwrap().type_ref, "Cell");
    }

    #[test]
    fn explicit_same_name_redefines_and_new_names() {
        let els = model();
        let res = Resolver::new(&els);
        let (o, m) = entry(&els, "P::LfpCell", "chem");
        let r = of_entry(&els, &res, o, m).unwrap();
        assert!(!r.implicit);
        assert_eq!(r.redefined.qualified_name(), "P::Cell::chem");
        // The redefined feature's own type is inferred from its value.
        assert_eq!(inherited_type_of_entry(&els, &res, o, m).unwrap().type_ref, "ScalarValues::Integer");
        let (o, m) = entry(&els, "P::LfpCell", "chemistry");
        assert!(of_entry(&els, &res, o, m).is_none());
        assert!(inherited_type_of_entry(&els, &res, o, m).is_none());
    }

    #[test]
    fn specialization_table() {
        let els = model();
        let res = Resolver::new(&els);
        let s = |a: &str, b: &str| specializes(&els, &res, "P", a, "P", b);
        assert_eq!(s("ScalarValues::Real", "ScalarValues::Real"), Some(true));
        assert_eq!(s("ScalarValues::Integer", "ScalarValues::Real"), Some(true));
        assert_eq!(s("Natural", "ScalarValues::Integer"), Some(true));
        assert_eq!(s("ScalarValues::Real", "ScalarValues::Integer"), Some(false));
        assert_eq!(s("ScalarValues::String", "ScalarValues::Real"), Some(false));
        assert_eq!(s("ISQ::MassValue", "ScalarValues::Real"), Some(false));
        assert_eq!(s("ScalarValues::Real", "ISQ::MassValue"), Some(false));
        assert_eq!(s("ISQ::LengthValue", "ISQ::MassValue"), Some(false));
        assert_eq!(s("DryMass", "Mass"), Some(true));
        assert_eq!(s("Mass", "DryMass"), Some(false));
        assert_eq!(s("DryMass", "ISQ::MassValue"), Some(true));
        assert_eq!(s("ScalarValues::Real", "Mass"), Some(false));
        assert_eq!(s("Unknown::Thing", "Mass"), None);
    }
}
