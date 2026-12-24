//! t-wise sampling of a product line (`ADR-SYS-SAMPLE-001`, `REQ-TRS-SAMPLE-000..007`, GH #620 item 1).
//!
//! The **interaction universe** is the concrete features that vary between valid products: not abstract, not
//! `retired`, neither core nor dead. A *t-tuple* gives `t` features of the universe a value each; it is *valid* when
//! some valid product contains it. The authored Configurations that are complete (not staged with open features),
//! not `retired` and valid products cover the tuples their effective selections contain. [`sample`] proposes, one
//! product at a time (IncLing/YASA style), valid products that cover the rest; [`gate_findings`] is the opt-in
//! `W255` of `validate`.
//!
//! Everything runs on the clause encoding of `feature-check --deep` ([`crate::feature_model::feature_space`]) with
//! the batsat engine ([`crate::solver`]); a proposal is checked with the same rules `validate` applies to a
//! Configuration, on the model as it would be with the proposal written ([`crate::mutate::elements_with`]).
//! The output depends only on the model, `t`, the seed and the options: tuples are ordered by feature qualified
//! name and shuffled by a fixed PRNG ([`SplitMix64`]), and no hash-map order reaches it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{json, Value};
use serde_yaml::{Mapping, Value as Yaml};

use crate::config::ValidateConfig;
use crate::cross_tier::CrossTier;
use crate::element::{ElementType, RawElement};
use crate::feature_model::{feature_space, FeatureSpace, MAX_DEEP_FEATURES};
use crate::solver::{Lit, Solver};
use crate::staging::StageContext;
use crate::validator::{Finding, Severity};

/// The largest number of candidate t-tuples (`C(n, t) · 2^t`) a run accepts (decision 8).
pub const MAX_CANDIDATES: u128 = 10_000_000;
/// The default `--max-configs`.
pub const DEFAULT_MAX_CONFIGS: usize = 1000;
/// The default `--id-prefix`.
pub const DEFAULT_ID_PREFIX: &str = "CONF-SAMPLE";
/// While extending one product, the number of tuples the solver may reject before the rest are left to later
/// products: bounds the work per product on a large universe without changing the result on a small one.
const MAX_REJECTED_PER_PRODUCT: usize = 1000;

/// Why a sampling run cannot start. Every variant is a refusal (exit status 1).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SampleError {
    #[error("the model declares no FeatureDef, so there is nothing to sample")]
    NoFeatureModel,
    #[error("--t must be 1, 2 or 3 (got {0})")]
    BadT(usize),
    #[error("the feature model has {0} features, above the limit of {MAX_DEEP_FEATURES} of the solver-backed analysis")]
    TooManyFeatures(usize),
    #[error("{features} features in the interaction universe give {candidates} candidate {t}-tuples, above the limit of {MAX_CANDIDATES}{hint}")]
    TooManyTuples { features: usize, t: usize, candidates: u128, hint: String },
    #[error("the feature model is void: no valid product exists (`feature-check --deep` explains why)")]
    Void,
    #[error("no Configuration '{0}' in the model")]
    BaseNotFound(String),
    #[error("--base '{id}' has status {status}; a derived Configuration needs an approved or released base (E215)")]
    BaseStatus { id: String, status: String },
    #[error("the decisions of --base '{0}' leave no valid product")]
    BaseVoid(String),
    #[error("the feature model has cross-tier constraints ({}), whose lower-tier facts only a Configuration consolidating that tier fixes — run `sample --base <CONF>` with such a Configuration", .0.join("; "))]
    CrossTierNeedsBase(Vec<String>),
    #[error("--id-prefix '{0}' does not make a valid Configuration id (expected CONF-<AREA>, giving CONF-<AREA>-001)")]
    BadIdPrefix(String),
}

/// Which authored Configurations count as covering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthoredRule {
    /// `sample`: every complete, non-retired Configuration, drafts included (question 5).
    Sample,
    /// The `W255` gate: the non-draft ones only (question 7).
    Gate,
}

// ── Tuples ────────────────────────────────────────────────────────────────────

/// A fixed-size bit set over tuple indices.
#[derive(Clone)]
struct Bits(Vec<u64>);

impl Bits {
    fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }
    fn get(&self, i: usize) -> bool {
        self.0[i / 64] >> (i % 64) & 1 == 1
    }
    fn set(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }
}

fn binom_u128(n: usize, k: usize) -> u128 {
    if k > n {
        return 0;
    }
    let mut r: u128 = 1;
    for i in 0..k {
        r = r * (n - i) as u128 / (i + 1) as u128;
    }
    r
}

/// The t-tuples over a universe of `n` features. Tuple index = `rank(combination) · 2^t + polarity`, where the rank is
/// the combination's colexicographic rank and bit `j` of the polarity is the value of its `j`-th feature.
struct Tuples {
    n: usize,
    t: usize,
    /// `binom[a][b]` = C(a, b) for `a ≤ n`, `b ≤ t`.
    binom: Vec<Vec<usize>>,
}

impl Tuples {
    fn new(n: usize, t: usize) -> Tuples {
        let binom = (0..=n).map(|a| (0..=t).map(|b| binom_u128(a, b) as usize).collect()).collect();
        Tuples { n, t, binom }
    }
    fn c(&self, a: usize, b: usize) -> usize {
        if b > a {
            0
        } else {
            self.binom[a][b]
        }
    }
    fn count(&self) -> usize {
        self.c(self.n, self.t) << self.t
    }
    fn index(&self, combo: &[usize], pol: usize) -> usize {
        let rank: usize = combo.iter().enumerate().map(|(i, &c)| self.c(c, i + 1)).sum();
        (rank << self.t) | pol
    }
    /// The combination and polarity of tuple `idx`.
    fn decode(&self, idx: usize) -> (Vec<usize>, usize) {
        let pol = idx & ((1 << self.t) - 1);
        let mut r = idx >> self.t;
        let mut combo = vec![0; self.t];
        let mut hi = self.n;
        for i in (1..=self.t).rev() {
            // the largest c < hi with C(c, i) ≤ r (binary search: C(·, i) is non-decreasing)
            let (mut lo, mut up) = (i - 1, hi - 1);
            while lo < up {
                let mid = (lo + up).div_ceil(2);
                if self.c(mid, i) <= r {
                    lo = mid;
                } else {
                    up = mid - 1;
                }
            }
            combo[i - 1] = lo;
            r -= self.c(lo, i);
            hi = lo;
        }
        (combo, pol)
    }
    /// Every combination, in lexicographic order of the feature positions.
    fn for_each_combo(&self, mut f: impl FnMut(&[usize])) {
        let (n, t) = (self.n, self.t);
        if t > n {
            return;
        }
        let mut idx: Vec<usize> = (0..t).collect();
        loop {
            f(&idx);
            let mut i = t;
            loop {
                if i == 0 {
                    return;
                }
                i -= 1;
                if idx[i] != i + n - t {
                    break;
                }
            }
            idx[i] += 1;
            for j in i + 1..t {
                idx[j] = idx[j - 1] + 1;
            }
        }
    }
    /// Every tuple `product` (a value per universe feature) contains.
    fn for_each_in(&self, product: &[bool], mut f: impl FnMut(usize)) {
        self.for_each_combo(|c| {
            let pol = c.iter().enumerate().map(|(j, &u)| (product[u] as usize) << j).sum();
            f(self.index(c, pol));
        });
    }
}

/// SplitMix64: a fixed, platform-independent PRNG, so a seed gives the same order everywhere.
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Fisher–Yates.
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
    }
}

// ── Preparation: universe, valid tuples, authored coverage ────────────────────

/// An authored Configuration as the coverage reads it.
#[derive(Debug, Clone)]
pub struct Authored {
    pub id: String,
    /// Whether its product counts as covering.
    pub counted: bool,
    /// Why it does not count.
    pub reason: Option<String>,
}

struct Base {
    idx: usize,
    id: String,
    feature_model: Option<String>,
    sub_configurations: Option<Vec<String>>,
    /// The features it leaves open (concrete or not).
    open: BTreeSet<String>,
}

/// The interaction universe of a model, which of its t-tuples are valid, and which the authored Configurations cover.
pub struct Prepared {
    pub t: usize,
    space: FeatureSpace,
    solver: Solver,
    /// Universe position → solver variable; ordered by qualified name.
    universe: Vec<usize>,
    tuples: Tuples,
    valid: Bits,
    covered: Bits,
    pub valid_count: usize,
    pub covered_count: usize,
    pub candidates: usize,
    pub authored: Vec<Authored>,
    base: Option<Base>,
}

fn is_cfg(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::Configuration)
}

fn lit(v: usize, on: bool) -> Lit {
    if on {
        Lit::pos(v)
    } else {
        Lit::neg(v)
    }
}

/// Index of the Configuration `r` names (id or qualified name).
fn find_cfg(elements: &[RawElement], r: &str) -> Option<usize> {
    elements.iter().position(|e| is_cfg(e) && (e.frontmatter.id.as_deref() == Some(r) || e.qualified_name == r))
}

/// Build the interaction universe of `elements` for strength `t`, decide which t-tuples are valid, and credit the
/// authored Configurations `rule` counts. With `base`, the universe is what that Configuration leaves open and its
/// decisions (and its consolidated lower tiers' selections) are fixed facts.
pub fn prepare(elements: &[RawElement], cross: &CrossTier, t: usize, base: Option<&str>, rule: AuthoredRule) -> Result<Prepared, SampleError> {
    if !(1..=3).contains(&t) {
        return Err(SampleError::BadT(t));
    }
    let nf = elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)).count();
    if nf == 0 {
        return Err(SampleError::NoFeatureModel);
    }
    if nf > MAX_DEEP_FEATURES {
        return Err(SampleError::TooManyFeatures(nf));
    }
    let space = feature_space(elements).ok_or(SampleError::NoFeatureModel)?;
    let ctx = StageContext::new(elements);
    let names = &space.names;
    let concrete = |q: &str| !space.is_abstract.contains(q);

    // Fixed facts: what --base decided, and what its consolidated lower tiers rule out.
    let mut facts: Vec<Lit> = Vec::new();
    let base = match base {
        None => {
            let labels = cross.constraint_labels(elements);
            if !labels.is_empty() {
                return Err(SampleError::CrossTierNeedsBase(labels));
            }
            None
        }
        Some(r) => {
            let i = find_cfg(elements, r).ok_or_else(|| SampleError::BaseNotFound(r.to_string()))?;
            let e = &elements[i];
            let id = crate::staging::label(e);
            let status = e.frontmatter.status.clone().unwrap_or_else(|| "(none)".to_string());
            if !matches!(status.as_str(), "approved" | "released") {
                return Err(SampleError::BaseStatus { id, status });
            }
            let closed = ctx.closed_selection(i);
            let open: BTreeSet<String> = match ctx.stage(i) {
                Some(_) => ctx.open_features(i).into_iter().collect(),
                None => names.iter().filter(|q| !closed.contains_key(*q)).cloned().collect(),
            };
            for (v, q) in names.iter().enumerate() {
                if !open.contains(q) && concrete(q) {
                    facts.push(lit(v, closed.get(q).copied().unwrap_or(false)));
                }
            }
            for q in cross.forced_off(elements, &e.qualified_name) {
                if let Some(&v) = space.var_of.get(&q) {
                    facts.push(Lit::neg(v));
                }
            }
            Some(Base { idx: i, id, feature_model: e.frontmatter.feature_model.clone(), sub_configurations: e.frontmatter.sub_configurations.clone(), open })
        }
    };

    let mut cnf = space.cnf.clone();
    for f in &facts {
        cnf.add(vec![*f]);
    }
    let mut solver = Solver::from_cnf(&cnf);
    let Some(m0) = solver.solve(&[]) else {
        return Err(match &base {
            Some(b) => SampleError::BaseVoid(b.id.clone()),
            None => SampleError::Void,
        });
    };

    // The universe: concrete, not retired, open (with --base), and neither core nor dead under the facts.
    let mut witnesses: Vec<Vec<bool>> = vec![m0];
    let mut universe: Vec<usize> = Vec::new();
    for (v, q) in names.iter().enumerate() {
        if !concrete(q) || space.retired.contains(q) || base.as_ref().is_some_and(|b| !b.open.contains(q)) {
            continue;
        }
        let can = |val: bool, solver: &mut Solver, witnesses: &mut Vec<Vec<bool>>| -> bool {
            if witnesses.iter().any(|m| m[v] == val) {
                return true;
            }
            match solver.solve(&[lit(v, val)]) {
                Some(m) => {
                    witnesses.push(m);
                    true
                }
                None => false,
            }
        };
        if can(true, &mut solver, &mut witnesses) && can(false, &mut solver, &mut witnesses) {
            universe.push(v);
        }
    }
    let n = universe.len();
    let candidates = binom_u128(n, t) << t;
    if candidates > MAX_CANDIDATES {
        let smaller = (1..t).rev().find(|&s| (binom_u128(n, s) << s) <= MAX_CANDIDATES);
        let mut hint = match smaller {
            Some(s) => format!(" — use --t {s}"),
            None => String::new(),
        };
        hint.push_str(if hint.is_empty() { " — " } else { ", or " });
        hint.push_str("narrow the universe with --base <CONF>");
        return Err(SampleError::TooManyTuples { features: n, t, candidates, hint });
    }
    let tuples = Tuples::new(n, t);
    let total = tuples.count();
    let project = |m: &[bool]| -> Vec<bool> { universe.iter().map(|&v| m[v]).collect() };
    let mut valid = Bits::new(total);
    let mut known = Bits::new(total);
    for m in &witnesses {
        tuples.for_each_in(&project(m), |i| {
            valid.set(i);
            known.set(i);
        });
    }

    // The authored products.
    let mut covered = Bits::new(total);
    let mut configs: Vec<usize> = elements.iter().enumerate().filter(|(_, e)| is_cfg(e)).map(|(i, _)| i).collect();
    configs.sort_by_key(|&i| crate::staging::label(&elements[i]));
    let mut authored = Vec::new();
    for i in configs {
        let e = &elements[i];
        if let Some(b) = &base {
            if i == b.idx || !ctx.ancestors(i).contains(&b.idx) {
                continue; // with --base, only its descendants are products of the sampled space
            }
        }
        let status = e.frontmatter.status.as_deref().unwrap_or("");
        let reason = if status == "retired" {
            Some("retired".to_string())
        } else if rule == AuthoredRule::Gate && status == "draft" {
            Some("draft".to_string())
        } else if e.frontmatter.feature_selections().is_empty() {
            Some("selects no feature (W016)".to_string())
        } else if !ctx.open_features(i).is_empty() {
            Some("staged with open features".to_string())
        } else {
            None
        };
        let id = crate::staging::label(e);
        if let Some(reason) = reason {
            authored.push(Authored { id, counted: false, reason: Some(reason) });
            continue;
        }
        let closed = ctx.closed_selection(i);
        let on = |q: &str| closed.get(q).copied().unwrap_or(false);
        let lits: Vec<Lit> = names.iter().enumerate().filter(|(_, q)| concrete(q)).map(|(v, q)| lit(v, on(q))).collect();
        if !solver.is_sat(&lits) {
            let why = if base.is_some() { "not a valid product within the base's decisions" } else { "not a valid product (feature-check --deep says why)" };
            authored.push(Authored { id, counted: false, reason: Some(why.to_string()) });
            continue;
        }
        let product: Vec<bool> = universe.iter().map(|&v| on(&names[v])).collect();
        tuples.for_each_in(&product, |i| {
            valid.set(i);
            known.set(i);
            covered.set(i);
        });
        authored.push(Authored { id, counted: true, reason: None });
    }

    // Every other tuple: one solver call each, every model found crediting all the tuples it contains.
    let mut ask: Vec<usize> = Vec::new();
    tuples.for_each_combo(|c| {
        for pol in 0..(1usize << t) {
            let i = tuples.index(c, pol);
            if !known.get(i) {
                ask.push(i);
            }
        }
    });
    for i in ask {
        if known.get(i) {
            continue;
        }
        let (c, pol) = tuples.decode(i);
        let lits: Vec<Lit> = c.iter().enumerate().map(|(j, &u)| lit(universe[u], pol >> j & 1 == 1)).collect();
        match solver.solve(&lits) {
            Some(m) => tuples.for_each_in(&project(&m), |k| {
                valid.set(k);
                known.set(k);
            }),
            None => known.set(i),
        }
    }
    let valid_count = (0..total).filter(|&i| valid.get(i)).count();
    let covered_count = (0..total).filter(|&i| covered.get(i)).count();
    Ok(Prepared { t, space, solver, universe, tuples, valid, covered, valid_count, covered_count, candidates: total, authored, base })
}

impl Prepared {
    /// The features of the universe, by qualified name, sorted.
    pub fn universe_names(&self) -> Vec<String> {
        self.universe.iter().map(|&v| self.space.names[v].clone()).collect()
    }

    /// Tuple `idx` as (feature, selected) pairs.
    fn tuple(&self, idx: usize) -> Vec<(String, bool)> {
        let (c, pol) = self.tuples.decode(idx);
        c.iter().enumerate().map(|(j, &u)| (self.space.names[self.universe[u]].clone(), pol >> j & 1 == 1)).collect()
    }

    /// The valid tuples `covered` misses, in canonical order (by feature qualified name, then polarity).
    fn missing(&self, covered: &Bits) -> Vec<usize> {
        let mut out = Vec::new();
        self.tuples.for_each_combo(|c| {
            for pol in 0..(1usize << self.t) {
                let i = self.tuples.index(c, pol);
                if self.valid.get(i) && !covered.get(i) {
                    out.push(i);
                }
            }
        });
        out
    }

    /// The valid tuples no counted authored Configuration covers.
    pub fn uncovered(&self) -> Vec<Vec<(String, bool)>> {
        self.missing(&self.covered).into_iter().map(|i| self.tuple(i)).collect()
    }

    /// Generate products (full solver models) one at a time until every valid tuple is covered or `max` products are
    /// made (decision 4). Returns the products and whether `max` stopped the generation.
    fn generate(&mut self, seed: u64, max: usize) -> (Vec<Vec<bool>>, bool) {
        let n = self.universe.len();
        let mut order = self.missing(&self.covered);
        SplitMix64::new(seed).shuffle(&mut order);
        let mut covered = self.covered.clone();
        let mut out: Vec<Vec<bool>> = Vec::new();
        let mut pos = 0;
        loop {
            while pos < order.len() && covered.get(order[pos]) {
                pos += 1;
            }
            if pos == order.len() {
                return (out, false);
            }
            if out.len() >= max {
                return (out, true);
            }
            let mut assign: Vec<Option<bool>> = vec![None; n];
            let mut lits: Vec<Lit> = Vec::new();
            let (c, pol) = self.tuples.decode(order[pos]);
            for (j, &u) in c.iter().enumerate() {
                let val = pol >> j & 1 == 1;
                assign[u] = Some(val);
                lits.push(lit(self.universe[u], val));
            }
            let Some(mut model) = self.solver.solve(&lits) else {
                covered.set(order[pos]); // cannot happen: the tuple is valid
                continue;
            };
            // Add every uncovered tuple the solver accepts alongside, in order.
            let mut rejected = 0usize;
            for &idx in &order[pos + 1..] {
                if covered.get(idx) {
                    continue;
                }
                let (c, pol) = self.tuples.decode(idx);
                let mut new: Vec<(usize, bool)> = Vec::new();
                let mut clash = false;
                for (j, &u) in c.iter().enumerate() {
                    let val = pol >> j & 1 == 1;
                    match assign[u] {
                        Some(a) if a != val => clash = true,
                        Some(_) => {}
                        None => new.push((u, val)),
                    }
                }
                if clash || new.is_empty() {
                    continue;
                }
                if new.iter().all(|&(u, val)| model[self.universe[u]] == val) {
                    for (u, val) in new {
                        assign[u] = Some(val);
                        lits.push(lit(self.universe[u], val));
                    }
                    continue;
                }
                if rejected >= MAX_REJECTED_PER_PRODUCT {
                    continue;
                }
                let mut trial = lits.clone();
                trial.extend(new.iter().map(|&(u, val)| lit(self.universe[u], val)));
                match self.solver.solve(&trial) {
                    Some(m) => {
                        model = m;
                        for (u, val) in new {
                            assign[u] = Some(val);
                        }
                        lits = trial;
                    }
                    None => rejected += 1,
                }
            }
            // Complete it, preferring for each open feature the value the uncovered tuples still want most.
            let mut want = vec![0i64; n];
            for &idx in &order[pos..] {
                if covered.get(idx) {
                    continue;
                }
                let (c, pol) = self.tuples.decode(idx);
                if c.iter().enumerate().any(|(j, &u)| assign[u].is_some_and(|a| a != (pol >> j & 1 == 1))) {
                    continue;
                }
                for (j, &u) in c.iter().enumerate() {
                    if assign[u].is_none() {
                        want[u] += if pol >> j & 1 == 1 { 1 } else { -1 };
                    }
                }
            }
            for u in 0..n {
                if assign[u].is_some() {
                    continue;
                }
                let v = self.universe[u];
                let pref = match want[u] {
                    w if w > 0 => true,
                    w if w < 0 => false,
                    _ => model[v],
                };
                if model[v] != pref {
                    let mut trial = lits.clone();
                    trial.push(lit(v, pref));
                    if let Some(m) = self.solver.solve(&trial) {
                        model = m;
                    }
                }
                assign[u] = Some(model[v]);
                lits.push(lit(v, model[v]));
            }
            let product: Vec<bool> = self.universe.iter().map(|&v| model[v]).collect();
            self.tuples.for_each_in(&product, |i| covered.set(i));
            out.push(model);
        }
    }
}

// ── Proposals ─────────────────────────────────────────────────────────────────

/// What a `sample` run is asked for.
pub struct SampleOptions<'a> {
    pub t: usize,
    pub seed: u64,
    pub base: Option<&'a str>,
    pub max_configs: usize,
    /// Compute `newSlices` (decision 9); `--no-slices` turns it off.
    pub slices: bool,
    pub id_prefix: &'a str,
    /// The directory the proposals are (or would be) written to, relative to the model root, `/`-separated.
    pub dir: &'a str,
    /// The command line, as recorded in a written proposal's body.
    pub command: &'a str,
    /// The binary version, as recorded in a written proposal's body.
    pub version: &'a str,
}

/// One proposed product.
#[derive(Debug, Clone)]
pub struct Proposal {
    pub id: String,
    /// Model-relative path of its file.
    pub rel: String,
    /// The file it is written as.
    pub content: String,
    /// The `features:` map it names.
    pub features: BTreeMap<String, bool>,
    /// The concrete features the product selects, sorted.
    pub selection: Vec<String>,
    pub bindings: BTreeMap<String, Yaml>,
    /// The tuples it covers that no authored Configuration and no earlier proposal covers.
    pub covers: Vec<Vec<(String, bool)>>,
    /// TestCases whose verification slice differs from their slice in every authored complete Configuration.
    pub new_slices: Option<usize>,
}

/// A product that was not proposed because it would not validate.
#[derive(Debug, Clone)]
pub struct Dropped {
    pub selection: Vec<String>,
    pub reason: String,
    /// The `parameterConstraints:` ids it breaks with every value tried, when that is why.
    pub constraints: Vec<String>,
    /// How many tuples it was to cover first.
    pub tuples: usize,
}

/// The result of [`sample`].
pub struct SampleReport {
    pub prep: Prepared,
    pub seed: u64,
    pub proposals: Vec<Proposal>,
    pub dropped: Vec<Dropped>,
    /// Valid tuples neither the authored Configurations nor the proposals cover, in canonical order.
    pub remaining: Vec<Vec<(String, bool)>>,
    /// `--max-configs` stopped the generation.
    pub stopped: bool,
}

/// A required parameter a proposal must bind (decision 5), with the values the repair may try, in order.
#[derive(Clone)]
struct Required {
    key: String,
    /// The lower bound (first `enumValues:` literal), the upper bound (last literal), then [`more_candidates`].
    cands: Vec<Yaml>,
    range: Option<(f64, f64)>,
    enums: Option<Vec<String>>,
}

impl Required {
    fn admits(&self, v: &Yaml) -> bool {
        match (&self.range, &self.enums, v) {
            (Some((lo, hi)), _, Yaml::Number(n)) => n.as_f64().is_some_and(|x| x >= *lo && x <= *hi),
            (_, Some(e), Yaml::String(s)) => e.contains(s),
            _ => false,
        }
    }
    fn push(&mut self, v: Yaml) {
        if self.admits(&v) && !self.cands.contains(&v) {
            self.cands.push(v);
        }
    }
}

/// The number literals of a constraint expression (`415` in `X.v == 415`).
fn literals(expr: &str) -> Vec<f64> {
    expr.split(|c: char| c.is_whitespace() || "()<>=!+*/,&|".contains(c))
        .filter(|t| !t.is_empty() && !t.chars().any(|c| c.is_alphabetic() || c == '_' || c == ':'))
        .filter_map(|t| t.parse::<f64>().ok())
        .collect()
}

fn number(x: f64) -> Yaml {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        Yaml::Number((x as i64).into())
    } else {
        Yaml::Number(x.into())
    }
}

fn parse_range(s: &str) -> Option<(f64, f64)> {
    let (lo, hi) = s.split_once("..")?;
    let hi = hi.trim();
    let hi = hi.strip_prefix('=').unwrap_or(hi).trim();
    Some((lo.trim().parse().ok()?, hi.parse().ok()?))
}

/// The required parameters of feature `fd` that a Configuration has to bind: `isRequired: true`, no value, default,
/// fallback or derivation, not bound at run time. `None` value pair when neither a range nor an enumeration gives a
/// value (left unbound, as an author would have to).
fn required_params(fd: &RawElement, narrow: &dyn Fn(&str) -> Option<crate::staging::Narrow>) -> Vec<Required> {
    use crate::staging::Narrow;
    let mut out = Vec::new();
    for p in fd.frontmatter.parameters.iter().flatten() {
        let Some(m) = p.as_mapping() else { continue };
        let get = |k: &str| m.get(Yaml::String(k.to_string()));
        let Some(name) = get("name").and_then(Yaml::as_str) else { continue };
        let required = get("isRequired").and_then(Yaml::as_bool).unwrap_or(false);
        let given = ["value", "default", "fallback", "derivedFrom"].iter().any(|k| get(k).is_some()) || get("isFixed").and_then(Yaml::as_bool).unwrap_or(false);
        let runtime = get("bindingTime").and_then(Yaml::as_str).and_then(crate::binding_time::BindingTime::parse).is_some_and(|b| b.is_runtime());
        if !required || given || runtime {
            continue;
        }
        let key = format!("{}.{name}", fd.qualified_name);
        let range = get("range").and_then(Yaml::as_str).and_then(parse_range);
        let enums: Option<Vec<String>> = get("enumValues").and_then(Yaml::as_sequence).map(|s| s.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
        let (range, enums) = match (narrow(&key), range, enums) {
            (Some(Narrow::Range(a, b)), Some((lo, hi)), _) => (Some((a.max(lo), b.min(hi))), None),
            (Some(Narrow::Range(a, b)), None, _) => (Some((a, b)), None),
            (_, Some(r), _) => (Some(r), None),
            (Some(Narrow::Enum(v)), _, _) if !v.is_empty() => (None, Some(v)),
            (_, None, Some(v)) if !v.is_empty() => (None, Some(v)),
            _ => continue,
        };
        let cands = match (&range, &enums) {
            (Some((lo, hi)), _) => vec![number(*lo), number(*hi)],
            (_, Some(v)) => vec![Yaml::String(v[0].clone()), Yaml::String(v[v.len() - 1].clone())],
            _ => continue,
        };
        let mut r = Required { key, cands: Vec::new(), range, enums };
        for c in cands {
            r.push(c);
        }
        out.push(r);
    }
    out
}

/// What the feature tree adds to the features named `true` (`ADR-SYS-CFGVAL-002`): every ancestor of a selected
/// feature, every mandatory member of a selected feature, every mandatory top-level feature.
fn tree_closure(space: &FeatureSpace, named: &BTreeSet<String>) -> BTreeSet<String> {
    let mut sel: BTreeSet<String> = named.clone();
    for q in &space.names {
        if space.mandatory.contains(q) && space.parent.get(q).cloned().flatten().is_none() {
            sel.insert(q.clone());
        }
    }
    loop {
        let before = sel.len();
        let snapshot: Vec<String> = sel.iter().cloned().collect();
        for q in &snapshot {
            if let Some(Some(p)) = space.parent.get(q) {
                sel.insert(p.clone());
            }
            for c in space.children.get(q).into_iter().flatten() {
                if space.mandatory.contains(c) {
                    sel.insert(c.clone());
                }
            }
        }
        if sel.len() == before {
            return sel;
        }
    }
}

fn tuple_text(t: &[(String, bool)]) -> String {
    t.iter().map(|(f, on)| if *on { f.clone() } else { format!("!{f}") }).collect::<Vec<_>>().join(" & ")
}

fn tuple_json(t: &[(String, bool)]) -> Value {
    Value::Array(t.iter().map(|(f, on)| json!({"feature": f, "selected": on})).collect())
}

/// The ids of the `parameterConstraints:` entries a finding message names.
fn constraint_id(msg: &str) -> Option<String> {
    let rest = msg.split("parameterConstraints '").nth(1)?;
    Some(rest.split('\'').next()?.to_string())
}

struct Draft {
    model: Vec<bool>,
    features: BTreeMap<String, bool>,
    selection: Vec<String>,
    required: Vec<Required>,
    /// The candidate each required parameter takes (an index into its `cands`).
    choice: Vec<usize>,
    first_tuples: usize,
}

#[allow(clippy::too_many_arguments)]
fn render(prep: &Prepared, opts: &SampleOptions, feature_model: &str, id: &str, k: usize, d: &Draft, covers: &[Vec<(String, bool)>]) -> (String, BTreeMap<String, Yaml>) {
    let s = |v: &str| Yaml::String(v.to_string());
    let mut m = Mapping::new();
    m.insert(s("type"), s("Configuration"));
    m.insert(s("id"), s(id));
    m.insert(s("name"), s(&format!("Sampled product {k} (t = {}, seed {})", opts.t, opts.seed)));
    m.insert(s("status"), s("draft"));
    m.insert(s("featureModel"), s(feature_model));
    if let Some(b) = &prep.base {
        m.insert(s("derivedFrom"), s(&b.id));
        if let Some(sc) = b.sub_configurations.as_ref().filter(|v| !v.is_empty()) {
            m.insert(s("subConfigurations"), Yaml::Sequence(sc.iter().map(|x| s(x)).collect()));
        }
    }
    m.insert(s("tags"), Yaml::Sequence(vec![s("sampled")]));
    let mut fm = Mapping::new();
    for (f, on) in &d.features {
        fm.insert(s(f), Yaml::Bool(*on));
    }
    m.insert(s("features"), Yaml::Mapping(fm));
    let bindings: BTreeMap<String, Yaml> = d.required.iter().zip(&d.choice).map(|(r, &c)| (r.key.clone(), r.cands[c].clone())).collect();
    if !bindings.is_empty() {
        let mut bm = Mapping::new();
        for (k, v) in &bindings {
            bm.insert(s(k), v.clone());
        }
        m.insert(s("parameterBindings"), Yaml::Mapping(bm));
    }
    let yaml = serde_yaml::to_string(&Yaml::Mapping(m)).unwrap_or_default();
    let mut body = format!(
        "Proposed by `{}` (syscribe {}): a t-wise sample with t = {}, seed {}{} (ADR-SYS-SAMPLE-001). Review it, then promote it or delete it.\n",
        opts.command,
        opts.version,
        opts.t,
        opts.seed,
        prep.base.as_ref().map(|b| format!(", deciding what `{}` leaves open", b.id)).unwrap_or_default(),
    );
    body.push_str(&format!("\nIt covers {} combination(s) of {} feature decision(s) that no authored Configuration and no earlier proposal covers:\n\n", covers.len(), opts.t));
    for c in covers {
        let parts: Vec<String> = c.iter().map(|(f, on)| format!("`{f}` {}", if *on { "selected" } else { "not selected" })).collect();
        body.push_str(&format!("- {}\n", parts.join(", ")));
    }
    (format!("---\n{yaml}---\n\n{body}"), bindings)
}

/// Move each parameter `d` binds that a broken constraint reads to its next candidate; `false` when none can move.
fn advance(d: &mut Draft, broken: &BTreeSet<String>, exprs: &BTreeMap<String, String>) -> bool {
    let read: BTreeSet<String> = broken.iter().filter_map(|id| exprs.get(id)).flat_map(|x| crate::feature_model::extract_param_paths(x)).collect();
    let mut moved = false;
    for (r, c) in d.required.iter().zip(d.choice.iter_mut()) {
        if read.contains(&r.key) && *c + 1 < r.cands.len() {
            *c += 1;
            moved = true;
        }
    }
    moved
}

/// Propose valid products that, with the authored Configurations, cover every valid t-tuple (decisions 4–9). Nothing
/// is written: each proposal comes with the file that `--write` writes, checked on the model as it would be with
/// every proposal written.
pub fn sample(elements: &[RawElement], model_root: &Path, config: &ValidateConfig, opts: &SampleOptions) -> Result<SampleReport, SampleError> {
    let first_id = crate::reserved_ids::format_id(opts.id_prefix, 1);
    if !crate::resolver::is_stable_id(&first_id) || !opts.id_prefix.starts_with("CONF") {
        return Err(SampleError::BadIdPrefix(opts.id_prefix.to_string()));
    }
    let cross = CrossTier::build(elements, config);
    let mut prep = prepare(elements, &cross, opts.t, opts.base, AuthoredRule::Sample)?;
    let (models, stopped) = prep.generate(opts.seed, opts.max_configs);
    let ctx = StageContext::new(elements);
    let space = &prep.space;
    let concrete = |q: &str| !space.is_abstract.contains(q);

    // featureModel: the base's, else the one the authored Configurations name most, else the catalogue root.
    let feature_model = match &prep.base {
        Some(b) => b.feature_model.clone().unwrap_or_else(|| space.catalogue.clone()),
        None => {
            let mut count: BTreeMap<String, usize> = BTreeMap::new();
            for e in elements.iter().filter(|e| is_cfg(e)) {
                if let Some(f) = &e.frontmatter.feature_model {
                    *count.entry(f.clone()).or_default() += 1;
                }
            }
            count.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(f, _)| f).unwrap_or_else(|| space.catalogue.clone())
        }
    };
    let base_idx = prep.base.as_ref().map(|b| b.idx);
    let base_bound: BTreeSet<String> = match base_idx {
        Some(i) => match elements[i].frontmatter.effective_parameter_bindings() {
            Some(Yaml::Mapping(m)) => m.keys().filter_map(|k| k.as_str()).map(|k| ctx.canon_key(k)).collect(),
            _ => BTreeSet::new(),
        },
        None => BTreeSet::new(),
    };
    let fdefs: BTreeMap<&str, &RawElement> =
        elements.iter().filter(|e| e.frontmatter.element_type == Some(ElementType::FeatureDef)).map(|e| (e.qualified_name.as_str(), e)).collect();

    // Each product as a draft: the features: map, the parameters it must bind, the tuples it was made for.
    let mut drafts: Vec<Draft> = Vec::new();
    let mut seen = prep.covered.clone();
    for model in models {
        let on = |q: &str| space.var_of.get(q).is_some_and(|&v| model[v]);
        let selection: Vec<String> = space.names.iter().filter(|q| concrete(q) && on(q)).cloned().collect();
        let mut features: BTreeMap<String, bool> = BTreeMap::new();
        match &prep.base {
            // a child decides exactly what the base leaves open
            Some(b) => {
                for q in b.open.iter().filter(|q| concrete(q) && space.var_of.contains_key(*q)) {
                    features.insert(q.clone(), on(q));
                }
            }
            // every decision of the universe, and what else the product selects that the tree does not imply
            None => {
                for &v in &prep.universe {
                    features.insert(space.names[v].clone(), model[v]);
                }
                let named: BTreeSet<String> = features.iter().filter(|(_, on)| **on).map(|(q, _)| q.clone()).collect();
                let implied = tree_closure(space, &named);
                for q in &selection {
                    if !implied.contains(q) && !features.contains_key(q) {
                        features.insert(q.clone(), true);
                    }
                }
            }
        }
        if features.is_empty() {
            // a product that selects only what the tree implies still names one decision (W016 otherwise)
            if let Some(q) = space.names.iter().find(|q| concrete(q) && !space.retired.contains(*q)) {
                features.insert(q.clone(), on(q));
            }
        }
        let narrow = |key: &str| base_idx.and_then(|i| ctx.effective_narrowing(i, key));
        let mut required: Vec<Required> = Vec::new();
        for q in &selection {
            if let Some(fd) = fdefs.get(q.as_str()) {
                required.extend(required_params(fd, &narrow).into_iter().filter(|r| !base_bound.contains(&r.key)));
            }
        }
        let product: Vec<bool> = prep.universe.iter().map(|&v| model[v]).collect();
        let mut first_tuples = 0;
        prep.tuples.for_each_in(&product, |i| {
            if prep.valid.get(i) && !seen.get(i) {
                seen.set(i);
                first_tuples += 1;
            }
        });
        let choice = vec![0; required.len()];
        drafts.push(Draft { model, features, selection, required, choice, first_tuples });
    }

    // The repair's further candidates (a refinement of decision 5, REQ-TRS-SAMPLE-004 #repair): after the two
    // bounds, the constants the constraints that read the parameter compare it with, then the values the authored
    // Configurations bind it to — each inside the parameter's range or enumeration.
    let mut exprs: BTreeMap<String, String> = BTreeMap::new();
    for pkg in elements {
        for c in pkg.frontmatter.parameter_constraints.iter().flatten() {
            let Some(m) = c.as_mapping() else { continue };
            let get = |k: &str| m.get(Yaml::String(k.to_string())).and_then(Yaml::as_str);
            if let (Some(id), Some(expr)) = (get("id"), get("expression")) {
                exprs.entry(id.to_string()).or_insert_with(|| expr.to_string());
            }
        }
    }
    let mut authored_values: BTreeMap<String, Vec<Yaml>> = BTreeMap::new();
    for e in elements.iter().filter(|e| is_cfg(e)) {
        if let Some(Yaml::Mapping(m)) = e.frontmatter.effective_parameter_bindings() {
            for (k, v) in m {
                if let Some(k) = k.as_str() {
                    authored_values.entry(ctx.canon_key(k)).or_default().push(v.clone());
                }
            }
        }
    }
    for d in drafts.iter_mut() {
        for r in d.required.iter_mut() {
            let key = r.key.clone();
            let lits: Vec<f64> = exprs.values().filter(|x| crate::feature_model::extract_param_paths(x).contains(&key)).flat_map(|x| literals(x)).collect();
            for x in lits {
                r.push(number(x));
            }
            for v in authored_values.get(&r.key).into_iter().flatten() {
                let v = match v.as_f64() {
                    Some(x) => number(x),
                    None => v.clone(),
                };
                r.push(v);
            }
        }
    }

    // Allocate ids as `next-id` would (the model's ids and live reservations), and check the drafts on the model as it
    // would be with them written: lower bounds first, the upper bounds for a proposal that breaks a parameter
    // constraint, then drop what still does not validate.
    let taken = crate::reserved_ids::taken_ids(elements);
    let reserved: Vec<String> = crate::reserved_ids::read(&crate::reserved_ids::locate(model_root)).map(|l| l.into_iter().map(|r| r.id).collect()).unwrap_or_default();
    let first = crate::reserved_ids::next_number(taken.iter().map(String::as_str).chain(reserved.iter().map(String::as_str)), opts.id_prefix);
    let dir = opts.dir.trim_matches('/');
    let rel_of = |id: &str| if dir.is_empty() { format!("{id}.md") } else { format!("{dir}/{id}.md") };
    let ids: Vec<String> = (0..drafts.len()).map(|k| crate::reserved_ids::format_id(opts.id_prefix, first + k as u32)).collect();
    let mut dropped: Vec<Dropped> = Vec::new();
    // None = still to judge, Some(true) = clean, Some(false) = dropped
    let mut state: Vec<Option<bool>> = vec![None; drafts.len()];
    const MAX_ROUNDS: usize = 8;
    for round in 0..MAX_ROUNDS {
        let judged: Vec<usize> = (0..drafts.len()).filter(|&k| state[k].is_none()).collect();
        if judged.is_empty() {
            break;
        }
        let keep: Vec<usize> = (0..drafts.len()).filter(|&k| state[k] != Some(false)).collect();
        let files: Vec<(usize, std::path::PathBuf, String)> =
            keep.iter().map(|&k| (k, model_root.join(rel_of(&ids[k])), render(&prep, opts, &feature_model, &ids[k], k + 1, &drafts[k], &[]).0)).collect();
        let written: Vec<(std::path::PathBuf, String)> = files.iter().map(|(_, p, c)| (p.clone(), c.clone())).collect();
        let cand = crate::mutate::elements_with(model_root, elements, &written);
        let cand_cross = CrossTier::build(&cand, config);
        let cctx = StageContext::new(&cand);
        let mut findings: Vec<Finding> = crate::feature_model::configuration_validity_findings_with(&cand, &cand_cross);
        findings.extend(crate::feature_model::parameter_constraint_findings(&cand).into_iter().filter(|f| matches!(f.code, "E221" | "W025" | "E250")));
        findings.extend(crate::staging::staged_configuration_findings(&cand));
        findings.extend(crate::feature_lifecycle::findings(&cand).into_iter().filter(|f| f.severity == Severity::Error));
        for (k, path, _) in &files {
            let k = *k;
            if state[k].is_some() {
                continue;
            }
            let mine: Vec<&Finding> = findings.iter().filter(|f| Path::new(&f.file) == path.as_path()).collect();
            let broken: BTreeSet<String> = mine.iter().filter(|f| matches!(f.code, "E221" | "W025")).filter_map(|f| constraint_id(&f.message)).collect();
            let other: BTreeSet<&str> = mine.iter().filter(|f| !matches!(f.code, "E221" | "W025")).map(|f| f.code).collect();
            // the written selection must close to the product
            let closes = cand.iter().position(|e| Path::new(&e.file_path) == path.as_path()).is_some_and(|ci| {
                let closed = cctx.closed_selection(ci);
                drafts[k].selection.iter().all(|q| closed.get(q) == Some(&true)) && closed.iter().filter(|(q, on)| **on && concrete(q)).all(|(q, _)| drafts[k].selection.contains(q))
            });
            let (sel, first_tuples) = (drafts[k].selection.clone(), drafts[k].first_tuples);
            let drop = |reason: String, constraints: Vec<String>| Dropped { selection: sel.clone(), reason, constraints, tuples: first_tuples };
            if !closes {
                dropped.push(drop("its features: map does not close to the product".to_string(), Vec::new()));
                state[k] = Some(false);
            } else if !other.is_empty() {
                dropped.push(drop(format!("it would not validate: {}", other.into_iter().collect::<Vec<_>>().join(", ")), Vec::new()));
                state[k] = Some(false);
            } else if broken.is_empty() {
                state[k] = Some(true);
            } else if round + 1 < MAX_ROUNDS && advance(&mut drafts[k], &broken, &exprs) {
                // judged again with the next candidate of each parameter the broken constraints read
            } else {
                let constraints: Vec<String> = broken.into_iter().collect();
                dropped.push(drop(format!("it breaks parameterConstraints {} with every value tried", constraints.join(", ")), constraints));
                state[k] = Some(false);
            }
        }
    }
    let alive: Vec<usize> = (0..drafts.len()).filter(|&k| state[k] == Some(true)).collect();

    // The final proposals, numbered without gaps; their coverage recounted in order.
    let mut covered = prep.covered.clone();
    let mut proposals: Vec<Proposal> = Vec::new();
    for (n, &k) in alive.iter().enumerate() {
        let d = &drafts[k];
        let product: Vec<bool> = prep.universe.iter().map(|&v| d.model[v]).collect();
        let mut covers = Vec::new();
        prep.tuples.for_each_in(&product, |i| {
            if prep.valid.get(i) && !covered.get(i) {
                covered.set(i);
                covers.push(i);
            }
        });
        covers.sort_unstable_by_key(|&i| prep.tuple(i));
        let covers: Vec<Vec<(String, bool)>> = covers.into_iter().map(|i| prep.tuple(i)).collect();
        let id = crate::reserved_ids::format_id(opts.id_prefix, first + n as u32);
        let (content, bindings) = render(&prep, opts, &feature_model, &id, n + 1, d, &covers);
        proposals.push(Proposal { rel: rel_of(&id), id, content, features: d.features.clone(), selection: d.selection.clone(), bindings, covers, new_slices: None });
    }
    let remaining: Vec<Vec<(String, bool)>> = prep.missing(&covered).into_iter().map(|i| prep.tuple(i)).collect();

    // newSlices: the tests whose verification slice the proposal changes against every authored complete product.
    if opts.slices && !proposals.is_empty() {
        let files: Vec<(std::path::PathBuf, String)> = proposals.iter().map(|p| (model_root.join(&p.rel), p.content.clone())).collect();
        let cand = crate::mutate::elements_with(model_root, elements, &files);
        let cctx = StageContext::new(&cand);
        let mut authored: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (i, e) in cand.iter().enumerate().filter(|(_, e)| is_cfg(e)) {
            let complete = e.frontmatter.status.as_deref() != Some("retired") && !e.frontmatter.feature_selections().is_empty() && cctx.open_features(i).is_empty();
            if !complete || files.iter().any(|(p, _)| Path::new(&e.file_path) == p.as_path()) {
                continue;
            }
            for (tc, h) in crate::evidence_transfer::slice_hashes(&cand, e) {
                authored.entry(tc).or_default().insert(h);
            }
        }
        for p in proposals.iter_mut() {
            let path = model_root.join(&p.rel);
            let Some(e) = cand.iter().find(|e| Path::new(&e.file_path) == path.as_path()) else { continue };
            let n = crate::evidence_transfer::slice_hashes(&cand, e).into_iter().filter(|(tc, h)| !authored.get(tc).is_some_and(|s| s.contains(h))).count();
            p.new_slices = Some(n);
        }
    }
    let seed = opts.seed;
    Ok(SampleReport { prep, seed, proposals, dropped, remaining, stopped })
}

fn pct(a: usize, b: usize) -> String {
    if b == 0 {
        "100.0".to_string()
    } else {
        format!("{:.1}", a as f64 * 100.0 / b as f64)
    }
}

impl Prepared {
    /// The coverage part of the `--json` document.
    pub fn coverage_json(&self) -> Value {
        json!({
            "t": self.t,
            "base": self.base.as_ref().map(|b| b.id.clone()),
            "universe": self.universe_names(),
            "candidateTuples": self.candidates,
            "validTuples": self.valid_count,
            "coveredTuples": self.covered_count,
            "authored": self.authored.iter().map(|a| json!({"id": a.id, "counted": a.counted, "reason": a.reason})).collect::<Vec<_>>(),
            "uncoveredTuples": self.uncovered().iter().map(|t| tuple_json(t)).collect::<Vec<_>>(),
        })
    }
}

impl SampleReport {
    /// The `--json` document. Deterministic: the same model, options and seed give the same bytes.
    pub fn to_json(&self) -> Value {
        let mut v = self.prep.coverage_json();
        let o = v.as_object_mut().expect("an object");
        o.insert("seed".into(), json!(self.seed));
        o.insert(
            "proposals".into(),
            Value::Array(
                self.proposals
                    .iter()
                    .map(|p| {
                        let mut j = json!({
                            "id": p.id,
                            "file": p.rel,
                            "features": p.features,
                            "selection": p.selection,
                            "parameterBindings": serde_json::to_value(&p.bindings).unwrap_or(Value::Null),
                            "newTuples": p.covers.len(),
                            "covers": p.covers.iter().map(|t| tuple_json(t)).collect::<Vec<_>>(),
                        });
                        if let Some(n) = p.new_slices {
                            j["newSlices"] = json!(n);
                        }
                        j
                    })
                    .collect(),
            ),
        );
        o.insert(
            "dropped".into(),
            Value::Array(self.dropped.iter().map(|d| json!({"selection": d.selection, "reason": d.reason, "constraints": d.constraints, "tuples": d.tuples})).collect()),
        );
        let after = self.prep.valid_count - self.remaining.len();
        o.insert("coveredAfter".into(), json!(after));
        o.insert("stoppedByMaxConfigs".into(), json!(self.stopped));
        o.insert("remainingTuples".into(), Value::Array(self.remaining.iter().map(|t| tuple_json(t)).collect()));
        v
    }

    /// The text report.
    pub fn to_text(&self) -> String {
        let p = &self.prep;
        let mut o = String::new();
        let base = p.base.as_ref().map(|b| format!(", --base {}", b.id)).unwrap_or_default();
        o.push_str(&format!("# t-wise sample (t = {}, seed {}{base})\n\n", p.t, self.seed));
        let what = if p.base.is_some() { "open in the base, concrete, varying, not retired" } else { "concrete, varying between valid products, not retired" };
        o.push_str(&format!("Universe: {} feature(s) ({what})\n", p.universe.len()));
        o.push_str(&format!(
            "Valid {}-tuples: {} of {} candidate(s) ({} in no valid product)\n",
            p.t,
            p.valid_count,
            p.candidates,
            p.candidates - p.valid_count
        ));
        let counted: Vec<&str> = p.authored.iter().filter(|a| a.counted).map(|a| a.id.as_str()).collect();
        o.push_str(&format!(
            "Covered by the authored Configurations: {} of {} ({} %) by {} Configuration(s){}\n",
            p.covered_count,
            p.valid_count,
            pct(p.covered_count, p.valid_count),
            counted.len(),
            if counted.is_empty() { String::new() } else { format!(": {}", counted.join(", ")) }
        ));
        for a in p.authored.iter().filter(|a| !a.counted) {
            o.push_str(&format!("Not counted: {} ({})\n", a.id, a.reason.as_deref().unwrap_or("")));
        }
        o.push('\n');
        if self.proposals.is_empty() && self.dropped.is_empty() {
            if p.covered_count == p.valid_count {
                o.push_str(&format!("Every valid {}-tuple is covered: nothing to propose.\n", p.t));
            }
        } else {
            o.push_str(&format!("## Proposals ({})\n\n", self.proposals.len()));
            for (k, pr) in self.proposals.iter().enumerate() {
                let slices = match pr.new_slices {
                    Some(0) => ", no test's slice changes (the interactions it covers are observed by no test)".to_string(),
                    Some(n) => format!(", changes the verification slice of {n} test(s)"),
                    None => String::new(),
                };
                o.push_str(&format!("{}. {} — covers {} new tuple(s){slices}\n", k + 1, pr.id, pr.covers.len()));
                o.push_str(&format!("   selects: {}\n", if pr.selection.is_empty() { "(nothing)".to_string() } else { pr.selection.join(", ") }));
                if !pr.bindings.is_empty() {
                    let b: Vec<String> = pr.bindings.iter().map(|(k, v)| format!("{k} = {}", serde_yaml::to_string(v).unwrap_or_default().trim())).collect();
                    o.push_str(&format!("   parameterBindings: {}\n", b.join(", ")));
                }
            }
            for d in &self.dropped {
                o.push_str(&format!("Dropped: a product selecting {} — {} ({} tuple(s) left uncovered)\n", d.selection.join(", "), d.reason, d.tuples));
            }
            o.push('\n');
        }
        let after = p.valid_count - self.remaining.len();
        o.push_str(&format!("Coverage with the proposals: {} of {} ({} %)\n", after, p.valid_count, pct(after, p.valid_count)));
        if self.stopped {
            o.push_str("--max-configs stopped the generation.\n");
        }
        if !self.remaining.is_empty() {
            o.push_str(&format!("\nUncovered {}-tuples ({}):\n", p.t, self.remaining.len()));
            for t in &self.remaining {
                o.push_str(&format!("  {}\n", tuple_text(t)));
            }
        }
        o
    }
}

/// `W255` (`[variability] interaction_coverage = <t>`, `REQ-TRS-SAMPLE-007`): once per model, when the non-draft
/// complete Configurations leave valid t-tuples uncovered. Judged on the model's own feature tree (a lower tier's
/// selections are not facts here; `sample --base` applies them). `file` is where the finding is reported.
pub fn gate_findings(elements: &[RawElement], t: usize, file: &str) -> Vec<Finding> {
    let warn = |msg: String| vec![Finding { code: "W255", file: file.to_string(), message: msg, severity: Severity::Warning }];
    match prepare(elements, &CrossTier::none(), t, None, AuthoredRule::Gate) {
        Err(SampleError::NoFeatureModel) => Vec::new(),
        Err(e) => warn(format!("interaction coverage (t = {t}) cannot be judged: {e}")),
        Ok(p) if p.covered_count < p.valid_count => {
            let missing = p.uncovered();
            let shown: Vec<String> = missing.iter().take(5).map(|t| tuple_text(t)).collect();
            let more = if missing.len() > shown.len() { format!(", and {} more", missing.len() - shown.len()) } else { String::new() };
            let counted = p.authored.iter().filter(|a| a.counted).count();
            warn(format!(
                "interaction coverage (t = {t}): the {counted} non-draft complete Configuration(s) cover {} of {} valid {t}-tuples of feature decisions ({} %) over {} feature(s); {} uncovered: {}{more} — `syscribe sample --t {t}` proposes Configurations that cover them",
                p.covered_count,
                p.valid_count,
                pct(p.covered_count, p.valid_count),
                p.universe.len(),
                missing.len(),
                shown.join("; ")
            ))
        }
        Ok(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuple_index_round_trips_and_is_dense() {
        for (n, t) in [(1, 1), (5, 1), (6, 2), (7, 3), (3, 3)] {
            let tu = Tuples::new(n, t);
            let mut seen = vec![false; tu.count()];
            tu.for_each_combo(|c| {
                for pol in 0..(1 << t) {
                    let i = tu.index(c, pol);
                    assert!(!seen[i], "index {i} twice");
                    seen[i] = true;
                    assert_eq!(tu.decode(i), (c.to_vec(), pol));
                }
            });
            assert!(seen.iter().all(|s| *s), "n={n} t={t}: not dense");
        }
        assert_eq!(Tuples::new(2, 3).count(), 0);
    }

    #[test]
    fn the_prng_is_fixed() {
        let mut r = SplitMix64::new(0);
        assert_eq!(r.next_u64(), 0xE220_A839_7B1D_CDAF);
        let mut v: Vec<u32> = (0..10).collect();
        SplitMix64::new(7).shuffle(&mut v);
        let mut w: Vec<u32> = (0..10).collect();
        SplitMix64::new(7).shuffle(&mut w);
        assert_eq!(v, w);
        assert_ne!(v, (0..10).collect::<Vec<_>>());
    }
}
