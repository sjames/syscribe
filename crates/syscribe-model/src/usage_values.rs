//! A usage checked against its definition, part A (GH #599, `ADR-SYS-USAGE-001` rules 1–5,
//! `REQ-TRS-USAGE-002`..`-006`).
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
//! A value bound to a feature parameter (`{{Feature.param}}`) is checked per Configuration only, where the
//! projection substitutes it (`projection::validate_projected`). When the redefined feature is a gated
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
    fn check_decl(&mut self, d: Decl<'a>, value: Option<&'a Y>, subj: &Subject<'_>) {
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
                self.out.push((true, "E682", subj.file.to_string(), format!("{} is bound to {bound}{pos}, which {w}", subj.text())));
            }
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
                Some(x) if x.frontmatter.element_type == Some(T::EnumerationDef) => self.out.push((
                    true,
                    "E684",
                    subj.file.to_string(),
                    format!(
                        "{} is bound to '{shown}'{pos}, a literal of the enumeration '{}', but its type is the enumeration '{enq}'{via}; use one of: {}",
                        subj.text(),
                        x.qualified_name,
                        closest_first(lit, &lits)
                    ),
                )),
                _ => self.out.push((
                    true,
                    "E684",
                    subj.file.to_string(),
                    format!("{} is bound to '{shown}'{pos}, which is not a literal of its enumeration '{enq}'{via}; use one of: {}", subj.text(), closest_first(lit, &lits)),
                )),
            }
            return;
        }
        if !lits.iter().any(|l| l == shown.trim()) {
            self.out.push((
                true,
                "E684",
                subj.file.to_string(),
                format!("{} is bound to '{shown}'{pos}, which is not a literal of its enumeration '{enq}'{via}; its literals, closest first: {}", subj.text(), closest_first(shown.trim(), &lits)),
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
            if relevant {
                let subj = Subject { file: &owner.file_path, name: path.clone(), owner: &owner.qualified_name };
                self.check_decl(d, value, &subj);
            }
            if let Some(Y::Sequence(sub)) = m.get("features") {
                let ctx = self.type_element(d);
                self.walk_entries(owner, sub, &path, Some(ctx));
            }
        }
    }
}

/// Every value check of part A (see the module docs).
pub fn check(elements: &[RawElement], resolver: &Resolver) -> Vec<Finding> {
    let mut c = Ctx { elements, resolver, cache: RefCell::new(HashMap::new()), visiting: RefCell::new(HashSet::new()), out: Vec::new() };
    for e in elements {
        let fm = &e.frontmatter;
        let Some(ty) = fm.element_type.as_ref() else { continue };
        if matches!(ty, T::Configuration) {
            continue;
        }
        if is_usage(ty) && (fm.value.as_ref().is_some_and(|v| !v.is_null()) || fm.subsets.as_ref().is_some_and(|s| !s.is_empty())) {
            let name = fm.name.clone().unwrap_or_else(|| e.qualified_name.clone());
            let subj = Subject { file: &e.file_path, name, owner: &e.qualified_name };
            c.check_decl(Decl::Element(e), fm.value.as_ref(), &subj);
        }
        if let Some(list) = fm.features.as_deref() {
            c.walk_entries(e, list, "", None);
        }
    }
    c.out
}
