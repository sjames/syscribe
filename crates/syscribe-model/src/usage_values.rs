//! A usage checked against its definition (GH #599, `ADR-SYS-USAGE-001`): part A, rules 1–5
//! (`REQ-TRS-USAGE-002`..`-006`), and part B, rules 6 and 8 (`REQ-TRS-USAGE-007`, `-009`).
//!
//! Every value is checked against its feature's *effective type*: the feature's own `typedBy:` (or the
//! legacy `type:` naming a definition), resolved from the declaring scope like `E111`; else the
//! effective type of the feature it redefines — explicitly or by name, [`crate::redefinition`] — else
//! that of the feature it subsets. This covers `features:` entries at every nesting depth and usage
//! elements (whatever their origin), and gives:
//!
//! - `E682` — a value outside the effective type's `range:`/`pattern:`, or those written on the entry
//!   itself or on the entry it redefines (an entry's `range:`/`pattern:` narrows its type in place, except
//!   on a `MetadataDef`, `FeatureDef` or `FeatureModel`); a list is checked member by member;
//! - `E680`/`E683` — an entry's `range:`/`pattern:` is malformed, or does not narrow its type's or the
//!   redefined entry's;
//! - `E684` — a value of an enumeration-typed feature that is no literal of that enumeration;
//! - `E685` — a reference value that names nothing: a reference is a qualified name, an id or a feature of an
//!   enclosing namespace, optionally followed by a feature chain into inline features (`Pkg::Part.feature`),
//!   never a display name;
//! - `W684` — a reference to an element of another type, and a usage whose type does not specialise the
//!   type of a feature it `subsets:`;
//! - `E686` — a number of values outside the feature's effective multiplicity (own, else inherited, else
//!   the SysML v2 §7.6.3 default `1..1` for an attribute, item, part or port owned by a definition or usage).
//!
//! Part B adds:
//!
//! - `E688` — a feature that redefines a variation usage (an `isVariation: true` usage element, or a `features:`
//!   entry with `isVariation: true`, whose nested entries are its variants) and chooses something that is none of
//!   its variants, by `typedBy:`, `subsets:` or `value:`; a value naming a variant is not a reference to check;
//! - `W685` — a usage marked `isComplete: true` (or beneath a package marked so) that gives no value for a
//!   mandatory attribute it inherits.
//!
//! `E687` and the other variation-membership rules are in [`crate::structure_checks`].
//!
//! A value bound to a feature parameter (`{{Feature.param}}`) is checked per Configuration, where it is substituted:
//! `placeholders::bound_value_findings` substitutes each stored Configuration's value and runs [`check_bound`], whose
//! `E682`/`E684` messages then name the placeholder and the Configurations (GH #625); `projection::validate_projected`
//! the lens's value for the other codes. When the redefined feature is a gated
//! alternative group (GH #601) whose alternatives disagree, the inherited fact is unknown in the base model
//! and is checked per Configuration, where only one alternative remains. When the type or redefined feature
//! does not resolve nothing is checked: `E111`/`E113`/`E512` report the reference.
//!
//! The effective facts of a redefined or subsetted feature are computed once per `(owner, feature name)` and
//! cached for the pass.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use serde_yaml::{Mapping, Value as Y};

use crate::data_types::{self, Effective, Interval};
use crate::element::{ElementType as T, RawElement};
use crate::redefinition::{self, FeatureDecl};
use crate::resolver::{is_stable_id, Resolver};

/// `(is_error, code, file, message)`.
pub type Finding = data_types::Finding;

/// A fact about a feature: not stated anywhere along its chain, known, or unknown (an unresolved
/// redefinition, or gated alternatives that disagree).
#[derive(Clone, Debug, PartialEq)]
enum Inh<X> {
    Absent,
    Known(X),
    Unknown,
}

impl<X: Clone + PartialEq> Inh<X> {
    fn over(self, base: &Inh<X>) -> Inh<X> {
        match self {
            Inh::Absent => base.clone(),
            s => s,
        }
    }

    fn merge(&self, o: &Inh<X>) -> Inh<X> {
        if self == o {
            self.clone()
        } else {
            Inh::Unknown
        }
    }

    fn known(&self) -> Option<&X> {
        match self {
            Inh::Known(x) => Some(x),
            _ => None,
        }
    }
}

/// A type reference as written, with the scope it resolves from and the feature that states it.
#[derive(Clone, Debug, PartialEq)]
struct TypeRef {
    reference: String,
    scope: String,
    /// The feature that states it (`Owner::feat` or `Owner::outer.inner`).
    from: String,
    /// The resolved qualified name, else the reference (identity for comparing alternatives).
    key: String,
}

/// The effective facts of a feature declaration.
#[derive(Clone, Debug)]
struct Info {
    ty: Inh<TypeRef>,
    mult: Inh<(String, String)>,
    is_ref: Inh<bool>,
    range: Inh<(Interval, String, String)>,
    pattern: Inh<(String, String)>,
    unit: Inh<String>,
}

impl Info {
    fn absent() -> Info {
        Info { ty: Inh::Absent, mult: Inh::Absent, is_ref: Inh::Absent, range: Inh::Absent, pattern: Inh::Absent, unit: Inh::Absent }
    }

    fn unknown() -> Info {
        Info { ty: Inh::Unknown, mult: Inh::Unknown, is_ref: Inh::Unknown, range: Inh::Unknown, pattern: Inh::Unknown, unit: Inh::Unknown }
    }

    fn over(self, base: &Info) -> Info {
        Info {
            ty: self.ty.over(&base.ty),
            mult: self.mult.over(&base.mult),
            is_ref: self.is_ref.over(&base.is_ref),
            range: self.range.over(&base.range),
            pattern: self.pattern.over(&base.pattern),
            unit: self.unit.over(&base.unit),
        }
    }

    fn merge(&self, o: &Info) -> Info {
        Info {
            ty: self.ty.merge(&o.ty),
            mult: self.mult.merge(&o.mult),
            is_ref: self.is_ref.merge(&o.is_ref),
            range: self.range.merge(&o.range),
            pattern: self.pattern.merge(&o.pattern),
            unit: self.unit.merge(&o.unit),
        }
    }

    fn is_reference(&self) -> bool {
        self.is_ref.known() == Some(&true)
    }
}

/// A feature declaration being checked or looked up.
#[derive(Clone, Copy)]
enum Decl<'a> {
    /// A usage element.
    Element(&'a RawElement),
    /// A `features:` entry of `owner`. `nested` is `None` at the top level; for a nested entry it holds the
    /// resolved type of the entry it is nested in, whose features it redefines by name.
    Entry { owner: &'a RawElement, entry: &'a Mapping, nested: Option<Option<&'a RawElement>> },
}

impl<'a> Decl<'a> {
    fn from_feature(fd: FeatureDecl<'a>) -> Decl<'a> {
        match fd {
            FeatureDecl::Element(e) => Decl::Element(e),
            FeatureDecl::Inline { owner, entry } => Decl::Entry { owner, entry, nested: None },
        }
    }

    /// The qualified name the declaration's own references resolve from.
    fn scope(&self) -> &'a str {
        match self {
            Decl::Element(e) => &e.qualified_name,
            Decl::Entry { owner, .. } => &owner.qualified_name,
        }
    }

    /// `Owner::feat`, how a finding names the feature a fact comes from (only a top-level entry or a usage
    /// element is ever redefined or subsetted).
    fn label(&self) -> String {
        match self {
            Decl::Element(e) => e.qualified_name.clone(),
            Decl::Entry { owner, entry, .. } => format!("{}::{}", owner.qualified_name, str_of(entry, "name").unwrap_or("?")),
        }
    }
}

fn str_of<'m>(m: &'m Mapping, k: &str) -> Option<&'m str> {
    m.get(k).and_then(Y::as_str)
}

fn strings(v: &Y) -> Vec<&str> {
    match v {
        Y::String(s) => vec![s.as_str()],
        Y::Sequence(q) => q.iter().filter_map(Y::as_str).collect(),
        _ => vec![],
    }
}

fn is_usage(t: &T) -> bool {
    matches!(
        t,
        T::Part
            | T::Item
            | T::Attribute
            | T::Port
            | T::Connection
            | T::Interface
            | T::Action
            | T::Constraint
            | T::Requirement
            | T::Calculation
            | T::State
            | T::Flow
            | T::UseCase
            | T::View
            | T::Metadata
            | T::Allocation
            | T::ExhibitState
            | T::Concern
            | T::Case
            | T::AnalysisCase
            | T::VerificationCase
            | T::Occurrence
            | T::EventOccurrence
            | T::Individual
            | T::Succession
            | T::BindingConnector
            | T::Enumeration
            | T::Rendering
    )
}

fn is_definition(t: &T) -> bool {
    t.name().ends_with("Def")
}

/// A definition whose values are things, not data: a value of a feature it types is a reference.
fn is_structure_def(t: &T) -> bool {
    matches!(
        t,
        T::PartDef
            | T::ItemDef
            | T::PortDef
            | T::OccurrenceDef
            | T::EventOccurrenceDef
            | T::IndividualDef
            | T::ConnectionDef
            | T::InterfaceDef
            | T::AllocationDef
            | T::FlowDef
            | T::ActionDef
            | T::StateDef
            | T::UseCaseDef
            | T::CaseDef
            | T::AnalysisCaseDef
            | T::VerificationCaseDef
            | T::RequirementDef
            | T::ConcernDef
            | T::ViewDef
            | T::ViewpointDef
            | T::RenderingDef
            | T::PlantDef
    )
}

/// Owners whose `features:` entries declare something else with `range:`/`pattern:` (stereotype attributes,
/// feature parameters) and keep that meaning.
fn range_exempt(owner: &RawElement) -> bool {
    matches!(owner.frontmatter.element_type, Some(T::MetadataDef | T::FeatureDef | T::FeatureModel))
}

/// A whole `{{…}}` template (a feature-parameter placeholder or a value reference): checked per product only.
fn is_template(v: &Y) -> bool {
    v.as_str().is_some_and(|s| {
        let s = s.trim();
        (s.starts_with("{{") && s.ends_with("}}")) || crate::placeholders::parse_whole(s).is_some()
    })
}

/// A library type whose one value is a collection (`[1, 2, 3]` is one vector, not three values).
fn is_collection_type(r: &str) -> bool {
    let r = r.trim();
    r.starts_with("Collections::") || r.starts_with("VectorValues::") || r.contains("Vector") || r.contains("Array") || r.contains("Matrix")
}

struct Ctx<'a, 'r> {
    elements: &'a [RawElement],
    resolver: &'r Resolver,
    cache: RefCell<HashMap<String, Info>>,
    visiting: RefCell<HashSet<String>>,
    out: Vec<Finding>,
    /// The owned elements of each qualified name, built on first use (part B).
    children: RefCell<Option<HashMap<String, Vec<&'a RawElement>>>>,
    /// The names of the variation usages and inline variation entries (part B): only a feature of one of these
    /// names (or redefining one) can redefine a variation.
    variation_names: HashSet<String>,
    /// Values substituted for a feature-parameter placeholder (GH #625), by address: the placeholder as written.
    /// A finding about one names the placeholder and the value, with [`crate::placeholders::IN_CONFIGS`] where the
    /// Configurations go.
    notes: HashMap<usize, String>,
}

/// What a declaration redefines or subsets.
enum Parent<'a> {
    None,
    Found(FeatureDecl<'a>),
    Unknown,
}

impl<'a, 'r> Ctx<'a, 'r> {
    fn scoped(&self, from: &str, r: &str) -> Option<&'a RawElement> {
        self.resolver.resolve_scoped_ref(self.elements, from, r.trim())
    }

    /// A qualified name (relative to `from`, walking outward) or an id; never a display name.
    fn strict(&self, from: &str, r: &str) -> Option<&'a RawElement> {
        let r = r.trim();
        if r.is_empty() {
            return None;
        }
        if is_stable_id(r) {
            return self.resolver.get_by_id(self.elements, r);
        }
        let mut scope = from;
        loop {
            let candidate = if scope.is_empty() { r.to_string() } else { format!("{scope}::{r}") };
            if let Some(e) = self.resolver.get(self.elements, &candidate) {
                return Some(e);
            }
            if scope.is_empty() {
                return None;
            }
            scope = scope.rfind("::").map_or("", |i| &scope[..i]);
        }
    }

    fn found(&self, fd: Option<FeatureDecl<'a>>) -> Parent<'a> {
        match fd {
            // A definition (or package) named in `subsets:`/`redefines:` is no feature to inherit from.
            Some(FeatureDecl::Element(e)) if !e.frontmatter.element_type.as_ref().is_some_and(is_usage) => Parent::Unknown,
            Some(fd) => Parent::Found(fd),
            None => Parent::Unknown,
        }
    }

    fn redefined_by_ref(&self, scope: &'a RawElement, include_self: bool, r: &str) -> Option<FeatureDecl<'a>> {
        redefinition::redefined_by_ref(self.elements, self.resolver, scope, include_self, r)
    }

    fn find_member(&self, owner: &'a RawElement, name: &str, include_self: bool) -> Option<FeatureDecl<'a>> {
        redefinition::find_member(self.elements, self.resolver, owner, name, include_self, &mut HashSet::new())
    }

    /// The feature `d` redefines (explicitly or by name), else the first one it subsets.
    fn parent(&self, d: Decl<'a>) -> Parent<'a> {
        // `(context, include context's own features, redefines, subsets, name)`
        let (ctx, include_self, redefines, subsets, name): (Option<&'a RawElement>, bool, Option<&'a Y>, Vec<&'a str>, Option<&'a str>) = match d {
            Decl::Element(e) => {
                let fm = &e.frontmatter;
                let (owner, name) = match e.qualified_name.rsplit_once("::") {
                    Some((o, n)) => (self.resolver.get(self.elements, o), Some(n)),
                    None => (None, None),
                };
                (owner, false, fm.redefines.as_ref(), fm.subsets.iter().flatten().map(String::as_str).collect(), name)
            }
            Decl::Entry { owner, entry, nested, .. } => {
                let subsets = entry.get("subsets").map(strings).unwrap_or_default();
                match nested {
                    None => (Some(owner), false, entry.get("redefines"), subsets, str_of(entry, "name")),
                    Some(t) => (t, true, entry.get("redefines"), subsets, str_of(entry, "name")),
                }
            }
        };
        if let Some(rv) = redefines {
            let Some(r) = strings(rv).into_iter().next() else { return Parent::Unknown };
            return match ctx {
                Some(c) => self.found(self.redefined_by_ref(c, include_self, r)),
                None => Parent::Unknown,
            };
        }
        if let (Some(c), Some(n)) = (ctx, name) {
            if let Some(fd) = self.find_member(c, n, include_self) {
                return self.found(Some(fd));
            }
        }
        if subsets.is_empty() {
            return Parent::None;
        }
        let Some(c) = ctx else { return Parent::Unknown };
        for s in subsets {
            if let Some(fd) = self.redefined_by_ref(c, include_self, s) {
                return self.found(Some(fd));
            }
        }
        Parent::Unknown
    }

    fn type_ref(&self, reference: &str, scope: &str, from: String) -> TypeRef {
        let key = self.scoped(scope, reference).map(|e| e.qualified_name.clone()).unwrap_or_else(|| reference.trim().to_string());
        TypeRef { reference: reference.trim().to_string(), scope: scope.to_string(), from, key }
    }

    /// What the declaration states itself.
    fn own(&self, d: Decl<'a>) -> Info {
        let mut i = Info::absent();
        match d {
            Decl::Element(e) => {
                let fm = &e.frontmatter;
                if let Some(t) = fm.typed_by.as_ref().and_then(|v| strings(v).into_iter().next()) {
                    i.ty = Inh::Known(self.type_ref(t, &e.qualified_name, e.qualified_name.clone()));
                }
                if let Some(m) = &fm.multiplicity {
                    i.mult = Inh::Known((m.clone(), e.qualified_name.clone()));
                }
                if let Some(r) = fm.is_reference {
                    i.is_ref = Inh::Known(r);
                }
                if let Some(u) = &fm.unit {
                    i.unit = Inh::Known(u.clone());
                }
            }
            Decl::Entry { owner, entry, .. } => {
                let label = d.label();
                if let Some(t) = redefinition::stated_type_of_entry(entry) {
                    i.ty = Inh::Known(self.type_ref(t, &owner.qualified_name, label.clone()));
                }
                if let Some(m) = str_of(entry, "multiplicity") {
                    i.mult = Inh::Known((m.to_string(), label.clone()));
                }
                if let Some(r) = entry.get("isReference").and_then(Y::as_bool) {
                    i.is_ref = Inh::Known(r);
                }
                if let Some(u) = str_of(entry, "unit") {
                    i.unit = Inh::Known(u.to_string());
                }
                if !range_exempt(owner) {
                    if let Some(raw) = str_of(entry, "range") {
                        if let Some(iv) = Interval::parse(raw) {
                            i.range = Inh::Known((iv, label.clone(), raw.to_string()));
                        }
                    }
                    if let Some(p) = str_of(entry, "pattern").filter(|p| regex::Regex::new(p).is_ok()) {
                        i.pattern = Inh::Known((p.to_string(), label));
                    }
                }
            }
        }
        i
    }

    /// The SysML v2 §7.6.3 default: `1..1` for an attribute, item, part or port usage owned by a definition
    /// or usage with no redefinition or subsetting; otherwise no bound to check.
    fn default_mult(&self, d: Decl<'a>) -> Inh<(String, String)> {
        let (kind, owner_ok) = match d {
            Decl::Element(e) => {
                let owner = e.qualified_name.rsplit_once("::").and_then(|(o, _)| self.resolver.get(self.elements, o));
                (e.frontmatter.element_type.clone(), owner.and_then(|o| o.frontmatter.element_type.as_ref()).is_some_and(|t| is_usage(t) || is_definition(t)))
            }
            Decl::Entry { owner, entry, nested, .. } => {
                let kind = str_of(entry, "type")
                    .filter(|t| crate::feature_keys::is_usage_kind(t))
                    .and_then(|t| serde_yaml::from_str::<T>(t).ok())
                    .unwrap_or(T::Attribute);
                let owner_ok = nested.is_some() || owner.frontmatter.element_type.as_ref().is_some_and(|t| is_usage(t) || is_definition(t));
                (Some(kind), owner_ok)
            }
        };
        if owner_ok && matches!(kind, Some(T::Attribute | T::Item | T::Part | T::Port)) {
            Inh::Known(("1".into(), String::new()))
        } else {
            Inh::Absent
        }
    }

    /// The effective facts of a declaration: its own over those of what it redefines or subsets.
    fn info(&self, d: Decl<'a>) -> Info {
        let base = match self.parent(d) {
            Parent::None => {
                let mut b = Info::absent();
                b.mult = self.default_mult(d);
                b
            }
            Parent::Unknown => Info::unknown(),
            Parent::Found(fd) => self.feature_info(fd),
        };
        self.own(d).over(&base)
    }

    /// The effective facts of a redefined or subsetted feature, cached per `(owner, name)`. A gated
    /// alternative group (same-name entries of one list) gives a fact only where every alternative agrees.
    fn feature_info(&self, fd: FeatureDecl<'a>) -> Info {
        let key = fd.qualified_name();
        if let Some(i) = self.cache.borrow().get(&key) {
            return i.clone();
        }
        if !self.visiting.borrow_mut().insert(key.clone()) {
            return Info::unknown();
        }
        let info = match fd {
            FeatureDecl::Element(e) => self.info(Decl::Element(e)),
            FeatureDecl::Inline { owner, entry } => {
                let name = str_of(entry, "name");
                let group: Vec<&'a Mapping> = owner
                    .frontmatter
                    .features
                    .iter()
                    .flatten()
                    .filter_map(Y::as_mapping)
                    .filter(|m| name.is_some() && str_of(m, "name") == name)
                    .collect();
                let mut acc: Option<Info> = None;
                for m in if group.is_empty() { vec![entry] } else { group } {
                    let i = self.info(Decl::Entry { owner, entry: m, nested: None });
                    acc = Some(match acc {
                        None => i,
                        Some(a) => a.merge(&i),
                    });
                }
                acc.unwrap_or_else(Info::unknown)
            }
        };
        self.visiting.borrow_mut().remove(&key);
        self.cache.borrow_mut().insert(key, info.clone());
        info
    }

    /// A reference value's target: a qualified name or id, then a feature chain (`::` or `.` separated).
    fn resolve_reference(&self, from: &str, text: &str) -> Option<Target<'a>> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        if is_stable_id(t) {
            return self.resolver.get_by_id(self.elements, t).map(Target::Elem);
        }
        let mut dotted = t.split('.');
        let head = dotted.next()?;
        let rest: Vec<&str> = dotted.collect();
        let segs: Vec<&str> = head.split("::").collect();
        for k in (1..=segs.len()).rev() {
            if let Some(e) = self.strict(from, &segs[..k].join("::")) {
                let chain: Vec<&str> = segs[k..].iter().chain(rest.iter()).copied().collect();
                return self.walk_chain(Target::Elem(e), &chain);
            }
        }
        // A feature of an enclosing namespace, owned or inherited (`slotA` inside `Board`), nearest first.
        let mut scope = from;
        while !scope.is_empty() {
            if let Some(s) = self.resolver.get(self.elements, scope) {
                if let Some(fd) = self.find_member(s, segs[0], true) {
                    let chain: Vec<&str> = segs[1..].iter().chain(rest.iter()).copied().collect();
                    return self.walk_chain(Target::Feat(Decl::from_feature(fd)), &chain);
                }
            }
            scope = scope.rfind("::").map_or("", |i| &scope[..i]);
        }
        None
    }

    fn type_element(&self, d: Decl<'a>) -> Option<&'a RawElement> {
        let i = self.info(d);
        let t = i.ty.known()?;
        self.scoped(&t.scope, &t.reference)
    }

    fn walk_chain(&self, start: Target<'a>, chain: &[&str]) -> Option<Target<'a>> {
        let mut cur = start;
        for seg in chain {
            let seg = seg.trim();
            if seg.is_empty() {
                return None;
            }
            cur = match cur {
                Target::Elem(e) => Target::Feat(Decl::from_feature(self.find_member(e, seg, true)?)),
                Target::Feat(d) => {
                    let nested = match d {
                        Decl::Entry { owner, entry, .. } => entry
                            .get("features")
                            .and_then(Y::as_sequence)
                            .into_iter()
                            .flatten()
                            .filter_map(Y::as_mapping)
                            .find(|m| str_of(m, "name") == Some(seg))
                            .map(|m| Decl::Entry { owner, entry: m, nested: Some(self.type_element(d)) }),
                        Decl::Element(e) => self.find_member(e, seg, true).map(Decl::from_feature),
                    };
                    match nested {
                        Some(n) => Target::Feat(n),
                        None => Target::Feat(Decl::from_feature(self.find_member(self.type_element(d)?, seg, true)?)),
                    }
                }
            };
        }
        Some(cur)
    }

    /// The type of a reference target, as `(reference, scope)`: a definition is its own type, a usage or
    /// feature has its effective type.
    fn target_type(&self, t: Target<'a>) -> Option<(String, String)> {
        match t {
            Target::Elem(e) => {
                let ty = e.frontmatter.element_type.as_ref()?;
                if is_definition(ty) {
                    Some((e.qualified_name.clone(), String::new()))
                } else if is_usage(ty) {
                    self.info(Decl::Element(e)).ty.known().map(|t| (t.reference.clone(), t.scope.clone()))
                } else {
                    None
                }
            }
            Target::Feat(d) => self.info(d).ty.known().map(|t| (t.reference.clone(), t.scope.clone())),
        }
    }
}

#[derive(Clone, Copy)]
enum Target<'a> {
    Elem(&'a RawElement),
    Feat(Decl<'a>),
}

/// What an entry's own range/pattern must narrow: `(range, declared by)`, `(pattern, declared by)`.
type Narrowing = (Option<(Interval, String)>, Option<(String, String)>);

/// How a finding names the feature: `feature 'x' of 'Owner'`.
struct Subject<'s> {
    file: &'s str,
    name: String,
    owner: &'s str,
}

impl Subject<'_> {
    fn text(&self) -> String {
        format!("feature '{}' of '{}'", self.name, self.owner)
    }
}

fn literals(en: &RawElement) -> Vec<String> {
    en.frontmatter
        .values
        .iter()
        .flatten()
        .filter_map(|v| match v {
            Y::Mapping(m) => str_of(m, "name").map(str::to_string),
            Y::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

fn closest_first(word: &str, lits: &[String]) -> String {
    let mut l: Vec<(usize, usize, &String)> = lits.iter().enumerate().map(|(i, s)| (crate::hints::edit_distance(word, s), i, s)).collect();
    l.sort();
    l.into_iter().map(|(_, _, s)| s.as_str()).collect::<Vec<_>>().join(", ")
}

impl<'a> Ctx<'a, '_> {
    /// Every check of one declaration's value (and its entry `range:`/`pattern:` and `subsets:`).
    fn check_decl(&mut self, d: Decl<'a>, value: Option<&'a Y>, subj: &Subject<'_>, choice: bool) {
        let own = self.own(d);
        let info = self.info(d);
        let ty_el = info.ty.known().and_then(|t| self.scoped(&t.scope, &t.reference));
        if let Decl::Entry { owner, entry, .. } = d {
            if !range_exempt(owner) {
                self.check_entry_constraints(d, owner, entry, ty_el, subj);
            }
        }
        self.check_subsets(d, subj);
        let Some(value) = value.filter(|v| !v.is_null()) else { return };
        if is_template(value) {
            return;
        }
        let members: Vec<&Y> = match value {
            Y::Sequence(q) => q.iter().collect(),
            v => vec![v],
        };
        let from = info.ty.known().filter(|_| own.ty.known().is_none()).map(|t| t.from.clone());
        let via = from.as_deref().map(|f| format!(" (its type is that of '{f}')")).unwrap_or_default();

        // E686 — the number of values.
        if !members.iter().any(|m| is_template(m)) && !info.ty.known().is_some_and(|t| is_collection_type(&t.reference)) {
            if let Some((m, mfrom)) = info.mult.known() {
                if let Some((lo, hi)) = crate::structure_checks::parse_multiplicity(m) {
                    let n = members.len() as u64;
                    if n < lo || hi.is_some_and(|h| n > h) {
                        let whence = if mfrom.is_empty() {
                            " (the SysML v2 default for an attribute, item, part or port owned by a definition or usage)".to_string()
                        } else if own.mult.known().is_none() {
                            format!(" (from '{mfrom}')")
                        } else {
                            String::new()
                        };
                        let plural = if n == 1 { "value" } else { "values" };
                        self.out.push((true, "E686", subj.file.to_string(), format!("{} is given {n} {plural}, outside its multiplicity '{m}'{whence}", subj.text())));
                    }
                }
            }
        }

        let n = members.len();
        for (i, m) in members.iter().enumerate() {
            if is_template(m) {
                continue;
            }
            let shown = match m {
                Y::String(s) => s.clone(),
                other => data_types::text_of(other),
            };
            let pos = if n > 1 { format!(" (value {} of {n})", i + 1) } else { String::new() };
            let ty_kind = ty_el.and_then(|t| t.frontmatter.element_type.clone());
            if info.is_reference() || ty_kind.as_ref().is_some_and(is_structure_def) {
                // A value choosing a variant of a redefined variation is checked as a choice (E688).
                if choice {
                    continue;
                }
                if let Y::String(s) = m {
                    self.check_reference(d, s, &info, subj, &pos);
                }
                continue;
            }
            if let (Some(T::EnumerationDef), Some(en)) = (ty_kind.as_ref(), ty_el) {
                self.check_enum(d, m, &shown, en, subj, &pos, &via);
                continue;
            }
            // E682 — the type's constraints, then the entry's own.
            let mut why = None;
            if let Some(def) = ty_el.filter(|t| t.frontmatter.element_type == Some(T::AttributeDef)) {
                why = data_types::violation(m, &data_types::effective(def, self.elements, self.resolver)).map(|w| format!("{w}{via}"));
            }
            if why.is_none() {
                let eff = Effective { range: info.range.known().map(|(iv, f, raw)| (*iv, f.clone(), raw.clone())), pattern: info.pattern.known().cloned(), unit: info.unit.known().cloned() };
                if eff.range.is_some() || eff.pattern.is_some() {
                    why = data_types::violation(m, &eff);
                }
            }
            if let Some(w) = why {
                let bound = if matches!(m, Y::Sequence(_) | Y::Mapping(_)) { "a collection".to_string() } else { data_types::text_of(m) };
                let msg = match self.noted(m, &bound, &pos) {
                    Some(head) => format!("{} {head}, {}", subj.text(), continued(&w)),
                    None => format!("{} is bound to {bound}{pos}, which {w}", subj.text()),
                };
                self.out.push((true, "E682", subj.file.to_string(), msg));
            }
        }
    }

    /// For a value substituted for a placeholder (GH #625): `is bound to {{F.p}}{pos}, which is <shown> in <IN_CONFIGS>`.
    fn noted(&self, m: &Y, shown: &str, pos: &str) -> Option<String> {
        let ph = self.notes.get(&(m as *const Y as usize))?;
        Some(format!("is bound to {ph}{pos}, which is {shown} in {}", crate::placeholders::IN_CONFIGS))
    }

    /// `is bound to 'x'{pos}, which is` — or, for a substituted value, `is bound to {{F.p}}{pos}, which is 'x' in …,`.
    fn not_literal_head(&self, m: &Y, shown: &str, pos: &str) -> String {
        match self.noted(m, &format!("'{shown}'"), pos) {
            Some(h) => format!("{h},"),
            None => format!("is bound to '{shown}'{pos}, which is"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_enum(&mut self, d: Decl<'a>, m: &Y, shown: &str, en: &'a RawElement, subj: &Subject<'_>, pos: &str, via: &str) {
        let lits = literals(en);
        let enq = &en.qualified_name;
        if let Some((prefix, lit)) = shown.trim().rsplit_once("::").filter(|_| m.is_string()) {
            match self.scoped(d.scope(), prefix) {
                // E124's: the literal is missing from the enumeration it names.
                Some(x) if x.qualified_name == *enq => {}
                Some(x) if x.frontmatter.element_type == Some(T::EnumerationDef) => {
                    let head = self.noted(m, &format!("'{shown}'"), pos).unwrap_or_else(|| format!("is bound to '{shown}'{pos}"));
                    self.out.push((
                        true,
                        "E684",
                        subj.file.to_string(),
                        format!(
                            "{} {head}, a literal of the enumeration '{}', but its type is the enumeration '{enq}'{via}; use one of: {}",
                            subj.text(),
                            x.qualified_name,
                            closest_first(lit, &lits)
                        ),
                    ))
                }
                _ => {
                    let head = self.not_literal_head(m, shown, pos);
                    self.out.push((
                        true,
                        "E684",
                        subj.file.to_string(),
                        format!("{} {head} not a literal of its enumeration '{enq}'{via}; use one of: {}", subj.text(), closest_first(lit, &lits)),
                    ))
                }
            }
            return;
        }
        if !lits.iter().any(|l| l == shown.trim()) {
            let head = self.not_literal_head(m, shown, pos);
            self.out.push((
                true,
                "E684",
                subj.file.to_string(),
                format!("{} {head} not a literal of its enumeration '{enq}'{via}; its literals, closest first: {}", subj.text(), closest_first(shown.trim(), &lits)),
            ));
        }
    }

    fn check_reference(&mut self, d: Decl<'a>, text: &str, info: &Info, subj: &Subject<'_>, pos: &str) {
        let Some(target) = self.resolve_reference(d.scope(), text) else {
            self.out.push((
                true,
                "E685",
                subj.file.to_string(),
                format!(
                    "{} refers to '{text}'{pos}, which names no element; a reference value is a qualified name or id, optionally followed by a feature chain (`Pkg::Part.feature`)",
                    subj.text()
                ),
            ));
            return;
        };
        let Some(t) = info.ty.known() else { return };
        let Some((tref, tscope)) = self.target_type(target) else { return };
        if redefinition::specializes(self.elements, self.resolver, &tscope, &tref, &t.scope, &t.reference) == Some(false) {
            self.out.push((
                false,
                "W684",
                subj.file.to_string(),
                format!("{} refers to '{text}'{pos}, typed '{tref}', which is neither its type '{}' nor a specialization of it", subj.text(), t.reference),
            ));
        }
    }

    /// W684 — a usage whose own type does not specialise the type of a feature it subsets.
    fn check_subsets(&mut self, d: Decl<'a>, subj: &Subject<'_>) {
        let (stated, scope, subsets, ctx, include_self): (Option<&str>, &str, Vec<&str>, Option<&'a RawElement>, bool) = match d {
            Decl::Element(e) => (
                e.frontmatter.typed_by.as_ref().and_then(|v| strings(v).into_iter().next()),
                &e.qualified_name,
                e.frontmatter.subsets.iter().flatten().map(String::as_str).collect(),
                e.qualified_name.rsplit_once("::").and_then(|(o, _)| self.resolver.get(self.elements, o)),
                false,
            ),
            Decl::Entry { owner, entry, nested, .. } => (
                redefinition::stated_type_of_entry(entry),
                &owner.qualified_name,
                entry.get("subsets").map(strings).unwrap_or_default(),
                nested.unwrap_or(Some(owner)),
                nested.is_some(),
            ),
        };
        let (Some(stated), Some(ctx)) = (stated, ctx) else { return };
        for s in subsets {
            let Parent::Found(fd) = self.found(self.redefined_by_ref(ctx, include_self, s)) else { continue };
            let base = self.feature_info(fd);
            let Some(bt) = base.ty.known() else { continue };
            if redefinition::specializes(self.elements, self.resolver, scope, stated, &bt.scope, &bt.reference) == Some(false) {
                let what = match d {
                    Decl::Element(e) => format!("usage '{}'", e.qualified_name),
                    Decl::Entry { .. } => format!("inline feature '{}'", subj.name),
                };
                self.out.push((
                    false,
                    "W684",
                    subj.file.to_string(),
                    format!(
                        "{what} subsets '{}', typed '{}', but is typed '{stated}', which is neither that type nor a specialization of it",
                        fd.qualified_name(),
                        bt.reference
                    ),
                ));
            }
        }
    }

    /// E680/E683 for an entry's own `range:`/`pattern:` (REQ-TRS-USAGE-006).
    fn check_entry_constraints(&mut self, d: Decl<'a>, owner: &'a RawElement, entry: &'a Mapping, ty_el: Option<&'a RawElement>, subj: &Subject<'_>) {
        let (rv, pv) = (entry.get("range"), entry.get("pattern"));
        if rv.is_none() && pv.is_none() {
            return;
        }
        let name = &subj.name;
        let q = &owner.qualified_name;
        let file = subj.file.to_string();
        let own_range = match rv {
            Some(Y::String(raw)) => match Interval::parse(raw) {
                Some(i) => Some(i),
                None => {
                    self.out.push((true, "E680", file.clone(), format!("{q}: range '{raw}' of inline feature '{name}' is not an interval (use `lo..hi`, `[lo, hi]`, `(lo, hi)`, `[lo, hi)` or `(lo, hi]` with lo <= hi)")));
                    None
                }
            },
            Some(_) => {
                self.out.push((true, "E680", file.clone(), format!("{q}: range of inline feature '{name}' must be text such as `0..250`")));
                None
            }
            None => None,
        };
        let own_pattern = match pv {
            Some(Y::String(p)) => match regex::Regex::new(p) {
                Ok(_) => Some(p.as_str()),
                Err(e) => {
                    self.out.push((true, "E680", file.clone(), format!("{q}: pattern '{p}' of inline feature '{name}' is not a valid regular expression: {e}")));
                    None
                }
            },
            Some(_) => {
                self.out.push((true, "E680", file.clone(), format!("{q}: pattern of inline feature '{name}' must be text holding a regular expression")));
                None
            }
            None => None,
        };
        // What it narrows: the type's constraints, and those of the entry it redefines.
        let mut outer: Vec<Narrowing> = Vec::new();
        if let Some(def) = ty_el.filter(|t| t.frontmatter.element_type == Some(T::AttributeDef)) {
            let e = data_types::effective(def, self.elements, self.resolver);
            outer.push((e.range.map(|(i, o, _)| (i, o)), e.pattern));
        }
        if let Parent::Found(fd) = self.parent(d) {
            let b = self.feature_info(fd);
            outer.push((b.range.known().map(|(i, o, _)| (*i, o.clone())), b.pattern.known().cloned()));
        }
        for (r, p) in outer {
            if let (Some(own), Some((pr, by))) = (own_range, r) {
                if !own.within(&pr) {
                    self.out.push((true, "E683", file.clone(), format!("{q}: range {} of inline feature '{name}' is not within {} of {by}", own.text(), pr.text())));
                }
            }
            if let (Some(own), Some((pp, by))) = (own_pattern, p) {
                if own != pp {
                    self.out.push((
                        true,
                        "E683",
                        file.clone(),
                        format!("{q}: pattern '{own}' of inline feature '{name}' differs from '{pp}' of {by}, and a pattern cannot be shown to narrow another"),
                    ));
                }
            }
        }
    }

    /// The entries of one `features:` list, depth first; `nested` as in [`Decl::Entry`].
    fn walk_entries(&mut self, owner: &'a RawElement, list: &'a [Y], prefix: &str, nested: Option<Option<&'a RawElement>>) {
        for (i, v) in list.iter().enumerate() {
            let Some(m) = v.as_mapping() else { continue };
            let seg = str_of(m, "name").map(str::to_string).unwrap_or_else(|| format!("#{}", i + 1));
            let path = if prefix.is_empty() { seg } else { format!("{prefix}.{seg}") };
            let d = Decl::Entry { owner, entry: m, nested };
            let value = m.get("value");
            let relevant = value.is_some_and(|v| !v.is_null()) || m.contains_key("range") || m.contains_key("pattern") || m.contains_key("subsets");
            let may_choose = self.may_choose(str_of(m, "name"), m.get("redefines"));
            if relevant || may_choose {
                let subj = Subject { file: &owner.file_path, name: path.clone(), owner: &owner.qualified_name };
                let choice = may_choose && self.check_choice(d, &subj);
                if relevant {
                    self.check_decl(d, value, &subj, choice);
                }
            }
            if let Some(Y::Sequence(sub)) = m.get("features") {
                let ctx = self.type_element(d);
                self.walk_entries(owner, sub, &path, Some(ctx));
            }
        }
    }
}

/// `w`, a reason starting `is …` or another verb, continuing `which is 150 in CONF-X, …`.
fn continued(w: &str) -> String {
    match w.strip_prefix("is ") {
        Some(rest) => rest.to_string(),
        None => format!("and {w}"),
    }
}

/// Every check of this module, parts A and B (see the module docs).
pub fn check(elements: &[RawElement], resolver: &Resolver) -> Vec<Finding> {
    run(elements, resolver, None, HashMap::new())
}

/// The checks of the elements named in `only` (W685 aside), where `notes` maps the address of each value substituted
/// for a feature-parameter placeholder to the placeholder: a finding about one names it (GH #625,
/// `placeholders::bound_value_findings`).
pub fn check_bound(elements: &[RawElement], resolver: &Resolver, only: &HashSet<String>, notes: HashMap<usize, String>) -> Vec<Finding> {
    run(elements, resolver, Some(only), notes)
}

fn run(elements: &[RawElement], resolver: &Resolver, only: Option<&HashSet<String>>, notes: HashMap<usize, String>) -> Vec<Finding> {
    let mut c = Ctx {
        elements,
        resolver,
        cache: RefCell::new(HashMap::new()),
        visiting: RefCell::new(HashSet::new()),
        out: Vec::new(),
        children: RefCell::new(None),
        variation_names: variation_names(elements),
        notes,
    };
    for e in elements {
        let fm = &e.frontmatter;
        let Some(ty) = fm.element_type.as_ref() else { continue };
        if matches!(ty, T::Configuration) || only.is_some_and(|o| !o.contains(&e.qualified_name)) {
            continue;
        }
        let relevant = fm.value.as_ref().is_some_and(|v| !v.is_null()) || fm.subsets.as_ref().is_some_and(|s| !s.is_empty());
        let may_choose = is_usage(ty) && c.may_choose(e.qualified_name.rsplit("::").next(), fm.redefines.as_ref());
        if is_usage(ty) && (relevant || may_choose) {
            let name = fm.name.clone().unwrap_or_else(|| e.qualified_name.clone());
            let subj = Subject { file: &e.file_path, name, owner: &e.qualified_name };
            let choice = may_choose && c.check_choice(Decl::Element(e), &subj);
            if relevant {
                c.check_decl(Decl::Element(e), fm.value.as_ref(), &subj, choice);
            }
        }
        if let Some(list) = fm.features.as_deref() {
            c.walk_entries(e, list, "", None);
        }
    }
    // W685 — opt-in completeness (REQ-TRS-USAGE-009): nothing to do unless some element states `isComplete:`.
    if only.is_none() && elements.iter().any(|e| e.frontmatter.is_complete.is_some()) {
        for e in elements {
            if e.frontmatter.element_type.as_ref().is_some_and(is_usage) {
                if let Some(via) = c.marked_complete(e) {
                    c.check_complete(e, via);
                }
            }
        }
    }
    c.out
}

/// The names of the variation usages (`isVariation: true` usage elements) and inline variation entries
/// (`isVariation: true` on a `features:` entry, at any depth).
fn variation_names(elements: &[RawElement]) -> HashSet<String> {
    fn walk(list: &[Y], out: &mut HashSet<String>) {
        for m in list.iter().filter_map(Y::as_mapping) {
            if m.get("isVariation").and_then(Y::as_bool) == Some(true) {
                if let Some(n) = str_of(m, "name") {
                    out.insert(n.to_string());
                }
            }
            if let Some(Y::Sequence(sub)) = m.get("features") {
                walk(sub, out);
            }
        }
    }
    let mut out = HashSet::new();
    for e in elements {
        let fm = &e.frontmatter;
        if matches!(fm.element_type, Some(T::Configuration)) {
            continue;
        }
        if fm.is_variation == Some(true) && fm.element_type.as_ref().is_some_and(is_usage) {
            if let Some(n) = e.qualified_name.rsplit("::").next() {
                out.insert(n.to_string());
            }
        }
        if let Some(list) = fm.features.as_deref() {
            walk(list, &mut out);
        }
    }
    out
}

/// A variation usage a feature redefines, with its variants (part B, `REQ-TRS-USAGE-007`).
struct Variation<'a> {
    /// `Pkg::Vehicle::engine`, or `Owner::entry` for an inline variation.
    label: String,
    /// The resolved qualified name of the variation's own type, if any: restating it chooses nothing.
    own_type: Option<String>,
    /// Variant usage elements: owned with `isVariant: true`, or naming the variation in `variantOf:`.
    elems: Vec<&'a RawElement>,
    /// Variant `features:` entries: those of a variation element, or the nested entries of an inline variation.
    entries: Vec<&'a Mapping>,
    /// The resolved qualified names of the variants' stated types.
    types: Vec<String>,
}

impl Variation<'_> {
    fn names(&self) -> Vec<String> {
        self.elems
            .iter()
            .map(|e| e.qualified_name.rsplit("::").next().unwrap_or("").to_string())
            .chain(self.entries.iter().filter_map(|m| str_of(m, "name")).map(str::to_string))
            .collect()
    }

    fn has_elem(&self, e: &RawElement) -> bool {
        self.elems.iter().any(|v| v.qualified_name == e.qualified_name)
    }

    fn has_entry(&self, m: &Mapping) -> bool {
        self.entries.iter().any(|v| std::ptr::eq(*v, m))
    }
}

fn is_attribute_entry(m: &Mapping) -> bool {
    match str_of(m, "type") {
        Some(t) if crate::feature_keys::is_usage_kind(t) => t == "Attribute",
        _ => true,
    }
}

impl<'a> Ctx<'a, '_> {
    /// The elements `q` owns.
    fn children(&self, q: &str) -> Vec<&'a RawElement> {
        let mut c = self.children.borrow_mut();
        let idx = c.get_or_insert_with(|| {
            let mut m: HashMap<String, Vec<&'a RawElement>> = HashMap::new();
            for e in self.elements {
                if let Some((p, _)) = e.qualified_name.rsplit_once("::") {
                    m.entry(p.to_string()).or_default().push(e);
                }
            }
            m
        });
        idx.get(q).cloned().unwrap_or_default()
    }

    /// Whether a feature named `name` (or redefining `redefines`) may redefine a variation: a cheap name filter.
    fn may_choose(&self, name: Option<&str>, redefines: Option<&Y>) -> bool {
        if self.variation_names.is_empty() {
            return false;
        }
        name.is_some_and(|n| self.variation_names.contains(n))
            || redefines.map(strings).unwrap_or_default().iter().any(|r| {
                let last = r.rsplit("::").next().unwrap_or(r);
                self.variation_names.contains(last.rsplit('.').next().unwrap_or(last))
            })
    }

    /// The feature `d` redefines, explicitly or by name (not one it only subsets).
    fn redefined(&self, d: Decl<'a>) -> Option<FeatureDecl<'a>> {
        let (ctx, include_self, redefines, name): (Option<&'a RawElement>, bool, Option<&'a Y>, Option<&'a str>) = match d {
            Decl::Element(e) => {
                let (owner, name) = match e.qualified_name.rsplit_once("::") {
                    Some((o, n)) => (self.resolver.get(self.elements, o), Some(n)),
                    None => (None, None),
                };
                (owner, false, e.frontmatter.redefines.as_ref(), name)
            }
            Decl::Entry { owner, entry, nested } => match nested {
                None => (Some(owner), false, entry.get("redefines"), str_of(entry, "name")),
                Some(t) => (t, true, entry.get("redefines"), str_of(entry, "name")),
            },
        };
        let c = ctx?;
        if let Some(rv) = redefines {
            let r = strings(rv).into_iter().next()?;
            return self.redefined_by_ref(c, include_self, r);
        }
        self.find_member(c, name?, include_self)
    }

    fn stated_key(&self, scope: &str, r: Option<&str>) -> Option<String> {
        r.and_then(|r| self.scoped(scope, r)).map(|e| e.qualified_name.clone())
    }

    /// The variation `fd` is, with its variants; `None` when it is no variation usage.
    fn variation_of(&self, fd: FeatureDecl<'a>) -> Option<Variation<'a>> {
        match fd {
            FeatureDecl::Element(v) if v.frontmatter.is_variation == Some(true) && v.frontmatter.element_type.as_ref().is_some_and(is_usage) => {
                let q = &v.qualified_name;
                let mut elems: Vec<&'a RawElement> = self.children(q).into_iter().filter(|c| c.frontmatter.is_variant == Some(true)).collect();
                for e in self.elements.iter().filter(|e| e.frontmatter.variant_of.is_some()) {
                    let named = e.frontmatter.variant_of.as_deref().and_then(|r| self.scoped(&e.qualified_name, r)).is_some_and(|t| t.qualified_name == *q);
                    if named && !elems.iter().any(|x| x.qualified_name == e.qualified_name) {
                        elems.push(e);
                    }
                }
                let entries: Vec<&'a Mapping> = v.frontmatter.features.iter().flatten().filter_map(Y::as_mapping).collect();
                let mut types: Vec<String> = elems
                    .iter()
                    .filter_map(|e| self.stated_key(&e.qualified_name, e.frontmatter.typed_by.as_ref().and_then(|t| strings(t).into_iter().next())))
                    .collect();
                types.extend(entries.iter().filter_map(|m| self.stated_key(q, redefinition::stated_type_of_entry(m))));
                let own_type = self.stated_key(q, v.frontmatter.typed_by.as_ref().and_then(|t| strings(t).into_iter().next()));
                Some(Variation { label: q.clone(), own_type, elems, entries, types })
            }
            FeatureDecl::Inline { owner, entry } if entry.get("isVariation").and_then(Y::as_bool) == Some(true) => {
                let q = &owner.qualified_name;
                let entries: Vec<&'a Mapping> = entry.get("features").and_then(Y::as_sequence).into_iter().flatten().filter_map(Y::as_mapping).collect();
                let types = entries.iter().filter_map(|m| self.stated_key(q, redefinition::stated_type_of_entry(m))).collect();
                let own_type = self.stated_key(q, redefinition::stated_type_of_entry(entry));
                Some(Variation { label: fd.qualified_name(), own_type, elems: Vec::new(), entries, types })
            }
            _ => None,
        }
    }

    fn names_variant(&self, var: &Variation<'a>, t: Target<'a>) -> bool {
        match t {
            Target::Elem(e) | Target::Feat(Decl::Element(e)) => var.has_elem(e),
            Target::Feat(Decl::Entry { entry, .. }) => var.has_entry(entry),
        }
    }

    /// E688 (REQ-TRS-USAGE-007): when `d` redefines a variation usage, each choice it states — `typedBy:`, `subsets:`,
    /// `value:` — names one of the variants. Returns whether `d` redefines a variation.
    fn check_choice(&mut self, d: Decl<'a>, subj: &Subject<'_>) -> bool {
        let Some(fd) = self.redefined(d) else { return false };
        let Some(var) = self.variation_of(fd) else { return false };
        let (typed, subsets, value, scope, ctx, include_self): (Option<&'a str>, Vec<&'a str>, Option<&'a Y>, &'a str, Option<&'a RawElement>, bool) = match d {
            Decl::Element(e) => (
                e.frontmatter.typed_by.as_ref().and_then(|v| strings(v).into_iter().next()),
                e.frontmatter.subsets.iter().flatten().map(String::as_str).collect(),
                e.frontmatter.value.as_ref(),
                &e.qualified_name,
                e.qualified_name.rsplit_once("::").and_then(|(o, _)| self.resolver.get(self.elements, o)),
                false,
            ),
            Decl::Entry { owner, entry, nested } => (
                redefinition::stated_type_of_entry(entry),
                entry.get("subsets").map(strings).unwrap_or_default(),
                entry.get("value"),
                &owner.qualified_name,
                nested.unwrap_or(Some(owner)),
                nested.is_some(),
            ),
        };
        let mut bad: Vec<String> = Vec::new();
        if let Some(t) = typed {
            if let Some(te) = self.scoped(scope, t) {
                let k = &te.qualified_name;
                if !(var.has_elem(te) || var.types.contains(k) || var.own_type.as_ref() == Some(k)) {
                    bad.push(format!("is typed '{t}'"));
                }
            }
        }
        for s in subsets {
            let target = ctx.and_then(|c| self.redefined_by_ref(c, include_self, s)).map(|f| Target::Feat(Decl::from_feature(f))).or_else(|| self.strict(scope, s).map(Target::Elem));
            if let Some(t) = target {
                if !self.names_variant(&var, t) {
                    bad.push(format!("subsets '{s}'"));
                }
            }
        }
        if let Some(v) = value.filter(|v| !v.is_null() && !is_template(v)) {
            let members: Vec<&Y> = match v {
                Y::Sequence(q) => q.iter().collect(),
                v => vec![v],
            };
            let names = var.names();
            for m in members.into_iter().filter(|m| !is_template(m)) {
                let ok = match m {
                    Y::String(s) => {
                        let s = s.trim();
                        if !s.contains("::") && !s.contains('.') {
                            names.iter().any(|n| n == s)
                        } else {
                            self.resolve_reference(scope, s).is_some_and(|t| self.names_variant(&var, t))
                        }
                    }
                    _ => false,
                };
                if !ok {
                    bad.push(format!("is bound to '{}'", data_types::text_of(m)));
                }
            }
        }
        if !bad.is_empty() {
            self.out.push((
                true,
                "E688",
                subj.file.to_string(),
                format!(
                    "{} redefines the variation '{}' but {}, which is none of its variants; choose one of: {} (a `value:` naming a variant, a `typedBy:` naming a variant's type, or `subsets:` a variant), or leave the choice open",
                    subj.text(),
                    var.label,
                    bad.join(" and "),
                    var.names().join(", ")
                ),
            ));
        }
        true
    }

    /// Whether `e` is marked complete: its own `isComplete:`, else that of the nearest enclosing package that states
    /// one. `Some(None)` when marked by itself, `Some(Some(pkg))` when by a package.
    fn marked_complete(&self, e: &'a RawElement) -> Option<Option<String>> {
        if let Some(b) = e.frontmatter.is_complete {
            return b.then_some(None);
        }
        // The enclosing packages, nearest first, ending with the model root (qualified name "").
        let mut q = e.qualified_name.as_str();
        while !q.is_empty() {
            let p = q.rsplit_once("::").map_or("", |(p, _)| p);
            if let Some(a) = self.resolver.get(self.elements, p) {
                if matches!(a.frontmatter.element_type, Some(T::Package | T::LibraryPackage | T::Namespace)) {
                    if let Some(b) = a.frontmatter.is_complete {
                        let name = if p.is_empty() { "<model root>".to_string() } else { p.to_string() };
                        return b.then_some(Some(name));
                    }
                }
            }
            q = p;
        }
        None
    }

    /// The names of the attributes `owner` inherits through its `supertype:`/`typedBy:`/`subsets:`, transitively,
    /// nearest first.
    fn inherited_attributes(&self, owner: &'a RawElement, seen: &mut HashSet<String>, out: &mut Vec<String>) {
        let fm = &owner.frontmatter;
        let bases: Vec<&str> = [fm.supertype.as_ref(), fm.typed_by.as_ref()]
            .into_iter()
            .flatten()
            .flat_map(strings)
            .chain(fm.subsets.iter().flatten().map(String::as_str))
            .collect();
        for r in bases {
            let Some(b) = self.scoped(&owner.qualified_name, r) else { continue };
            self.attributes_of(b, seen, out);
        }
    }

    /// The names of the attributes `b` declares (owned elements and `features:` entries) or inherits, nearest first.
    fn attributes_of(&self, b: &'a RawElement, seen: &mut HashSet<String>, out: &mut Vec<String>) {
        if !seen.insert(b.qualified_name.clone()) {
            return;
        }
        // An entry of kind `Attribute` typed by a part, item or other structure definition is no data attribute
        // (an untyped entry is read as `Attribute`), so it needs no value.
        let data = |scope: &str, t: Option<&str>| !t.and_then(|t| self.scoped(scope, t)).and_then(|t| t.frontmatter.element_type.as_ref()).is_some_and(is_structure_def);
        for c in self.children(&b.qualified_name) {
            if c.frontmatter.element_type == Some(T::Attribute) && data(&c.qualified_name, c.frontmatter.typed_by.as_ref().and_then(|t| strings(t).into_iter().next())) {
                let n = c.qualified_name.rsplit("::").next().unwrap_or("").to_string();
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        for m in b.frontmatter.features.iter().flatten().filter_map(Y::as_mapping) {
            if let (Some(n), true) = (str_of(m, "name"), is_attribute_entry(m) && data(&b.qualified_name, redefinition::stated_type_of_entry(m))) {
                if !out.iter().any(|x| x == n) {
                    out.push(n.to_string());
                }
            }
        }
        self.inherited_attributes(b, seen, out);
    }

    /// Whether a declaration gives a value itself: `value:`, `default:`, or (an entry) nested `features:`; for an
    /// entry, any alternative of its gated group.
    fn gives_value(fd: FeatureDecl<'a>) -> bool {
        let set = |v: Option<&Y>| v.is_some_and(|v| !v.is_null());
        match fd {
            FeatureDecl::Element(e) => set(e.frontmatter.value.as_ref()) || set(e.frontmatter.default.as_ref()),
            FeatureDecl::Inline { owner, entry } => {
                let name = str_of(entry, "name");
                let one = |m: &Mapping| set(m.get("value")) || set(m.get("default")) || m.get("features").and_then(Y::as_sequence).is_some_and(|q| !q.is_empty());
                one(entry) || owner.frontmatter.features.iter().flatten().filter_map(Y::as_mapping).any(|m| name.is_some() && str_of(m, "name") == name && one(m))
            }
        }
    }

    fn is_derived(fd: FeatureDecl<'a>) -> bool {
        match fd {
            FeatureDecl::Element(e) => e.frontmatter.is_derived == Some(true),
            FeatureDecl::Inline { entry, .. } => entry.get("isDerived").and_then(Y::as_bool) == Some(true),
        }
    }

    /// Whether a value reaches `start`: along its redefinition chain, or from its type's `default:`.
    fn given(&self, start: Decl<'a>) -> bool {
        let mut cur = start;
        let mut seen = HashSet::new();
        loop {
            if Self::decl_gives_value(cur) {
                return true;
            }
            if !seen.insert(cur.label()) {
                break;
            }
            match self.parent(cur) {
                Parent::Found(next) => cur = Decl::from_feature(next),
                _ => break,
            }
        }
        // The type's `default:`, along its `supertype:` chain.
        let Some(mut t) = self.type_element(start) else { return false };
        let mut seen = HashSet::new();
        loop {
            if t.frontmatter.default.as_ref().is_some_and(|v| !v.is_null()) {
                return true;
            }
            if !seen.insert(t.qualified_name.clone()) {
                return false;
            }
            let Some(next) = t.frontmatter.supertype.as_ref().and_then(|s| strings(s).into_iter().next()).and_then(|r| self.scoped(&t.qualified_name, r)) else {
                return false;
            };
            t = next;
        }
    }

    /// [`Self::gives_value`] for a declaration; a nested entry gives a value by itself only.
    fn decl_gives_value(d: Decl<'a>) -> bool {
        match d {
            Decl::Element(e) => Self::gives_value(FeatureDecl::Element(e)),
            Decl::Entry { owner, entry, nested: None } => Self::gives_value(FeatureDecl::Inline { owner, entry }),
            Decl::Entry { entry, .. } => {
                let set = |v: Option<&Y>| v.is_some_and(|v| !v.is_null());
                set(entry.get("value")) || set(entry.get("default")) || entry.get("features").and_then(Y::as_sequence).is_some_and(|q| !q.is_empty())
            }
        }
    }

    /// Whether `d` is mandatory: its effective lower bound is at least 1.
    fn mandatory(&self, d: Decl<'a>) -> bool {
        self.info(d).mult.known().and_then(|(m, _)| crate::structure_checks::parse_multiplicity(m)).is_some_and(|(lo, _)| lo >= 1)
    }

    /// `'<path>' of '<declaring owner>'` for a missing attribute declared at `base`.
    fn missing_label(path: &str, base: FeatureDecl<'a>) -> String {
        let from = base.qualified_name();
        let owner = from.rsplit_once("::").map_or(from.as_str(), |(o, _)| o).to_string();
        format!("'{path}' of '{owner}'")
    }

    /// GH #614 (REQ-TRS-USAGE-009 #entries): the inline part, item and port entries of `list` (the `features:` of
    /// `u`, or of an entry of it whose type is `ctx`), at any depth, each checked against the mandatory attributes
    /// of its effective type. A missing one is pushed to `missing` named by its path (`rx.id`).
    fn check_complete_entries(&self, u: &'a RawElement, list: &'a [Y], prefix: &str, ctx: Option<Option<&'a RawElement>>, missing: &mut Vec<String>) {
        for (i, v) in list.iter().enumerate() {
            let Some(m) = v.as_mapping() else { continue };
            let seg = str_of(m, "name").map(str::to_string).unwrap_or_else(|| format!("#{}", i + 1));
            let path = if prefix.is_empty() { seg } else { format!("{prefix}.{seg}") };
            let d = Decl::Entry { owner: u, entry: m, nested: ctx };
            let ty = self.type_element(d);
            let structure = match str_of(m, "type").filter(|t| crate::feature_keys::is_usage_kind(t)) {
                Some(k) => matches!(k, "Part" | "Item" | "Port"),
                None => ty.and_then(|t| t.frontmatter.element_type.as_ref()).is_some_and(|t| matches!(t, T::PartDef | T::ItemDef | T::PortDef)),
            };
            if !structure || Self::is_derived(FeatureDecl::Inline { owner: u, entry: m }) {
                continue;
            }
            let sub: &'a [Y] = m.get("features").and_then(Y::as_sequence).map_or(&[], Vec::as_slice);
            if let Some(t) = ty {
                self.check_complete_entry(u, t, sub, &path, missing);
            }
            self.check_complete_entries(u, sub, &path, Some(ty), missing);
        }
    }

    /// The mandatory attributes of the type `t` an inline entry at `path` of `u` (with nested entries `sub`) leaves
    /// without a value.
    fn check_complete_entry(&self, u: &'a RawElement, t: &'a RawElement, sub: &'a [Y], path: &str, missing: &mut Vec<String>) {
        let mut names = Vec::new();
        self.attributes_of(t, &mut HashSet::new(), &mut names);
        let entries: Vec<&'a Mapping> = sub.iter().filter_map(Y::as_mapping).collect();
        for n in &names {
            let Some(base) = self.find_member(t, n, true) else { continue };
            let key = base.qualified_name();
            // The nested entries that redefine it, by name or under another name; any of a gated group may give it.
            let local: Vec<&'a Mapping> = entries
                .iter()
                .copied()
                .filter(|m| match m.get("redefines").and_then(|v| strings(v).into_iter().next()) {
                    Some(r) => self.redefined_by_ref(t, true, r).is_some_and(|b| b.qualified_name() == key),
                    None => str_of(m, "name") == Some(n.as_str()),
                })
                .collect();
            if Self::is_derived(base) || local.iter().any(|m| m.get("isDerived").and_then(Y::as_bool) == Some(true)) {
                continue;
            }
            let start = match local.first() {
                Some(m) => Decl::Entry { owner: u, entry: m, nested: Some(Some(t)) },
                None => Decl::from_feature(base),
            };
            if !self.mandatory(start) {
                continue;
            }
            let any_local = local.iter().any(|m| Self::decl_gives_value(Decl::Entry { owner: u, entry: m, nested: Some(Some(t)) }));
            if any_local || self.given(start) {
                continue;
            }
            missing.push(Self::missing_label(&format!("{path}.{n}"), base));
        }
    }

    /// The attributes `names` that `u` inherits and leaves without a value, as [`Self::missing_label`]s.
    fn check_complete_own(&self, u: &'a RawElement, names: &[String], missing: &mut Vec<String>) {
        // The inherited features `u` redefines under another name: redefined qualified name -> u's declaration.
        let mut renamed: HashMap<String, FeatureDecl<'a>> = HashMap::new();
        for m in u.frontmatter.features.iter().flatten().filter_map(Y::as_mapping) {
            if let Some(r) = m.get("redefines").and_then(|v| strings(v).into_iter().next()) {
                if let Some(b) = self.redefined_by_ref(u, false, r) {
                    renamed.entry(b.qualified_name()).or_insert(FeatureDecl::Inline { owner: u, entry: m });
                }
            }
        }
        for c in self.children(&u.qualified_name) {
            if let Some(r) = c.frontmatter.redefines.as_ref().and_then(|v| strings(v).into_iter().next()) {
                if let Some(b) = self.redefined_by_ref(u, false, r) {
                    renamed.entry(b.qualified_name()).or_insert(FeatureDecl::Element(c));
                }
            }
        }
        for n in names {
            let Some(base) = self.find_member(u, n, false) else { continue };
            let start = renamed.get(&base.qualified_name()).copied().or_else(|| self.find_member(u, n, true)).unwrap_or(base);
            if Self::is_derived(base) || Self::is_derived(start) {
                continue;
            }
            let start = Decl::from_feature(start);
            if !self.mandatory(start) || self.given(start) {
                continue;
            }
            missing.push(Self::missing_label(n, base));
        }
    }

    /// W685 (REQ-TRS-USAGE-009): `u` gives a value for every mandatory attribute it inherits, and so does each of its
    /// inline part, item and port entries (GH #614).
    fn check_complete(&mut self, u: &'a RawElement, via: Option<String>) {
        let mut names = Vec::new();
        self.inherited_attributes(u, &mut HashSet::new(), &mut names);
        let mut missing = Vec::new();
        if !names.is_empty() {
            self.check_complete_own(u, &names, &mut missing);
        }
        let own = missing.len();
        if let Some(list) = u.frontmatter.features.as_deref() {
            self.check_complete_entries(u, list, "", None, &mut missing);
        }
        if missing.is_empty() {
            return;
        }
        let marked = match via {
            None => "is marked `isComplete: true`".to_string(),
            Some(p) => format!("is in the package '{p}', marked `isComplete: true`,"),
        };
        let n = missing.len();
        self.out.push((
            false,
            "W685",
            u.file_path.clone(),
            format!(
                "usage '{}' {marked} but gives no value for {n} mandatory attribute{} {}: {}; give each a value (an entry `{{name: <attribute>, value: …}}`{}), or set `isComplete: false` on the usage",
                u.qualified_name,
                if n == 1 { "" } else { "s" },
                if own == n { "it inherits" } else if own == 0 { "its inline entries inherit" } else { "it or its inline entries inherit" },
                missing.join(", "),
                if own == n { "" } else { ", nested in the inline entry for a dotted path" }
            ),
        ));
    }
}
