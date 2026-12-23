//! The realisation stage of a design element (GH #616, `ADR-SYS-BT-003`, `REQ-TRS-BT-045..049`).
//!
//! A `FeatureDef`'s binding window says when the product line *allows* a decision; the mechanism that *uses* it fixes
//! the latest stage at which its asset can still accept it. This module reads that bound and checks the two against
//! each other:
//!
//! * a **consumer** is a SysML definition or usage with an effective `realisedAt:` (its own, else that of its
//!   `typedBy:` definition, else of the nearest element of its `supertype:` chain that states one), or a build
//!   variable — `buildExports:` on a `FeatureDef`, `buildVar:` on a parameter or on a `CalculationDef` — whose stage
//!   is derived: the build stage, `[variability] build_stage` (default `compile`, [`install_build_stage`]);
//! * its **edges** are what it consumes: the features its effective gate and its entries' gates name, the parameters
//!   its placeholders read (followed through `drives:`/`bindTo:` to the driver and through `derivedFrom:` to the
//!   inputs) and the parameters whose `consumedBy:` names it or a path its `implementedBy:` names or contains; a build
//!   variable consumes its own selection or value, a calculation every parameter its body reads;
//! * [`findings`]: `E230` (a `realisedAt:` naming no stage), `E765` (the consumer's stage is earlier than the window
//!   of an item it needs in every product), `W758` (the window reaches past it; not for a draft consumer) and `E766`
//!   (a staged `Configuration` leaves an item undecided past the consumer's stage, reported on the earliest
//!   Configuration of the chain). An item without a window and a consumer without a stage take part in none.
//!   `realisedAt: runtime` never conflicts.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::RwLock;

use serde_yaml::Value as Y;

use crate::binding_time::{BindingTime, BindingWindow};
use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;
use crate::staging::{label, StageContext};
use crate::validator::{Finding, Severity};
use crate::variability::{self, FeatureExpr};

/// The frontmatter key.
pub const FIELD: &str = "realisedAt";

static BUILD_STAGE: RwLock<Option<String>> = RwLock::new(None);

/// Install the build stage of the loaded model (`[variability] build_stage`, already checked against the
/// vocabulary); `None` restores the default, `compile`.
pub fn install_build_stage(name: Option<&str>) {
    if let Ok(mut w) = BUILD_STAGE.write() {
        *w = name.map(str::to_string);
    }
}

/// The stage at which the build consumes `buildExports:`/`buildVar:`.
pub fn build_stage() -> Option<BindingTime> {
    let name = BUILD_STAGE.read().ok().and_then(|r| r.clone());
    name.and_then(|n| BindingTime::parse(&n)).or_else(|| BindingTime::parse("compile"))
}

/// Whether `realisedAt:` is a schema field of the type: a SysML definition or usage that realises architecture or
/// behaviour. Elsewhere (the native process types, a requirement, a view, metadata, a package) it is `W047`.
pub fn hosts(t: Option<&ElementType>) -> bool {
    use ElementType::*;
    matches!(
        t,
        Some(
            PartDef
                | ItemDef
                | AttributeDef
                | PortDef
                | ConnectionDef
                | InterfaceDef
                | ActionDef
                | ConstraintDef
                | CalculationDef
                | StateDef
                | PlantDef
                | FlowDef
                | UseCaseDef
                | EnumerationDef
                | OccurrenceDef
                | EventOccurrenceDef
                | VerificationCaseDef
                | AnalysisCaseDef
                | AllocationDef
                | CaseDef
                | IndividualDef
                | SuccessionDef
                | Part
                | Item
                | Attribute
                | Port
                | Connection
                | Interface
                | Action
                | Constraint
                | Calculation
                | State
                | Flow
                | UseCase
                | Allocation
                | ExhibitState
                | Case
                | AnalysisCase
                | VerificationCase
                | Occurrence
                | EventOccurrence
                | Individual
                | Succession
                | BindingConnector
                | Enumeration
        )
    )
}

/// The `W047` message for `realisedAt:` on a type that does not take it (`type_label`, element `qname`).
pub fn misplaced_message(type_label: &str, qname: &str) -> String {
    format!(
        "unrecognized frontmatter field 'realisedAt' on {type_label} '{qname}' — the latest stage a realisation accepts \
         a variability decision belongs on the design element that realises it (a PartDef, Part, StateDef, ActionDef, … \
         whose `implementedBy:` names the code), not on a {type_label} (ADR-SYS-BT-003); 'realisedAt' is ignored"
    )
}

/// The `W047` message for `realisedAt:` inside a `features:` entry.
pub fn entry_message(entry: &str) -> String {
    format!(
        "unrecognized key 'realisedAt' in features: entry '{entry}' — an entry takes no realisation stage of its own: \
         state it on the design element that realises the decision (the element itself, or its definition, \
         ADR-SYS-BT-003); 'realisedAt' is ignored"
    )
}

/// How a consumer fixes its stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanism {
    /// `realisedAt:` on a design element (its own or inherited).
    RealisedAt,
    /// `buildExports:` on a `FeatureDef`: the build consumes the feature's selection.
    BuildExports,
    /// `buildVar:` on a parameter: the build consumes its value.
    BuildVar,
    /// `buildVar:` on a `CalculationDef`: the build consumes every parameter its body reads.
    CalculationBuildVar,
}

/// What is consumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Feature,
    Parameter,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Feature => "feature",
            Kind::Parameter => "parameter",
        }
    }
}

/// One consumption edge.
#[derive(Debug, Clone)]
pub struct Edge {
    /// A feature's qualified name, or `<FeatureDef qname>.<param>`.
    pub item: String,
    pub kind: Kind,
    /// How it is consumed, for messages (`through its appliesWhen:`, `through a placeholder`, …).
    pub via: String,
    /// The feature is needed in every product: a top-level conjunct of the gate, literal or negated. Every edge that
    /// is not a gate's is.
    pub every_product: bool,
    pub window: Option<BindingWindow>,
}

/// One consumer: an element with a mechanism stage and the items it consumes.
#[derive(Debug, Clone)]
pub struct Consumer {
    /// Index of the element that holds the mechanism (the design element, the `FeatureDef`, the `CalculationDef`).
    pub elem: usize,
    pub qname: String,
    pub file: String,
    pub mechanism: Mechanism,
    /// The build variable(s), for a build consumer.
    pub var: Option<String>,
    /// What the mechanism is on: the element, the feature, the parameter key or the calculation.
    pub subject: String,
    pub stage: BindingTime,
    pub derived: bool,
    pub draft: bool,
    /// The effective gate of a design element: it is absent where this is false.
    pub presence: Option<FeatureExpr>,
    /// The feature owning a `buildVar:` parameter: the variable is absent where the feature is deselected.
    pub owner_feature: Option<String>,
    /// The gates whose features it consumes (its effective gate, its entries' gates).
    pub gates: Vec<FeatureExpr>,
    pub edges: Vec<Edge>,
}

impl Consumer {
    pub fn is_build(&self) -> bool {
        self.mechanism != Mechanism::RealisedAt
    }

    /// The field that states the mechanism.
    pub fn field(&self) -> &'static str {
        match self.mechanism {
            Mechanism::RealisedAt => FIELD,
            Mechanism::BuildExports => "buildExports",
            Mechanism::BuildVar | Mechanism::CalculationBuildVar => "buildVar",
        }
    }

    /// The consumer as a message names it.
    pub fn describe(&self) -> String {
        let var = self.var.as_deref().unwrap_or("");
        let st = self.stage.name();
        match self.mechanism {
            Mechanism::RealisedAt => format!("'{}' (realisedAt: {st})", self.qname),
            Mechanism::BuildExports => format!("buildExports {var} of feature '{}' (consumed by the build at {st})", self.subject),
            Mechanism::BuildVar => format!("buildVar {var} of parameter '{}' (consumed by the build at {st})", self.subject),
            Mechanism::CalculationBuildVar => format!("buildVar {var} of calculation '{}' (consumed by the build at {st})", self.subject),
        }
    }

    /// Readers show an edge of a stated `realisedAt:`, and an edge of a build variable whose item has a window, so a
    /// model with neither reads as before (`REQ-TRS-BT-049 #unchanged`).
    pub fn visible(&self, e: &Edge) -> bool {
        self.mechanism == Mechanism::RealisedAt || e.window.is_some()
    }

    /// `Design::Esc [compile]`, `buildVar MOTOR_KV [compile, derived]`.
    pub fn short(&self) -> String {
        match self.mechanism {
            Mechanism::RealisedAt => format!("{} [{}]", self.qname, self.stage.name()),
            _ => format!("{} {} [{}, derived]", self.field(), self.var.as_deref().unwrap_or(""), self.stage.name()),
        }
    }
}

fn strings(v: Option<&Y>) -> Vec<String> {
    match v {
        Some(Y::String(s)) => vec![s.trim().to_string()],
        Some(Y::Sequence(xs)) => xs.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).collect(),
        _ => Vec::new(),
    }
}

fn is_feature_def(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::FeatureDef)
}

/// The top-level conjuncts of `x`, literal or negated: the features it needs in every product.
fn every_product_features(x: &FeatureExpr) -> Vec<String> {
    match x {
        FeatureExpr::Feat(q) => vec![q.clone()],
        FeatureExpr::Not(inner) => match inner.as_ref() {
            FeatureExpr::Feat(q) => vec![q.clone()],
            _ => Vec::new(),
        },
        FeatureExpr::And(a, b) => {
            let mut v = every_product_features(a);
            v.extend(every_product_features(b));
            v
        }
        FeatureExpr::Or(..) => Vec::new(),
    }
}

/// A path entry with `repo:`, `./`, a `#symbol` and a trailing `/` removed, for comparing `consumedBy:` with
/// `implementedBy:`.
fn norm_path(p: &str) -> String {
    let p = p.trim();
    let p = p.strip_prefix("repo:").unwrap_or(p);
    let p = p.split('#').next().unwrap_or(p);
    let p = p.strip_prefix("./").unwrap_or(p);
    p.trim_end_matches('/').to_string()
}

/// The model facts the consumers are read from. Built once per check.
pub struct Index<'a> {
    elements: &'a [RawElement],
    resolver: Resolver,
    alias: HashMap<String, String>,
    fdefs: HashSet<String>,
    /// `<FeatureDef qname>.<param>` → (owning FeatureDef index, entry).
    params: HashMap<String, (usize, &'a serde_yaml::Mapping)>,
    feature_win: HashMap<String, BindingWindow>,
    drives: crate::drives::DriveGraph,
}

impl<'a> Index<'a> {
    pub fn new(elements: &'a [RawElement]) -> Self {
        let mut params = HashMap::new();
        for (i, fd) in elements.iter().enumerate().filter(|(_, e)| is_feature_def(e)) {
            for p in fd.frontmatter.parameters.iter().flatten() {
                let Y::Mapping(m) = p else { continue };
                if let Some(n) = m.get("name").and_then(Y::as_str) {
                    params.insert(format!("{}.{n}", fd.qualified_name), (i, m));
                }
            }
        }
        Index {
            elements,
            resolver: Resolver::new(elements),
            alias: variability::feature_id_to_qname(elements),
            fdefs: elements.iter().filter(|e| is_feature_def(e)).map(|e| e.qualified_name.clone()).collect(),
            params,
            feature_win: crate::staging::feature_windows(elements),
            drives: crate::drives::DriveGraph::new(elements),
        }
    }

    fn param_window(&self, key: &str) -> Option<BindingWindow> {
        let (_, m) = self.params.get(key)?;
        let s = |k: &str| m.get(k).and_then(Y::as_str);
        BindingWindow::read(s("bindingTime"), s("latestBindingTime")).0
    }

    fn is_fixed(&self, key: &str) -> bool {
        self.params.get(key).is_some_and(|(_, m)| m.get("isFixed").and_then(Y::as_bool) == Some(true) || m.get("value").is_some())
    }

    /// `<FeatureDef qname>.<param>` for a feature reference (qualified name or `FEAT-*` id) and a parameter, when
    /// the parameter is declared.
    fn param_key(&self, feature: &str, param: &str) -> Option<String> {
        let f = variability::canon_feature_ref(feature, &self.alias);
        let key = format!("{f}.{param}");
        self.params.contains_key(&key).then_some(key)
    }

    /// The parameter edges for reading `key`: the parameter itself, or the driver it takes its value from, or the
    /// inputs it is derived from.
    fn expand(&self, key: &str, via: &str, out: &mut Vec<Edge>, seen: &mut HashSet<String>) {
        if !seen.insert(key.to_string()) {
            return;
        }
        if let Some(e) = self.drives.driver_of(key) {
            let how = match e.via {
                crate::drives::Via::Drives => "drives:",
                crate::drives::Via::BindTo => "bindTo:",
            };
            self.expand(&e.driver.clone(), &format!("{via}, through the {how} of '{key}'"), out, seen);
            return;
        }
        if let Some((fi, m)) = self.params.get(key) {
            if let Some(src) = crate::derived::expression(m) {
                let fd = &self.elements[*fi];
                let names: Vec<String> = fd.frontmatter.parameters.iter().flatten().filter_map(|p| p.get("name").and_then(Y::as_str).map(str::to_string)).collect();
                let mut inputs = Vec::new();
                if let Ok(parsed) = crate::expr::parse(src) {
                    for n in parsed.names() {
                        if let Some((f, p)) = crate::derived::input(&fd.qualified_name, &n, |s| names.iter().any(|x| x == s)) {
                            if let Some(k) = self.param_key(f, p) {
                                inputs.push(k);
                            }
                        }
                    }
                }
                if !inputs.is_empty() {
                    for k in inputs {
                        self.expand(&k, &format!("{via}, through the derivedFrom: of '{key}'"), out, seen);
                    }
                    return;
                }
            }
        }
        if !out.iter().any(|e| e.item == key) {
            out.push(Edge { item: key.to_string(), kind: Kind::Parameter, via: via.to_string(), every_product: true, window: self.param_window(key) });
        }
    }

    fn own_stage(&self, i: usize) -> Option<BindingTime> {
        let e = &self.elements[i];
        if !hosts(e.frontmatter.element_type.as_ref()) {
            return None;
        }
        e.frontmatter.realised_at.as_deref().and_then(BindingTime::parse)
    }

    fn index_of(&self, r: &str) -> Option<usize> {
        let t = self.resolver.resolve_ref(self.elements, r)?;
        self.elements.iter().position(|e| std::ptr::eq(e, t))
    }

    /// The element's own stage, else the nearest of its `supertype:` chain's.
    fn chain_stage(&self, i: usize, seen: &mut HashSet<usize>) -> Option<BindingTime> {
        if !seen.insert(i) {
            return None;
        }
        self.own_stage(i).or_else(|| {
            strings(self.elements[i].frontmatter.supertype.as_ref()).iter().filter_map(|s| self.index_of(s)).find_map(|t| self.chain_stage(t, seen))
        })
    }

    /// The effective stage of element `i` (`REQ-TRS-BT-045 #effective`): its own `realisedAt:`, else that of the
    /// definition it is `typedBy:`, else that of the nearest element of its `supertype:` chain that states one.
    pub fn effective_stage(&self, i: usize) -> Option<BindingTime> {
        if !hosts(self.elements[i].frontmatter.element_type.as_ref()) {
            return None;
        }
        if let Some(s) = self.own_stage(i) {
            return Some(s);
        }
        let mut seen = HashSet::from([i]);
        strings(self.elements[i].frontmatter.typed_by.as_ref())
            .iter()
            .filter_map(|t| self.index_of(t))
            .find_map(|t| self.chain_stage(t, &mut seen))
            .or_else(|| self.chain_stage_from_supertypes(i, &mut seen))
    }

    fn chain_stage_from_supertypes(&self, i: usize, seen: &mut HashSet<usize>) -> Option<BindingTime> {
        strings(self.elements[i].frontmatter.supertype.as_ref()).iter().filter_map(|s| self.index_of(s)).find_map(|t| self.chain_stage(t, seen))
    }

    /// Gate edges of `x` (a canonical expression) read `via`.
    fn gate_edges(&self, x: &FeatureExpr, via: &str, out: &mut Vec<Edge>) {
        let every = every_product_features(x);
        for op in x.operands() {
            if !self.fdefs.contains(&op) {
                continue;
            }
            let ep = every.contains(&op);
            match out.iter_mut().find(|e| e.item == op) {
                Some(e) => e.every_product |= ep,
                None => out.push(Edge { item: op.clone(), kind: Kind::Feature, via: via.to_string(), every_product: ep, window: self.feature_win.get(&op).copied() }),
            }
        }
    }

    /// The parameters a calculation reads, through the calculations it calls (`seen` breaks a cycle).
    fn calc_reads(&self, i: usize, out: &mut Vec<Edge>, seen: &mut HashSet<usize>) {
        if !seen.insert(i) {
            return;
        }
        let def = &self.elements[i];
        let Some(body) = def.frontmatter.body.as_deref() else { return };
        let Ok(parsed) = crate::expr::parse(body) else { return };
        let mut names = Vec::new();
        fn walk(e: &crate::expr::Expr, out: &mut Vec<String>) {
            use crate::expr::Expr;
            match e {
                Expr::Lit(_) => {}
                Expr::Name(n) => out.push(n.clone()),
                Expr::Unary(_, a) => walk(a, out),
                Expr::Bin(_, a, b) => {
                    walk(a, out);
                    walk(b, out);
                }
                Expr::If(c, a, b) => {
                    walk(c, out);
                    walk(a, out);
                    walk(b, out);
                }
                Expr::Call(n, args) => {
                    out.push(n.clone());
                    args.iter().for_each(|a| walk(a, out));
                }
            }
        }
        walk(&parsed, &mut names);
        let mut pseen = HashSet::new();
        for n in names {
            if let Some((f, p)) = n.rsplit_once('.') {
                if let Some(k) = self.param_key(f, p) {
                    self.expand(&k, "through its body", out, &mut pseen);
                    continue;
                }
            }
            if let Some(t) = self.index_of(&n).filter(|&t| self.elements[t].frontmatter.element_type == Some(ElementType::CalculationDef)) {
                self.calc_reads(t, out, seen);
            }
        }
    }

    /// Every consumer of the model, design elements first, in element order.
    pub fn consumers(&self) -> Vec<Consumer> {
        let mut out = Vec::new();
        if self.fdefs.is_empty() {
            return out;
        }
        let pkg = variability::package_conditions(self.elements);
        // consumedBy: entries, by the element they resolve to or by path
        let mut by_elem: HashMap<usize, Vec<String>> = HashMap::new();
        let mut by_path: Vec<(String, String)> = Vec::new();
        for (key, (_, m)) in &self.params {
            for s in strings(m.get("consumedBy")) {
                match self.index_of(&s) {
                    Some(t) => by_elem.entry(t).or_default().push(key.clone()),
                    None => by_path.push((norm_path(&s), key.clone())),
                }
            }
        }
        by_path.sort();
        for (i, e) in self.elements.iter().enumerate() {
            let Some(stage) = self.effective_stage(i) else { continue };
            let fm = &e.frontmatter;
            let mut edges = Vec::new();
            let mut gates = Vec::new();
            let presence = variability::effective_expr_canon(e, &pkg, &self.alias);
            if let Some(x) = &presence {
                self.gate_edges(x, "through its appliesWhen:", &mut edges);
                gates.push(x.clone());
            }
            for en in crate::variant_values::entries(fm) {
                if let Ok(Some(x)) = crate::variant_values::gates_expr(&en.gates, &self.alias) {
                    self.gate_edges(&x, &format!("through the appliesWhen: of entry `{}`", en.path), &mut edges);
                    gates.push(x);
                }
            }
            let mut seen = HashSet::new();
            let mut phs = crate::placeholders::of_element(e);
            phs.extend(crate::placeholders::of_machine(e));
            for ph in phs {
                if let Some(k) = self.param_key(&ph.feature, &ph.param) {
                    self.expand(&k, "through a placeholder", &mut edges, &mut seen);
                }
            }
            let mut declared: Vec<String> = by_elem.get(&i).cloned().unwrap_or_default();
            let implemented: Vec<String> = fm.implemented_by.iter().flatten().map(|s| norm_path(s)).filter(|s| !s.is_empty()).collect();
            for (p, key) in &by_path {
                if implemented.iter().any(|im| p == im || p.starts_with(&format!("{im}/"))) {
                    declared.push(key.clone());
                }
            }
            declared.sort();
            declared.dedup();
            for k in declared {
                self.expand(&k, "through consumedBy:", &mut edges, &mut seen);
            }
            out.push(Consumer {
                elem: i,
                qname: e.qualified_name.clone(),
                file: e.file_path.clone(),
                mechanism: Mechanism::RealisedAt,
                var: None,
                subject: e.qualified_name.clone(),
                stage,
                derived: false,
                draft: fm.status.as_deref() == Some("draft"),
                presence,
                owner_feature: None,
                gates,
                edges,
            });
        }
        let Some(build) = build_stage() else { return out };
        for (i, e) in self.elements.iter().enumerate() {
            let fm = &e.frontmatter;
            let draft = fm.status.as_deref() == Some("draft");
            let base = |mechanism, var: String, subject: String, owner: Option<String>, edges: Vec<Edge>| Consumer {
                elem: i,
                qname: e.qualified_name.clone(),
                file: e.file_path.clone(),
                mechanism,
                var: Some(var),
                subject,
                stage: build,
                derived: true,
                draft,
                presence: None,
                owner_feature: owner,
                gates: Vec::new(),
                edges,
            };
            if is_feature_def(e) {
                let vars: Vec<String> = fm.build_exports.iter().flatten().filter_map(|x| x.get("var").and_then(Y::as_str).map(str::to_string)).collect();
                if !vars.is_empty() {
                    let edge = Edge {
                        item: e.qualified_name.clone(),
                        kind: Kind::Feature,
                        via: "(its selection)".to_string(),
                        every_product: true,
                        window: self.feature_win.get(&e.qualified_name).copied(),
                    };
                    out.push(base(Mechanism::BuildExports, vars.join(", "), e.qualified_name.clone(), None, vec![edge]));
                }
                for p in fm.parameters.iter().flatten() {
                    let (Some(var), Some(name)) = (p.get("buildVar").and_then(Y::as_str), p.get("name").and_then(Y::as_str)) else { continue };
                    let key = format!("{}.{name}", e.qualified_name);
                    let mut edges = Vec::new();
                    self.expand(&key, "(its value)", &mut edges, &mut HashSet::new());
                    out.push(base(Mechanism::BuildVar, var.to_string(), key, Some(e.qualified_name.clone()), edges));
                }
            } else if fm.element_type == Some(ElementType::CalculationDef) {
                if let Some(var) = fm.build_var.as_deref() {
                    let mut edges = Vec::new();
                    self.calc_reads(i, &mut edges, &mut HashSet::new());
                    out.push(base(Mechanism::CalculationBuildVar, var.to_string(), e.qualified_name.clone(), None, edges));
                }
            }
        }
        out
    }
}

/// An item a consumer reads that a Configuration has not decided by the consumer's stage.
#[derive(Debug, Clone)]
pub struct Late {
    pub item: String,
    pub kind: Kind,
    pub via: String,
    pub window: Option<BindingWindow>,
    /// The stage of the Configuration that decided it, when one of the chain did.
    pub decided_at: Option<String>,
    /// The gate it leaves undecided, for a feature read through a gate.
    pub gate: bool,
}

/// The per-Configuration view the `E766` check and the readers share.
pub struct ConfigView<'a, 'b> {
    elements: &'a [RawElement],
    ix: &'b Index<'a>,
    ctx: StageContext<'a>,
    open: std::cell::RefCell<HashMap<(usize, BindingTime), HashSet<String>>>,
}

impl<'a, 'b> ConfigView<'a, 'b> {
    pub fn new(elements: &'a [RawElement], ix: &'b Index<'a>) -> Self {
        ConfigView { elements, ix, ctx: StageContext::new(elements), open: Default::default() }
    }

    pub fn stage(&self, cfg: usize) -> Option<BindingTime> {
        self.ctx.stage(cfg)
    }

    fn open_at(&self, cfg: usize, st: BindingTime) -> HashSet<String> {
        self.open.borrow_mut().entry((cfg, st)).or_insert_with(|| self.ctx.open_features_at(cfg, st)).clone()
    }

    fn known(&self, cfg: usize, st: Option<BindingTime>) -> impl Fn(&str) -> Option<bool> {
        let open = st.map(|s| self.open_at(cfg, s)).unwrap_or_default();
        let sel = self.ctx.closed_selection(cfg);
        move |f: &str| if open.contains(f) { None } else { Some(sel.get(f).copied().unwrap_or(false)) }
    }

    /// The earliest stage at which a Configuration of `cfg`'s chain decided an item (`None` when none did; the inner
    /// `None` when an unstaged one did, which decides at once). A staged decision is closed for every descendant
    /// (`E754`), so a descendant that restates it decides nothing new.
    fn earliest(&self, cfg: usize, names: impl Fn(usize) -> bool) -> Option<Option<BindingTime>> {
        let stages: Vec<Option<BindingTime>> = std::iter::once(cfg).chain(self.ctx.ancestors(cfg)).filter(|&c| names(c)).map(|c| self.ctx.stage(c)).collect();
        if stages.is_empty() {
            None
        } else if stages.iter().any(Option::is_none) {
            Some(None)
        } else {
            Some(stages.into_iter().flatten().min())
        }
    }

    /// When `cfg`'s chain decided feature `f` (see [`Self::earliest`]).
    fn feature_decider(&self, cfg: usize, f: &str) -> Option<Option<BindingTime>> {
        self.earliest(cfg, |c| self.ctx.own_selection(c).contains_key(f))
    }

    /// As [`Self::feature_decider`], for a parameter binding the Configuration effectively has.
    fn param_decider(&self, cfg: usize, key: &str) -> Option<Option<BindingTime>> {
        let effective: HashSet<String> = match self.elements[cfg].frontmatter.effective_parameter_bindings() {
            Some(Y::Mapping(m)) => m.keys().filter_map(|k| k.as_str()).map(|k| self.ctx.canon_key(k)).collect(),
            _ => HashSet::new(),
        };
        if !effective.contains(key) {
            return None;
        }
        self.earliest(cfg, |c| self.ctx.own_bindings(c).contains_key(key))
    }

    /// Whether consumer `c` is present in Configuration `cfg` (its gate, or its parameter's feature, is not false at
    /// the Configuration's stage).
    pub fn present(&self, c: &Consumer, cfg: usize, st: Option<BindingTime>) -> bool {
        let known = self.known(cfg, st);
        if c.presence.as_ref().is_some_and(|g| g.eval_tri(&known) == Some(false)) {
            return false;
        }
        !c.owner_feature.as_deref().is_some_and(|f| known(f) == Some(false))
    }

    /// The stage at which `cfg`'s chain decided `item`, as a reader shows it.
    pub fn decided_at(&self, cfg: usize, e: &Edge) -> Option<String> {
        let d = match e.kind {
            Kind::Feature => self.feature_decider(cfg, &e.item),
            Kind::Parameter => self.param_decider(cfg, &e.item),
        };
        d.flatten().map(|s| s.name())
    }

    /// The items consumer `c` reads that staged Configuration `cfg` (at a stage no earlier than `c`'s) leaves undecided
    /// at `c`'s stage. Empty when `cfg` is unstaged or earlier, when `c` is absent from it, or for `realisedAt: runtime`.
    pub fn late(&self, c: &Consumer, cfg: usize) -> Vec<Late> {
        let mut out = Vec::new();
        let Some(st) = self.ctx.stage(cfg) else { return out };
        let l = c.stage;
        if st < l || l.is_runtime() || !self.present(c, cfg, Some(st)) {
            return out;
        }
        let open_l = self.open_at(cfg, l);
        let known_l = self.known(cfg, Some(l));
        for g in &c.gates {
            if g.eval_tri(&known_l).is_some() {
                continue;
            }
            for op in g.operands() {
                if open_l.contains(&op) && !out.iter().any(|x: &Late| x.item == op) {
                    let e = c.edges.iter().find(|e| e.item == op);
                    out.push(Late {
                        item: op.clone(),
                        kind: Kind::Feature,
                        via: e.map(|e| e.via.clone()).unwrap_or_default(),
                        window: self.ix.feature_win.get(&op).copied(),
                        decided_at: self.feature_decider(cfg, &op).flatten().map(|s| s.name()),
                        gate: true,
                    });
                }
            }
        }
        let owner_known = self.known(cfg, Some(st));
        for e in &c.edges {
            if out.iter().any(|x| x.item == e.item) {
                continue;
            }
            match e.kind {
                // a feature read through a gate is judged by the gate above
                Kind::Feature if c.gates.iter().any(|g| g.operands().contains(&e.item)) => {}
                Kind::Feature => {
                    if open_l.contains(&e.item) {
                        out.push(Late { item: e.item.clone(), kind: Kind::Feature, via: e.via.clone(), window: e.window, decided_at: self.feature_decider(cfg, &e.item).flatten().map(|s| s.name()), gate: false });
                    }
                }
                Kind::Parameter => {
                    let Some(w) = e.window else { continue };
                    if w.latest <= l || self.ix.is_fixed(&e.item) {
                        continue;
                    }
                    // a parameter of a feature this Configuration has switched off is read by nothing
                    if let Some((fi, _)) = self.ix.params.get(&e.item) {
                        if owner_known(&self.elements[*fi].qualified_name) == Some(false) {
                            continue;
                        }
                    }
                    match self.param_decider(cfg, &e.item) {
                        Some(None) => {}
                        Some(Some(s)) if s <= l => {}
                        d => out.push(Late { item: e.item.clone(), kind: Kind::Parameter, via: e.via.clone(), window: e.window, decided_at: d.flatten().map(|s| s.name()), gate: false }),
                    }
                }
            }
        }
        out
    }
}

fn err(code: &'static str, file: &str, message: String) -> Finding {
    Finding { code, file: file.to_string(), message, severity: Severity::Error }
}

fn warn(code: &'static str, file: &str, message: String) -> Finding {
    Finding { code, file: file.to_string(), message, severity: Severity::Warning }
}

fn remedy(c: &Consumer) -> String {
    if c.is_build() {
        format!("drop the {}:", c.field())
    } else {
        "realise it later (a later realisedAt:)".to_string()
    }
}

/// `<consumer>: the parameter's` when the edge is the build variable's own item, else `<consumer> consumes <kind>
/// '<item>' <via>, whose` — the head of the declaration messages.
fn head(c: &Consumer, e: &Edge) -> String {
    if e.item == c.subject {
        format!("{}: the {}'s", c.describe(), e.kind.name())
    } else {
        format!("{} consumes {} '{}' {}, whose", c.describe(), e.kind.name(), e.item, e.via)
    }
}

/// `E765` for edge `e` of consumer `c` (the window opens after the consumer's stage).
fn e765(c: &Consumer, e: &Edge, w: BindingWindow) -> Finding {
    let l = c.stage.name();
    err(
        "E765",
        &c.file,
        format!(
            "{} binding window {} opens after {l} — no product can decide it while the realisation can still accept it; give it a window that opens by {l}, or {}",
            head(c, e),
            w.describe(),
            remedy(c)
        ),
    )
}

fn e766(c: &Consumer, cfg: &RawElement, st: BindingTime, x: &Late) -> Finding {
    let l = c.stage.name();
    let what = match x.window {
        Some(w) => format!("{} '{}' ({})", x.kind.name(), x.item, w.describe()),
        None => format!("{} '{}'", x.kind.name(), x.item),
    };
    let state = match &x.decided_at {
        Some(at) => format!("decided only at {at}, after {l}"),
        None => format!("open at {l}"),
    };
    let lead = if x.gate {
        format!("the gate of {} is undecided at {l}: {what} is {state}", c.describe())
    } else if x.item == c.subject {
        format!("{what} is {state}, but {} cannot take a later decision", c.describe())
    } else {
        format!("{what} is {state}, but {} consumes it {} and accepts it no later than {l}", c.describe(), x.via)
    };
    err(
        "E766",
        &cfg.file_path,
        format!(
            "Configuration '{}' (bindingStage {}): {lead} — decide it in a Configuration at {l} or earlier, narrow its window, or {} (a Configuration cannot waive this)",
            label(cfg),
            st.name(),
            if c.is_build() { format!("drop the {}:", c.field()) } else { "change the mechanism (a later realisedAt:)".to_string() }
        ),
    )
}

/// `E765` and `W758` of the declarations, with the `(consumer, item)` pairs that are `E765`.
fn declaration_findings(cons: &[Consumer]) -> (Vec<Finding>, HashSet<(usize, String)>) {
    let mut f = Vec::new();
    let mut pairs = HashSet::new();
    for (ci, c) in cons.iter().enumerate() {
        if c.stage.is_runtime() {
            continue;
        }
        for e in c.edges.iter().filter(|e| e.every_product) {
            let Some(w) = e.window else { continue };
            if c.stage < w.earliest {
                pairs.insert((ci, e.item.clone()));
                f.push(e765(c, e, w));
            } else if w.contains(c.stage) && c.stage < w.latest && !c.draft {
                let l = c.stage.name();
                f.push(warn(
                    "W758",
                    &c.file,
                    format!(
                        "{} binding window {} reaches past {l} — a product that decides it after {l} cannot reach this realisation; decide it by {l} in every staged Configuration, narrow the window, or {}",
                        head(c, e),
                        w.describe(),
                        remedy(c)
                    ),
                ));
            }
        }
    }
    (f, pairs)
}

/// The realisation checks of `validate` (see the module docs): `E230` for `realisedAt:`, `E765`, `W758`, `E766`.
pub fn findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut f = Vec::new();
    for e in elements.iter().filter(|e| hosts(e.frontmatter.element_type.as_ref())) {
        if let Some(v) = e.frontmatter.realised_at.as_deref() {
            if BindingTime::parse(v).is_none() {
                f.push(err(
                    "E230",
                    &e.file_path,
                    format!("element '{}' has realisedAt '{v}' which is not one of {}", e.qualified_name, crate::binding_time::active().names_hint()),
                ));
            }
        }
    }
    if !elements.iter().any(is_feature_def) {
        return f;
    }
    let ix = Index::new(elements);
    let cons = ix.consumers();
    if cons.is_empty() {
        return f;
    }
    let (decl, e765_pairs) = declaration_findings(&cons);
    f.extend(decl);

    // E766: per staged Configuration, once on the earliest of a chain that reaches the consumer's stage.
    let configs: Vec<usize> = elements.iter().enumerate().filter(|(_, e)| e.frontmatter.element_type == Some(ElementType::Configuration)).map(|(i, _)| i).collect();
    let view = ConfigView::new(elements, &ix);
    let staged: Vec<usize> = configs.iter().copied().filter(|&k| view.stage(k).is_some()).collect();
    if staged.is_empty() {
        return f;
    }
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for (ci, c) in cons.iter().enumerate() {
        if c.stage.is_runtime() {
            continue;
        }
        let late: HashMap<usize, Vec<Late>> = staged.iter().map(|&k| (k, view.late(c, k))).collect();
        for &k in &staged {
            for x in &late[&k] {
                if e765_pairs.contains(&(ci, x.item.clone())) {
                    continue;
                }
                let earlier = view.ctx.ancestors(k).into_iter().any(|a| late.get(&a).is_some_and(|l| l.iter().any(|y| y.item == x.item)));
                if earlier {
                    continue;
                }
                let st = view.stage(k).unwrap_or(c.stage);
                let finding = e766(c, &elements[k], st, x);
                if seen.insert((finding.file.clone(), finding.message.clone())) {
                    f.push(finding);
                }
            }
        }
    }
    f
}

/// What `build-config --config` refuses (`REQ-TRS-BT-048 #buildconfig`): every `E765` of a build variable, and the
/// items a build variable reads that Configuration `cfg_idx` leaves undecided at the build stage (`E766`, reported
/// here for `cfg_idx` itself even when `validate` names an ancestor).
pub fn build_findings(elements: &[RawElement], cfg_idx: usize) -> Vec<Finding> {
    let mut f = Vec::new();
    if !elements.iter().any(is_feature_def) {
        return f;
    }
    let ix = Index::new(elements);
    let cons: Vec<Consumer> = ix.consumers().into_iter().filter(Consumer::is_build).collect();
    if cons.is_empty() {
        return f;
    }
    let (decl, pairs) = declaration_findings(&cons);
    f.extend(decl.into_iter().filter(|x| x.code == "E765"));
    let view = ConfigView::new(elements, &ix);
    let Some(st) = view.stage(cfg_idx) else { return f };
    for (ci, c) in cons.iter().enumerate() {
        for x in view.late(c, cfg_idx) {
            if !pairs.contains(&(ci, x.item.clone())) {
                f.push(e766(c, &elements[cfg_idx], st, &x));
            }
        }
    }
    f
}

/// One consumed item, as `show` reports it.
#[derive(Debug, Clone)]
pub struct Consumed {
    pub item: String,
    pub kind: Kind,
    pub via: String,
    pub window: Option<BindingWindow>,
    /// Under a staged Configuration: the stage that decided it (`None`: open).
    pub decided_at: Option<String>,
    /// Under a Configuration: `E766` would report it there.
    pub late: Option<bool>,
}

/// An element's realisation (`REQ-TRS-BT-049 #show`).
#[derive(Debug, Clone)]
pub struct Realisation {
    pub stage: BindingTime,
    pub derived: bool,
    pub consumes: Vec<Consumed>,
}

impl Realisation {
    /// The `realisation` object of `show --json`.
    pub fn to_json(&self) -> serde_json::Value {
        let consumes: Vec<serde_json::Value> = self
            .consumes
            .iter()
            .map(|c| {
                let mut v = serde_json::json!({
                    "item": c.item,
                    "kind": c.kind.name(),
                    "via": c.via,
                    "window": c.window.map(|w| w.describe()),
                });
                if let Some(l) = c.late {
                    v["late"] = serde_json::json!(l);
                    v["decidedAt"] = serde_json::json!(c.decided_at);
                }
                v
            })
            .collect();
        serde_json::json!({ "stage": self.stage.name(), "derived": self.derived, "consumes": consumes })
    }
}

/// The realisation of element `qname`, read on the whole model, with what Configuration `cfg_idx` leaves late.
/// `None` for an element that is not a consumer, and for a build variable whose items have no window.
pub fn realisation_of(elements: &[RawElement], qname: &str, cfg_idx: Option<usize>) -> Option<Realisation> {
    let i = elements.iter().position(|e| e.qualified_name == qname)?;
    let ix = Index::new(elements);
    let mut cons: Vec<Consumer> = ix.consumers().into_iter().filter(|c| c.elem == i).collect();
    if cons.is_empty() {
        // a stated stage with no feature model to consume from
        let stage = ix.effective_stage(i)?;
        return Some(Realisation { stage, derived: false, consumes: Vec::new() });
    }
    cons.sort_by_key(|c| c.stage);
    let explicit = cons.iter().any(|c| !c.is_build());
    let view = ConfigView::new(elements, &ix);
    let mut consumes: Vec<Consumed> = Vec::new();
    for c in &cons {
        let late: Vec<Late> = cfg_idx.map(|k| view.late(c, k)).unwrap_or_default();
        for e in c.edges.iter().filter(|e| c.visible(e)) {
            if consumes.iter().any(|x| x.item == e.item) {
                continue;
            }
            let (decided_at, is_late) = match cfg_idx {
                Some(k) => (if view.stage(k).is_some() { view.decided_at(k, e) } else { None }, Some(late.iter().any(|x| x.item == e.item))),
                None => (None, None),
            };
            consumes.push(Consumed { item: e.item.clone(), kind: e.kind, via: e.via.clone(), window: e.window, decided_at, late: is_late });
        }
    }
    if !explicit && consumes.is_empty() {
        return None;
    }
    Some(Realisation { stage: cons[0].stage, derived: !explicit, consumes })
}

/// The consumers of feature `feature_qname` and of its parameters, for `feature <F>` (`REQ-TRS-BT-049 #feature`):
/// key `""` for the selection, else the parameter name; each value `Design::Esc [compile]`, sorted. Only what readers
/// show ([`Consumer::visible`]).
pub fn feature_consumers(elements: &[RawElement], feature_qname: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let ix = Index::new(elements);
    let prefix = format!("{feature_qname}.");
    for c in ix.consumers() {
        for e in c.edges.iter().filter(|e| c.visible(e)) {
            let key = if e.item == feature_qname {
                String::new()
            } else if let Some(p) = e.item.strip_prefix(&prefix) {
                p.to_string()
            } else {
                continue;
            };
            let v = out.entry(key).or_default();
            let s = c.short();
            if !v.contains(&s) {
                v.push(s);
            }
        }
    }
    for v in out.values_mut() {
        v.sort();
    }
    out
}

/// The earliest mechanism stage among the consumers present in Configuration `cfg_idx` at `stage`, per windowed item
/// (a feature's qualified name or `<feature>.<param>`), for the generator request's `latestAccepted`
/// (`REQ-TRS-BT-049 #contract`). Empty for a model with no consumer.
pub fn latest_accepted(elements: &[RawElement], cfg_idx: usize, stage: Option<BindingTime>) -> HashMap<String, BindingTime> {
    let mut out: HashMap<String, BindingTime> = HashMap::new();
    if !elements.iter().any(is_feature_def) {
        return out;
    }
    let ix = Index::new(elements);
    let cons = ix.consumers();
    if cons.is_empty() {
        return out;
    }
    let view = ConfigView::new(elements, &ix);
    for c in &cons {
        if !view.present(c, cfg_idx, stage) {
            continue;
        }
        for e in c.edges.iter().filter(|e| e.window.is_some()) {
            let s = out.entry(e.item.clone()).or_insert(c.stage);
            if c.stage < *s {
                *s = c.stage;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_product_features_are_the_top_level_conjuncts() {
        let p = |s: &str| variability::parse(s).unwrap();
        assert_eq!(every_product_features(&p("A::X")), ["A::X"]);
        assert_eq!(every_product_features(&p("A::X and not A::Y")), ["A::X", "A::Y"]);
        assert!(every_product_features(&p("A::X or A::Y")).is_empty());
        assert_eq!(every_product_features(&p("A::X and (A::Y or A::Z)")), ["A::X"]);
        assert!(every_product_features(&p("not (A::X and A::Y)")).is_empty());
    }

    #[test]
    fn paths_compare_without_prefixes_symbols_and_trailing_slashes() {
        assert_eq!(norm_path("repo:src/"), "src");
        assert_eq!(norm_path("./src/telemetry.c#send"), "src/telemetry.c");
        assert_eq!(norm_path(" src/a.c "), "src/a.c");
    }

    #[test]
    fn hosts_are_design_kinds_only() {
        assert!(hosts(Some(&ElementType::PartDef)) && hosts(Some(&ElementType::StateDef)) && hosts(Some(&ElementType::Part)));
        for t in [ElementType::Requirement, ElementType::TestCase, ElementType::FeatureDef, ElementType::Configuration, ElementType::ADR, ElementType::Package] {
            assert!(!hosts(Some(&t)), "{t:?}");
        }
    }
}
