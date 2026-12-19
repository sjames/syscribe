//! Unresolved structural cross-references (REQ-TRS-XREF-007, GH #125).
//!
//! `supertype:`, `typedBy:` (element-level and on inline `features:` entries),
//! `subsets:`, `redefines:` and `satisfies:` must resolve (§11.5 step 4, §11.7).
//! An unresolved one is reported as `E110`–`E114`:
//!
//! | Code | Field |
//! |---|---|
//! | `E110` | `supertype:` |
//! | `E111` | `typedBy:` (element-level, and inline `features:` entries) |
//! | `E112` | `subsets:` |
//! | `E113` | `redefines:` |
//! | `E114` | `satisfies:` |
//!
//! Resolution follows §11.5 and never flags a reference the rest of the tool
//! would resolve:
//!
//! 1. the ordinary id / qualified-name / display-name lookup
//!    ([`Resolver::resolve_ref`]), widened through the referencing element's
//!    enclosing-package scope chain ([`Resolver::resolve_scoped_ref`]) — the
//!    same lookup `graph.rs` and `W007` use for `typedBy:`, so SysML v2-ingested,
//!    plugin- and annotation-synthesized elements resolve exactly as elsewhere;
//! 2. a `./name` sibling reference (§5.2);
//! 3. `imports:` and `aliases:` declared by the element or any enclosing package
//!    (§5.3, §5.4, §11.5 step 3c);
//! 4. an inline, non-file feature of a resolvable owner (`Owner::feat`, or a bare
//!    `feat` of the element's owner), including one inherited through the owner's
//!    `supertype:`/`typedBy:` chain — `redefines:`/`subsets:` routinely name such
//!    features. A `redefines:` reference is narrower (GH #598, REQ-TRS-FMT-008):
//!    it names a feature the redefining feature's owner *inherits*, never the
//!    redefining feature itself or another feature its owner declares
//!    ([`Ctx::redefinition_resolves`]);
//! 5. the SysML v2 standard library: the auto-imported built-in packages
//!    (`ScalarValues`, `Base` — an unknown member of those is `W043`'s job), the
//!    curated ISQ/SI recognition, and any reference into a standard-library
//!    package (`ISQ::…`, `Parts::Part::…`, …) whose top-level name the model does
//!    not itself declare.
//!
//! A reference that resolves in a loaded `[repos]` peer is valid (§14.4). In a
//! `[repos]`-configured model an unresolved reference is reported as `E512`
//! (cross-repo reference resolves nowhere) instead of `E110`–`E114`, exactly as
//! `verifies:`/`derivedFrom:`/`satisfies:`/`allocatedTo:` already are — never both.
//! A connection endpoint is the exception: it is a member chain, not a
//! cross-repo reference, so it is always `E127`/`W056`, and its walk continues
//! into a peer element's members (REQ-TRS-REPO-002).

use std::collections::HashSet;

use crate::config::{LoadedRepo, ValidateConfig};
use crate::element::{ElementType, RawElement};
use crate::members::parent_qname;
use crate::resolver::{builtin_type_kind, BuiltinType, Resolver};
use crate::validator::{Finding, Severity};

/// Top-level package names of the SysML v2 / KerML standard library (the
/// Kernel, Systems, Domain and Quantities-and-Units libraries). A reference
/// whose first segment is one of these, and which the model does not itself
/// declare, is an external library reference — never flagged.
pub const STDLIB_PACKAGES: &[&str] = &[
    // Kernel semantic / data-type / function libraries (KerML)
    "Base", "Links", "Occurrences", "Objects", "Performances", "Transfers", "Feedbacks",
    "Clocks", "Observation", "Triggers", "SpatialFrames", "ControlPerformances",
    "StatePerformances", "TransitionPerformances", "FeatureReferencingPerformances",
    "KerML", "Metaobjects", "ScalarValues", "VectorValues", "Collections",
    "BaseFunctions", "DataFunctions", "ScalarFunctions", "BooleanFunctions",
    "StringFunctions", "NumericalFunctions", "ComplexFunctions", "RealFunctions",
    "RationalFunctions", "IntegerFunctions", "NaturalFunctions", "TrigFunctions",
    "VectorFunctions", "SequenceFunctions", "CollectionFunctions", "ControlFunctions",
    "OccurrenceFunctions",
    // Systems library (SysML)
    "SysML", "Items", "Parts", "Ports", "Connections", "Interfaces", "Allocations",
    "Actions", "States", "Calculations", "Constraints", "Requirements", "Cases",
    "AnalysisCases", "VerificationCases", "UseCases", "Views", "Metadata",
    "Attributes", "Flows", "StandardViewDefinitions",
    // Domain libraries
    "AnalysisTooling", "SampledFunctions", "StateSpaceRepresentation",
    "TradeStudies", "ModelingMetadata", "RiskMetadata", "ParametersOfInterestMetadata",
    "ImageMetadata", "CauseAndEffect", "RequirementDerivation", "ShapeItems",
    "SpatialItems", "Quantities", "MeasurementReferences", "MeasurementRefCalculations",
    "QuantityCalculations", "TensorCalculations", "VectorCalculations", "Time",
    "ISQ", "ISQBase", "ISQSpaceTime", "ISQMechanics", "ISQThermodynamics",
    "ISQElectromagnetism", "ISQLight", "ISQAcoustics", "ISQChemistryMolecular",
    "ISQAtomicNuclear", "ISQCondensedMatter", "ISQCharacteristicNumbers",
    "ISQInformation", "SI", "SIPrefixes", "USCustomaryUnits",
];

/// Well-known root types of the standard library that SysML v2 sources
/// commonly reference by their bare name (the implicit supertypes of §11.4,
/// KerML's `Links::Link`/`BinaryLink`, and the `ScalarValues` primitives).
/// A bare reference to one of these, not shadowed by an in-model element, is a
/// library reference.
pub const STDLIB_BARE_TYPES: &[&str] = &[
    "Anything", "DataValue", "Link", "BinaryLink", "Occurrence", "EventOccurrence",
    "Object", "Performance", "Transfer", "Item", "Part", "Port", "Connection",
    "Interface", "Allocation", "Action", "StateAction", "Calculation", "Constraint",
    "Requirement", "Case", "AnalysisCase", "VerificationCase", "UseCase", "View",
    "Viewpoint", "Rendering", "SemanticMetadata", "Boolean", "String", "Integer",
    "Natural", "Real", "Rational", "Complex", "Number", "NumericalValue", "ScalarValue",
];

/// A standard-library type reference (a built-in `ScalarValues`/`Base` member, a recognised
/// ISQ/SI name, a member of a standard-library package, or a well-known bare library type),
/// not considering whether the model shadows it (REQ-TRS-FMT-004).
pub fn is_library_type(r: &str) -> bool {
    let r = r.trim();
    if !matches!(builtin_type_kind(r), BuiltinType::NotBuiltin) || (r.contains("::") && crate::units::is_recognised_type_ref(r)) {
        return true;
    }
    match r.split_once("::") {
        Some((head, _)) => STDLIB_PACKAGES.contains(&head),
        None => STDLIB_BARE_TYPES.contains(&r),
    }
}

/// Frontmatter lists whose mapping entries declare named inline members.
fn inline_member_lists(e: &RawElement) -> impl Iterator<Item = &serde_yaml::Value> {
    let fm = &e.frontmatter;
    [
        fm.features.as_deref(),
        fm.parameters.as_deref(),
        fm.performs.as_deref(),
        fm.sub_actions.as_deref(),
        fm.sub_states.as_deref(),
        fm.ends.as_deref(),
        fm.operations.as_deref(),
        fm.connections.as_deref(),
        fm.flow_connections.as_deref(),
        fm.items.as_deref(),
    ]
    .into_iter()
    .flatten()
    .flatten()
}

fn yaml_strings(v: &serde_yaml::Value) -> Vec<&str> {
    match v {
        serde_yaml::Value::String(s) => vec![s.as_str()],
        serde_yaml::Value::Sequence(seq) => seq.iter().filter_map(|x| x.as_str()).collect(),
        _ => vec![],
    }
}

fn map_str<'a>(m: &'a serde_yaml::Mapping, k: &str) -> Option<&'a str> {
    m.get(serde_yaml::Value::String(k.to_string())).and_then(|v| v.as_str())
}

struct Ctx<'a> {
    elements: &'a [RawElement],
    resolver: &'a Resolver,
    config: &'a ValidateConfig,
    /// First `::` segment of every element's qualified name — the top-level
    /// names the model itself declares (shadowing a library package name).
    top_level: HashSet<&'a str>,
}

/// An element reached by a member / feature-chain walk, with the namespace it
/// lives in: the composing model (`peer: None`) or a `[repos]` peer
/// (ADR-SYS-REPO-001 — a peer element's own references resolve in the peer).
#[derive(Clone, Copy)]
struct Node<'a> {
    elem: &'a RawElement,
    peer: Option<&'a LoadedRepo>,
}

impl<'a> Node<'a> {
    fn local(elem: &'a RawElement) -> Self {
        Self { elem, peer: None }
    }

    /// Cycle-guard key: qualified names of different repos may coincide.
    fn key(&self) -> String {
        match self.peer {
            None => self.elem.qualified_name.clone(),
            Some(repo) => format!("{}\u{1f}{}", repo.alias, self.elem.qualified_name),
        }
    }
}

/// Where a `supertype:`/`typedBy:` reference of a [`Node`] leads.
enum TypeRef<'a> {
    /// An element whose members can be enumerated (local or peer).
    Found(Node<'a>),
    /// A type whose members cannot be enumerated: a library type, or anything
    /// a peer element names that does not resolve in the peer (its own peers
    /// are not followed) — the walk stays lenient.
    Opaque,
    /// A local reference resolving nowhere (reported by its own rule).
    Unresolved,
}

impl<'a> Ctx<'a> {
    fn scoped(&self, from: &str, r: &str) -> Option<&'a RawElement> {
        self.resolver.resolve_scoped_ref(self.elements, from, r)
    }

    /// The element `qname` in `peer`'s namespace (`None`: the composing model).
    fn get_in(&self, peer: Option<&'a LoadedRepo>, qname: &str) -> Option<&'a RawElement> {
        match peer {
            None => self.resolver.get(self.elements, qname),
            Some(repo) => repo.model.get(qname),
        }
    }

    /// Resolve a type reference `t` written on `from`, in `from`'s namespace. A
    /// local reference that resolves nowhere locally may name a peer element
    /// (REQ-TRS-REPO-002); a peer element's own references stay in its peer.
    fn resolve_type(&self, from: Node<'a>, t: &str) -> TypeRef<'a> {
        match from.peer {
            None => {
                if let Some(e) = self.scoped(&from.elem.qualified_name, t) {
                    TypeRef::Found(Node::local(e))
                } else if self.is_library_ref(t) {
                    TypeRef::Opaque
                } else if let Some(pe) = self.config.peer_element(t) {
                    TypeRef::Found(Node { elem: pe.elem, peer: Some(pe.repo) })
                } else {
                    TypeRef::Unresolved
                }
            }
            Some(repo) => match repo.model.resolve_scoped(&from.elem.qualified_name, t) {
                Some(e) => TypeRef::Found(Node { elem: e, peer: Some(repo) }),
                None => TypeRef::Opaque,
            },
        }
    }

    /// A standard-library reference (item 5 of the module doc).
    fn is_library_ref(&self, r: &str) -> bool {
        if !matches!(builtin_type_kind(r), BuiltinType::NotBuiltin)
            || (r.contains("::") && crate::units::is_recognised_type_ref(r))
        {
            return true;
        }
        match r.split_once("::") {
            Some((head, _)) => STDLIB_PACKAGES.contains(&head) && !self.top_level.contains(head),
            None => STDLIB_BARE_TYPES.contains(&r),
        }
    }

    /// Whether `owner` declares — as a child element file or an inline entry —
    /// a member named `name`, directly or through its `supertype:`/`typedBy:`
    /// chain (continuing into a `[repos]` peer, REQ-TRS-REPO-002). Cycle-safe.
    fn has_member(&self, owner: Node<'a>, name: &str, seen: &mut HashSet<String>) -> bool {
        if !seen.insert(owner.key()) {
            return false;
        }
        let oq = &owner.elem.qualified_name;
        let child = if oq.is_empty() { name.to_string() } else { format!("{oq}::{name}") };
        if self.get_in(owner.peer, &child).is_some() {
            return true;
        }
        let declares_inline = inline_member_lists(owner.elem).any(|v| match v {
            serde_yaml::Value::Mapping(m) => map_str(m, "name") == Some(name),
            _ => false,
        });
        if declares_inline {
            return true;
        }
        let fm = &owner.elem.frontmatter;
        for field in [fm.supertype.as_ref(), fm.typed_by.as_ref()].into_iter().flatten() {
            for t in yaml_strings(field) {
                if owner.peer.is_none() && self.is_library_ref(t) {
                    // An inherited library feature (e.g. `Parts::Part`'s members)
                    // cannot be enumerated — stay lenient.
                    return true;
                }
                match self.resolve_type(owner, t) {
                    TypeRef::Found(target) => {
                        if self.has_member(target, name, seen) {
                            return true;
                        }
                    }
                    TypeRef::Opaque => return true,
                    TypeRef::Unresolved => {}
                }
            }
        }
        false
    }

    /// The member `name` of `owner` — a child element, an inline entry, or one
    /// inherited through `supertype:`/`typedBy:`. `None`: no such member.
    /// `Some(None)`: it exists but its type cannot be followed (untyped, library
    /// or unresolved). `Some(Some(n))`: the element whose members the next
    /// chain segment is looked up in — possibly a `[repos]` peer element
    /// (REQ-TRS-REPO-002).
    fn member_type(
        &self,
        owner: Node<'a>,
        name: &str,
        seen: &mut HashSet<String>,
    ) -> Option<Option<Node<'a>>> {
        if !seen.insert(owner.key()) {
            return None;
        }
        let oq = &owner.elem.qualified_name;
        let child = if oq.is_empty() { name.to_string() } else { format!("{oq}::{name}") };
        if let Some(c) = self.get_in(owner.peer, &child) {
            return Some(Some(Node { elem: c, peer: owner.peer }));
        }
        for v in inline_member_lists(owner.elem) {
            let serde_yaml::Value::Mapping(m) = v else { continue };
            if map_str(m, "name") != Some(name) {
                continue;
            }
            return Some(map_str(m, "typedBy").and_then(|tb| match self.resolve_type(owner, tb) {
                TypeRef::Found(n) => Some(n),
                TypeRef::Opaque | TypeRef::Unresolved => None,
            }));
        }
        let fm = &owner.elem.frontmatter;
        for field in [fm.supertype.as_ref(), fm.typed_by.as_ref()].into_iter().flatten() {
            for t in yaml_strings(field) {
                match self.resolve_type(owner, t) {
                    TypeRef::Found(target) => {
                        if let Some(r) = self.member_type(target, name, seen) {
                            return Some(r);
                        }
                    }
                    // A library or unresolved supertype may supply any member.
                    TypeRef::Opaque | TypeRef::Unresolved => return Some(None),
                }
            }
        }
        None
    }

    /// Walk a dotted feature chain from `start`; `Err(segment)` names the first
    /// segment that is not a member of the element reached so far.
    /// The names an endpoint's first segment may take in `elem`: its inline features and its
    /// direct child elements, sorted (REQ-TRS-FMT-003).
    fn members_of(&self, elem: &RawElement) -> Vec<String> {
        let mut v: Vec<String> = elem
            .frontmatter
            .features
            .iter()
            .flatten()
            .filter_map(|f| match f {
                serde_yaml::Value::Mapping(m) => map_str(m, "name").map(str::to_string),
                _ => None,
            })
            .collect();
        let prefix = format!("{}::", elem.qualified_name);
        for e in self.elements {
            if let Some(rest) = e.qualified_name.strip_prefix(prefix.as_str()) {
                if !rest.contains("::") {
                    v.push(rest.to_string());
                }
            }
        }
        v.sort();
        v.dedup();
        v
    }

    fn walk_chain(&self, start: &'a RawElement, chain: &str) -> Result<(), String> {
        let norm = chain.replace("::", ".");
        let mut owner = Some(Node::local(start));
        for seg in norm.split('.').map(str::trim).filter(|s| !s.is_empty()) {
            let Some(o) = owner else { return Ok(()) };
            match self.member_type(o, seg, &mut HashSet::new()) {
                None => return Err(seg.to_string()),
                Some(next) => owner = next,
            }
        }
        Ok(())
    }

    /// `r` names a feature the element itself inherits through its `supertype:`/
    /// `typedBy:` chain or declares inline — what an inline feature may redefine
    /// or subset.
    fn inherited_by_element(&self, elem: &'a RawElement, r: &str) -> bool {
        let name = r.rsplit("::").next().unwrap_or(r);
        self.has_member(Node::local(elem), name, &mut HashSet::new())
    }

    /// GH #598 (REQ-TRS-FMT-008): whether the `redefines:` reference `r` names a feature the
    /// redefining feature may redefine. `owner` is the element that owns the redefining feature
    /// (the element itself for a `features:` entry, the parent for an element-level
    /// `redefines:`); `feature` is the redefining element for an element-level `redefines:`.
    ///
    /// A redefined feature is one `owner` inherits — through its `supertype:`/`typedBy:`/
    /// `subsets:`, transitively — never the redefining feature itself and never another feature
    /// `owner` declares. `A::x` resolves `x` among the features of `A` (declared or inherited);
    /// when `A` is `owner` itself, only among the features `owner` inherits.
    fn redefinition_resolves(
        &self,
        owner: Option<&'a RawElement>,
        feature: Option<&'a RawElement>,
        r: &str,
    ) -> bool {
        let r = r.trim();
        // The scope the reference is written in.
        let Some(scope) = feature.or(owner) else { return true };
        if r.is_empty() {
            return true;
        }
        // A `./sibling` reference or a dotted feature chain resolves as any other reference.
        if r.starts_with("./") || r.contains('.') {
            return self.resolves(scope, r);
        }
        if self.is_library_ref(r) || self.config.peer_resolves(r) || self.resolves_via_imports(scope, r) {
            return true;
        }
        let is_owner = |e: &RawElement| owner.is_some_and(|o| o.qualified_name == e.qualified_name);
        let is_self = |e: &RawElement| feature.is_some_and(|f| f.qualified_name == e.qualified_name);
        let owned_by_owner =
            |e: &RawElement| owner.is_some_and(|o| parent_qname(&e.qualified_name) == Some(o.qualified_name.as_str()));
        match r.rsplit_once("::") {
            None => self.owner_inherits(owner, r),
            Some((ns, feat)) => {
                if let Some(e) = self.scoped(&scope.qualified_name, r) {
                    if !is_self(e) && !owned_by_owner(e) {
                        return true;
                    }
                }
                if self.is_library_ref(ns) {
                    return true;
                }
                match self.scoped(&scope.qualified_name, ns) {
                    Some(o) if is_owner(o) => self.owner_inherits(owner, feat),
                    Some(o) if is_self(o) => false,
                    Some(o) => self.has_member(Node::local(o), feat, &mut HashSet::new()),
                    // A namespace not visible from the scope: a base of `owner` (transitively)
                    // named so, as in `redefines: CanController::id` on a part typed by
                    // `Defs::CanController`. Failing that, for a `features:` entry, the feature
                    // `owner` inherits by that name (lenient, as before).
                    None => match self.base_named(owner, ns) {
                        Some(b) => self.has_member(b, feat, &mut HashSet::new()),
                        None => feature.is_none() && self.owner_inherits(owner, feat),
                    },
                }
            }
        }
    }

    /// The names of the features `node` declares (owned usage elements and inline entries) or
    /// inherits through `supertype:`/`typedBy:`, transitively; `seen` guards cycles.
    fn member_names(&self, node: Node<'a>, seen: &mut HashSet<String>, out: &mut Vec<String>) {
        if !seen.insert(node.key()) {
            return;
        }
        let prefix = if node.elem.qualified_name.is_empty() { String::new() } else { format!("{}::", node.elem.qualified_name) };
        let children: Vec<&RawElement> = match node.peer {
            None => self.elements.iter().collect(),
            Some(repo) => repo.model.elements.iter().collect(),
        };
        for e in children {
            if let Some(rest) = e.qualified_name.strip_prefix(prefix.as_str()) {
                if !rest.is_empty() && !rest.contains("::") {
                    out.push(rest.to_string());
                }
            }
        }
        for v in node.elem.frontmatter.features.iter().flatten() {
            if let serde_yaml::Value::Mapping(m) = v {
                if let Some(n) = map_str(m, "name") {
                    out.push(n.to_string());
                }
            }
        }
        self.inherited_names(node, seen, out);
    }

    /// The names of the features `node` inherits through its `supertype:`/`typedBy:`/`subsets:`
    /// (its own declarations excluded).
    fn inherited_names(&self, node: Node<'a>, seen: &mut HashSet<String>, out: &mut Vec<String>) {
        seen.insert(node.key());
        let fm = &node.elem.frontmatter;
        let bases: Vec<&str> = [fm.supertype.as_ref(), fm.typed_by.as_ref()]
            .into_iter()
            .flatten()
            .flat_map(yaml_strings)
            .chain(fm.subsets.iter().flatten().map(String::as_str))
            .collect();
        for t in bases {
            if let TypeRef::Found(b) = self.resolve_type(node, t) {
                self.member_names(b, seen, out);
            }
        }
    }

    /// GH #598: the hint appended to an unresolved `redefines:` (`E113`): the features the
    /// reference may name — those of `A` for `A::x`, else those `owner` inherits — closest to the
    /// written name first by edit distance, at most eight.
    fn redefinition_hint(&self, owner: Option<&'a RawElement>, feature: Option<&'a RawElement>, r: &str) -> String {
        const SHOWN: usize = 8;
        let r = r.trim();
        let Some(scope) = feature.or(owner) else { return String::new() };
        let is_owner = |e: &RawElement| owner.is_some_and(|o| o.qualified_name == e.qualified_name);
        let is_self = |e: &RawElement| feature.is_some_and(|f| f.qualified_name == e.qualified_name);
        let feat = r.rsplit("::").next().unwrap_or(r);
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        let target = r.rsplit_once("::").and_then(|(ns, _)| match self.scoped(&scope.qualified_name, ns) {
            Some(o) if is_owner(o) || is_self(o) => None,
            Some(o) => Some(Node::local(o)),
            None => self.base_named(owner, ns),
        });
        let label = match (target, owner) {
            (Some(t), _) => {
                self.member_names(t, &mut seen, &mut names);
                format!("'{}' has", t.elem.qualified_name)
            }
            (None, Some(o)) => {
                self.inherited_names(Node::local(o), &mut seen, &mut names);
                format!("'{}' inherits", o.qualified_name)
            }
            (None, None) => return String::new(),
        };
        names.sort();
        names.dedup();
        if names.is_empty() {
            return format!("; {label} no features to redefine");
        }
        let fl = feat.to_lowercase();
        names.sort_by_cached_key(|n| (crate::hints::edit_distance(&fl, &n.to_lowercase()), n.clone()));
        let more = names.len().saturating_sub(SHOWN);
        names.truncate(SHOWN);
        let list = names.join(", ");
        if more > 0 {
            format!("; {label} {list} and {more} more")
        } else {
            format!("; {label} {list}")
        }
    }

    /// The element among `owner`'s bases (`supertype:`/`typedBy:`/`subsets:`, transitively)
    /// whose qualified name is `ns` or ends with `::ns`. Cycle-safe.
    fn base_named(&self, owner: Option<&'a RawElement>, ns: &str) -> Option<Node<'a>> {
        let owner = owner?;
        let suffix = format!("::{ns}");
        let mut seen = HashSet::from([Node::local(owner).key()]);
        let mut queue = vec![Node::local(owner)];
        while let Some(n) = queue.pop() {
            let fm = &n.elem.frontmatter;
            let bases = [fm.supertype.as_ref(), fm.typed_by.as_ref()]
                .into_iter()
                .flatten()
                .flat_map(yaml_strings)
                .chain(fm.subsets.iter().flatten().map(String::as_str));
            for t in bases {
                if let TypeRef::Found(b) = self.resolve_type(n, t) {
                    let q = &b.elem.qualified_name;
                    if q == ns || q.ends_with(&suffix) {
                        return Some(b);
                    }
                    if seen.insert(b.key()) {
                        queue.push(b);
                    }
                }
            }
        }
        None
    }

    /// Whether `owner` inherits a feature named `name` through its `supertype:`/`typedBy:`/
    /// `subsets:` (its own declarations excluded). Lenient where the inherited features cannot be
    /// enumerated: a library or unresolved base (the latter is reported by its own rule), or no
    /// base at all on a kind whose implicit library supertype (§11.4) has features of its own.
    fn owner_inherits(&self, owner: Option<&'a RawElement>, name: &str) -> bool {
        let Some(owner) = owner else { return false };
        let fm = &owner.frontmatter;
        let bases: Vec<&str> = [fm.supertype.as_ref(), fm.typed_by.as_ref()]
            .into_iter()
            .flatten()
            .flat_map(yaml_strings)
            .chain(fm.subsets.iter().flatten().map(String::as_str))
            .collect();
        if bases.is_empty() {
            return !matches!(
                fm.element_type,
                None | Some(
                    ElementType::Package
                        | ElementType::PartDef
                        | ElementType::Part
                        | ElementType::ItemDef
                        | ElementType::Item
                        | ElementType::AttributeDef
                        | ElementType::Attribute
                        | ElementType::PortDef
                        | ElementType::Port
                )
            );
        }
        let node = Node::local(owner);
        let mut seen = HashSet::from([node.key()]);
        for t in bases {
            if self.is_library_ref(t) {
                return true;
            }
            match self.resolve_type(node, t) {
                TypeRef::Found(target) => {
                    if self.has_member(target, name, &mut seen) {
                        return true;
                    }
                }
                TypeRef::Opaque | TypeRef::Unresolved => return true,
            }
        }
        false
    }

    /// `r` resolves to an inline (or inherited) feature: `Owner::feat` with a
    /// resolvable `Owner`, or — for a bare name — a member of the referencing
    /// element's owner.
    fn resolves_as_feature(&self, elem: &'a RawElement, r: &str) -> bool {
        match r.rsplit_once("::") {
            Some((owner, feat)) => {
                if self.is_library_ref(owner) {
                    return true;
                }
                match self.scoped(&elem.qualified_name, owner) {
                    Some(o) => self.has_member(Node::local(o), feat, &mut HashSet::new()),
                    None => false,
                }
            }
            None => {
                let Some(parent) = parent_qname(&elem.qualified_name) else { return false };
                let Some(owner) = self.resolver.get(self.elements, parent) else { return false };
                self.has_member(Node::local(owner), r, &mut HashSet::new())
            }
        }
    }

    /// `r` resolves through an `imports:`/`aliases:` declaration of `elem` or
    /// any enclosing namespace (§11.5 step 3c, §5.4).
    fn resolves_via_imports(&self, elem: &RawElement, r: &str) -> bool {
        let (head, rest) = match r.split_once("::") {
            Some((h, t)) => (h, Some(t)),
            None => (r, None),
        };
        let mut scope = Some(elem.qualified_name.as_str());
        while let Some(q) = scope {
            if let Some(ns) = self.resolver.get(self.elements, q) {
                let fm = &ns.frontmatter;
                for a in fm.aliases.iter().flatten() {
                    let serde_yaml::Value::Mapping(m) = a else { continue };
                    if map_str(m, "name") == Some(head) {
                        if let Some(target) = map_str(m, "for") {
                            let full = match rest {
                                Some(t) => format!("{target}::{t}"),
                                None => target.to_string(),
                            };
                            if self.scoped(q, &full).is_some()
                                || self.is_library_ref(&full)
                                || self.is_library_ref(target)
                            {
                                return true;
                            }
                        }
                    }
                }
                for imp in fm.imports.iter().flatten() {
                    let target = match imp {
                        serde_yaml::Value::String(s) => s.as_str(),
                        serde_yaml::Value::Mapping(m) => match map_str(m, "target") {
                            Some(t) => t,
                            None => continue,
                        },
                        _ => continue,
                    };
                    if self.import_provides(q, target, head, r) {
                        return true;
                    }
                }
            }
            scope = parent_qname(q);
        }
        false
    }

    /// Whether `head` is the first segment of a qualified name the model itself
    /// declares. A wildcard import of a library package must not excuse a
    /// reference into the model's own namespaces (it cannot enumerate those).
    fn names_model_namespace(&self, head: &str) -> bool {
        // A model package that reuses a standard-library package name keeps the
        // library leniency (`Calculations::Calculation` under a model
        // `Calculations/` directory), as it had before.
        if STDLIB_PACKAGES.contains(&head) {
            return false;
        }
        let prefix = format!("{head}::");
        self.elements
            .iter()
            .any(|e| e.qualified_name == head || e.qualified_name.starts_with(&prefix))
    }

    /// Whether a wildcard import of the library package `pkg` makes `r` (first
    /// segment `head`) visible. Where the package's full membership is known
    /// (`ISQ`, `SI`, `ScalarValues`, … — [`crate::units::library_member_known`]) an
    /// unknown first segment is *not* provided (GH #210); for any other library
    /// package, whose members cannot be enumerated, the import stays lenient.
    fn library_wildcard_provides(&self, pkg: &str, head: &str, r: &str, recursive: bool) -> bool {
        if self.names_model_namespace(head) {
            return false;
        }
        if !self.top_level.contains(pkg) {
            match crate::units::library_member_known(pkg, head) {
                Some(true) => return true,
                // `pkg::**` also exposes the library's nested packages.
                Some(false) => return recursive && STDLIB_PACKAGES.contains(&head),
                None => {}
            }
        }
        self.is_library_ref(&format!("{pkg}::{r}")) || self.is_library_ref(pkg)
    }

    /// Whether one `imports:` entry `target`, declared in namespace `ns`, makes
    /// the reference `r` (whose first segment is `head`) visible.
    fn import_provides(&self, ns: &str, target: &str, head: &str, r: &str) -> bool {
        let target = target.trim();
        if let Some(pkg) = target.strip_suffix("::**") {
            if self.library_wildcard_provides(pkg, head, r, true) {
                return true;
            }
            let Some(p) = self.scoped(ns, pkg) else { return false };
            let prefix = format!("{}::", p.qualified_name);
            let suffix = format!("::{r}");
            return self
                .elements
                .iter()
                .any(|e| e.qualified_name.starts_with(&prefix) && e.qualified_name.ends_with(&suffix));
        }
        if let Some(pkg) = target.strip_suffix("::*") {
            let full = format!("{pkg}::{r}");
            if self.library_wildcard_provides(pkg, head, r, false) {
                return true;
            }
            return self.scoped(ns, &full).is_some();
        }
        // Membership import: `Pkg::Name` makes `Name` visible.
        let last = target.rsplit("::").next().unwrap_or(target);
        if last != head {
            return false;
        }
        let full = match r.split_once("::") {
            Some((_, t)) => format!("{target}::{t}"),
            None => target.to_string(),
        };
        // `import ISQ::Bogus;` — a member the complete library table lacks (GH #210).
        if let Some((pkg, member)) = target.rsplit_once("::") {
            if !self.top_level.contains(pkg.split("::").next().unwrap_or(pkg))
                && crate::units::library_member_known(pkg, member) == Some(false)
            {
                return self.scoped(ns, &full).is_some();
            }
        }
        self.is_library_ref(&full) || self.is_library_ref(target) || self.scoped(ns, &full).is_some()
    }

    /// E128 — a `via:`/`to:` port or receiver chain on a send/accept step. The step
    /// is written in an action that is performed by some part, so its chain may
    /// name a port or part the action itself does not own: it resolves when it
    /// resolves as a reference, walks as a feature chain from the element, or its
    /// first segment names any element or inline member in the model (`known`).
    fn port_chain_resolves(&self, elem: &'a RawElement, chain: &str, known: &HashSet<String>) -> bool {
        let c = chain.trim();
        if c.is_empty() || self.resolves(elem, c) || self.walk_chain(elem, c).is_ok() {
            return true;
        }
        let head = c.replace("::", ".");
        let head = head.split('.').next().unwrap_or("").trim().to_string();
        head.is_empty() || head == "self" || head == "this" || known.contains(&head)
    }

    fn resolves(&self, elem: &'a RawElement, r: &str) -> bool {
        let r = r.trim();
        if r.is_empty() {
            return true;
        }
        if let Some(sib) = r.strip_prefix("./") {
            let parent = parent_qname(&elem.qualified_name).unwrap_or("");
            let full = if parent.is_empty() { sib.to_string() } else { format!("{parent}::{sib}") };
            return self.resolver.get(self.elements, &full).is_some()
                || self
                    .resolver
                    .get(self.elements, parent)
                    .is_some_and(|o| self.has_member(Node::local(o), sib, &mut HashSet::new()));
        }
        self.scoped(&elem.qualified_name, r).is_some()
            || self.is_library_ref(r)
            || self.config.peer_resolves(r)
            || self.resolves_as_feature(elem, r)
            || self.resolves_via_imports(elem, r)
    }
}

fn error(code: &'static str, file: &str, msg: String) -> Finding {
    Finding { code, file: file.to_string(), message: msg, severity: Severity::Error }
}

/// E110–E114: every unresolved `supertype:`/`typedBy:`/`subsets:`/
/// `redefines:`/`satisfies:` reference, one finding per reference. In a
/// `[repos]`-configured model an unresolved reference is `E512` instead (the
/// convention every other cross-reference field already follows, §14.4), so a
/// reference is never reported twice.
pub fn unresolved_structural_ref_findings(
    elements: &[RawElement],
    resolver: &Resolver,
    config: &ValidateConfig,
) -> Vec<Finding> {
    let ctx = Ctx {
        elements,
        resolver,
        config,
        top_level: elements
            .iter()
            .filter(|e| !e.qualified_name.is_empty())
            .map(|e| e.qualified_name.split("::").next().unwrap_or(""))
            .collect(),
    };
    let mut out = Vec::new();
    let report = |code: &'static str, field: &str, file: &str, r: &str, suffix: String| -> Finding {
        if config.has_repos() {
            error(
                "E512",
                file,
                format!("cross-repo {field} reference '{r}' resolves neither locally nor in any loaded repo{suffix}"),
            )
        } else {
            error(code, file, format!("unresolved {field} reference '{r}'{suffix}"))
        }
    };
    let mut warns: Vec<Finding> = Vec::new();
    for elem in elements {
        let fm = &elem.frontmatter;
        let file = elem.file_path.as_str();
        for s in fm.supertype.iter().flat_map(yaml_strings) {
            if !ctx.resolves(elem, s) {
                out.push(report("E110", "supertype", file, s, String::new()));
            }
        }
        // An ingested `allocation` usage is checked like any other: SysML v2
        // ingestion maps `allocation def` to `AllocationDef` (REQ-TRS-SYSMLV2-029,
        // GH #142), so its typedBy can resolve in-model.
        for s in fm.typed_by.iter().flat_map(yaml_strings) {
            if !ctx.resolves(elem, s) {
                out.push(report("E111", "typedBy", file, s, String::new()));
            }
        }
        for feat in fm.features.iter().flatten() {
            let serde_yaml::Value::Mapping(m) = feat else { continue };
            let Some(tb) = m.get(serde_yaml::Value::String("typedBy".into())) else { continue };
            let fname = map_str(m, "name").unwrap_or("?");
            for s in yaml_strings(tb) {
                if !ctx.resolves(elem, s) {
                    out.push(report("E111", "typedBy", file, s, format!(" on inline feature '{fname}'")));
                }
            }
        }
        for s in fm.subsets.iter().flatten() {
            if !ctx.resolves(elem, s) {
                out.push(report("E112", "subsets", file, s, String::new()));
            }
        }
        // GH #580: reference and cross subsetting resolve like `subsets:`. Their target is often a
        // feature chain (`references p.p1`), a path through features: its first segment is checked.
        for (field, list) in [("references", &fm.references), ("crosses", &fm.crosses)] {
            for s in list.iter().flatten() {
                let head = s.split('.').next().unwrap_or(s);
                if !ctx.resolves(elem, head) {
                    out.push(report("E112", field, file, s, String::new()));
                }
            }
        }
        // GH #598: a redefined feature is one the owner inherits, never the element itself.
        let owner = parent_qname(&elem.qualified_name).and_then(|p| resolver.get(elements, p));
        for s in fm.redefines.iter().flat_map(yaml_strings) {
            if !ctx.redefinition_resolves(owner, Some(elem), s) {
                let hint = ctx.redefinition_hint(owner, Some(elem), s);
                out.push(report("E113", "redefines", file, s, hint));
            }
        }
        // GH #201 — inline-feature `redefines:`/`subsets:`, `dependsOn:`, `imports:`
        // and `aliases:` targets.
        for feat in fm.features.iter().flatten() {
            let serde_yaml::Value::Mapping(m) = feat else { continue };
            let fname = map_str(m, "name").unwrap_or("?");
            if let Some(v) = m.get(serde_yaml::Value::String("redefines".into())) {
                // GH #598: resolved among the features `elem` inherits, never the entry itself
                // or another entry of `elem`.
                for s in yaml_strings(v) {
                    if !ctx.redefinition_resolves(Some(elem), None, s) {
                        let hint = ctx.redefinition_hint(Some(elem), None, s);
                        out.push(report("E113", "redefines", file, s, format!(" on inline feature '{fname}'{hint}")));
                    }
                }
            }
            if let Some(v) = m.get(serde_yaml::Value::String("subsets".into())) {
                for s in yaml_strings(v) {
                    if !ctx.resolves(elem, s) && !ctx.inherited_by_element(elem, s) {
                        out.push(report("E112", "subsets", file, s, format!(" on inline feature '{fname}'")));
                    }
                }
            }
        }
        // `connections:` endpoints, plus the `from`/`to` of `flowConnections:` and the
        // `after`/`before` of `successionConnections:` on a structural element (a
        // behavioral element's own flow/succession endpoints are E116's, GH #207).
        let behavioral_owner = matches!(
            fm.element_type,
            Some(
                ElementType::ActionDef | ElementType::Action | ElementType::UseCaseDef | ElementType::UseCase
                    | ElementType::CaseDef | ElementType::Case | ElementType::AnalysisCaseDef
                    | ElementType::AnalysisCase | ElementType::VerificationCaseDef | ElementType::VerificationCase
            )
        );
        let mut chains: Vec<String> = Vec::new();
        {
            for entry in fm.connections.iter().flatten() {
                let Some(parsed) = crate::connections::parse_entry(entry) else { continue };
                chains.extend(parsed.endpoints.into_iter().map(|ep| ep.chain));
            }
            if !behavioral_owner {
                for (list, keys) in [
                    (fm.flow_connections.as_deref(), ["from", "to"]),
                    (fm.succession_connections.as_deref(), ["after", "before"]),
                ] {
                    for v in list.unwrap_or(&[]) {
                        let serde_yaml::Value::Mapping(m) = v else { continue };
                        chains.extend(keys.iter().filter_map(|k| map_str(m, k)).map(str::to_string));
                    }
                }
            }
        }
        for c in chains.iter().map(|c| c.trim()) {
            if c.is_empty() || ctx.resolves(elem, c) {
                continue;
            }
            // An ingested endpoint is owner-qualified (`Owner::a::b::c`, GH #206); the walk
            // starts at the owner, so drop that prefix.
            let owner_prefix = format!("{}::", elem.qualified_name);
            let rel = c.strip_prefix(owner_prefix.as_str()).unwrap_or(c);
            if let Err(seg) = ctx.walk_chain(elem, rel) {
                let head = rel.replace("::", ".");
                if head.split('.').next().map(str::trim) == Some(seg.as_str()) {
                    // Always E127, `[repos]` or not: a member of the holding element
                    // is never a cross-repo reference (REQ-TRS-REPO-002).
                    out.push(error("E127", file, e127_message(&ctx, elem, c, &seg)));
                } else {
                    // The owning part exists but the port named after it is not found on
                    // it: models often wire a sibling port loosely, so advise only.
                    warns.push(Finding {
                        code: "W056",
                        file: file.to_string(),
                        message: format!("connection endpoint '{c}': '{seg}' is not a member of the element it is looked up in"),
                        severity: Severity::Warning,
                    });
                }
            }
        }
        // W059 — a `visibility: private` element referenced from outside the
        // namespace that owns it.
        {
            let mut private_refs: Vec<&str> = fm.supertype.iter().flat_map(yaml_strings).collect();
            private_refs.extend(fm.typed_by.iter().flat_map(yaml_strings));
            for feat in fm.features.iter().flatten() {
                if let serde_yaml::Value::Mapping(m) = feat {
                    if let Some(tb) = map_str(m, "typedBy") {
                        private_refs.push(tb);
                    }
                }
            }
            for r in private_refs {
                let Some(t) = ctx.scoped(&elem.qualified_name, r) else { continue };
                if t.frontmatter.visibility.as_deref() != Some("private") {
                    continue;
                }
                let owner = parent_qname(&t.qualified_name).unwrap_or("");
                let inside = owner.is_empty()
                    || elem.qualified_name == owner
                    || elem.qualified_name.starts_with(&format!("{owner}::"));
                if !inside {
                    warns.push(Finding {
                        code: "W059",
                        file: file.to_string(),
                        message: format!("'{r}' is `visibility: private` in '{owner}' and is referenced from outside it"),
                        severity: Severity::Warning,
                    });
                }
            }
        }
        for s in fm.depends_on.iter().flatten() {
            if !ctx.resolves(elem, s) {
                out.push(report("E126", "dependsOn", file, s, String::new()));
            }
        }
        for imp in fm.imports.iter().flatten() {
            let target = match imp {
                serde_yaml::Value::String(s) => Some(s.as_str()),
                serde_yaml::Value::Mapping(m) => map_str(m, "target"),
                _ => None,
            };
            let Some(t) = target.map(str::trim) else { continue };
            let pkg = t.strip_suffix("::**").or_else(|| t.strip_suffix("::*")).unwrap_or(t);
            let library_pkg = {
                let head = pkg.split("::").next().unwrap_or(pkg);
                STDLIB_PACKAGES.contains(&head) && !ctx.top_level.contains(head)
            };
            if !pkg.is_empty() && !library_pkg && !ctx.resolves(elem, pkg) {
                out.push(report("E126", "imports", file, t, String::new()));
            }
        }
        for a in fm.aliases.iter().flatten() {
            let serde_yaml::Value::Mapping(m) = a else { continue };
            if let Some(t) = map_str(m, "for") {
                if !ctx.resolves(elem, t) {
                    out.push(report("E126", "aliases", file, t, format!(" (alias '{}')", map_str(m, "name").unwrap_or("?"))));
                }
            }
        }
        // satisfies: resolved exactly as the satisfiedBy index resolves it. In a
        // `[repos]` model the existing satisfies check already reports E512.
        if !config.has_repos() {
            for s in fm.satisfies.iter().flatten() {
                if resolver.resolve_ref(elements, s).is_none() {
                    out.push(report("E114", "satisfies", file, s, String::new()));
                }
            }
        }
    }
    out.extend(warns);
    out
}

/// Closed vocabularies of the behavior schema (spec §8.7).
const SUB_ACTION_KINDS: &[&str] = &[
    "Action", "PerformAction", "SendAction", "AcceptAction", "AssignmentAction", "IfAction",
    "LoopAction", "TerminateAction", "DecisionNode", "ForkNode", "JoinNode", "MergeNode",
];
const CONTROL_NODE_KINDS: &[&str] = &["DecisionNode", "ForkNode", "JoinNode", "MergeNode"];
const LOOP_KINDS: &[&str] = &["while", "until", "for", "loop"];
const PARAM_DIRECTIONS: &[&str] = &["in", "out", "inout", "return"];

/// Every sub-action mapping reachable from `list` through `then:`/`else:`/
/// `body:`/`subActions:`.
fn walk_sub_actions<'v>(list: &'v [serde_yaml::Value], out: &mut Vec<&'v serde_yaml::Mapping>) {
    for v in list {
        let serde_yaml::Value::Mapping(m) = v else { continue };
        out.push(m);
        for key in ["then", "else", "body", "subActions"] {
            if let Some(serde_yaml::Value::Sequence(inner)) = m.get(serde_yaml::Value::String(key.into())) {
                walk_sub_actions(inner, out);
            }
        }
    }
}

/// Every state mapping reachable from `list` through nested `subStates:`.
fn walk_states<'v>(list: &'v [serde_yaml::Value], out: &mut Vec<&'v serde_yaml::Mapping>) {
    for v in list {
        let serde_yaml::Value::Mapping(m) = v else { continue };
        out.push(m);
        if let Some(serde_yaml::Value::Sequence(inner)) = m.get(serde_yaml::Value::String("subStates".into())) {
            walk_states(inner, out);
        }
    }
}

fn map_seq<'a>(m: &'a serde_yaml::Mapping, k: &str) -> &'a [serde_yaml::Value] {
    match m.get(serde_yaml::Value::String(k.to_string())) {
        Some(serde_yaml::Value::Sequence(s)) => s,
        _ => &[],
    }
}

/// `E115` — an unresolved reference in a behavior field (sub-action/parameter
/// `typedBy`, `payload`, `includes`, `extends[].target`, `subject`, `result`,
/// `returnType`); `E116` — a succession/binding/flow endpoint whose first
/// segment names no sub-action, control node or parameter of the element;
/// `E117` — a value outside a behavior field's closed vocabulary (sub-action
/// or control-node `kind`, `loopKind`, parameter `direction`). GH #199.
pub fn behavior_ref_findings(
    elements: &[RawElement],
    resolver: &Resolver,
    config: &ValidateConfig,
) -> Vec<Finding> {
    let ctx = Ctx {
        elements,
        resolver,
        config,
        top_level: elements
            .iter()
            .filter(|e| !e.qualified_name.is_empty())
            .map(|e| e.qualified_name.split("::").next().unwrap_or(""))
            .collect(),
    };
    let mut out = Vec::new();
    // GH #581 (REQ-TRS-SYSMLV2-113): an element's child elements, by qualified name -- a succession
    // endpoint may name one (a case's `then action a { … }` is its child `Action`).
    let qnames: HashSet<&str> = elements.iter().map(|e| e.qualified_name.as_str()).collect();
    // Every name a send/accept `via:`/`to:` chain may start with: any element's own
    // name or any inline member name (ports, parts, features) anywhere in the model.
    let mut known_names: HashSet<String> = HashSet::new();
    for e in elements {
        if let Some(last) = e.qualified_name.rsplit("::").next().filter(|l| !l.is_empty()) {
            known_names.insert(last.to_string());
        }
        for v in inline_member_lists(e) {
            if let serde_yaml::Value::Mapping(m) = v {
                if let Some(n) = map_str(m, "name") {
                    known_names.insert(n.to_string());
                }
            }
        }
    }
    for elem in elements {
        let fm = &elem.frontmatter;
        let file = elem.file_path.as_str();
        // A Diagram's `subject:` is checked by the diagram rules (it may name a bare directory).
        if matches!(fm.element_type, Some(crate::element::ElementType::Diagram)) {
            continue;
        }
        // An FMEAEntry's `ref:` (stored as `subject`) is reported once, as `W904`
        // (GH #218) — not also as a behavior-field `E115`.
        if matches!(fm.element_type, Some(crate::element::ElementType::FMEAEntry)) {
            continue;
        }
        // GH #207 — `via:`/`to:` chains of send/accept steps and of state-transition
        // `accept:` triggers must name something that exists.
        {
            let mut chains: Vec<(String, String)> = Vec::new();
            let mut all_subs: Vec<&serde_yaml::Mapping> = Vec::new();
            walk_sub_actions(fm.sub_actions.as_deref().unwrap_or(&[]), &mut all_subs);
            for m in &all_subs {
                let n = map_str(m, "name").unwrap_or("?");
                let keys: &[&str] = match map_str(m, "kind") {
                    Some("SendAction") => &["via", "to"],
                    Some("AcceptAction") => &["via"],
                    _ => &[],
                };
                for k in keys {
                    if let Some(c) = map_str(m, k) {
                        chains.push((format!("sub-action '{n}' `{k}`"), c.to_string()));
                    }
                }
            }
            let mut states: Vec<&serde_yaml::Mapping> = Vec::new();
            walk_states(fm.sub_states.as_deref().unwrap_or(&[]), &mut states);
            let mut transitions: Vec<&serde_yaml::Value> = fm.transitions.iter().flatten().collect();
            for st in &states {
                transitions.extend(map_seq(st, "transitions"));
            }
            for t in transitions {
                let serde_yaml::Value::Mapping(tm) = t else { continue };
                if let Some(serde_yaml::Value::Mapping(acc)) = tm.get(serde_yaml::Value::String("accept".into())) {
                    if let Some(c) = map_str(acc, "via") {
                        chains.push(("transition accept `via`".to_string(), c.to_string()));
                    }
                }
            }
            for (what, c) in chains {
                if ctx.port_chain_resolves(elem, &c, &known_names) {
                    continue;
                }
                if config.has_repos() {
                    out.push(error(
                        "E512",
                        file,
                        format!("cross-repo {what} reference '{c}' resolves neither locally nor in any loaded repo"),
                    ));
                } else {
                    out.push(error(
                        "E128",
                        file,
                        format!("{what} chain '{c}' names no port, part or feature in the model"),
                    ));
                }
            }
        }
        let empty: Vec<serde_yaml::Value> = Vec::new();
        let subs_list = fm.sub_actions.as_ref().unwrap_or(&empty);
        let nodes = fm.control_nodes.as_ref().unwrap_or(&empty);
        let params = fm.parameters.as_ref().unwrap_or(&empty);
        let has_refs = fm.includes.is_some()
            || fm.extends.is_some()
            || fm.subject.is_some()
            || fm.result_type.is_some()
            || fm.return_type.is_some();
        if subs_list.is_empty() && nodes.is_empty() && params.is_empty() && !has_refs
            && fm.succession_connections.is_none()
            && fm.binding_connections.is_none()
        {
            continue;
        }
        let mut unresolved = |what: &str, r: &str| {
            let r = r.trim();
            if !r.is_empty() && !ctx.resolves(elem, r) {
                let mut msg = format!("unresolved {what} reference '{r}'");
                if config.has_repos() {
                    msg = format!("cross-repo {what} reference '{r}' resolves neither locally nor in any loaded repo");
                    out.push(error("E512", file, msg));
                } else {
                    out.push(error("E115", file, msg));
                }
            }
        };
        let mut subs: Vec<&serde_yaml::Mapping> = Vec::new();
        walk_sub_actions(subs_list, &mut subs);
        let mut names: HashSet<&str> = HashSet::new();
        let mut bad: Vec<String> = Vec::new();
        let check_param = |m: &serde_yaml::Mapping, owner: &str, unresolved: &mut dyn FnMut(&str, &str), bad: &mut Vec<String>| {
            if let Some(t) = map_str(m, "typedBy") {
                unresolved(&format!("{owner} parameter typedBy"), t);
            }
            if let Some(d) = map_str(m, "direction") {
                if !PARAM_DIRECTIONS.contains(&d) {
                    bad.push(format!("parameter direction '{d}' on {owner} (expected in, out, inout or return)"));
                }
            }
        };
        for v in params {
            if let serde_yaml::Value::Mapping(m) = v {
                if let Some(n) = map_str(m, "name") {
                    names.insert(n);
                }
                check_param(m, "element", &mut unresolved, &mut bad);
            }
        }
        for v in nodes {
            let serde_yaml::Value::Mapping(m) = v else { continue };
            let n = map_str(m, "name").unwrap_or("?");
            names.insert(n);
            match map_str(m, "kind") {
                Some(k) if CONTROL_NODE_KINDS.contains(&k) => {}
                Some(k) => bad.push(format!("control node '{n}' kind '{k}' (expected {})", CONTROL_NODE_KINDS.join(", "))),
                None => {}
            }
            for p in map_seq(m, "parameters") {
                if let serde_yaml::Value::Mapping(pm) = p {
                    check_param(pm, &format!("control node '{n}'"), &mut unresolved, &mut bad);
                }
            }
        }
        for m in &subs {
            let n = map_str(m, "name").unwrap_or("?");
            names.insert(n);
            if let Some(t) = map_str(m, "typedBy") {
                unresolved(&format!("sub-action '{n}' typedBy"), t);
            }
            // GH #568: `subsets:` names the action this step subsets; a dotted feature chain
            // (`vehicle.drive`) is a path through features, not a model reference.
            if let Some(v) = m.get(serde_yaml::Value::String("subsets".into())) {
                for t in yaml_strings(v).into_iter().filter(|t| !t.contains('.')) {
                    unresolved(&format!("sub-action '{n}' subsets"), t);
                }
            }
            if let Some(t) = map_str(m, "payload") {
                unresolved(&format!("sub-action '{n}' payload"), t);
            }
            if let Some(k) = map_str(m, "kind") {
                if !SUB_ACTION_KINDS.contains(&k) {
                    bad.push(format!("sub-action '{n}' kind '{k}' (expected {})", SUB_ACTION_KINDS.join(", ")));
                }
            }
            if let Some(k) = map_str(m, "loopKind") {
                if !LOOP_KINDS.contains(&k) {
                    bad.push(format!("sub-action '{n}' loopKind '{k}' (expected while, until, for or loop)"));
                } else if k == "loop" && m.contains_key(serde_yaml::Value::String("condition".into())) {
                    // GH #580: `loop` repeats with no condition; a conditioned loop is `while`/`until`.
                    bad.push(format!("sub-action '{n}' loopKind 'loop' with a condition (an unconditional loop has none; use while or until)"));
                }
            }
            for p in map_seq(m, "parameters") {
                if let serde_yaml::Value::Mapping(pm) = p {
                    // Invocation bindings (`{name, value}`) carry no typedBy/direction.
                    check_param(pm, &format!("sub-action '{n}'"), &mut unresolved, &mut bad);
                }
            }
        }
        for s in fm.includes.iter().flatten() {
            unresolved("includes", s);
        }
        for e in fm.extends.iter().flatten() {
            if let serde_yaml::Value::Mapping(m) = e {
                if let Some(t) = map_str(m, "target") {
                    unresolved("extends target", t);
                }
            }
        }
        if let Some(s) = &fm.subject {
            unresolved("subject", s);
        }
        if let Some(s) = &fm.result_type {
            unresolved("result", s);
        }
        if let Some(s) = &fm.return_type {
            unresolved("returnType", s);
        }
        // Endpoint chains: the first segment must name something the element owns.
        // An element that declares no sub-actions, control nodes or parameters has no
        // names to check against (steps may live only in its prose).
        let has_names = !names.is_empty();
        let mut endpoint = |what: &str, chain: Option<&str>| {
            let Some(c) = chain else { return };
            if !has_names {
                return;
            }
            let head = c.trim().split(['.', ':']).next().unwrap_or("").trim();
            if head.is_empty() || names.contains(head) || head == "self" || head == "this" {
                return;
            }
            // GH #581 (REQ-TRS-SYSMLV2-113): `start`/`done` are the standard start and end of every
            // action and case (`first start then a;`), and a child element is a node of the flow.
            if matches!(head, "start" | "done") || qnames.contains(format!("{}::{head}", elem.qualified_name).as_str()) {
                return;
            }
            out.push(error(
                "E116",
                file,
                format!("{what} '{c}' names no sub-action, control node or parameter of this element"),
            ));
        };
        use crate::element::ElementType as T;
        let behavioral = matches!(
            fm.element_type,
            Some(T::ActionDef | T::Action | T::UseCaseDef | T::UseCase | T::CaseDef | T::Case
                | T::AnalysisCaseDef | T::AnalysisCase | T::VerificationCaseDef | T::VerificationCase)
        );
        for v in fm.succession_connections.iter().flatten().filter(|_| behavioral) {
            if let serde_yaml::Value::Mapping(m) = v {
                endpoint("succession `after`", map_str(m, "after"));
                endpoint("succession `before`", map_str(m, "before"));
            }
        }
        for v in fm.binding_connections.iter().flatten().filter(|_| behavioral) {
            if let serde_yaml::Value::Mapping(m) = v {
                endpoint("binding `left`", map_str(m, "left"));
                endpoint("binding `right`", map_str(m, "right"));
            }
        }
        if matches!(
            fm.element_type,
            Some(crate::element::ElementType::ActionDef) | Some(crate::element::ElementType::Action)
        ) {
            for v in fm.flow_connections.iter().flatten() {
                if let serde_yaml::Value::Mapping(m) = v {
                    endpoint("flow `from`", map_str(m, "from"));
                    endpoint("flow `to`", map_str(m, "to"));
                }
            }
        }
        for b in bad {
            out.push(error("E117", file, format!("invalid value: {b}")));
        }
    }
    out
}

/// The `E127` message (REQ-TRS-FMT-003): where the endpoint was looked up, what is there, and,
/// for a `Connection` directly under a package, where the connection belongs.
fn e127_message(ctx: &Ctx, elem: &RawElement, chain: &str, seg: &str) -> String {
    const SHOWN: usize = 12;
    let mut msg = format!(
        "unresolved connection endpoint reference '{chain}': '{seg}' is not a member of '{}', the element it is looked up in",
        elem.qualified_name
    );
    let members = ctx.members_of(elem);
    if members.is_empty() {
        msg.push_str("; it has no members");
    } else {
        let shown: Vec<&str> = members.iter().take(SHOWN).map(String::as_str).collect();
        let more = if members.len() > SHOWN { format!(", … ({} more)", members.len() - SHOWN) } else { String::new() };
        msg.push_str(&format!("; its members are {}{more}", shown.join(", ")));
    }
    let under_package = parent_qname(&elem.qualified_name)
        .and_then(|p| ctx.resolver.get(ctx.elements, p))
        .is_some_and(|o| matches!(o.frontmatter.element_type, None | Some(ElementType::Package | ElementType::LibraryPackage | ElementType::Namespace)));
    if under_package && matches!(elem.frontmatter.element_type, Some(ElementType::Connection | ElementType::Interface | ElementType::Flow)) {
        msg.push_str(
            ". A connection directly under a package looks its endpoints up in itself: put it in the \
             `connections:` of the part that owns both ends (`from: a.p`, `to: b.q`)",
        );
    }
    msg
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
        let mut c: Vec<_> = unresolved_structural_ref_findings(elements, &resolver, &ValidateConfig::default())
            .into_iter()
            .map(|f| f.code)
            .collect();
        c.sort();
        c
    }

    fn e113_messages(elements: &[RawElement]) -> Vec<String> {
        let resolver = Resolver::new(elements);
        unresolved_structural_ref_findings(elements, &resolver, &ValidateConfig::default())
            .into_iter()
            .filter(|f| f.code == "E113")
            .map(|f| format!("{}: {}", f.file, f.message))
            .collect()
    }

    fn e127_messages(elements: &[RawElement]) -> Vec<String> {
        let resolver = Resolver::new(elements);
        unresolved_structural_ref_findings(elements, &resolver, &ValidateConfig::default())
            .into_iter()
            .filter(|f| f.code == "E127")
            .map(|f| f.message)
            .collect()
    }

    // TC-TRS-FMT-003 (REQ-TRS-FMT-003)
    #[test]
    fn e127_names_the_lookup_element_and_its_members() {
        let els = vec![
            elem("P", "type: Package"),
            elem("P::Port", "type: PortDef"),
            elem("P::Ctl", "type: PartDef\nfeatures:\n  - name: rangeIn\n    type: Port\n    typedBy: P::Port\n"),
            elem(
                "P::Sys",
                "type: PartDef\nfeatures:\n  - name: controller\n    type: Part\n    typedBy: P::Ctl\n  - name: radar\n    type: Part\n    typedBy: P::Ctl\nconnections:\n  - from: ctrl.rangeIn\n    to: radar.rangeIn\n",
            ),
        ];
        let m = e127_messages(&els);
        assert_eq!(m.len(), 1, "{m:?}");
        assert!(m[0].contains("'P::Sys'") && m[0].contains("its members are controller, radar"), "{m:?}");
        assert!(!m[0].contains("directly under a package"), "{m:?}");
    }

    // TC-TRS-FMT-003 (REQ-TRS-FMT-003)
    #[test]
    fn e127_on_package_level_connection_says_where_it_belongs() {
        let els = vec![
            elem("P", "type: Package"),
            elem("P::RangeConnection", "type: Connection\nconnections:\n  - from: controller::rangeIn\n    to: radar.rangeOut\n"),
        ];
        let m = e127_messages(&els);
        assert!(!m.is_empty(), "{m:?}");
        assert!(m[0].contains("'P::RangeConnection'") && m[0].contains("no members"), "{m:?}");
        assert!(m[0].contains("directly under a package") && m[0].contains("`connections:` of the part"), "{m:?}");
    }

    #[test]
    fn every_field_reports_its_own_code() {
        let els = vec![
            elem("P", "type: Package"),
            elem(
                "P::W",
                "type: PartDef\nsupertype: Nope::A\nfeatures:\n  - name: f\n    typedBy: Nope::F\n",
            ),
            elem(
                "P::w",
                "type: Part\ntypedBy: Nope::D\nsubsets: [Nope::S]\nredefines: Nope::R\nsatisfies: [REQ-NOPE-001]\n",
            ),
        ];
        assert_eq!(codes(&els), vec!["E110", "E111", "E111", "E112", "E113", "E114"]);
    }

    #[test]
    fn scoped_sibling_feature_import_alias_and_library_refs_resolve() {
        let els = vec![
            elem("", "type: Package\nimports:\n  - ISQ::*\n"),
            elem("P", "type: Package\naliases:\n  - name: EDef\n    for: P::Q::Engine\n"),
            elem("P::Q", "type: Package"),
            elem(
                "P::Q::Engine",
                "type: PartDef\nsupertype: Parts::Part\nfeatures:\n  - name: mass\n    typedBy: ISQ::MassValue\n  - name: n\n    typedBy: ScalarValues::Real\n",
            ),
            elem("P::Q::Turbo", "type: PartDef\nsupertype: Engine\nfeatures:\n  - name: t\n    typedBy: TorqueValue\n"),
            elem("P::e", "type: Part\ntypedBy: EDef\nsubsets: [./f]\nredefines: P::Q::Engine::mass\n"),
            elem("P::f", "type: Part\ntypedBy: P::Q::Engine\n"),
            elem("P::f::g", "type: Part\nredefines: mass\n"),
            elem("P::link", "type: Connection\ntypedBy: Link\n"),
        ];
        assert!(codes(&els).is_empty(), "{:?}", codes(&els));
    }

    #[test]
    fn model_package_shadows_a_library_package_name() {
        // A model that declares its own top-level `Requirements` package gets
        // no library leniency for `Requirements::…`.
        let els = vec![
            elem("Requirements", "type: Package"),
            elem("X", "type: PartDef\nsupertype: Requirements::Missing\n"),
        ];
        assert_eq!(codes(&els), vec!["E110"]);
    }

    #[test]
    fn inherited_feature_through_supertype_chain_resolves() {
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - name: speed\n"),
            elem("B", "type: PartDef\nsupertype: A\n"),
            elem("C", "type: PartDef\nsupertype: B\n"),
            elem("C::s", "type: Part\nredefines: speed\n"),
            elem("D", "type: PartDef\nsupertype: E\n"),
            elem("E", "type: PartDef\nsupertype: D\n"),
            elem("E::x", "type: Part\nredefines: nothing\n"),
        ];
        // The D/E supertype cycle terminates and still reports the missing feature.
        assert_eq!(codes(&els), vec!["E113"]);
    }

    #[test]
    fn library_wildcard_import_does_not_excuse_a_model_namespace_reference() {
        // GH #198: `imports: [ISQ::*]` must not silence unresolved references
        // into the model's own packages.
        let els = vec![
            elem("P", "type: Package\nimports:\n  - ISQ::*\n"),
            elem("P::A", "type: PartDef\nsupertype: P::Nope\n"),
            elem("P::B", "type: PartDef\nfeatures:\n  - name: m\n    typedBy: MassValue\n"),
        ];
        assert_eq!(codes(&els), vec!["E110"]);
    }

    fn typed_by_under_import(import: &str, name: &str) -> Vec<&'static str> {
        let els = vec![
            elem("P", &format!("type: Package\nimports:\n  - {import}\n")),
            elem("P::A", &format!("type: PartDef\nfeatures:\n  - name: m\n    typedBy: {name}\n")),
        ];
        codes(&els)
    }

    #[test]
    fn gh210_unknown_bare_name_under_complete_library_wildcard_is_reported() {
        // Known members stay clean (real ISQ/SI/ScalarValues/Base names).
        for (imp, n) in [
            ("ISQ::*", "MassValue"),
            ("ISQ::*", "TemperatureDifferenceValue"),
            ("ISQ::*", "ElectricPotentialDifferenceValue"),
            ("ISQ::**", "LengthValue"),
            ("SI::*", "kilogram"),
            ("SI::*", "MassValue"),
            ("SI::*", "kilo"),
            ("SIPrefixes::*", "milli"),
            ("ScalarValues::*", "Positive"),
            ("Base::*", "Anything"),
            ("ISQMechanics::*", "ForceValue"),
        ] {
            let c = typed_by_under_import(imp, n);
            assert!(c.is_empty(), "{imp} {n}: {c:?}");
        }
        // Unknown names are now E111.
        for (imp, n) in [
            ("ISQ::*", "NoSuchQuantityValue"),
            ("ISQ::**", "NoSuchQuantityValue"),
            ("SI::*", "furlongs"),
            ("SIPrefixes::*", "MassValue"),
            ("ScalarValues::*", "Floaty"),
            ("Base::*", "Nothing"),
        ] {
            assert_eq!(typed_by_under_import(imp, n), vec!["E111"], "{imp} {n}");
        }
    }

    #[test]
    fn gh210_membership_import_of_unknown_library_member_is_reported() {
        assert!(typed_by_under_import("ISQ::MassValue", "MassValue").is_empty());
        assert_eq!(typed_by_under_import("ISQ::Bogus", "Bogus"), vec!["E111"]);
    }

    #[test]
    fn gh210_unenumerated_library_wildcards_stay_lenient() {
        // Packages whose membership is not tabulated keep the old leniency.
        assert!(typed_by_under_import("Parts::*", "Part").is_empty());
        assert!(typed_by_under_import("Parts::*", "Anything").is_empty());
        assert!(typed_by_under_import("Actions::*", "Whatever").is_empty());
    }

    #[test]
    fn gh210_model_package_named_isq_keeps_old_behaviour() {
        let els = vec![
            elem("ISQ", "type: Package"),
            elem("ISQ::Mine", "type: PartDef"),
            elem("P", "type: Package\nimports:\n  - ISQ::*\n"),
            elem("P::A", "type: PartDef\nsupertype: Mine\n"),
        ];
        assert!(codes(&els).is_empty(), "{:?}", codes(&els));
    }

    #[test]
    fn gh210_library_member_tables_cover_the_standard_library() {
        use crate::units::library_member_known as k;
        assert_eq!(k("ISQ", "MassValue"), Some(true));
        assert_eq!(k("ISQ", "Zzz"), Some(false));
        assert_eq!(k("SI", "N"), Some(true));
        assert_eq!(k("SI", "Zzz"), Some(false));
        assert_eq!(k("ScalarValues", "Positive"), Some(true));
        assert_eq!(k("Parts", "Part"), None);
        assert!(crate::units::isq_name_known("ISQ::ElectricPotentialDifferenceValue") == Some(true));
    }

    fn behavior_codes(elements: &[RawElement]) -> Vec<&'static str> {
        let resolver = Resolver::new(elements);
        let mut c: Vec<_> = behavior_ref_findings(elements, &resolver, &ValidateConfig::default())
            .into_iter()
            .map(|f| f.code)
            .collect();
        c.sort();
        c
    }

    #[test]
    fn behavior_fields_resolve_and_valid_model_is_clean() {
        let els = vec![
            elem("B", "type: Package"),
            elem("B::Move", "type: ActionDef"),
            elem("T", "type: Package"),
            elem("T::Sig", "type: ItemDef"),
            elem("S", "type: PartDef\nfeatures:\n  - {name: port, type: Port}\n"),
            elem(
                "B::Serve",
                "type: ActionDef\nparameters:\n  - {name: p, typedBy: T::Sig, direction: in}\n\
                 subActions:\n  - {name: a, kind: PerformAction, typedBy: B::Move}\n  - {name: s, kind: SendAction, payload: T::Sig, via: port}\n  - name: l\n    kind: LoopAction\n    loopKind: while\n    body:\n      - {name: inner, kind: Action}\n\
                 controlNodes:\n  - {name: f, kind: ForkNode}\nsuccessionConnections:\n  - {after: a, before: f}\n  - {after: f, before: inner}\nbindingConnections:\n  - {left: a.x, right: p}\n",
            ),
            elem("B::UC", "type: UseCaseDef\nsubject: S\nincludes: [B::Move]\nextends:\n  - {target: B::Move}\n"),
        ];
        assert!(behavior_codes(&els).is_empty(), "{:?}", behavior_codes(&els));
    }

    #[test]
    fn dangling_behavior_references_are_e115() {
        let els = vec![
            elem(
                "A",
                "type: ActionDef\nparameters:\n  - {name: p, typedBy: Nope::P, direction: in}\nsubActions:\n  - {name: a, typedBy: Nope::X}\n  - {name: s, kind: SendAction, payload: Nope::Y}\n",
            ),
            elem("U", "type: UseCaseDef\nsubject: Nope::S\nincludes: [Nope::I]\nextends:\n  - {target: Nope::T}\nresult: Nope::R\n"),
        ];
        assert_eq!(behavior_codes(&els), vec!["E115"; 7]);
    }

    #[test]
    fn dangling_succession_and_binding_endpoints_are_e116() {
        let els = vec![elem(
            "A",
            "type: ActionDef\nsubActions:\n  - {name: a}\nsuccessionConnections:\n  - {after: a, before: ghost}\nbindingConnections:\n  - {left: nothing.x, right: a}\n",
        )];
        assert_eq!(behavior_codes(&els), vec!["E116", "E116"]);
    }

    #[test]
    fn closed_vocabularies_are_e117() {
        let els = vec![elem(
            "A",
            "type: ActionDef\nparameters:\n  - {name: p, direction: sideways}\nsubActions:\n  - {name: a, kind: Bogus}\n  - {name: l, kind: LoopAction, loopKind: whilst}\ncontrolNodes:\n  - {name: n, kind: Flibber}\n",
        )];
        assert_eq!(behavior_codes(&els), vec!["E117"; 4]);
    }

    #[test]
    fn part_binding_connections_are_not_behavior_endpoints() {
        let els = vec![elem("P", "type: PartDef\nbindingConnections:\n  - {left: a.x, right: y}\n")];
        assert!(behavior_codes(&els).is_empty());
    }

    #[test]
    fn imports_aliases_depends_on_and_inline_redefinitions_are_checked() {
        // GH #201.
        let els = vec![
            elem("P", "type: Package\nimports:\n  - Nowhere::*\n  - P::Q\naliases:\n  - {name: Z, for: P::Nothing}\n  - {name: Y, for: P::Q}\n"),
            elem("P::Q", "type: PartDef\nfeatures:\n  - {name: mass}\n"),
            elem(
                "P::R",
                "type: PartDef\nsupertype: P::Q\ndependsOn: [P::Missing, P::Q]\nfeatures:\n  - {name: mass, redefines: mass}\n  - {name: bad, redefines: nope}\n  - {name: s, subsets: ghost}\n",
            ),
        ];
        assert_eq!(codes(&els), vec!["E112", "E113", "E126", "E126", "E126"]);
    }

    #[test]
    fn connection_endpoint_chains_are_walked() {
        let els = vec![
            elem("PD", "type: PortDef\nfeatures:\n  - {name: tx}\n"),
            elem("Eng", "type: PartDef\nfeatures:\n  - {name: out, type: Port, typedBy: PD}\n"),
            elem(
                "Sys",
                "type: PartDef\nfeatures:\n  - {name: e, type: Part, typedBy: Eng}\nconnections:\n  - {from: e.out.tx, to: e.out}\n  - {from: e.nope, to: e.out}\n  - {from: ghost.p, to: e.out}\n  - {from: e.out.zz, to: e.out}\n",
            ),
        ];
        assert_eq!(codes(&els), vec!["E127", "W056", "W056"]);
    }

    /// A composition with one `[repos]` peer `sensing` mounted at `Sensing`.
    fn peer_config() -> ValidateConfig {
        let peer = vec![
            elem("SensingModule", "type: Package"),
            elem("SensingModule::SensorBase", "type: PartDef\nfeatures:\n  - {name: status, kind: port}\n"),
            elem(
                "SensingModule::SensorUnit",
                "type: PartDef\nsupertype: SensingModule::SensorBase\nfeatures:\n  - {name: command, kind: port}\n",
            ),
            elem("SensingModule::Board", "type: PartDef\ntypedBy: SensingModule::Elsewhere\n"),
            elem("SensingModule::Leaf", "type: PartDef\n"),
        ];
        ValidateConfig {
            repos: vec![LoadedRepo::in_memory("sensing", peer)],
            repo_mounts: vec![crate::config::RepoMount {
                alias: "sensing".into(),
                mount: "Sensing".into(),
                peer_qname: "SensingModule".into(),
            }],
            ..Default::default()
        }
    }

    fn codes_with(elements: &[RawElement], config: &ValidateConfig) -> Vec<(&'static str, String)> {
        let resolver = Resolver::new(elements);
        let mut c: Vec<_> = unresolved_structural_ref_findings(elements, &resolver, config)
            .into_iter()
            .map(|f| (f.code, f.message))
            .collect();
        c.sort();
        c
    }

    #[test]
    fn repo_002_connection_chain_continues_into_a_peer_type() {
        let cfg = peer_config();
        let hub = |conns: &str| {
            vec![elem(
                "Hub",
                &format!(
                    "type: PartDef\nfeatures:\n  - {{name: command, kind: port}}\n  - {{name: sensing, kind: part, typedBy: Sensing::SensorUnit}}\n  - {{name: board, kind: part, typedBy: Sensing::Board}}\nconnections:\n{conns}"
                ),
            )]
        };
        // Owned and inherited (peer supertype, resolved in the peer) ports are members.
        let ok = hub("  - {from: command, to: sensing.command}\n  - {from: command, to: sensing.status}\n");
        assert!(codes_with(&ok, &cfg).is_empty(), "{:?}", codes_with(&ok, &cfg));
        // A missing peer port is W056; a missing local part is E127, never E512.
        let bad = hub("  - {from: command, to: sensing.nosuchport}\n  - {from: command, to: nosuchpart.command}\n");
        let got: Vec<_> = codes_with(&bad, &cfg).into_iter().map(|(c, _)| c).collect();
        assert_eq!(got, vec!["E127", "W056"]);
        // A peer type whose own type leaves the peer (unresolved there) stays lenient.
        let lenient = hub("  - {from: command, to: board.anything}\n");
        assert!(codes_with(&lenient, &cfg).is_empty());
    }

    #[test]
    fn repo_002_peer_supertype_of_the_holder_bounds_its_members() {
        let cfg = peer_config();
        let els = vec![elem(
            "Hub",
            "type: PartDef\nsupertype: Sensing::SensorUnit\nconnections:\n  - {from: command, to: status}\n  - {from: command, to: ghost.p}\n",
        )];
        let got: Vec<_> = codes_with(&els, &cfg).into_iter().map(|(c, m)| (c, m.contains("ghost"))).collect();
        assert_eq!(got, vec![("E127", true)]);
    }

    #[test]
    fn repo_001_peer_element_lookup_order_and_display() {
        let cfg = peer_config();
        let by_mount = cfg.peer_element("Sensing::SensorUnit").expect("mount path");
        assert_eq!(by_mount.elem.qualified_name, "SensingModule::SensorUnit");
        assert_eq!(by_mount.repo.alias, "sensing");
        assert_eq!(cfg.peer_display_name(&by_mount), "Sensing::SensorUnit");
        assert_eq!(cfg.peer_element("SensingModule::Leaf").unwrap().elem.qualified_name, "SensingModule::Leaf");
        assert_eq!(cfg.peer_element("Leaf").unwrap().elem.qualified_name, "SensingModule::Leaf");
        assert!(cfg.peer_element("Nope").is_none());
        assert!(cfg.peer_element("Sensing::Nope").is_none());
        assert!(cfg.peer_resolves("Sensing::Board") && !cfg.peer_resolves("  "));
        // Cloning the configuration shares the peer model.
        let clone = cfg.clone();
        assert!(std::sync::Arc::ptr_eq(&clone.repos[0].model, &cfg.repos[0].model));
    }

    fn behavior_codes_of(els: &[RawElement]) -> Vec<&'static str> {
        let resolver = Resolver::new(els);
        let mut c: Vec<_> = behavior_ref_findings(els, &resolver, &ValidateConfig::default())
            .into_iter()
            .map(|f| f.code)
            .collect();
        c.sort();
        c
    }

    #[test]
    fn flow_and_succession_endpoints_on_structural_elements_are_walked() {
        // GH #207.
        let els = vec![
            elem("PD", "type: PortDef\nfeatures:\n  - {name: tx}\n"),
            elem("Eng", "type: PartDef\nfeatures:\n  - {name: out, type: Port, typedBy: PD}\n"),
            elem(
                "Sys",
                "type: PartDef\nfeatures:\n  - {name: e, type: Part, typedBy: Eng}\nflowConnections:\n  - {from: e.out, to: e.out.tx}\n  - {from: ghost.p, to: e.out}\n  - {from: e.out, to: e.nope}\nsuccessionConnections:\n  - {after: e, before: e}\n  - {after: ghost, before: e}\n",
            ),
        ];
        assert_eq!(codes(&els), vec!["E127", "E127", "W056"]);
    }

    #[test]
    fn behavioral_flow_endpoints_are_left_to_e116() {
        let els = vec![elem(
            "A",
            "type: ActionDef\nsubActions:\n  - {name: a}\nflowConnections:\n  - {from: a, to: ghost}\nsuccessionConnections:\n  - {after: a, before: ghost}\n",
        )];
        assert!(codes(&els).is_empty());
    }

    #[test]
    fn send_accept_via_and_to_chains_are_e128() {
        let els = vec![
            elem("Ctl", "type: PartDef\nfeatures:\n  - {name: cmdPort, type: Port}\n"),
            elem(
                "Act",
                "type: ActionDef\nsubActions:\n  - {name: s1, kind: SendAction, via: cmdPort, to: Ctl}\n  - {name: s2, kind: SendAction, via: cmdPort.x, to: nobody}\n  - {name: a1, kind: AcceptAction, via: ghostPort}\n  - {name: a2, kind: AcceptAction, via: cmdPort}\n  - name: i\n    kind: IfAction\n    condition: c\n    then:\n      - {name: s3, kind: SendAction, via: missing}\n  - {name: p, kind: PerformAction, via: ignoredHere}\n",
            ),
        ];
        // s2.to=nobody, a1.via=ghostPort, s3.via=missing; `cmdPort.x` has a known head.
        assert_eq!(behavior_codes_of(&els), vec!["E128", "E128", "E128"]);
    }

    #[test]
    fn transition_accept_via_is_checked() {
        let els = vec![
            elem("P", "type: PartDef\nfeatures:\n  - {name: ctl, type: Port}\n"),
            elem(
                "SM",
                "type: StateDef\nsubStates:\n  - name: off\n    transitions:\n      - {target: on, accept: {payload: X, via: ctl}}\n      - {target: on, accept: {payload: X, via: nowhere}}\n  - name: on\ntransitions:\n  - {source: on, target: off, accept: {payload: X, via: alsoMissing}}\n",
            ),
        ];
        assert_eq!(behavior_codes_of(&els), vec!["E128", "E128"]);
    }

    #[test]
    fn via_resolves_to_a_port_element_by_qualified_name() {
        let els = vec![
            elem("Pk", "type: Package"),
            elem("Pk::Port1", "type: Port"),
            elem("Act", "type: ActionDef\nsubActions:\n  - {name: s, kind: SendAction, via: Pk::Port1}\n"),
        ];
        assert!(behavior_codes_of(&els).is_empty());
    }

    #[test]
    fn private_elements_are_not_referenced_from_outside_their_package() {
        let els = vec![
            elem("A", "type: Package"),
            elem("A::Hidden", "type: PartDef\nvisibility: private"),
            elem("A::Inside", "type: PartDef\nsupertype: A::Hidden"),
            elem("B", "type: Package"),
            elem("B::Outside", "type: PartDef\nsupertype: A::Hidden"),
        ];
        let resolver = Resolver::new(&els);
        let w: Vec<_> = unresolved_structural_ref_findings(&els, &resolver, &ValidateConfig::default())
            .into_iter()
            .filter(|f| f.code == "W059")
            .collect();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].file.contains("Outside"));
    }

    // TC-TRS-FMT-008 (REQ-TRS-FMT-008, GH #598): a `redefines:` target resolves among the
    // features the redefining feature's owner inherits, never against the feature itself.
    fn can_model(extra: Vec<RawElement>) -> Vec<RawElement> {
        let mut els = vec![
            elem("Configuration", "type: Package"),
            elem("Configuration::Types", "type: Package"),
            elem("Configuration::Types::Int0To255", "type: AttributeDef\nsupertype: ScalarValues::Integer\n"),
            elem("Configuration::Definitions", "type: Package"),
            elem("Configuration::Definitions::Can", "type: Package"),
            elem(
                "Configuration::Definitions::Can::CanController",
                "type: PartDef\nfeatures:\n  - name: CanControllerId\n    typedBy: Configuration::Types::Int0To255\n",
            ),
            elem("Configuration::Ecu", "type: Package"),
        ];
        els.extend(extra);
        els
    }

    #[test]
    fn xref_598_inline_misspelt_redefinition_of_itself_is_e113() {
        let els = can_model(vec![elem(
            "Configuration::Ecu::Controller0",
            "type: Part\ntypedBy: Configuration::Definitions::Can::CanController\nfeatures:\n  - name: CanControllerIdTypo\n    redefines: CanController::CanControllerIdTypo\n    typedBy: Configuration::Types::Int0To255\n    value: 0\n",
        )]);
        assert_eq!(codes(&els), vec!["E113"]);
    }

    #[test]
    fn xref_598_inline_correct_redefinition_is_clean() {
        let els = can_model(vec![elem(
            "Configuration::Ecu::Controller0",
            "type: Part\ntypedBy: Configuration::Definitions::Can::CanController\nfeatures:\n  - name: CanControllerId\n    redefines: CanController::CanControllerId\n    value: 0\n  - name: id2\n    redefines: CanControllerId\n  - name: CanControllerId2\n    redefines: Configuration::Definitions::Can::CanController::CanControllerId\n",
        )]);
        assert!(codes(&els).is_empty(), "{:?}", codes(&els));
    }

    #[test]
    fn xref_598_inline_unqualified_misspelt_redefinition_is_e113() {
        let els = can_model(vec![elem(
            "Configuration::Ecu::Controller0",
            "type: Part\ntypedBy: Configuration::Definitions::Can::CanController\nfeatures:\n  - name: CanControllerIdTypo\n    redefines: CanControllerIdTypo\n",
        )]);
        assert_eq!(codes(&els), vec!["E113"]);
    }

    #[test]
    fn xref_598_redefinition_of_an_owner_sibling_or_the_owner_itself_is_e113() {
        // A feature cannot redefine another feature its own owner declares, nor name the owner as
        // the namespace of the feature it redefines.
        let els = can_model(vec![elem(
            "Configuration::Ecu::Controller0",
            "type: Part\ntypedBy: Configuration::Definitions::Can::CanController\nfeatures:\n  - name: a\n  - name: b\n    redefines: a\n  - name: c\n    redefines: Controller0::c\n",
        )]);
        assert_eq!(codes(&els), vec!["E113", "E113"]);
    }

    #[test]
    fn xref_598_element_level_misspelt_redefinition_is_e113() {
        let els = can_model(vec![
            elem("Configuration::Ecu::Controller0", "type: Part\ntypedBy: Configuration::Definitions::Can::CanController\n"),
            elem(
                "Configuration::Ecu::Controller0::CanControllerIdTypo",
                "type: Attribute\nredefines: CanController::CanControllerIdTypo\nvalue: 0\n",
            ),
            elem("Configuration::Ecu::Controller0::Other", "type: Attribute\nredefines: Other\n"),
            elem("Configuration::Ecu::Controller0::Self", "type: Attribute\nredefines: Controller0::Self\n"),
            elem("Configuration::Ecu::Controller0::CanControllerId", "type: Attribute\nredefines: CanControllerId\nvalue: 1\n"),
            elem("Configuration::Ecu::Controller0::Id3", "type: Attribute\nredefines: CanController::CanControllerId\n"),
        ]);
        assert_eq!(codes(&els), vec!["E113", "E113", "E113"], "{:?}", e113_messages(&els));
    }

    #[test]
    fn xref_598_redefinition_chain_through_specialization_resolves() {
        // C specializes B specializes A; B redefines A's `x`, C redefines B's (re)definition of
        // it, both inline and as an owned usage element.
        let els = vec![
            elem("A", "type: PartDef\nfeatures:\n  - name: x\n"),
            elem("B", "type: PartDef\nsupertype: A\nfeatures:\n  - name: x\n    redefines: x\n"),
            elem("C", "type: PartDef\nsupertype: B\nfeatures:\n  - name: x\n    redefines: B::x\n  - name: y\n    redefines: x\n  - name: z\n    redefines: A::x\n"),
            elem("D", "type: PartDef\nsupertype: C\n"),
            elem("D::x", "type: Part\nredefines: x\n"),
            elem("D::w", "type: Part\nredefines: C::y\n"),
            elem("D::v", "type: Part\nredefines: q\n"),
        ];
        assert_eq!(codes(&els), vec!["E113"]);
    }
}
