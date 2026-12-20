//! Structural-semantics checks the format spec (§11.7) requires of a conformant
//! validator (GH #200):
//!
//! * `E118` — malformed or reversed `multiplicity:`;
//! * `E119` — `visibility:` other than `public`/`protected`/`private`;
//! * `E120` — `supertype:` on a usage (a usage is typed with `typedBy:`);
//! * `E121` — `isVariant: true` on an element not owned by a variation;
//! * `E122` — `EnumerationDef` without `values:`, or specializing another
//!   `EnumerationDef`;
//! * `E123` — a usage typed by a definition of the wrong kind, or
//!   `conjugates:` naming something that is not a `PortDef`;
//! * `E124` — an enumeration literal `Enum::lit` that the enumeration lacks;
//! * `E125` — an `InterfaceDef`/`ConnectionDef` that declares fewer than two `ends:`;
//! * `E687` — a usage owned by a variation that is not a variant, or a variation
//!   definition specialising a variation (GH #599).
//!
//! Only authored Markdown elements are checked, except the variation rules
//! (`E121`, `E122`, `E687`), which hold for every origin (GH #599); ingested
//! `.sysml`/`.kerml` members otherwise have their own diagnostics (`W544`, …).

use crate::element::{ElementType as T, RawElement};
use crate::resolver::Resolver;
use crate::validator::{Finding, Severity};

fn warning(code: &'static str, file: &str, msg: String) -> Finding {
    Finding { code, file: file.to_string(), message: msg, severity: Severity::Warning }
}

fn error(code: &'static str, file: &str, msg: String) -> Finding {
    Finding { code, file: file.to_string(), message: msg, severity: Severity::Error }
}

/// Why a multiplicity text is malformed, if it is. A bound is a natural
/// number, `*`, or an identifier / feature chain (SysML allows expressions).
fn multiplicity_problem(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(t).trim();
    if t.is_empty() {
        return Some("is empty".into());
    }
    let bound_ok = |b: &str| {
        let b = b.trim();
        b == "*"
            || (!b.is_empty() && b.chars().all(|c| c.is_ascii_digit()))
            || (b.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && b.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.')))
    };
    let parts: Vec<&str> = t.split("..").collect();
    match parts.as_slice() {
        [b] if bound_ok(b) => None,
        [lo, hi] if bound_ok(lo) && bound_ok(hi) => {
            if let (Ok(l), Ok(h)) = (lo.trim().parse::<u64>(), hi.trim().parse::<u64>()) {
                if l > h {
                    return Some(format!("has lower bound {l} above upper bound {h}"));
                }
            }
            if lo.trim() == "*" {
                return Some("has `*` as its lower bound".into());
            }
            None
        }
        _ => Some("is not `N`, `N..M`, `N..*` or `*` (bounds are natural numbers or names)".into()),
    }
}

/// "a" or "an" for a type name (`an Attribute`, `a Port`).
fn article(name: &str) -> &'static str {
    if name.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" }
}

/// How to fix an `E123`: the common data-record mistake first (an `Attribute` typed by an
/// `ItemDef`, or the mirror), else the definition kinds that can type the usage (GH #254).
fn e123_remedy(usage: &T, def: &T, def_name: &str, allowed: &[T]) -> String {
    match (usage, def) {
        (T::Attribute, T::ItemDef) => format!(
            "Define '{def_name}' as an `AttributeDef` (a data record or value type); change the usage to `type: Item` only if it is a flowing item (sent/received or carried by a flow)."
        ),
        (T::Item, T::AttributeDef) => format!(
            "Define '{def_name}' as an `ItemDef` if it is something that flows, or change the usage to `type: Attribute` if it is a data record or value."
        ),
        _ => {
            let names: Vec<String> = allowed.iter().map(|t| format!("{t:?}")).collect();
            format!(
                "{} {usage:?} must be typed by one of: {}.",
                if article(&format!("{usage:?}")) == "an" { "An" } else { "A" },
                names.join(", ")
            )
        }
    }
}

fn usage_expected_defs(t: &T) -> Option<&'static [T]> {
    Some(match t {
        T::Part | T::Item | T::Individual | T::Occurrence => {
            &[T::PartDef, T::ItemDef, T::OccurrenceDef, T::IndividualDef, T::EventOccurrenceDef]
        }
        T::Port => &[T::PortDef],
        T::Attribute => &[T::AttributeDef, T::EnumerationDef],
        T::Enumeration => &[T::EnumerationDef],
        T::Connection => &[T::ConnectionDef, T::InterfaceDef],
        T::Interface => &[T::InterfaceDef],
        T::Action => &[T::ActionDef],
        T::State | T::ExhibitState => &[T::StateDef],
        // A calculation/constraint usage may be typed by the part it is evaluated
        // in (the demo model's context-part idiom), besides its own definition.
        T::Constraint => &[T::ConstraintDef, T::PartDef, T::ItemDef],
        T::Calculation => &[T::CalculationDef, T::PartDef, T::ItemDef],
        T::UseCase => &[T::UseCaseDef],
        T::View => &[T::ViewDef],
        T::Metadata => &[T::MetadataDef],
        T::Allocation => &[T::AllocationDef],
        _ => return None,
    })
}

fn is_usage(t: &T) -> bool {
    usage_expected_defs(t).is_some()
}

fn type_from_name(s: &str) -> Option<T> {
    serde_yaml::from_str::<T>(s).ok().filter(|t| *t != T::Unknown)
}

fn yaml_str<'a>(m: &'a serde_yaml::Mapping, k: &str) -> Option<&'a str> {
    m.get(serde_yaml::Value::String(k.to_string())).and_then(|v| v.as_str())
}

fn yaml_strings(v: &serde_yaml::Value) -> Vec<&str> {
    match v {
        serde_yaml::Value::String(s) => vec![s.as_str()],
        serde_yaml::Value::Sequence(seq) => seq.iter().filter_map(|x| x.as_str()).collect(),
        _ => vec![],
    }
}

fn parent_of(q: &str) -> Option<&str> {
    q.rsplit_once("::").map(|(p, _)| p)
}

/// A parsed multiplicity: `(lower, upper)`, `upper == None` meaning unbounded.
/// `None` for malformed text or a non-numeric (named / expression) bound, which
/// cannot be compared statically.
pub(crate) fn parse_multiplicity(text: &str) -> Option<(u64, Option<u64>)> {
    let t = text.trim();
    let t = t.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(t).trim();
    let num = |b: &str| b.trim().parse::<u64>().ok();
    let parts: Vec<&str> = t.split("..").collect();
    match parts.as_slice() {
        ["*"] => Some((0, None)),
        [n] => num(n).map(|n| (n, Some(n))),
        [lo, hi] => {
            let lo = num(lo)?;
            if hi.trim() == "*" {
                Some((lo, None))
            } else {
                Some((lo, Some(num(hi)?)))
            }
        }
        _ => None,
    }
}

/// Whether `inner` is contained in `outer` (a redefinition may only narrow).
fn mult_contained(inner: (u64, Option<u64>), outer: (u64, Option<u64>)) -> bool {
    inner.0 >= outer.0
        && match (inner.1, outer.1) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some(i), Some(o)) => i <= o,
        }
}

/// The multiplicity of the feature a `redefines:` reference names, if it can be
/// determined: `Owner::feat`, or a bare name inherited by `scope` (the owner
/// whose supertype chain is searched). The lookup is the shared one of
/// [`crate::redefinition`].
fn redefined_multiplicity(
    elements: &[RawElement],
    resolver: &Resolver,
    scope: &RawElement,
    include_scope_self: bool,
    r: &str,
) -> Option<String> {
    crate::redefinition::redefined_by_ref(elements, resolver, scope, include_scope_self, r)?.multiplicity()
}

/// W068 — see the validation catalogue.
fn redefinition_multiplicity_finding(
    file: &str,
    what: &str,
    r: &str,
    own: &str,
    base: &str,
) -> Option<Finding> {
    let (o, b) = (parse_multiplicity(own)?, parse_multiplicity(base)?);
    if mult_contained(o, b) {
        return None;
    }
    Some(warning(
        "W068",
        file,
        format!("{what} has multiplicity '{own}' which is not contained in the multiplicity '{base}' of the feature it redefines ('{r}'); a redefinition may only narrow the redefined multiplicity"),
    ))
}

/// `E121`, `E687`, `E122` — the variation rules (SysML v2 §7.6.7, §7.8, §8.4.2.3), for an element of any origin
/// (GH #599, `REQ-TRS-USAGE-007`, `ADR-SYS-USAGE-001` owner decision 6).
fn variation_findings(elements: &[RawElement], resolver: &Resolver, elem: &RawElement, out: &mut Vec<Finding>) {
    let fm = &elem.frontmatter;
    let file = elem.file_path.as_str();
    let q = elem.qualified_name.as_str();
    let Some(ty) = fm.element_type.as_ref() else { return };
    let owner = parent_of(q).and_then(|p| resolver.get(elements, p));
    let owned_by_variation = owner.is_some_and(|p| p.frontmatter.is_variation == Some(true));
    if fm.is_variant == Some(true) {
        let via_variant_of = fm
            .variant_of
            .as_deref()
            .and_then(|v| resolver.resolve_scoped_ref(elements, q, v))
            .is_some_and(|p| p.frontmatter.is_variation == Some(true));
        if !owned_by_variation && !via_variant_of {
            out.push(error(
                "E121",
                file,
                "`isVariant: true` on an element that is neither a member of a variation (`isVariation: true`) nor names one in `variantOf:`".into(),
            ));
        }
    } else if owned_by_variation && is_usage(ty) {
        // E687 — every owned usage of a variation is a variant (validate*VariationMembership).
        let v = owner.map_or("", |p| p.qualified_name.as_str());
        out.push(error(
            "E687",
            file,
            format!("'{q}' is owned by the variation '{v}' but is not a variant: every usage a variation owns is one of its variants (SysML v2 §7.6.7); mark it `isVariant: true`, or move it out of the variation"),
        ));
    }
    // E687 — a variation definition does not specialise a variation (validateDefinitionVariationSpecialization).
    if fm.is_variation == Some(true) && format!("{ty:?}").ends_with("Def") {
        for s in fm.supertype.iter().flat_map(yaml_strings) {
            if resolver.resolve_scoped_ref(elements, q, s).is_some_and(|t| t.frontmatter.is_variation == Some(true)) {
                out.push(error(
                    "E687",
                    file,
                    format!("the variation '{q}' specialises the variation '{s}'; a variation definition cannot specialise another variation (SysML v2 §8.4.2.3) — specialise the definition its variants share instead"),
                ));
            }
        }
    }
    if *ty == T::EnumerationDef {
        if fm.values.as_ref().is_none_or(|v| v.is_empty()) {
            out.push(error("E122", file, "an EnumerationDef must list its literals in `values:`".into()));
        }
        for s in fm.supertype.iter().flat_map(yaml_strings) {
            if resolver
                .resolve_scoped_ref(elements, q, s)
                .is_some_and(|t| t.frontmatter.element_type == Some(T::EnumerationDef))
            {
                out.push(error(
                    "E122",
                    file,
                    format!("an EnumerationDef cannot specialize another EnumerationDef ('{s}')"),
                ));
            }
        }
    }
}

pub fn structure_findings(elements: &[RawElement], resolver: &Resolver) -> Vec<Finding> {
    let mut out = Vec::new();
    for elem in elements {
        // GH #599 (`ADR-SYS-USAGE-001` owner decision 6): the variation rules (`E121`, `E122`, `E687`) hold for every
        // origin; the rest of this pass checks authored Markdown only.
        if !elem.file_path.ends_with(".md") {
            variation_findings(elements, resolver, elem, &mut out);
            continue;
        }
        let fm = &elem.frontmatter;
        let file = elem.file_path.as_str();
        let q = elem.qualified_name.as_str();
        let Some(ty) = fm.element_type.as_ref() else { continue };

        // W058 — a name-identified element's qualified name is its path, so a
        // `name:` that differs from the file stem (or directory) is never what
        // references must use; flag the silent mismatch (GH #201).
        if !ty.is_id_identified() && !matches!(ty, T::FeatureModel | T::FMEASheet) {
            if let (Some(n), Some(seg)) = (fm.name.as_deref(), q.rsplit("::").next()) {
                if !seg.is_empty() && n != seg && !n.contains(' ') && !n.starts_with('<') {
                    out.push(warning(
                        "W058",
                        file,
                        format!("`name: {n}` differs from the file name '{seg}' that forms the qualified name '{q}' — references must use '{seg}'; rename the file or the `name:`"),
                    ));
                }
            }
        }
        if let Some(m) = &fm.multiplicity {
            if let Some(why) = multiplicity_problem(m) {
                out.push(error("E118", file, format!("multiplicity '{m}' {why}")));
            }
        }
        for f in fm.features.iter().flatten() {
            let serde_yaml::Value::Mapping(fm_) = f else { continue };
            if let Some(m) = yaml_str(fm_, "multiplicity") {
                if let Some(why) = multiplicity_problem(m) {
                    let n = yaml_str(fm_, "name").unwrap_or("?");
                    out.push(error("E118", file, format!("multiplicity '{m}' on inline feature '{n}' {why}")));
                }
            }
        }
        // W068 — a redefining feature's multiplicity must lie within the redefined one's.
        if let Some(own) = fm.multiplicity.as_deref() {
            if let Some(owner) = parent_of(q).and_then(|p| resolver.get(elements, p)) {
                for r in fm.redefines.iter().flat_map(yaml_strings) {
                    // Search the owner's supertype chain first; the owner's own declaration of
                    // the name is only a fallback (the element may be that very declaration).
                    let base = redefined_multiplicity(elements, resolver, owner, false, r)
                        .or_else(|| redefined_multiplicity(elements, resolver, owner, true, r));
                    if let Some(base) = base {
                        out.extend(redefinition_multiplicity_finding(file, "element", r, own, &base));
                    }
                }
            }
        }
        for f in fm.features.iter().flatten() {
            let serde_yaml::Value::Mapping(m) = f else { continue };
            let n = yaml_str(m, "name").unwrap_or("?");
            if let Some(own) = yaml_str(m, "multiplicity") {
                match m.get(serde_yaml::Value::String("redefines".into())) {
                    Some(rv) => {
                        for r in yaml_strings(rv) {
                            // Inline feature: the redefined feature is inherited, never the entry itself.
                            if let Some(base) = redefined_multiplicity(elements, resolver, elem, false, r) {
                                out.extend(redefinition_multiplicity_finding(
                                    file,
                                    &format!("inline feature '{n}'"),
                                    r,
                                    own,
                                    &base,
                                ));
                            }
                        }
                    }
                    // REQ-TRS-FMT-004: a same-named entry redefines the inherited feature implicitly.
                    None => {
                        if let Some(r) = crate::redefinition::of_entry(elements, resolver, elem, m) {
                            if let Some(base) = r.redefined.multiplicity() {
                                out.extend(redefinition_multiplicity_finding(
                                    file,
                                    &format!("inline feature '{n}'"),
                                    &r.redefined.qualified_name(),
                                    own,
                                    &base,
                                ));
                            }
                        }
                    }
                }
            }
            // W069 — a type restated on a redefining entry must be the redefined feature's type or
            // a specialization of it (REQ-TRS-FMT-004).
            if let Some(stated) = crate::redefinition::stated_type_of_entry(m) {
                if let Some(r) = crate::redefinition::of_entry(elements, resolver, elem, m) {
                    if let Some(base) = crate::redefinition::type_of(elements, resolver, r.redefined) {
                        let verdict = crate::redefinition::specializes(elements, resolver, q, stated, &base.scope, &base.type_ref);
                        if verdict == Some(false) {
                            let target = r.redefined.qualified_name();
                            let via = if base.from == target { String::new() } else { format!(" (from '{}')", base.from) };
                            out.push(warning(
                                "W069",
                                file,
                                format!(
                                    "inline feature '{n}' redefines '{target}', typed '{}'{via}, but states the type '{stated}', which is neither that type nor a specialization of it; drop the type to inherit it, or name a specialization of '{}'",
                                    base.type_ref, base.type_ref
                                ),
                            ));
                        }
                    }
                }
            }
        }
        // W066 — `type:` in a features: entry names the usage kind (REQ-TRS-FMT-005).
        for (entry, t) in crate::feature_keys::type_not_kind(fm) {
            out.push(warning("W066", file, crate::feature_keys::type_not_kind_message(&entry, &t)));
        }
        if let Some(v) = &fm.visibility {
            if !matches!(v.as_str(), "public" | "protected" | "private") {
                out.push(error("E119", file, format!("visibility '{v}' is not public, protected or private")));
            }
        }
        if is_usage(ty) && fm.supertype.is_some() {
            out.push(error(
                "E120",
                file,
                format!("a {ty:?} is a usage — type it with `typedBy:` (and specialize with `subsets:`), not `supertype:`"),
            ));
        }
        variation_findings(elements, resolver, elem, &mut out);
        // GH #581 (`REQ-TRS-SYSMLV2-113`): an `Attribute` with `isReference: true` is a kindless SysML
        // `ref` usage, which any definition may type.
        let kindless_ref = *ty == T::Attribute && fm.is_reference == Some(true);
        if let Some(allowed) = usage_expected_defs(ty).filter(|_| !kindless_ref) {
            let mut check = |r: &str, ctx: &str| {
                let Some(t) = resolver.resolve_scoped_ref(elements, q, r) else { return };
                let Some(tt) = t.frontmatter.element_type.as_ref() else { return };
                let is_def = format!("{tt:?}").ends_with("Def");
                if is_def && !allowed.contains(tt) {
                    out.push(error(
                        "E123",
                        file,
                        format!(
                            "{ctx} is typed by '{r}', {} {tt:?}, which cannot type {} {ty:?}. {}",
                            article(&format!("{tt:?}")),
                            article(&format!("{ty:?}")),
                            e123_remedy(ty, tt, r, allowed)
                        ),
                    ));
                }
            };
            for r in fm.typed_by.iter().flat_map(yaml_strings) {
                check(r, "usage");
            }
        }
        for f in fm.features.iter().flatten() {
            let serde_yaml::Value::Mapping(m) = f else { continue };
            let (Some(kind), Some(tb)) = (yaml_str(m, "type").and_then(type_from_name), yaml_str(m, "typedBy")) else {
                continue;
            };
            // GH #599 (`REQ-TRS-USAGE-004`): an inline `Attribute` with `isReference: true` is a kindless `ref`
            // usage, which any definition may type — as for a usage element (`REQ-TRS-SYSMLV2-113`).
            if kind == T::Attribute && m.get(serde_yaml::Value::String("isReference".into())).and_then(|v| v.as_bool()) == Some(true) {
                continue;
            }
            let Some(allowed) = usage_expected_defs(&kind) else { continue };
            let Some(t) = resolver.resolve_scoped_ref(elements, q, tb) else { continue };
            let Some(tt) = t.frontmatter.element_type.as_ref() else { continue };
            if format!("{tt:?}").ends_with("Def") && !allowed.contains(tt) {
                let n = yaml_str(m, "name").unwrap_or("?");
                out.push(error(
                    "E123",
                    file,
                    format!(
                        "inline feature '{n}' ({kind:?}) is typed by '{tb}', {} {tt:?}, which cannot type it. {}",
                        article(&format!("{tt:?}")),
                        e123_remedy(&kind, tt, tb, allowed)
                    ),
                ));
            }
        }
        if let Some(c) = &fm.conjugates {
            let ok_owner = *ty == T::PortDef;
            let target_ok = resolver
                .resolve_scoped_ref(elements, q, c)
                .is_none_or(|t| t.frontmatter.element_type == Some(T::PortDef));
            if !ok_owner || !target_ok {
                out.push(error("E123", file, format!("`conjugates: {c}` must be declared on a PortDef and name a PortDef")));
            }
        }
        if matches!(ty, T::InterfaceDef | T::ConnectionDef) {
            if let Some(ends) = &fm.ends {
                if ends.len() < 2 {
                    out.push(error("E125", file, format!("{ty:?} declares {} end(s); a connection needs at least two", ends.len())));
                }
            }
        }
        // E124 — `value: Enum::literal` against the enumeration's literals.
        let value_literal = |v: &serde_yaml::Value| -> Option<String> { v.as_str().map(str::to_string) };
        let mut check_literal = |val: &str| {
            let Some((en, lit)) = val.trim().rsplit_once("::") else { return };
            let Some(e) = resolver.resolve_scoped_ref(elements, q, en) else { return };
            if e.frontmatter.element_type != Some(T::EnumerationDef) {
                return;
            }
            let has = e.frontmatter.values.iter().flatten().any(|v| match v {
                serde_yaml::Value::Mapping(m) => yaml_str(m, "name") == Some(lit),
                serde_yaml::Value::String(s) => s == lit,
                _ => false,
            });
            if !has {
                out.push(error("E124", file, format!("'{lit}' is not a literal of enumeration '{en}'")));
            }
        };
        if let Some(s) = fm.value.as_ref().and_then(value_literal) {
            check_literal(&s);
        }
        for f in fm.features.iter().flatten() {
            if let serde_yaml::Value::Mapping(m) = f {
                if let Some(s) = yaml_str(m, "value") {
                    check_literal(s);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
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

    fn codes(elements: &[RawElement]) -> Vec<&'static str> {
        let resolver = Resolver::new(elements);
        let mut c: Vec<_> = structure_findings(elements, &resolver).into_iter().map(|f| f.code).collect();
        c.sort();
        c
    }

    #[test]
    fn valid_structure_is_clean() {
        let els = vec![
            elem("E", "type: EnumerationDef\nvalues: [{name: a}, {name: b}]"),
            elem("PD", "type: PortDef"),
            elem("Eng", "type: PartDef\nisVariation: true\nmultiplicity: \"0..maxN\""),
            elem("Eng::V6", "type: Part\nisVariant: true\nmultiplicity: \"1..*\"\ntypedBy: Eng"),
            elem("p", "type: Port\ntypedBy: PD\nvisibility: private"),
            elem("x", "type: Part\ntypedBy: Eng\nsubsets: [Eng]\nfeatures:\n  - {name: a, type: Attribute, typedBy: E, value: \"E::a\", multiplicity: \"[2]\"}"),
            elem("I", "type: InterfaceDef\nends: [{name: a}, {name: b}]"),
        ];
        assert!(codes(&els).is_empty(), "{:?}", codes(&els));
    }

    #[test]
    fn each_violation_has_its_code() {
        let els = vec![
            elem("E", "type: EnumerationDef\nvalues: [{name: a}]"),
            elem("PD", "type: PortDef"),
            elem("PartD", "type: PartDef\nmultiplicity: \"5..2\"\nvisibility: secret"),
            elem("U", "type: Part\nsupertype: PartD"),
            elem("V", "type: Part\nisVariant: true"),
            elem("NoVals", "type: EnumerationDef"),
            elem("Sub", "type: EnumerationDef\nvalues: [{name: z}]\nsupertype: E"),
            elem("K", "type: Part\ntypedBy: PD"),
            elem("Conj", "type: PortDef\nconjugates: PartD"),
            elem("Lit", "type: Attribute\ntypedBy: E\nvalue: \"E::nope\""),
            elem("I", "type: InterfaceDef\nends: [{name: a}]"),
            elem("Inl", "type: PartDef\nfeatures:\n  - {name: f, type: Port, typedBy: PartD, multiplicity: \"abc def\"}"),
        ];
        assert_eq!(
            codes(&els),
            vec!["E118", "E118", "E119", "E120", "E121", "E122", "E122", "E123", "E123", "E123", "E124", "E125"]
        );
    }

    #[test]
    fn ingested_sysml_members_are_not_checked() {
        let mut e = elem("S", "type: PartDef\nmultiplicity: \"3..1\"");
        e.file_path = "S.sysml".into();
        assert!(codes(&[e]).is_empty());
    }

    #[test]
    fn name_differing_from_the_file_stem_is_w058() {
        let els = vec![
            elem("Cases::ServeUC", "type: UseCaseDef\nname: RideUC"),
            elem("Cases::Ok", "type: UseCaseDef\nname: Ok"),
            elem("Cases::Prose", "type: UseCaseDef\nname: A free label"),
            elem("Reqs::REQ-001", "type: Requirement\nid: REQ-001\nname: Anything goes"),
        ];
        let resolver = Resolver::new(&els);
        let w: Vec<_> = structure_findings(&els, &resolver).into_iter().filter(|f| f.code == "W058").collect();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].file.contains("ServeUC"));
    }

    fn w068(elements: &[RawElement]) -> usize {
        let resolver = Resolver::new(elements);
        structure_findings(elements, &resolver).iter().filter(|f| f.code == "W068").count()
    }

    #[test]
    fn multiplicity_parsing_forms() {
        assert_eq!(parse_multiplicity("1"), Some((1, Some(1))));
        assert_eq!(parse_multiplicity("[3]"), Some((3, Some(3))));
        assert_eq!(parse_multiplicity("0..1"), Some((0, Some(1))));
        assert_eq!(parse_multiplicity("[1..*]"), Some((1, None)));
        assert_eq!(parse_multiplicity("*"), Some((0, None)));
        assert_eq!(parse_multiplicity(" 2 .. 4 "), Some((2, Some(4))));
        assert_eq!(parse_multiplicity("0..maxN"), None);
        assert_eq!(parse_multiplicity("abc def"), None);
    }

    #[test]
    fn multiplicity_containment_table() {
        let c = |a: &str, b: &str| mult_contained(parse_multiplicity(a).unwrap(), parse_multiplicity(b).unwrap());
        assert!(c("1", "1"));
        assert!(c("1", "0..1"));
        assert!(c("1", "*"));
        assert!(c("1..*", "*"));
        assert!(c("2..4", "1..*"));
        assert!(c("[2]", "1..3"));
        assert!(!c("0..1", "1"));
        assert!(!c("*", "1..*"));
        assert!(!c("1..*", "1"));
        assert!(!c("0..2", "1..3"));
        assert!(!c("2", "1"));
        assert!(!c("0", "1..*"));
    }

    #[test]
    fn inline_feature_redefinition_widening_is_w068() {
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - {name: wheel, multiplicity: \"1..2\"}\n  - {name: free}\n"),
            elem("B", "type: PartDef\nsupertype: A\nfeatures:\n  - {name: w, redefines: wheel, multiplicity: \"0..2\"}\n"),
            elem("C", "type: PartDef\nsupertype: B\nfeatures:\n  - {name: w2, redefines: wheel, multiplicity: \"*\"}\n"),
        ];
        // B widens the lower bound; C inherits `wheel` through B's chain and widens the upper.
        assert_eq!(w068(&els), 2);
    }

    #[test]
    fn inline_feature_redefinition_narrowing_is_clean() {
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - {name: wheel, multiplicity: \"*\"}\n  - {name: seat, multiplicity: \"[1..4]\"}\n"),
            elem(
                "B",
                "type: PartDef\nsupertype: A\nfeatures:\n  - {name: w, redefines: wheel, multiplicity: \"4\"}\n  - {name: s, redefines: seat, multiplicity: \"2..3\"}\n  - {name: same, redefines: seat, multiplicity: \"[1..4]\"}\n",
            ),
        ];
        assert_eq!(w068(&els), 0);
    }

    #[test]
    fn redefinition_without_a_declared_multiplicity_on_either_side_is_silent() {
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - {name: wheel}\n  - {name: seat, multiplicity: \"1\"}\n"),
            elem(
                "B",
                "type: PartDef\nsupertype: A\nfeatures:\n  - {name: w, redefines: wheel, multiplicity: \"5\"}\n  - {name: s, redefines: seat}\n  - {name: u, redefines: unknownthing, multiplicity: \"9\"}\n",
            ),
        ];
        assert_eq!(w068(&els), 0);
    }

    #[test]
    fn named_bounds_are_not_compared() {
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - {name: wheel, multiplicity: \"0..maxN\"}\n"),
            elem("B", "type: PartDef\nsupertype: A\nfeatures:\n  - {name: w, redefines: wheel, multiplicity: \"7\"}\n"),
        ];
        assert_eq!(w068(&els), 0);
    }

    #[test]
    fn element_level_redefinition_is_checked() {
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - {name: speed, multiplicity: \"1\"}\n"),
            elem("B", "type: PartDef\nsupertype: A\n"),
            elem("B::s", "type: Part\nredefines: speed\nmultiplicity: \"0..1\"\n"),
            elem("B::ok", "type: Part\nredefines: speed\nmultiplicity: \"1\"\n"),
            elem("B::none", "type: Part\nredefines: speed\n"),
        ];
        assert_eq!(w068(&els), 1);
    }

    #[test]
    fn element_level_redefinition_of_a_qualified_feature() {
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - {name: speed, multiplicity: \"1..2\"}\n"),
            elem("A::file", "type: Part\nmultiplicity: \"0..1\"\n"),
            elem("P", "type: Package"),
            elem("P::x", "type: Part\nredefines: A::speed\nmultiplicity: \"3\"\n"),
            elem("P::y", "type: Part\nredefines: A::file\nmultiplicity: \"1..*\"\n"),
            elem("P::z", "type: Part\nredefines: A::file\nmultiplicity: \"[0]\"\n"),
        ];
        // x widens 1..2 to 3; y widens 0..1 to 1..*; z (0) is inside 0..1.
        assert_eq!(w068(&els), 2);
    }

    #[test]
    fn redefinition_cycles_terminate() {
        let els = vec![
            elem("D", "type: PartDef\nsupertype: E\n"),
            elem("E", "type: PartDef\nsupertype: D\nfeatures:\n  - {name: x, redefines: nothing, multiplicity: \"2\"}\n"),
        ];
        assert_eq!(w068(&els), 0);
    }

    // TC-TRS-FMT-004 (REQ-TRS-FMT-004)
    fn redef_model(lfp_capacity: &str) -> Vec<RawElement> {
        vec![
            elem("P::Cell", "type: PartDef\nname: Cell\nfeatures:\n  - {name: capacity, typedBy: ScalarValues::Real, unit: Ah}"),
            elem("P::LfpCell", &format!("type: PartDef\nname: LfpCell\nsupertype: Cell\nfeatures:\n  - {lfp_capacity}\n  - {{name: chemistry, typedBy: ISQ::MassValue}}")),
            elem("P::Pack", "type: PartDef\nname: Pack"),
            elem("P::Pack::cell", "type: Part\nname: cell\ntypedBy: Cell\nmultiplicity: \"2..4\""),
            elem("P::BigPack", "type: PartDef\nname: BigPack\nsupertype: Pack\nfeatures:\n  - {name: cell, multiplicity: \"6\"}"),
            elem("P::OkPack", "type: PartDef\nname: OkPack\nsupertype: Pack\nfeatures:\n  - {name: cell, multiplicity: \"3\", typedBy: LfpCell}"),
        ]
    }

    fn messages(elements: &[RawElement], code: &str) -> Vec<String> {
        let resolver = Resolver::new(elements);
        structure_findings(elements, &resolver).into_iter().filter(|f| f.code == code).map(|f| f.message).collect()
    }

    #[test]
    fn conflicting_restated_type_on_a_redefinition_is_w069() {
        let w = messages(&redef_model("{name: capacity, typedBy: ISQ::MassValue, value: 100}"), "W069");
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("'P::Cell::capacity'") && w[0].contains("'ScalarValues::Real'") && w[0].contains("'ISQ::MassValue'"), "{w:?}");
        // The same through an explicit `redefines:` of the same name.
        assert_eq!(messages(&redef_model("{name: capacity, redefines: capacity, typedBy: ScalarValues::String}"), "W069").len(), 1);
        // A deprecated `type: <Type>` is still read as the typing.
        assert_eq!(messages(&redef_model("{name: capacity, type: ScalarValues::Boolean}"), "W069").len(), 1);
    }

    #[test]
    fn compatible_or_absent_restated_type_and_new_names_are_clean() {
        for entry in [
            "{name: capacity, value: 100, unit: Ah}",
            "{name: capacity, typedBy: ScalarValues::Real, value: 100}",
            "{name: capacity, typedBy: ScalarValues::Integer, value: 100}",
            "{name: capacity, redefines: capacity, value: 100}",
            "{name: capacity, type: Attribute, value: 100}",
        ] {
            let els = redef_model(entry);
            assert!(messages(&els, "W069").is_empty(), "{entry}: {:?}", messages(&els, "W069"));
        }
        // `chemistry` redefines nothing, and `OkPack.cell` narrows and specializes Cell.
        assert!(messages(&redef_model("{name: capacity, value: 1}"), "W069").is_empty());
    }

    #[test]
    fn implicit_redefinition_widening_is_w068() {
        let w = messages(&redef_model("{name: capacity, value: 1}"), "W068");
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("inline feature 'cell'") && w[0].contains("'P::Pack::cell'") && w[0].contains("'2..4'"), "{w:?}");
    }

    // TC-TRS-FMT-005 (REQ-TRS-FMT-005)
    #[test]
    fn type_naming_a_type_in_an_entry_is_w066() {
        let els = vec![elem(
            "P::B",
            "type: PartDef\nname: B\nfeatures:\n  - {name: p, type: Port, typedBy: X}\n  - {name: m, type: ISQ::MassValue}",
        )];
        let w = messages(&els, "W066");
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("'m'") && w[0].contains("`typedBy: ISQ::MassValue`"), "{w:?}");
    }
}
