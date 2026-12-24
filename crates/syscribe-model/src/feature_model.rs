//! Holistic feature-model validation (§9), surfaced via the explicit
//! `syscribe feature-check` command — deliberately **not** part of the default
//! `validate` pass, which stays per-element and fast.
//!
//! Structural rules (REQ-TRS-FM-002): `E212` requires/excludes resolution, `W011`/`W012`
//! dead / always-on optional features. Configuration validity (`E216`–`E220`, `E244`;
//! `ADR-SYS-CFGVAL-001`) is [`configuration_validity_findings`], which plain `validate` runs too.
//!
//! Parameter-integrity rules (REQ-TRS-FM-003): `E207` `derivedFrom:` cycles,
//! `E202` driven-value range (`drives:`, or the deprecated `bindTo:`), `E213` unresolved `parameterConstraints`
//! paths, `W014` constraint `appliesWhen:` features absent from every
//! Configuration. Binding-time ordering `E229` (REQ-TRS-PARAM-004): a parameter
//! whose `bindingTime:` is earlier than a `derivedFrom`/`drives`/`bindTo` source it depends on.

use std::collections::{HashMap, HashSet};

use crate::binding_time::{BindingWindow, WindowIssue};
use crate::element::{ElementType, RawElement};
use crate::solver::{Cnf, Lit};
use crate::validator::{Finding, Severity};
use crate::variability::FeatureExpr;

fn err(code: &'static str, file: &str, msg: String) -> Finding {
    Finding { code, file: file.to_string(), message: msg, severity: Severity::Error }
}
fn warn(code: &'static str, file: &str, msg: String) -> Finding {
    Finding { code, file: file.to_string(), message: msg, severity: Severity::Warning }
}

fn is(e: &RawElement, t: ElementType) -> bool {
    e.frontmatter.element_type.as_ref() == Some(&t)
}

fn strings_from_seq(v: &[serde_yaml::Value]) -> Vec<String> {
    v.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()
}


fn num(v: &serde_yaml::Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_i64().map(|i| i as f64))
}

fn parse_range(s: &str) -> Option<(f64, f64)> {
    // Accept both "min..max" and the inclusive "min..=max"; identical [min,max] semantics.
    let (lo, hi) = s.split_once("..")?;
    let hi = hi.trim();
    let hi = hi.strip_prefix('=').unwrap_or(hi).trim();
    Some((lo.trim().parse().ok()?, hi.parse().ok()?))
}

struct Param {
    name: String,
    range: Option<(f64, f64)>,
    derived_from: Option<String>,
    /// Fixed `value:` or `default:` as a number, used as the fallback value when a
    /// parameter reference is not bound by a `Configuration` (E221 evaluation).
    fallback: Option<f64>,
    /// Fixed `value:` alone — final whatever a Configuration does.
    fixed: Option<f64>,
    /// Binding window; `None` when `bindingTime:`/`latestBindingTime:` are absent or
    /// unusable (the defect itself is reported by [`binding_window_findings`]).
    window: Option<BindingWindow>,
    /// The window's defects, as authored (E230/E750).
    window_issues: Vec<WindowIssue>,
}

fn parse_params(fd: &RawElement) -> Vec<Param> {
    let mut out = Vec::new();
    if let Some(list) = &fd.frontmatter.parameters {
        for p in list {
            let serde_yaml::Value::Mapping(m) = p else { continue };
            let get = |k: &str| m.get(serde_yaml::Value::String(k.to_string()));
            let Some(name) = get("name").and_then(|v| v.as_str()) else { continue };
            out.push(Param {
                name: name.to_string(),
                range: get("range").and_then(|v| v.as_str()).and_then(parse_range),
                derived_from: get("derivedFrom").and_then(|v| v.as_str()).map(|s| s.to_string()),
                fallback: get("value").and_then(num).or_else(|| get("default").and_then(num)),
                fixed: get("value").and_then(num),
                window: read_window(get("bindingTime"), get("latestBindingTime")).0,
                window_issues: read_window(get("bindingTime"), get("latestBindingTime")).1,
            });
        }
    }
    out
}

/// Read a window off two raw YAML values (`bindingTime:` and `latestBindingTime:`).
/// A non-string value is treated as absent: the format has no other way to name a stage.
fn read_window(
    earliest: Option<&serde_yaml::Value>,
    latest: Option<&serde_yaml::Value>,
) -> (Option<BindingWindow>, Vec<WindowIssue>) {
    BindingWindow::read(earliest.and_then(|v| v.as_str()), latest.and_then(|v| v.as_str()))
}

/// A token is a parameter reference iff it carries a feature path (`::`) and a
/// A token is a *parameter-reference candidate* if it carries a feature path
/// (`::`). The canonical valid form additionally has a dotted member
/// (`Features::Topology.maxCpus`); a `::`-only candidate
/// (`Features::Topology::maxCpus`) is a malformed reference, flagged `E213`
/// rather than silently dropped. Numeric literals like `3.0` (a `.` but no `::`)
/// are not candidates.
fn is_ref_candidate(tok: &str) -> bool {
    tok.contains("::")
}

/// Extract parameter-reference candidate tokens from an expression (any token
/// containing `::`), for classification by the constraint checker.
pub(crate) fn extract_param_paths(expr: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in expr.chars() {
        if c.is_alphanumeric() || c == '_' || c == ':' || c == '.' {
            cur.push(c);
        } else {
            if is_ref_candidate(&cur) {
                out.push(cur.clone());
            }
            cur.clear();
        }
    }
    if is_ref_candidate(&cur) {
        out.push(cur);
    }
    out
}

/// Evaluate a `parameterConstraints` expression `LHS <cmp> RHS` over numeric
/// literals and parameter references, resolving each reference via `resolve`.
/// Returns `Some(true/false)` when fully evaluable, `None` when a referenced
/// parameter is unresolved or the expression cannot be parsed.
pub(crate) fn eval_constraint(expr: &str, resolve: &dyn Fn(&str) -> Option<f64>) -> Option<bool> {
    let arith = (|| {
        let (pos, op) = split_comparison(expr)?;
        let lhs = eval_arith(&expr[..pos], resolve)?;
        let rhs = eval_arith(&expr[pos + op.len()..], resolve)?;
        Some(match op {
            ">=" => lhs >= rhs,
            "<=" => lhs <= rhs,
            ">" => lhs > rhs,
            "<" => lhs < rhs,
            "==" => (lhs - rhs).abs() < f64::EPSILON,
            "!=" => (lhs - rhs).abs() >= f64::EPSILON,
            _ => return None,
        })
    })();
    // Plain arithmetic keeps its exact behaviour; a function call (`max`, `ceil`, …), `if … then … else`
    // or a calculation is evaluated by the expression language over the same scalar values (GH #489).
    arith.or_else(|| eval_constraint_language(expr, resolve).ok())
}

/// A `parameterConstraints` expression evaluated by the expression language of `syscribe eval`; the error
/// says why it has no truth value (an unresolved reference, a domain or type error).
fn eval_constraint_language(expr: &str, resolve: &dyn Fn(&str) -> Option<f64>) -> Result<bool, String> {
    use crate::expr::{Quantity, Value};
    let parsed = crate::expr::parse(expr).map_err(|e| e.to_string())?;
    let lookup = |n: &str| resolve(n).map(|v| Value::Num(Quantity::scalar(v)));
    match parsed.eval(&lookup).map_err(|e| e.to_string())? {
        Value::Bool(b) => Ok(b),
        other => Err(format!("the expression is {}, not a comparison", other.kind())),
    }
}

/// The comparison operator of a `parameterConstraints` expression and its byte offset,
/// found at parenthesis depth 0 (two-character operators first).
fn split_comparison(expr: &str) -> Option<(usize, &'static str)> {
    const OPS: [&str; 6] = [">=", "<=", "==", "!=", ">", "<"];
    let bytes = expr.as_bytes();
    let mut depth = 0i32;
    let mut split: Option<(usize, &'static str)> = None;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ if depth == 0 => {
                for op in OPS {
                    if expr[i..].starts_with(op) {
                        split = Some((i, op));
                        break;
                    }
                }
            }
            _ => {}
        }
        if split.is_some() {
            break;
        }
        i += 1;
    }
    split
}

/// The truth of a `parameterConstraints` expression over a *partial* binding
/// (`REQ-TRS-BT-017`): holds whatever the open parameters become, fails whatever they
/// become, or depends on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tri {
    Satisfied,
    Violated,
    Undetermined,
}

impl Tri {
    pub fn name(self) -> &'static str {
        match self {
            Tri::Satisfied => "satisfied",
            Tri::Violated => "violated",
            Tri::Undetermined => "undetermined",
        }
    }
}

type Interval = (f64, f64);

/// Interval product, treating a NaN corner (`0 * inf`) as "no information".
fn imul(a: Interval, b: Interval) -> Interval {
    let c = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1];
    if c.iter().any(|x| x.is_nan()) {
        return (f64::NEG_INFINITY, f64::INFINITY);
    }
    (c.iter().cloned().fold(f64::INFINITY, f64::min), c.iter().cloned().fold(f64::NEG_INFINITY, f64::max))
}

fn idiv(a: Interval, b: Interval) -> Interval {
    if b.0 <= 0.0 && b.1 >= 0.0 {
        return (f64::NEG_INFINITY, f64::INFINITY); // divisor may be zero
    }
    imul(a, (1.0 / b.1, 1.0 / b.0))
}

/// Interval counterpart of [`ArithParser`]: every reference is an interval.
struct IntervalParser<'a> {
    toks: &'a [AtomTok],
    pos: usize,
    resolve: &'a dyn Fn(&str) -> Option<Interval>,
}

impl IntervalParser<'_> {
    fn peek(&self) -> Option<&AtomTok> {
        self.toks.get(self.pos)
    }
    fn expr(&mut self) -> Option<Interval> {
        let mut v = self.term()?;
        while let Some(AtomTok::Op(c @ ('+' | '-'))) = self.peek() {
            let c = *c;
            self.pos += 1;
            let r = self.term()?;
            v = if c == '+' { (v.0 + r.0, v.1 + r.1) } else { (v.0 - r.1, v.1 - r.0) };
        }
        Some(v)
    }
    fn term(&mut self) -> Option<Interval> {
        let mut v = self.factor()?;
        while let Some(AtomTok::Op(c @ ('*' | '/'))) = self.peek() {
            let c = *c;
            self.pos += 1;
            let r = self.factor()?;
            v = if c == '*' { imul(v, r) } else { idiv(v, r) };
        }
        Some(v)
    }
    fn factor(&mut self) -> Option<Interval> {
        match self.peek()? {
            AtomTok::Num(n) => {
                let n = *n;
                self.pos += 1;
                Some((n, n))
            }
            AtomTok::Ref(r) => {
                let v = (self.resolve)(r)?;
                self.pos += 1;
                Some(v)
            }
            AtomTok::Op('-') => {
                self.pos += 1;
                let v = self.factor()?;
                Some((-v.1, -v.0))
            }
            AtomTok::Op('(') => {
                self.pos += 1;
                let v = self.expr()?;
                matches!(self.peek(), Some(AtomTok::Op(')'))).then(|| {
                    self.pos += 1;
                    v
                })
            }
            _ => None,
        }
    }
}

fn eval_interval(s: &str, resolve: &dyn Fn(&str) -> Option<Interval>) -> Option<Interval> {
    let toks = tokenize_arith(s);
    let mut p = IntervalParser { toks: &toks, pos: 0, resolve };
    let v = p.expr()?;
    (p.pos == p.toks.len()).then_some(v)
}

/// Evaluate `LHS <cmp> RHS` with each parameter reference an interval (a bound value is
/// a point; an open parameter spans what it may still become). Interval arithmetic
/// over-approximates, so `Violated`/`Satisfied` are sound: they hold for *every* value
/// the open parameters can take. `None` when the expression cannot be parsed.
pub fn eval_constraint_tri(expr: &str, resolve: &dyn Fn(&str) -> Option<(f64, f64)>) -> Option<Tri> {
    let (pos, op) = split_comparison(expr)?;
    let (a, b) = eval_interval(&expr[..pos], resolve)?;
    let (c, d) = eval_interval(&expr[pos + op.len()..], resolve)?;
    let (always, never) = match op {
        "<=" => (b <= c, a > d),
        "<" => (b < c, a >= d),
        ">=" => (a >= d, b < c),
        ">" => (a > d, b <= c),
        "==" => (a == b && c == d && a == c, b < c || d < a),
        "!=" => (b < c || d < a, a == b && c == d && a == c),
        _ => return None,
    };
    Some(if always {
        Tri::Satisfied
    } else if never {
        Tri::Violated
    } else {
        Tri::Undetermined
    })
}

/// Evaluate the right-hand side of an assignment-style expression to a number.
///
/// Drops any `LHS =` prefix (e.g. `out = endurance` → `endurance`) — but not the
/// comparison operators `==`/`<=`/`>=`/`!=` — and evaluates the remainder via the
/// arithmetic evaluator, resolving each variable token through `resolve`. Returns
/// `None` if any reference is unresolved or the expression cannot be parsed.
///
/// Used by the MoE trade study (REQ-TRS-MG-007) to compute a MoE host element's
/// `expression:` under a configuration's `parameterBindings`.
pub fn eval_expr_rhs(expr: &str, resolve: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
    let rhs = assignment_rhs(expr);
    // Plain arithmetic keeps its exact behaviour; anything it cannot read (`min(a, b)`, `if a < b then a else b`,
    // comparisons, `sqrt`, ...) is evaluated by the expression language over the same scalar variables (GH #483).
    eval_arith(rhs, resolve).or_else(|| eval_language(rhs, resolve))
}

/// The expression after a leading `name =` assignment, or all of it.
pub fn assignment_rhs(expr: &str) -> &str {
    split_assignment_rhs(expr).unwrap_or(expr)
}

fn eval_language(rhs: &str, resolve: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
    use crate::expr::{Quantity, Value};
    let parsed = crate::expr::parse(rhs).ok()?;
    let lookup = |n: &str| resolve(n).map(|v| Value::Num(Quantity::scalar(v)));
    match parsed.eval(&lookup).ok()? {
        Value::Num(q) if q.dim == crate::units::Dim([0; 7]) && q.v.is_finite() => Some(q.v),
        _ => None,
    }
}

/// Return the slice after a single `=` that is an assignment (not part of a
/// comparison operator `==`/`<=`/`>=`/`!=`). Returns `None` if there is no such
/// assignment `=`.
fn split_assignment_rhs(expr: &str) -> Option<&str> {
    let bytes = expr.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'=' {
            let prev = if i > 0 { bytes[i - 1] } else { 0 };
            let next = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
            let is_cmp = next == b'='
                || prev == b'='
                || prev == b'<'
                || prev == b'>'
                || prev == b'!';
            if !is_cmp {
                return Some(&expr[i + 1..]);
            }
        }
        i += 1;
    }
    None
}

/// Recursive-descent arithmetic over `+ - * /`, parentheses, numeric literals and
/// parameter references. Returns `None` if any reference is unresolved.
fn eval_arith(s: &str, resolve: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
    let toks = tokenize_arith(s);
    let mut p = ArithParser { toks: &toks, pos: 0, resolve };
    let v = p.expr()?;
    if p.pos == p.toks.len() { Some(v) } else { None }
}

#[derive(Debug, PartialEq)]
enum AtomTok {
    Num(f64),
    Ref(String),
    Op(char), // + - * / ( )
}

fn tokenize_arith(s: &str) -> Vec<AtomTok> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<AtomTok>| {
        if cur.is_empty() {
            return;
        }
        if let Ok(n) = cur.parse::<f64>() {
            out.push(AtomTok::Num(n));
        } else {
            out.push(AtomTok::Ref(std::mem::take(cur)));
        }
        cur.clear();
    };
    for c in s.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' | ':' | '.' => cur.push(c),
            '+' | '-' | '*' | '/' | '(' | ')' => {
                flush(&mut cur, &mut out);
                out.push(AtomTok::Op(c));
            }
            c if c.is_whitespace() => flush(&mut cur, &mut out),
            // Any other character is unexpected: emit it as an Op so the parser
            // rejects the expression (returns None) rather than silently dropping it.
            other => {
                flush(&mut cur, &mut out);
                out.push(AtomTok::Op(other));
            }
        }
    }
    flush(&mut cur, &mut out);
    out
}

struct ArithParser<'a> {
    toks: &'a [AtomTok],
    pos: usize,
    resolve: &'a dyn Fn(&str) -> Option<f64>,
}

impl ArithParser<'_> {
    fn peek(&self) -> Option<&AtomTok> {
        self.toks.get(self.pos)
    }
    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(AtomTok::Op(c @ ('+' | '-'))) = self.peek() {
            let c = *c;
            self.pos += 1;
            let r = self.term()?;
            v = if c == '+' { v + r } else { v - r };
        }
        Some(v)
    }
    fn term(&mut self) -> Option<f64> {
        let mut v = self.factor()?;
        while let Some(AtomTok::Op(c @ ('*' | '/'))) = self.peek() {
            let c = *c;
            self.pos += 1;
            let r = self.factor()?;
            v = if c == '*' { v * r } else { v / r };
        }
        Some(v)
    }
    fn factor(&mut self) -> Option<f64> {
        match self.peek()? {
            AtomTok::Num(n) => {
                let n = *n;
                self.pos += 1;
                Some(n)
            }
            AtomTok::Ref(r) => {
                let v = (self.resolve)(r)?;
                self.pos += 1;
                Some(v)
            }
            AtomTok::Op('-') => {
                self.pos += 1;
                Some(-self.factor()?)
            }
            AtomTok::Op('(') => {
                self.pos += 1;
                let v = self.expr()?;
                matches!(self.peek(), Some(AtomTok::Op(')')))
                    .then(|| {
                        self.pos += 1;
                        v
                    })
            }
            _ => None,
        }
    }
}

/// DFS cycle detection over a param-name dependency graph.
fn has_cycle(deps: &HashMap<String, Vec<String>>) -> bool {
    fn dfs(n: &str, deps: &HashMap<String, Vec<String>>, state: &mut HashMap<String, u8>) -> bool {
        state.insert(n.to_string(), 1); // 1 = on stack
        if let Some(ds) = deps.get(n) {
            for d in ds {
                match state.get(d).copied().unwrap_or(0) {
                    1 => return true,
                    0 if dfs(d, deps, state) => return true,
                    _ => {}
                }
            }
        }
        state.insert(n.to_string(), 2); // 2 = done
        false
    }
    let mut state: HashMap<String, u8> = HashMap::new();
    for k in deps.keys() {
        if state.get(k).copied().unwrap_or(0) == 0 && dfs(k, deps, &mut state) {
            return true;
        }
    }
    false
}

/// True iff the model declares at least one `FeatureDef`.
pub fn has_feature_model(elements: &[RawElement]) -> bool {
    elements.iter().any(|e| is(e, ElementType::FeatureDef))
}

/// The effective numeric binding of a parameter reference in `cfg`, else its fixed/default value.
fn bound_value(cfg: &RawElement, r: &str, fallback: &HashMap<String, f64>) -> Option<f64> {
    if let Some(serde_yaml::Value::Mapping(b)) = cfg.frontmatter.effective_parameter_bindings() {
        if let Some(v) = b.get(serde_yaml::Value::String(r.to_string())) {
            if let Some(n) = v.as_f64().or_else(|| v.as_i64().map(|i| i as f64)) {
                return Some(n);
            }
        }
    }
    fallback.get(r).copied()
}

/// The numeric range `elements[cfg_idx]`'s `derivedFrom:` chain narrowed each parameter to.
fn narrow_fn<'a>(ctx: &'a crate::staging::StageContext<'a>, cfg_idx: usize) -> impl Fn(&str) -> Option<(f64, f64)> + 'a {
    move |r: &str| match ctx.effective_narrowing(cfg_idx, r) {
        Some(crate::staging::Narrow::Range(lo, hi)) => Some((lo, hi)),
        _ => None,
    }
}

/// What the feature model says about each parameter, for constraint evaluation.
#[derive(Default)]
struct ParamFacts {
    /// Fixed `value:`, else `default:`.
    fallback: HashMap<String, f64>,
    /// Fixed `value:` alone.
    fixed: HashMap<String, f64>,
    range: HashMap<String, (f64, f64)>,
    window: HashMap<String, BindingWindow>,
}

fn param_facts(fdefs: &[&RawElement]) -> ParamFacts {
    let mut facts = ParamFacts::default();
    for fd in fdefs {
        for p in parse_params(fd) {
            let key = format!("{}.{}", fd.qualified_name, p.name);
            if let Some(v) = p.fallback {
                facts.fallback.insert(key.clone(), v);
            }
            if let Some(v) = p.fixed {
                facts.fixed.insert(key.clone(), v);
            }
            if let Some(r) = p.range {
                facts.range.insert(key.clone(), r);
            }
            if let Some(w) = p.window {
                facts.window.insert(key, w);
            }
        }
    }
    facts
}

/// The truth of `expr` in `cfg` and the parameter references that have no value yet.
/// `partial = false` is the original rule: only a fully evaluable expression has a truth
/// value (an open reference makes it `Undetermined`). `partial = true` (a staged
/// Configuration, `REQ-TRS-BT-017`) lets an open reference span what it may still become,
/// so a constraint the bound values already break is `Violated`. A reference is a point
/// when a Configuration bound it, when it is fixed, or when its `default:` is final — the
/// parameter has no window, or the window closed before `stage`. Otherwise a later stage
/// can still change it, and it spans its declared range narrowed by the chain (everything,
/// when it declares none).
fn constraint_state(
    cfg: &RawElement,
    expr: &str,
    partial: bool,
    facts: &ParamFacts,
    derived: &HashMap<String, f64>,
    stage: Option<crate::binding_time::BindingTime>,
    narrow: &dyn Fn(&str) -> Option<(f64, f64)>,
) -> (Tri, Vec<String>) {
    if !partial {
        // A derived parameter (GH #490) reads as a bound value.
        let value = |r: &str| bound_value(cfg, r, &facts.fallback).or_else(|| derived.get(r).copied());
        let mut open: Vec<String> = extract_param_paths(expr).into_iter().filter(|r| value(r).is_none()).collect();
        open.sort();
        open.dedup();
        let state = match eval_constraint(expr, &value) {
            Some(true) => Tri::Satisfied,
            Some(false) => Tri::Violated,
            None => Tri::Undetermined,
        };
        return (state, open);
    }
    let binding = |r: &str| bound_value(cfg, r, &HashMap::new());
    let point = |r: &str| -> Option<f64> {
        binding(r).or_else(|| facts.fixed.get(r).copied()).or_else(|| derived.get(r).copied()).or_else(|| {
            let default_is_final = match (facts.window.get(r), stage) {
                (None, _) => true,
                (Some(w), Some(st)) => w.latest < st,
                (Some(_), None) => false,
            };
            facts.fallback.get(r).copied().filter(|_| default_is_final)
        })
    };
    let mut open: Vec<String> = extract_param_paths(expr).into_iter().filter(|r| point(r).is_none()).collect();
    open.sort();
    open.dedup();
    let resolve = |r: &str| -> Option<(f64, f64)> {
        Some(match point(r) {
            Some(v) => (v, v),
            None => {
                let declared = facts.range.get(r).copied().unwrap_or((f64::NEG_INFINITY, f64::INFINITY));
                narrow(r).map_or(declared, |(lo, hi)| (declared.0.max(lo), declared.1.min(hi)))
            }
        })
    };
    let mut state = eval_constraint_tri(expr, &resolve).unwrap_or(Tri::Undetermined);
    // The interval evaluator reads plain arithmetic only. Once every reference is a point the
    // expression language can judge a function call or `if` exactly (GH #489).
    if state == Tri::Undetermined && open.is_empty() {
        state = match eval_constraint(expr, &point) {
            Some(true) => Tri::Satisfied,
            Some(false) => Tri::Violated,
            None => Tri::Undetermined,
        };
    }
    (state, open)
}

/// The derived parameters (GH #490) that have a numeric value in `cfg`; empty when the model has none.
fn derived_for(elements: &[RawElement], cfg: &RawElement) -> HashMap<String, f64> {
    if crate::derived::declared(elements).is_empty() {
        return HashMap::new();
    }
    crate::derived::numeric_values(elements, &crate::resolver::Resolver::new(elements), cfg)
}

/// One `parameterConstraints:` entry as it stands for a Configuration.
#[derive(Debug, Clone)]
pub struct ConstraintState {
    pub id: String,
    pub expression: String,
    /// `severity: warning` (a violation is `W025`, else `E221`).
    pub warning: bool,
    pub state: Tri,
    /// Parameter references with no value in this Configuration yet.
    pub open: Vec<String>,
}

/// Every `parameterConstraints:` entry that applies to `elements[cfg_idx]` (its
/// `appliesWhen:` holds, every referenced parameter exists), evaluated three-valued on its
/// partial binding. Used by `residual`.
pub fn constraint_states(elements: &[RawElement], cfg_idx: usize) -> Vec<ConstraintState> {
    // The selection includes what the feature tree implies (a mandatory feature, a parent of a
    // selected child), as in the resolved contract (GH #606); an undecided feature counts as off.
    let ctx = crate::staging::StageContext::new(elements);
    let selected = crate::resolved_variability::feature_states(&ctx, elements, cfg_idx, ctx.stage(cfg_idx)).selected();
    constraint_entries(elements, cfg_idx, &|q| Some(selected.contains(q)))
        .into_iter()
        .filter(|e| e.applies == Some(true))
        .map(|e| e.state)
        .collect()
}

/// One `parameterConstraints:` entry with whether its `appliesWhen:` holds.
#[derive(Debug, Clone)]
pub struct ConstraintEntry {
    pub state: ConstraintState,
    /// The `appliesWhen:` as written (a list is shown as its terms joined by `and`).
    pub applies_when: Option<String>,
    /// Whether `appliesWhen:` holds: `None` while a feature it reads is still undecided.
    pub applies: Option<bool>,
}

/// Every well-formed `parameterConstraints:` entry of the model (an `expression:` naming only
/// declared parameters; anything else is `E213`'s), with whether it applies to
/// `elements[cfg_idx]` and its state there. `known(qname)` is a feature's selection: `None`
/// for one still undecided (`REQ-TRS-GENVAR-002`). An entry whose `appliesWhen:` is undecided is
/// `satisfied` only when it holds anyway, else `undetermined`; one that does not apply is
/// vacuously `satisfied`. Sorted by id.
pub fn constraint_entries(elements: &[RawElement], cfg_idx: usize, known: &dyn Fn(&str) -> Option<bool>) -> Vec<ConstraintEntry> {
    let cfg = &elements[cfg_idx];
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    let feat_alias = crate::variability::feature_id_to_qname(elements);
    let facts = param_facts(&fdefs);
    let paths: HashSet<String> = fdefs
        .iter()
        .flat_map(|fd| parse_params(fd).into_iter().map(move |p| format!("{}.{}", fd.qualified_name, p.name)))
        .collect();
    let ctx = crate::staging::StageContext::new(elements);
    let (stage, narrow) = (ctx.stage(cfg_idx), narrow_fn(&ctx, cfg_idx));
    let derived = derived_for(elements, cfg);
    let mut out = Vec::new();
    for pkg in elements.iter().filter(|e| {
        matches!(
            e.frontmatter.element_type,
            Some(ElementType::Package) | Some(ElementType::LibraryPackage) | Some(ElementType::Namespace) | Some(ElementType::FeatureModel)
        )
    }) {
        for c in pkg.frontmatter.parameter_constraints.as_deref().unwrap_or(&[]) {
            let serde_yaml::Value::Mapping(m) = c else { continue };
            let get = |k: &str| m.get(serde_yaml::Value::String(k.into()));
            let Some(expr) = get("expression").and_then(|v| v.as_str()) else { continue };
            if extract_param_paths(expr).iter().any(|p| !paths.contains(p)) {
                continue; // E213 territory
            }
            let aw = get("appliesWhen");
            let applies_when = match aw {
                Some(serde_yaml::Value::String(s)) => Some(s.clone()),
                Some(serde_yaml::Value::Sequence(items)) => {
                    let terms: Vec<&str> = items.iter().filter_map(|i| i.as_str()).collect();
                    Some(if terms.len() == 1 { terms[0].to_string() } else { terms.iter().map(|t| format!("({t})")).collect::<Vec<_>>().join(" and ") })
                }
                _ => None,
            };
            let applies = match aw.and_then(|aw| crate::variability::applies_when_expr(aw).ok().flatten()) {
                None => Some(true),
                Some(e) => e.canonicalize(&|q: &str| crate::variability::canon_feature_ref(q, &feat_alias)).eval_tri(&|q| known(q)),
            };
            let (inner, open) = constraint_state(cfg, expr, true, &facts, &derived, stage, &narrow);
            let state = match applies {
                Some(true) => inner,
                Some(false) => Tri::Satisfied,
                None if inner == Tri::Satisfied => Tri::Satisfied,
                None => Tri::Undetermined,
            };
            out.push(ConstraintEntry {
                state: ConstraintState {
                    id: get("id").and_then(|v| v.as_str()).unwrap_or("(unnamed)").to_string(),
                    expression: expr.to_string(),
                    warning: get("severity").and_then(|v| v.as_str()) == Some("warning"),
                    state,
                    open,
                },
                applies_when,
                applies,
            });
        }
    }
    out.sort_by(|a, b| a.state.id.cmp(&b.state.id));
    out
}

/// `E759` (`REQ-TRS-BT-026`): a parameter's `fallback:` — the safe value used when a late
/// binding is missing or invalid — must itself satisfy the parameter's `range:` and
/// `enumValues:`. Shared by `validate` and `feature-check`, so each reports it once.
pub fn parameter_contract_findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut f = Vec::new();
    for fd in elements.iter().filter(|e| is(e, ElementType::FeatureDef)) {
        for p in fd.frontmatter.parameters.iter().flatten() {
            let serde_yaml::Value::Mapping(m) = p else { continue };
            let get = |k: &str| m.get(serde_yaml::Value::String(k.to_string()));
            let (Some(name), Some(fb)) = (get("name").and_then(|v| v.as_str()), get("fallback")) else { continue };
            let at = format!("parameter '{}.{}' fallback", fd.qualified_name, name);
            if let (Some((lo, hi)), Some(n)) = (get("range").and_then(|v| v.as_str()).and_then(parse_range), fb.as_f64()) {
                if n < lo || n > hi {
                    f.push(err("E759", &fd.file_path, format!("{at} {n} is outside the parameter's range {lo}..{hi}")));
                }
            }
            if let (Some(allowed), Some(s)) = (get("enumValues").and_then(|v| v.as_sequence()), fb.as_str()) {
                if !allowed.iter().any(|a| a.as_str() == Some(s)) {
                    f.push(err("E759", &fd.file_path, format!("{at} '{s}' is not one of the parameter's enumValues")));
                }
            }
        }
    }
    f
}

/// Binding-window rules (`REQ-TRS-BT-006..009`, generalising `E229`/`E230` of
/// `REQ-TRS-PARAM-004`), shared by `validate` and `feature-check` so each reports
/// them once:
///
/// * `E230` — a `bindingTime:` / `latestBindingTime:` on a `FeatureDef` or one of its
///   parameters names a stage that is not in the effective vocabulary;
/// * `E750` — `latestBindingTime:` is earlier than `bindingTime:`;
/// * `E229` — a dependent closes its window before what it depends on opens: a
///   parameter against the sibling parameters named in its `derivedFrom:` expression
///   and its driver (`drives:`, or a deprecated `bindTo:`), and a feature against the features it `requires:`.
///
/// Only items that declare a window take part; an unspecified end opts the edge out.
pub fn binding_window_findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut f = Vec::new();
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() {
        return f;
    }
    let feat_alias = crate::variability::feature_id_to_qname(elements);

    let report = |f: &mut Vec<Finding>, file: &str, what: &str, issues: &[WindowIssue]| {
        for i in issues {
            match i {
                WindowIssue::UnknownStage { field, value } => f.push(err("E230", file, format!(
                    "{what} has {field} '{value}' which is not one of {}",
                    crate::binding_time::active().names_hint()))),
                WindowIssue::Inverted { earliest, latest } => f.push(err("E750", file, format!(
                    "{what} has latestBindingTime '{latest}' earlier than bindingTime '{earliest}' — its binding window closes before it opens"))),
            }
        }
    };

    // Feature windows, keyed by qname; parameter windows, keyed by `qname.param`.
    let mut feature_win: HashMap<&str, BindingWindow> = HashMap::new();
    let mut param_win: HashMap<String, BindingWindow> = HashMap::new();
    for fd in &fdefs {
        let (w, issues) = BindingWindow::read(
            fd.frontmatter.binding_time.as_deref(),
            fd.frontmatter.latest_binding_time.as_deref(),
        );
        report(&mut f, &fd.file_path, &format!("feature '{}'", fd.qualified_name), &issues);
        if let Some(w) = w {
            feature_win.insert(fd.qualified_name.as_str(), w);
        }
        for p in parse_params(fd) {
            report(&mut f, &fd.file_path, &format!("parameter '{}.{}'", fd.qualified_name, p.name), &p.window_issues);
            if let Some(w) = p.window {
                param_win.insert(format!("{}.{}", fd.qualified_name, p.name), w);
            }
        }
    }

    // A dependent that closes before its dependency opens could only ever be bound
    // earlier than a value it needs.
    let drives = crate::drives::DriveGraph::new(elements);
    let later = "which binds later — it cannot be bound earlier than a value it depends on";
    for fd in &fdefs {
        for p in parse_params(fd) {
            let Some(pw) = p.window else { continue };
            if let Some(expr) = &p.derived_from {
                let reads = crate::derived::sibling_inputs(fd, &p.name, expr, &feat_alias);
                for s in parse_params(fd) {
                    if !reads.contains(&s.name) {
                        continue;
                    }
                    if let Some(sw) = s.window {
                        if pw.closes_before_opens(sw) {
                            f.push(err("E229", &fd.file_path, format!(
                                "parameter '{}.{}' (bindingTime {}) is derived from '{}' (bindingTime {}), {later}",
                                fd.qualified_name, p.name, pw.describe(), s.name, sw.describe())));
                        }
                    }
                }
            }
            // The driver of a `drives:`/`bindTo:` edge (ADR-SYS-HPLE-002): the driven parameter is the dependent.
            if let Some(edge) = drives.driver_of(&format!("{}.{}", fd.qualified_name, p.name)) {
                if let Some(tw) = param_win.get(edge.driver.as_str()) {
                    if pw.closes_before_opens(*tw) {
                        let how = match edge.via {
                            crate::drives::Via::Drives => "is driven by",
                            crate::drives::Via::BindTo => "is bound to",
                        };
                        f.push(err("E229", &fd.file_path, format!(
                            "parameter '{}.{}' (bindingTime {}) {how} '{}' (bindingTime {}), {later}",
                            fd.qualified_name, p.name, pw.describe(), edge.from, tw.describe())));
                    }
                }
            }
        }
    }
    let alias = crate::variability::feature_id_to_qname(elements);
    for fd in &fdefs {
        let Some(fw) = feature_win.get(fd.qualified_name.as_str()) else { continue };
        let Some(req) = &fd.frontmatter.requires else { continue };
        for r in strings_from_seq(req) {
            let target = crate::variability::canon_feature_ref(&r, &alias);
            if let Some(tw) = feature_win.get(target.as_str()) {
                if fw.closes_before_opens(*tw) {
                    f.push(err("E229", &fd.file_path, format!(
                        "feature '{}' (bindingTime {}) requires '{}' (bindingTime {}), {later}",
                        fd.qualified_name, fw.describe(), target, tw.describe())));
                }
            }
        }
    }
    f
}

/// Cross-feature `parameterConstraints:` (§9.7): `E213` (unresolved/ill-formed parameter path),
/// `W014` (`appliesWhen` names a feature no Configuration selects), and the evaluation of each
/// constraint against every Configuration it applies to — `E221`, or `W025` for `severity: warning`.
/// A constraint still undetermined because parameters are open is not a violation (three-valued).
/// Shared by `feature-check` (all four codes) and `validate`/`bind` (E221/W025 only, GH #465).
pub fn parameter_constraint_findings(elements: &[RawElement]) -> Vec<Finding> {
    let mut f = Vec::new();
    if !has_feature_model(elements) {
        return f;
    }
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    let configs: Vec<&RawElement> =
        elements.iter().filter(|e| is(e, ElementType::Configuration)).collect();
    let feat_alias = crate::variability::feature_id_to_qname(elements);
    let sel_of = |cfg: &RawElement| {
        crate::variability::canon_selection(&cfg.frontmatter.feature_selections(), &feat_alias)
    };

    // ── E213/W014/E221/W025: cross-feature parameterConstraints (package _index.md) ──
    // Canonical parameter reference is the dotted form `<FeatureDef qname>.<param>`.
    let mut param_paths: HashSet<String> = HashSet::new();
    let facts = param_facts(&fdefs);
    let stage_ctx = crate::staging::StageContext::new(elements);
    let derived_of: Vec<HashMap<String, f64>> = configs.iter().map(|c| derived_for(elements, c)).collect();
    for fd in &fdefs {
        for p in parse_params(fd) {
            param_paths.insert(format!("{}.{}", fd.qualified_name, p.name));
        }
    }
    let mut selected_anywhere: HashSet<String> = HashSet::new();
    for cfg in &configs {
        for (k, v) in sel_of(cfg) {
            if v {
                selected_anywhere.insert(k);
            }
        }
    }
    for pkg in elements.iter().filter(|e| {
        matches!(
            e.frontmatter.element_type,
            Some(ElementType::Package)
                | Some(ElementType::LibraryPackage)
                | Some(ElementType::Namespace)
                // REQ-TRS-FM-005: a single-file `FeatureModel` sheet is the
                // feature model's own home for `parameterConstraints:`, not
                // just a `Package` `_index.md`.
                | Some(ElementType::FeatureModel)
        )
    }) {
        let Some(cons) = pkg.frontmatter.parameter_constraints.as_deref() else {
            continue;
        };
        for c in cons {
            let serde_yaml::Value::Mapping(m) = c else { continue };
            let cid = m
                .get(serde_yaml::Value::String("id".into()))
                .and_then(|v| v.as_str())
                .unwrap_or("(unnamed)");
            let expr = m
                .get(serde_yaml::Value::String("expression".into()))
                .and_then(|v| v.as_str());

            // E213: every referenced parameter path must resolve to a declared
            // parameter and use the canonical dotted form. A `::`-only path that
            // would resolve if dotted is flagged explicitly (never silently dropped).
            let mut all_resolvable = true;
            if let Some(expr) = expr {
                for path in extract_param_paths(expr) {
                    if param_paths.contains(&path) {
                        continue; // valid dotted reference
                    }
                    all_resolvable = false;
                    // A `::`-only candidate whose last-`::` → `.` reinterpretation
                    // names a declared parameter is the wrong separator, not unknown.
                    let dotted = path.rsplit_once("::").map(|(a, b)| format!("{}.{}", a, b));
                    if !path.contains('.')
                        && dotted.as_deref().is_some_and(|d| param_paths.contains(d))
                    {
                        f.push(err("E213", &pkg.file_path, format!(
                            "parameterConstraints '{}' references parameter '{}' with '::' before the parameter member; use the canonical dotted form '{}'",
                            cid, path, dotted.unwrap())));
                    } else {
                        f.push(err("E213", &pkg.file_path, format!(
                            "parameterConstraints '{}' references unresolved parameter path '{}'", cid, path)));
                    }
                }
            }

            // appliesWhen: parse with the boolean grammar (and/or/not), not as a literal.
            // Operands keyed by a FEAT-* id are normalized to the FeatureDef qname.
            let aw_expr = m
                .get(serde_yaml::Value::String("appliesWhen".into()))
                .and_then(|aw| crate::variability::applies_when_expr(aw).ok().flatten())
                .map(|e| e.canonicalize(&|q: &str| crate::variability::canon_feature_ref(q, &feat_alias)));
            // W014: each operand feature must be selected in some Configuration.
            if let Some(e) = &aw_expr {
                for feat in e.operands() {
                    if !selected_anywhere.contains(&feat) {
                        f.push(warn("W014", &pkg.file_path, format!(
                            "parameterConstraints '{}' appliesWhen references feature '{}' not selected in any Configuration", cid, feat)));
                    }
                }
            }

            // E221/W025: evaluate the expression against every Configuration whose
            // appliesWhen predicate holds. severity: warning -> W025, else E221.
            let Some(expr) = expr else { continue };
            if !all_resolvable {
                continue;
            }
            let warn_sev = m
                .get(serde_yaml::Value::String("severity".into()))
                .and_then(|v| v.as_str())
                == Some("warning");
            for (cfg_no, cfg) in configs.iter().enumerate() {
                let sel = sel_of(cfg);
                let holds = match &aw_expr {
                    None => true,
                    Some(e) => e.eval(&|q| sel.get(q).copied().unwrap_or(false)),
                };
                if !holds {
                    continue;
                }
                // A staged Configuration is deliberately partial, so judge it three-valued
                // (REQ-TRS-BT-017); an unstaged one only when fully evaluable, as before.
                let stage = crate::staging::stage_of(cfg).ok().flatten();
                let cfg_idx = elements.iter().position(|e| std::ptr::eq(e, *cfg));
                let narrow = cfg_idx.map(|i| narrow_fn(&stage_ctx, i));
                let (state, open) = constraint_state(
                    cfg, expr, stage.is_some(), &facts, &derived_of[cfg_no], stage,
                    &|r: &str| narrow.as_ref().and_then(|n| n(r)),
                );
                // GH #489: with every parameter valued, an expression with no truth value is a defect, never
                // a silent pass.
                if state == Tri::Undetermined && open.is_empty() {
                    let value = |r: &str| bound_value(cfg, r, &facts.fallback).or_else(|| derived_of[cfg_no].get(r).copied());
                    let why = eval_constraint_language(expr, &value).err().unwrap_or_else(|| "it is not a comparison the checker can evaluate".into());
                    f.push(err("E250", &cfg.file_path, format!(
                        "configuration '{}': parameterConstraints '{}' cannot be evaluated although every parameter has a value: {} — {}",
                        cfg.frontmatter.id.clone().unwrap_or_else(|| cfg.qualified_name.clone()), cid, expr, why)));
                }
                if state == Tri::Violated {
                    let cfg_id = cfg
                        .frontmatter
                        .id
                        .clone()
                        .unwrap_or_else(|| cfg.qualified_name.clone());
                    let mut msg = format!(
                        "configuration '{}' violates parameterConstraints '{}': {}",
                        cfg_id, cid, expr
                    );
                    if !open.is_empty() {
                        msg.push_str(&format!(" — whatever the still-open parameters ({}) become", open.join(", ")));
                    }
                    if warn_sev {
                        f.push(warn("W025", &cfg.file_path, msg));
                    } else {
                        f.push(err("E221", &cfg.file_path, msg));
                    }
                }
            }
        }
    }
    f
}

/// Run all feature-model validation rules. Returns an empty vector when no
/// feature model is present (the command treats that as a dormant no-op).
pub fn check_feature_model(elements: &[RawElement]) -> Vec<Finding> {
    check_feature_model_with(elements, &crate::cross_tier::CrossTier::none())
}

/// [`check_feature_model`] with the lower tiers the model consolidates (`ADR-SYS-HPLE-002`
/// decision 5): a `requires:`/`excludes:` target that resolves in a lower tier is not `E212`, and
/// is judged against the consolidated selections ([`configuration_validity_findings_with`]).
pub fn check_feature_model_with(elements: &[RawElement], cross: &crate::cross_tier::CrossTier) -> Vec<Finding> {
    let mut f = Vec::new();
    if !has_feature_model(elements) {
        return f;
    }

    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    let configs: Vec<&RawElement> =
        elements.iter().filter(|e| is(e, ElementType::Configuration)).collect();
    let fnames: HashSet<&str> = fdefs.iter().map(|e| e.qualified_name.as_str()).collect();
    // Feature id→qname alias map: a Configuration may key its `features:` selection
    // (and an element its `appliesWhen:`) by a FeatureDef's FEAT-* stable id, which
    // is normalized here to the canonical qname key space (REQ-TRS-ID-006).
    let feat_alias = crate::variability::feature_id_to_qname(elements);
    let sel_of = |cfg: &RawElement| {
        crate::variability::canon_selection(&cfg.frontmatter.feature_selections(), &feat_alias)
    };

    // ── E212: requires/excludes entries resolve to a FeatureDef ──────────────
    // A requires:/excludes: entry may be a FEAT-* stable id (e.g. via
    // crossTreeConstraints:, REQ-TRS-FM-005) rather than a qname — canonicalize
    // through the same id→qname alias `appliesWhen:`/`Configuration.features:`
    // already use (REQ-TRS-ID-006) before resolving and storing.
    for fd in &fdefs {
        let mut requires = Vec::new();
        if let Some(r) = &fd.frontmatter.requires {
            requires = strings_from_seq(r).into_iter().map(|r| crate::variability::canon_feature_ref(&r, &feat_alias)).collect();
        }
        let excludes: Vec<String> = fd.frontmatter.excludes.clone().unwrap_or_default()
            .into_iter().map(|x| crate::variability::canon_feature_ref(&x, &feat_alias)).collect();
        for r in requires.iter().chain(excludes.iter()) {
            if !fnames.contains(r.as_str()) && !cross.resolves(r) {
                f.push(err("E212", &fd.file_path,
                    format!("requires/excludes entry '{}' on '{}' does not resolve to a FeatureDef ({}){}",
                        r, fd.qualified_name, crate::variability::FORMS_TREE_REF,
                        crate::variability::did_you_mean_feature(r, elements))));
            }
        }
    }

    let abstract_names: HashSet<&str> = fdefs.iter().filter(|e| e.frontmatter.is_abstract == Some(true)).map(|e| e.qualified_name.as_str()).collect();

    // ── W240: too many features to derive abstract values (REQ-TRS-FMED-004) ──
    if !abstract_names.is_empty() && fdefs.len() > MAX_DEEP_FEATURES {
        if let Some(fd) = fdefs.iter().find(|e| abstract_names.contains(e.qualified_name.as_str())) {
            f.push(warn("W240", &fd.file_path, format!(
                "the model has {} features, over the limit of {} for deriving abstract features' values: an `appliesWhen:` on an abstract feature (here '{}') reads false in every configuration",
                fdefs.len(), MAX_DEEP_FEATURES, fd.qualified_name)));
        }
    }

    // ── W239: an abstract feature that groups nothing (REQ-TRS-FMED-004) ─────
    if !abstract_names.is_empty() {
        let tree = crate::feature_tree::feature_tree(elements);
        for n in tree.iter().filter(|n| abstract_names.contains(n.qname.as_str()) && n.children.is_empty()) {
            if let Some(fd) = fdefs.iter().find(|e| e.qualified_name == n.qname) {
                f.push(warn("W239", &fd.file_path, format!(
                    "abstract feature '{}' has no children: it groups nothing — drop `isAbstract:` or add the features it groups", n.qname)));
            }
        }
    }

    // ── E216–E220/E244 (per Configuration), shared with `validate` (REQ-TRS-CFGVAL-005) ──
    f.extend(configuration_validity_findings_with(elements, cross));
    // ── selection counts for W011/W012/W024 ──────────────────────────────────
    let mut sel_count: HashMap<&str, usize> = HashMap::new();
    for cfg in &configs {
        let sel = sel_of(cfg);
        for fd in &fdefs {
            if sel.get(fd.qualified_name.as_str()).copied().unwrap_or(false) {
                *sel_count.entry(fd.qualified_name.as_str()).or_insert(0) += 1;
            }
        }
    }

    // ── W011/W012: dead / always-on optional features ────────────────────────
    if !configs.is_empty() {
        for fd in &fdefs {
            if fd.frontmatter.group_kind.as_deref() != Some("optional") {
                continue;
            }
            // An abstract feature is not a choice: its value is derived, so "never/always selected" says nothing.
            // A retired one is in no Configuration by decision (ADR-SYS-FEATLIFE-001 decision 6).
            if fd.frontmatter.is_abstract == Some(true) || crate::feature_lifecycle::is_retired(fd) {
                continue;
            }
            // `groupKind` groups the children; membership is `mandatory:` (REQ-TRS-FM-004).
            // A mandatory group with optional children is meant to be in every product,
            // so "always selected" is expected, not a hint to change it (REQ-TRS-FM-007).
            let is_mandatory = fd.frontmatter.mandatory == Some(true);
            let q = fd.qualified_name.as_str();
            match sel_count.get(q).copied().unwrap_or(0) {
                0 => f.push(warn("W011", &fd.file_path,
                    format!("{} '{}' is selected in no Configuration (possible dead feature)",
                        if is_mandatory { "feature" } else { "optional feature" }, q))),
                n if n == configs.len() && !is_mandatory => f.push(warn("W012", &fd.file_path,
                    format!("optional feature '{}' is selected in every Configuration (consider mandatory: true)", q))),
                _ => {}
            }
        }
    }

    // ── E207: circular derivedFrom among a FeatureDef's own parameters ───────
    for fd in &fdefs {
        let params = parse_params(fd);
        let mut deps: HashMap<String, Vec<String>> = HashMap::new();
        for p in &params {
            if let Some(expr) = &p.derived_from {
                // Siblings by bare name or as `<feature>.param` — the reading `derived` evaluates (GH #634).
                deps.insert(p.name.clone(), crate::derived::sibling_inputs(fd, &p.name, expr, &feat_alias));
            }
        }
        if has_cycle(&deps) {
            f.push(err("E207", &fd.file_path,
                format!("circular derivedFrom dependency among parameters of FeatureDef '{}'", fd.qualified_name)));
        }
    }

    // ── E229/E230/E750: binding windows (REQ-TRS-BT-006..009) ─────────────────
    f.extend(binding_window_findings(elements));
    f.extend(parameter_contract_findings(elements));

    // ── E202: a driven value outside the driven parameter's range (drives:/bindTo:) ──
    let drives = crate::drives::DriveGraph::new(elements);
    let ranges: HashMap<String, (f64, f64)> = fdefs
        .iter()
        .flat_map(|fd| parse_params(fd).into_iter().filter_map(move |p| p.range.map(|r| (format!("{}.{}", fd.qualified_name, p.name), r))))
        .collect();
    let edges: Vec<(&crate::drives::Edge, (f64, f64))> = drives.edges().filter_map(|e| ranges.get(&e.driven).map(|r| (e, *r))).collect();
    if !edges.is_empty() {
        let canon_key = |k: &str| match k.rsplit_once('.') {
            Some((f, p)) => format!("{}.{}", crate::variability::canon_feature_ref(f, &feat_alias), p),
            None => k.to_string(),
        };
        for cfg in &configs {
            let Some(serde_yaml::Value::Mapping(b)) = cfg.frontmatter.effective_parameter_bindings() else {
                continue;
            };
            let bound: HashMap<String, &serde_yaml::Value> =
                b.iter().filter_map(|(k, v)| k.as_str().map(|k| (canon_key(k), v))).collect();
            for (e, (lo, hi)) in &edges {
                let Some(n) = bound.get(&e.driver).and_then(|v| num(v)) else { continue };
                if n < *lo || n > *hi {
                    f.push(err("E202", &cfg.file_path, format!(
                        "value {} bound to '{}' propagates to parameter '{}' ({}), outside its range {}..{}",
                        n, e.driver, e.driven,
                        if e.via == crate::drives::Via::Drives { "drives:" } else { "bindTo:" }, lo, hi)));
                }
            }
        }
    }

    // E213/W014/E221/W025 live in `parameter_constraint_findings`, shared with `validate`
    // (which keeps only E221/W025 so `bind` and `validate --config` refuse a violated limit).
    f.extend(parameter_constraint_findings(elements));
    f.extend(crate::derived::findings(elements));

    // ── W024: orphan FeatureDef ──────────────────────────────────────────────
    // A FeatureDef is an orphan when it is referenced by NO element's
    // `appliesWhen:` AND selected `true` by NO Configuration. feature-check-only.
    // Operands keyed by a FEAT-* id are normalized to the FeatureDef qname
    // before insertion, matching the sibling appliesWhen consumers above
    // (W014's `aw_expr` and the deep-analysis `elem_aw`) — otherwise a bare-id
    // `appliesWhen: FEAT-ROTOR` never matches `fd.qualified_name` and the
    // FeatureDef is false-flagged as orphaned.
    let mut referenced_by_applies_when: HashSet<String> = HashSet::new();
    for e in elements {
        if let Some(aw) = &e.frontmatter.applies_when {
            if let Ok(Some(expr)) = crate::variability::applies_when_expr(aw) {
                for op in expr.operands() {
                    referenced_by_applies_when
                        .insert(crate::variability::canon_feature_ref(&op, &feat_alias));
                }
            }
        }
    }
    for fd in &fdefs {
        let q = fd.qualified_name.as_str();
        let referenced = referenced_by_applies_when.contains(q);
        // GH #228: a group parent is selected whenever one of its descendants is.
        let prefix = format!("{q}::");
        let selected = sel_count.get(q).copied().unwrap_or(0) > 0
            || sel_count.iter().any(|(k, n)| *n > 0 && k.starts_with(&prefix));
        if !referenced && !selected && !crate::feature_lifecycle::is_retired(fd) {
            f.push(warn("W024", &fd.file_path, format!(
                "orphan feature '{}' is referenced by no appliesWhen and selected true by no Configuration", q)));
        }
    }

    f
}

/// The codes [`configuration_validity_findings`] raises, each about one `Configuration`.
pub const CONFIG_VALIDITY_CODES: &[&str] = &["E216", "E217", "E218", "E219", "E220", "E244"];

/// The features Configuration `elements[i]` leaves *open* — unknown to the configuration-validity
/// checks, as opposed to deselected (`REQ-TRS-CFGVAL-004`): for a `draft` Configuration every
/// feature its effective selection `sel` does not name; for a staged one the features projection
/// leaves open at its stage ([`crate::staging::StageContext::open_features`]); otherwise none.
/// One definition, shared by `E216`–`E220`/`E244` and `feature-check --deep`'s `E225`.
fn open_set(
    elements: &[RawElement],
    ctx: &crate::staging::StageContext,
    i: usize,
    sel: &std::collections::BTreeMap<String, bool>,
    fnames: &[&str],
) -> HashSet<String> {
    if elements[i].frontmatter.status.as_deref() == Some("draft") {
        return fnames.iter().filter(|q| !sel.contains_key(**q)).map(|q| q.to_string()).collect();
    }
    // A feature the effective selection names is decided, even in the `--config` lens, where the
    // ancestors that decided it are not part of the projected model.
    let mut open = ctx.open_features(i);
    open.retain(|q| !sel.contains_key(q));
    open
}

/// Configuration validity by direct, three-valued evaluation (`ADR-SYS-CFGVAL-001`,
/// `REQ-TRS-CFGVAL-001..005`), with no solver call: for every `Configuration` and its effective
/// selection (inherited, own and derived abstract values), each definitely violated constraint —
/// `E216` mandatory member not selected, `E217` `alternative` group and `E218` `or` group outside
/// its cardinality, `E244` a feature selected without its parent, `E219`/`E220` a `requires:` /
/// `excludes:` violated. A feature in the Configuration's [open set](open_set) is unknown and a
/// constraint is reported only when it is false for every value of its unknown features. A
/// Configuration with no selection (`W016`) is skipped. A violation the Configuration inherits
/// through `derivedFrom:` names the ancestor that decided it. Run by `validate` and `feature-check`.
pub fn configuration_validity_findings(elements: &[RawElement]) -> Vec<Finding> {
    configuration_validity_findings_with(elements, &crate::cross_tier::CrossTier::none())
}

/// [`configuration_validity_findings`] with the lower tiers the model consolidates
/// (`REQ-TRS-HPLE-006`): a `requires:`/`excludes:` target in a lower tier is judged against the
/// selections of the Configuration's consolidated subtree, not its own.
pub fn configuration_validity_findings_with(elements: &[RawElement], cross: &crate::cross_tier::CrossTier) -> Vec<Finding> {
    let mut f = Vec::new();
    if !elements.iter().any(|e| is(e, ElementType::Configuration)) {
        return f;
    }
    let Some(rules) = FeatureRules::new(elements) else { return f };
    let ctx = crate::staging::StageContext::new(elements);

    for (i, cfg) in elements.iter().enumerate().filter(|(_, e)| is(e, ElementType::Configuration)) {
        if cfg.frontmatter.feature_selections().is_empty() {
            continue; // W016 already says it selects nothing
        }
        let sel = ctx.closed_selection(i);
        let implied = cfg.frontmatter.implied_feature_selections();
        let id = crate::staging::label(cfg);

        // Who decided the features of a violation: the Configuration itself, or only ancestors.
        let chain: Vec<usize> = ctx.ancestors(i);
        let derived: HashSet<&str> = cfg.frontmatter.inherited.as_ref().map(|h| h.derived.iter().map(String::as_str).collect()).unwrap_or_default();
        let own = ctx.own_selection(i);
        let inherited_from = |feats: &[String]| -> String {
            let decided: Vec<&str> =
                feats.iter().map(String::as_str).filter(|q| sel.contains_key(*q) && !derived.contains(q) && !implied.contains_key(*q)).collect();
            if decided.is_empty() || decided.iter().any(|q| own.contains_key(*q)) {
                return String::new();
            }
            let mut from: Vec<String> = decided
                .iter()
                .map(|q| {
                    chain
                        .iter()
                        .find(|&&a| ctx.own_selection(a).contains_key(*q))
                        .map(|&a| crate::staging::label(&elements[a]))
                        // In the `--config` lens the ancestors are not in the projected model.
                        .or_else(|| cfg.frontmatter.derived_from.as_ref().and_then(|d| d.first().cloned()))
                        .unwrap_or_default()
                })
                .filter(|s| !s.is_empty())
                .collect();
            from.sort();
            from.dedup();
            if from.is_empty() {
                String::new()
            } else {
                format!(" (inherited from {})", from.join(", "))
            }
        };
        for v in rules.configuration_violations(elements, &ctx, i) {
            if matches!(v.code, "E219" | "E220") && v.features.get(1).is_some_and(|t| cross.resolves(t)) {
                continue; // a lower-tier target: judged against the consolidated selections below
            }
            f.push(err(v.code, &cfg.file_path, format!("configuration '{id}': {}{}", v.message, inherited_from(&v.features))));
        }
        for v in cross.violations(elements, i) {
            f.push(err(v.code, &cfg.file_path, format!("configuration '{id}': {}", v.message)));
        }
    }
    f
}

/// One feature rule a selection breaks (`E216`–`E220`, `E244`), as [`configuration_validity_findings`]
/// reports it, without the Configuration it is reported on.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleViolation {
    pub code: &'static str,
    pub message: String,
    /// The features the rule names (the group and its selected children for `E217`/`E218`).
    pub features: Vec<String>,
}

/// The feature tree and cross-tree rules a selection is judged against (`ADR-SYS-CFGVAL-001`): one
/// evaluation, shared by `validate` ([`configuration_validity_findings`]) and `params check`
/// (`REQ-TRS-BT-040`, [`crate::late_bound`]).
pub struct FeatureRules<'a> {
    fnames: Vec<&'a str>,
    fset: HashSet<&'a str>,
    by_name: HashMap<&'a str, &'a RawElement>,
    parent: HashMap<String, Option<String>>,
    children: HashMap<String, Vec<String>>,
    requires: HashMap<&'a str, Vec<String>>,
    excludes: HashMap<&'a str, Vec<String>>,
    /// Children before parents.
    bottom_up: Vec<&'a str>,
}

impl<'a> FeatureRules<'a> {
    /// `None` when the model declares no `FeatureDef`.
    pub fn new(elements: &'a [RawElement]) -> Option<Self> {
        let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
        if fdefs.is_empty() {
            return None;
        }
        let mut fnames: Vec<&str> = fdefs.iter().map(|e| e.qualified_name.as_str()).collect();
        fnames.sort_unstable();
        fnames.dedup();
        let fset: HashSet<&str> = fnames.iter().copied().collect();
        let by_name: HashMap<&str, &RawElement> = fdefs.iter().map(|e| (e.qualified_name.as_str(), *e)).collect();
        let (parent, children) = feature_parents(&fdefs);
        let alias = crate::variability::feature_id_to_qname(elements);
        // An unresolved target (`E212`) is never selected: a `requires:` of one is `E219` as well, as
        // `feature-check` has always reported it.
        let refs = |v: Vec<String>| -> Vec<String> { v.into_iter().map(|r| crate::variability::canon_feature_ref(&r, &alias)).collect() };
        let requires: HashMap<&str, Vec<String>> =
            fdefs.iter().map(|e| (e.qualified_name.as_str(), refs(e.frontmatter.requires.as_deref().map(strings_from_seq).unwrap_or_default()))).collect();
        let excludes: HashMap<&str, Vec<String>> =
            fdefs.iter().map(|e| (e.qualified_name.as_str(), refs(e.frontmatter.excludes.clone().unwrap_or_default()))).collect();
        let depth = |q: &str| {
            let (mut d, mut cur) = (0usize, q.to_string());
            while let Some(Some(p)) = parent.get(&cur) {
                d += 1;
                if d > fnames.len() {
                    break; // a parentFeature: cycle; E-coded elsewhere
                }
                cur = p.clone();
            }
            d
        };
        let mut bottom_up: Vec<&str> = fnames.clone();
        bottom_up.sort_by_key(|q| std::cmp::Reverse(depth(q)));
        Some(FeatureRules { fnames, fset, by_name, parent, children, requires, excludes, bottom_up })
    }

    /// The rules Configuration `elements[i]` breaks, judged on its closed effective selection
    /// (`ADR-SYS-CFGVAL-002`) with its [open set](open_set) unknown. `elements` must be the set the
    /// rules were built from, or one with the same `FeatureDef`s.
    pub fn configuration_violations(&self, elements: &[RawElement], ctx: &crate::staging::StageContext, i: usize) -> Vec<RuleViolation> {
        self.configuration_violations_with(elements, ctx, i, &HashSet::new())
    }

    /// [`Self::configuration_violations`] with the features in `unknown` unknown as well, unless the
    /// effective selection names them (`params check`: the toggles a values file leaves undecided,
    /// `REQ-TRS-BT-040`).
    pub fn configuration_violations_with(&self, elements: &[RawElement], ctx: &crate::staging::StageContext, i: usize, unknown: &HashSet<String>) -> Vec<RuleViolation> {
        // The closed effective selection (`ADR-SYS-CFGVAL-002`): an unnamed mandatory member of a
        // selected parent and an unnamed ancestor of a selected feature are already selected, so
        // `E216` remains only for a mandatory feature written `false`.
        let sel = ctx.closed_selection(i);
        let mut open = open_set(elements, ctx, i, &sel, &self.fnames);
        open.extend(unknown.iter().filter(|q| !sel.contains_key(*q)).cloned());
        self.violations(&sel, &open)
    }

    /// The rules `sel` breaks with the features in `open` unknown: a rule is broken only when it is
    /// false for every value of its unknown features.
    pub fn violations(&self, sel: &std::collections::BTreeMap<String, bool>, open: &HashSet<String>) -> Vec<RuleViolation> {
        let (fnames, fset, parent, children) = (&self.fnames, &self.fset, &self.parent, &self.children);
        let mut val: HashMap<&str, Option<bool>> =
            fnames.iter().map(|q| (*q, if open.contains(*q) { None } else { Some(sel.get(*q).copied().unwrap_or(false)) })).collect();
        // Selecting a feature selects its ancestors (GH #228): an ancestor the selection does not
        // name is implied, so only an explicitly deselected one is `E244`. Children before parents,
        // so the implication climbs the whole chain.
        for q in &self.bottom_up {
            if val[q] == Some(true) {
                if let Some(Some(p)) = parent.get(*q) {
                    if !sel.contains_key(p) {
                        if let Some(k) = fset.get(p.as_str()).copied() {
                            val.insert(k, Some(true));
                        }
                    }
                }
            }
        }
        // An abstract feature's value is derived under the closed world; while a feature below it is
        // still unknown, "not selected" is not yet a fact.
        for q in &self.bottom_up {
            if self.by_name[q].frontmatter.is_abstract == Some(true)
                && val[q] == Some(false)
                && children.get(*q).is_some_and(|ch| ch.iter().any(|c| val.get(c.as_str()).copied().flatten().is_none()))
            {
                val.insert(q, None);
            }
        }
        let v = |q: &str| if fset.contains(q) { val.get(q).copied().flatten() } else { Some(false) };
        let mut out = Vec::new();
        let mut push = |code: &'static str, message: String, feats: &[&str]| {
            out.push(RuleViolation { code, message, features: feats.iter().map(|s| s.to_string()).collect() });
        };

        for &q in fnames {
            let e = self.by_name[q];
            let p = parent.get(q).cloned().flatten();
            // E216 — a mandatory member deselected while its parent is selected (a top-level one at
            // all). The closure selects every unnamed one, so only an explicit `false` is left.
            if is_mandatory_member(e) && v(q) == Some(false) {
                match &p {
                    Some(p) if v(p) == Some(true) => push(
                        "E216",
                        format!("mandatory feature '{q}' is deselected although its parent '{p}' is selected"),
                        &[p.as_str(), q],
                    ),
                    None => push("E216", format!("mandatory top-level feature '{q}' is deselected"), &[q]),
                    _ => {}
                }
            }
            // E244 — a selected feature whose parent is deselected (an unnamed parent is implied above).
            if let Some(p) = &p {
                if v(q) == Some(true) && v(p) == Some(false) {
                    push("E244", format!("feature '{q}' is selected but its parent feature '{p}' is deselected"), &[q, p.as_str()]);
                }
            }
            // E217 / E218 — a selected group's count of selected children outside its cardinality.
            let gk = e.frontmatter.group_kind.as_deref().unwrap_or("optional");
            if (gk == "alternative" || gk == "or") && v(q) == Some(true) {
                let ch = children.get(q).cloned().unwrap_or_default();
                if !ch.is_empty() {
                    let card = group_card(gk, e.frontmatter.cardinality.as_deref(), ch.len());
                    let on: Vec<&str> = ch.iter().map(String::as_str).filter(|c| v(c) == Some(true)).collect();
                    let unknown = ch.iter().filter(|c| v(c).is_none()).count();
                    let (lo, hi) = card;
                    if on.len() + unknown < lo || hi.is_some_and(|h| on.len() > h) {
                        let (code, kind) = if gk == "alternative" { ("E217", "alternative") } else { ("E218", "or") };
                        let named = if on.is_empty() { String::new() } else { format!(" ({})", on.join(", ")) };
                        let open_note = if unknown > 0 { format!(" and {unknown} still open") } else { String::new() };
                        let mut feats: Vec<&str> = vec![q];
                        feats.extend(on.iter().copied());
                        push(
                            code,
                            format!(
                                "{kind} group '{q}' has {} selected child(ren){named}{open_note}, outside its cardinality {}",
                                on.len(),
                                card_str(card)
                            ),
                            &feats,
                        );
                    }
                }
            }
            if v(q) == Some(true) {
                // E219 / E220 — cross-tree constraints.
                for r in self.requires.get(q).into_iter().flatten() {
                    if v(r) == Some(false) {
                        push("E219", format!("feature '{q}' is selected but its required feature '{r}' is not"), &[q, r.as_str()]);
                    }
                }
                for x in self.excludes.get(q).into_iter().flatten() {
                    if v(x) == Some(true) {
                        push("E220", format!("feature '{q}' is selected but its excluded feature '{x}' is also selected"), &[q, x.as_str()]);
                    }
                }
            }
        }
        out
    }
}

// ════════════════════════════════════════════════════════════════════════════
// Solver-backed deep analysis (feature-check --deep) — REQ-TRS-FMA-001..006.
// Encodes the Boolean feature layer to CNF and runs SAT queries for void / dead
// / core / false-optional / configuration-validity, with deletion-based unsat
// cores for explanations. Boolean layer only (parameters are out of scope).
// ════════════════════════════════════════════════════════════════════════════

/// Conservative size guard (REQ-TRS-FMA-006): above this feature count the deep
/// analysis is skipped with a diagnostic rather than risking blow-up.
pub const MAX_DEEP_FEATURES: usize = 5000;

/// Structured result of the deep analysis.
pub struct DeepReport {
    pub findings: Vec<Finding>,
    pub void: bool,
    pub dead: Vec<String>,
    pub core: Vec<String>,
    pub false_optional: Vec<String>,
    pub invalid_configs: Vec<String>,
    /// Minimal correction sets for a void model (each a list of constraint
    /// labels whose removal restores satisfiability) — REQ-TRS-FMA-010.
    pub diagnoses: Vec<Vec<String>>,
    /// Set (with a reason) when the deep analysis was skipped (size guard).
    pub skipped: Option<String>,
}

impl DeepReport {
    fn empty() -> Self {
        DeepReport {
            findings: Vec::new(),
            void: false,
            dead: Vec::new(),
            core: Vec::new(),
            false_optional: Vec::new(),
            invalid_configs: Vec::new(),
            diagnoses: Vec::new(),
            skipped: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum CKind {
    ChildParent,
    Mandatory,
    Root,
    GroupAtLeast,
    GroupAtMost,
    Requires,
    Excludes,
    /// A `retired` feature is deselected in every product (`ADR-SYS-FEATLIFE-001` decision 4).
    Retired,
}

impl CKind {
    fn name(self) -> &'static str {
        match self {
            CKind::ChildParent => "childImpliesParent",
            CKind::Mandatory => "mandatory",
            CKind::Root => "rootMandatory",
            CKind::GroupAtLeast => "groupAtLeast",
            CKind::GroupAtMost => "groupAtMost",
            CKind::Requires => "requires",
            CKind::Excludes => "excludes",
            CKind::Retired => "retired",
        }
    }
}

struct Constraint {
    kind: CKind,
    /// The feature whose declaration produced it (for navigation).
    owner: String,
    label: String,
    clauses: Vec<Vec<Lit>>,
}

struct Encoding {
    var_of: HashMap<String, usize>,
    names: Vec<String>,
    files: HashMap<String, String>,
    parent: HashMap<String, Option<String>>,
    optional: Vec<String>,
    cons: Vec<Constraint>,
    /// Features marked `isAbstract: true`: grouping features with no realisation of their own.
    /// They stay in the formula, but they do not distinguish products and a configuration need
    /// not spell them out (`REQ-TRS-FMED-004`).
    is_abstract: HashSet<String>,
    /// Features with `status: retired` (`ADR-SYS-FEATLIFE-001`): each has a [`CKind::Retired`]
    /// constraint, so every analysis over [`Encoding::cnf`] deselects it.
    retired: HashSet<String>,
}

impl Encoding {
    /// The constraints other than the lifecycle ones: the feature model as if no feature were
    /// retired. A Configuration's selection is judged on it (`E225`, `E758`, abstract values),
    /// because selecting a retired feature is `E246`, and `W241` compares the two.
    fn without_retired(&self) -> Vec<usize> {
        (0..self.cons.len()).filter(|&i| self.cons[i].kind != CKind::Retired).collect()
    }

    /// The variables of the concrete (non-abstract) features, which are what distinguish products.
    fn concrete_vars(&self) -> Vec<usize> {
        self.names.iter().enumerate().filter(|(_, n)| !self.is_abstract.contains(*n)).map(|(i, _)| i).collect()
    }

    /// Whether `selection` (concrete features chosen on or off, absent meaning off unless in `open`)
    /// can be completed by some choice of the abstract and open features. Returns `None` when it can, else the
    /// constraints that clash. Requires/excludes obligations are left to `E219`/`E220`.
    fn abstract_completion_clash(&self, selection: &std::collections::BTreeMap<String, bool>, open: &HashSet<String>) -> Option<Vec<String>> {
        let keep: Vec<usize> = (0..self.cons.len()).filter(|&i| !matches!(self.cons[i].kind, CKind::Requires | CKind::Excludes | CKind::Retired)).collect();
        let assumptions: Vec<Lit> = self
            .names
            .iter()
            .enumerate()
            .filter(|(_, n)| !self.is_abstract.contains(*n) && !open.contains(*n))
            .map(|(i, n)| if selection.get(n).copied().unwrap_or(false) { Lit::pos(i) } else { Lit::neg(i) })
            .collect();
        if crate::solver::is_sat(&self.cnf_subset(&keep), &assumptions) {
            return None;
        }
        // Which constraints: the core over the structural ones.
        let mut core: Vec<String> = self.unsat_core(&assumptions).into_iter().filter(|&c| keep.contains(&c)).map(|c| self.cons[c].label.clone()).collect();
        core.sort();
        core.dedup();
        Some(core)
    }

    /// `selection` with every ancestor of a selected feature that it does not name added as selected
    /// (GH #228: selecting a feature selects its ancestors). An explicitly deselected ancestor stays.
    fn with_implied_ancestors(&self, selection: &std::collections::BTreeMap<String, bool>) -> std::collections::BTreeMap<String, bool> {
        let mut out = selection.clone();
        let mut stack: Vec<String> = selection.iter().filter(|(_, v)| **v).map(|(k, _)| k.clone()).collect();
        while let Some(q) = stack.pop() {
            if let Some(Some(p)) = self.parent.get(&q) {
                if !out.contains_key(p) {
                    out.insert(p.clone(), true);
                    stack.push(p.clone());
                }
            }
        }
        out
    }

    fn cnf(&self) -> Cnf {
        self.cnf_subset(&(0..self.cons.len()).collect::<Vec<_>>())
    }
    fn cnf_subset(&self, idx: &[usize]) -> Cnf {
        let mut c = Cnf::new(self.names.len());
        for &i in idx {
            for cl in &self.cons[i].clauses {
                c.add(cl.clone());
            }
        }
        c
    }
    /// Deletion-based minimal unsat core: indices of a subset of constraints that
    /// remains unsatisfiable (under `assumptions`) but where dropping any member
    /// becomes satisfiable. Assumes the full set is already unsatisfiable.
    fn unsat_core(&self, assumptions: &[Lit]) -> Vec<usize> {
        // One persistent solver with a selector variable per constraint (a clause
        // is only binding while its selector is assumed true). The solver's own
        // failed-assumption set is a small starting core; deletion then drops
        // every constraint that is not needed, each drop one incremental solve.
        let n = self.names.len();
        let mut cnf = Cnf::new(n + self.cons.len());
        for (c, con) in self.cons.iter().enumerate() {
            for cl in &con.clauses {
                let mut cl = cl.clone();
                cl.push(Lit::neg(n + c));
                cnf.add(cl);
            }
        }
        let mut solver = crate::solver::Solver::from_cnf(&cnf);
        let with = |sel: &[usize]| -> Vec<Lit> {
            let mut a: Vec<Lit> = sel.iter().map(|&c| Lit::pos(n + c)).collect();
            a.extend_from_slice(assumptions);
            a
        };
        let all: Vec<usize> = (0..self.cons.len()).collect();
        let mut keep: Vec<usize> = match solver.solve_failed(&with(&all)) {
            Ok(()) => return all, // not unsatisfiable: the contract was broken; every constraint is the honest answer
            Err(failed) => failed.into_iter().filter(|v| *v >= n).map(|v| v - n).collect(),
        };
        if keep.is_empty() {
            // Unsatisfiable on the user's assumptions alone (or the solver gave no core).
            return if solver.is_sat(&with(&[])) { all } else { Vec::new() };
        }
        let mut i = 0;
        while i < keep.len() {
            let trial: Vec<usize> = keep.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| *c).collect();
            if !solver.is_sat(&with(&trial)) {
                keep = trial;
            } else {
                i += 1;
            }
        }
        keep.sort_unstable();
        keep
    }
    fn core_labels(&self, core: &[usize]) -> String {
        let mut labels: Vec<String> = core.iter().map(|&i| self.cons[i].label.clone()).collect();
        labels.sort();
        labels.dedup();
        labels.join("; ")
    }

    /// Minimal correction sets (diagnoses) for a void model: each is a set of
    /// relaxable authoring constraints whose removal restores satisfiability
    /// (REQ-TRS-FMA-010). Structural `child ⇒ parent` clauses are never offered.
    fn correction_sets(&self) -> Vec<Vec<String>> {
        let relaxable: Vec<usize> = self
            .cons
            .iter()
            .enumerate()
            .filter(|(_, c)| !matches!(c.kind, CKind::ChildParent))
            .map(|(i, _)| i)
            .collect();
        let all: Vec<usize> = (0..self.cons.len()).collect();
        // Singleton corrections: a relaxable constraint whose removal alone fixes it.
        let mut out: Vec<Vec<String>> = Vec::new();
        for &r in &relaxable {
            let subset: Vec<usize> = all.iter().copied().filter(|&x| x != r).collect();
            if crate::solver::is_sat(&self.cnf_subset(&subset), &[]) {
                out.push(vec![self.cons[r].label.clone()]);
            }
        }
        // No singleton fix → one greedy minimal correction set (complement of a
        // maximal satisfiable subset).
        if out.is_empty() {
            let mut keep: Vec<usize> = self
                .cons
                .iter()
                .enumerate()
                .filter(|(_, c)| matches!(c.kind, CKind::ChildParent))
                .map(|(i, _)| i)
                .collect();
            let mut mcs: Vec<String> = Vec::new();
            for &r in &relaxable {
                let mut trial = keep.clone();
                trial.push(r);
                if crate::solver::is_sat(&self.cnf_subset(&trial), &[]) {
                    keep.push(r);
                } else {
                    mcs.push(self.cons[r].label.clone());
                }
            }
            if !mcs.is_empty() {
                out.push(mcs);
            }
        }
        out
    }
}

fn strip_last(q: &str) -> Option<&str> {
    q.rfind("::").map(|i| &q[..i])
}

/// All r-element subsets of `items`, in input order.
fn combinations(items: &[String], r: usize) -> Vec<Vec<String>> {
    let n = items.len();
    if r == 0 {
        return vec![vec![]];
    }
    if r > n {
        return vec![];
    }
    let mut out = Vec::new();
    let mut idx: Vec<usize> = (0..r).collect();
    loop {
        out.push(idx.iter().map(|&i| items[i].clone()).collect());
        // advance
        let mut i = r;
        loop {
            if i == 0 {
                return out;
            }
            i -= 1;
            if idx[i] != i + n - r {
                break;
            }
        }
        idx[i] += 1;
        for j in i + 1..r {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

/// A `cardinality:` read as a §6 multiplicity: `lo..hi`, `lo..*`, `*` (`0..*`) or an exact `n`
/// (`n..n`). `None` when it is not one, so the group kind's default applies. An unreadable upper
/// bound in `lo..hi` is read as the number of children `k`.
fn parse_cardinality(card: &str, k: usize) -> Option<(usize, Option<usize>)> {
    let s = card.trim();
    if s == "*" {
        return Some((0, None));
    }
    if let Some((lo, hi)) = s.split_once("..") {
        let m = lo.trim().parse::<usize>().unwrap_or(1);
        let n = if hi.trim() == "*" { None } else { hi.trim().parse::<usize>().ok().or(Some(k)) };
        return Some((m, n));
    }
    s.parse::<usize>().ok().map(|n| (n, Some(n)))
}

/// (min, max) selected children for a group; max == None means unbounded (`*`).
pub(crate) fn group_card(gk: &str, card: Option<&str>, k: usize) -> (usize, Option<usize>) {
    if let Some(c) = card.and_then(|s| parse_cardinality(s, k)) {
        return c;
    }
    match gk {
        "alternative" => (1, Some(1)),
        _ => (1, None), // or
    }
}

/// `lo..hi` / `lo..*` for a message.
fn card_str((lo, hi): (usize, Option<usize>)) -> String {
    match hi {
        Some(h) => format!("{lo}..{h}"),
        None => format!("{lo}..*"),
    }
}

/// Whether a feature is a mandatory member of its parent: the explicit `mandatory: true`, or the
/// legacy `groupKind: mandatory` shorthand on a feature that sets no `mandatory:` (REQ-TRS-FM-004).
fn is_mandatory_member(e: &RawElement) -> bool {
    match e.frontmatter.mandatory {
        Some(m) => m,
        None => e.frontmatter.group_kind.as_deref() == Some("mandatory"),
    }
}

/// The parent of every feature (its `parentFeature:` if that names a feature, else the nearest
/// enclosing feature by qualified name) and the sorted children of every feature. Shared by the
/// solver encoding and the direct checks, so both read the same tree.
fn feature_parents(fdefs: &[&RawElement]) -> (HashMap<String, Option<String>>, HashMap<String, Vec<String>>) {
    let fdef_set: HashSet<&str> = fdefs.iter().map(|e| e.qualified_name.as_str()).collect();
    let mut parent: HashMap<String, Option<String>> = HashMap::new();
    let mut children: HashMap<String, Vec<String>> = HashMap::new();
    for e in fdefs {
        let q = e.qualified_name.as_str();
        let p = e
            .frontmatter
            .parent_feature
            .as_deref()
            .filter(|pf| fdef_set.contains(pf))
            .map(str::to_string)
            .or_else(|| {
                let mut cur = strip_last(q);
                while let Some(p) = cur {
                    if fdef_set.contains(p) {
                        return Some(p.to_string());
                    }
                    cur = strip_last(p);
                }
                None
            });
        if let Some(pp) = &p {
            children.entry(pp.clone()).or_default().push(q.to_string());
        }
        parent.insert(q.to_string(), p);
    }
    for v in children.values_mut() {
        v.sort();
        v.dedup();
    }
    (parent, children)
}

fn build_encoding(fdefs: &[&RawElement]) -> Encoding {
    let mut names: Vec<String> = fdefs.iter().map(|e| e.qualified_name.clone()).collect();
    names.sort();
    let var_of: HashMap<String, usize> =
        names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    let fdef_set: HashSet<&str> = names.iter().map(|s| s.as_str()).collect();
    let by_name: HashMap<&str, &RawElement> =
        fdefs.iter().map(|e| (e.qualified_name.as_str(), *e)).collect();
    let files: HashMap<String, String> =
        fdefs.iter().map(|e| (e.qualified_name.clone(), e.file_path.clone())).collect();
    // A requires:/excludes: entry may be a FEAT-* stable id (e.g. via
    // crossTreeConstraints:, REQ-TRS-FM-005) rather than a qname — canonicalize
    // before matching against fdef_set, same alias `check_feature_model`'s
    // E212 pass and `appliesWhen:`/`Configuration.features:` already use.
    let feat_alias: HashMap<&str, &str> = fdefs
        .iter()
        .filter_map(|e| {
            e.frontmatter
                .id
                .as_deref()
                .filter(|id| crate::resolver::is_feat_id(id))
                .map(|id| (id, e.qualified_name.as_str()))
        })
        .collect();

    let (parent, children) = feature_parents(fdefs);

    let v = |q: &str| Lit::pos(var_of[q]);
    let nv = |q: &str| Lit::neg(var_of[q]);
    let mut cons: Vec<Constraint> = Vec::new();
    let mut optional: Vec<String> = Vec::new();

    for n in &names {
        let e = by_name[n.as_str()];
        let gk = e.frontmatter.group_kind.as_deref().unwrap_or("optional");
        // Membership is orthogonal to grouping (REQ-TRS-FM-004).
        let is_mandatory = is_mandatory_member(e);
        // Only a feature that is an optional member can be false-optional; a
        // mandatory one with the default group kind is simply mandatory.
        if gk == "optional" && !is_mandatory {
            optional.push(n.clone());
        }
        let p = parent.get(n).cloned().flatten();
        if let Some(p) = &p {
            cons.push(Constraint {
                kind: CKind::ChildParent,
                owner: n.clone(),
                label: format!("feature '{}' implies parent '{}'", n, p),
                clauses: vec![vec![nv(n), v(p)]],
            });
            if is_mandatory {
                cons.push(Constraint {
                    kind: CKind::Mandatory,
                    owner: n.clone(),
                    label: format!("feature '{}' is mandatory under '{}'", n, p),
                    clauses: vec![vec![nv(p), v(n)]],
                });
            }
        } else if is_mandatory {
            cons.push(Constraint {
                kind: CKind::Root,
                owner: n.clone(),
                label: format!("root feature '{}' is mandatory", n),
                clauses: vec![vec![v(n)]],
            });
        }

        if gk == "alternative" || gk == "or" {
            let ch = children.get(n).cloned().unwrap_or_default();
            if !ch.is_empty() {
                let (m, nmax) = group_card(gk, e.frontmatter.cardinality.as_deref(), ch.len());
                if m > ch.len() {
                    // More children required than exist: the group node cannot be selected.
                    cons.push(Constraint {
                        kind: CKind::GroupAtLeast,
                        owner: n.clone(),
                        label: format!("group '{}' requires at least {} selected child(ren)", n, m),
                        clauses: vec![vec![nv(n)]],
                    });
                } else if m >= 1 {
                    // at-least-m, conditioned on the group node being selected.
                    for combo in combinations(&ch, ch.len() - m + 1) {
                        let mut cl = vec![nv(n)];
                        for c in &combo {
                            cl.push(v(c));
                        }
                        cons.push(Constraint {
                            kind: CKind::GroupAtLeast,
                            owner: n.clone(),
                            label: format!("group '{}' requires at least {} selected child(ren)", n, m),
                            clauses: vec![cl],
                        });
                    }
                }
                if let Some(nm) = nmax {
                    if nm < ch.len() {
                        for combo in combinations(&ch, nm + 1) {
                            let cl: Vec<Lit> = combo.iter().map(|c| nv(c)).collect();
                            cons.push(Constraint {
                                kind: CKind::GroupAtMost,
                                owner: n.clone(),
                                label: format!("group '{}' allows at most {} selected child(ren)", n, nm),
                                clauses: vec![cl],
                            });
                        }
                    }
                }
            }
        }

        if let Some(r) = &e.frontmatter.requires {
            for raw in strings_from_seq(r) {
                let rq: &str = feat_alias.get(raw.as_str()).copied().unwrap_or(raw.as_str());
                if fdef_set.contains(rq) {
                    cons.push(Constraint {
                        kind: CKind::Requires,
                        owner: n.clone(),
                        label: format!("'{}' requires '{}'", n, rq),
                        clauses: vec![vec![nv(n), v(rq)]],
                    });
                }
            }
        }
        if let Some(x) = &e.frontmatter.excludes {
            for raw in x {
                let xq: &str = feat_alias.get(raw.as_str()).copied().unwrap_or(raw.as_str());
                if fdef_set.contains(xq) {
                    cons.push(Constraint {
                        kind: CKind::Excludes,
                        owner: n.clone(),
                        label: format!("'{}' excludes '{}'", n, xq),
                        clauses: vec![vec![nv(n), nv(xq)]],
                    });
                }
            }
        }
    }

    let is_abstract: HashSet<String> = fdefs.iter().filter(|e| e.frontmatter.is_abstract == Some(true)).map(|e| e.qualified_name.clone()).collect();
    // ADR-SYS-FEATLIFE-001 decision 4: a retired feature is deselected in every product.
    let mut retired: HashSet<String> = HashSet::new();
    for n in &names {
        if crate::feature_lifecycle::is_retired(by_name[n.as_str()]) {
            cons.push(Constraint { kind: CKind::Retired, owner: n.clone(), label: format!("feature '{}' is retired", n), clauses: vec![vec![nv(n)]] });
            retired.insert(n.clone());
        }
    }
    Encoding { var_of, names, files, parent, optional, cons, is_abstract, retired }
}

/// The Boolean feature layer as the t-wise sampler reads it (`ADR-SYS-SAMPLE-001`): the clause encoding every
/// solver-backed analysis uses ([`build_encoding`], retirements included), and the tree facts the sampler needs to
/// write a `features:` map the effective selection closes.
pub struct FeatureSpace {
    /// Every `FeatureDef`, by qualified name, sorted; variable `i` is `names[i]`.
    pub names: Vec<String>,
    pub var_of: HashMap<String, usize>,
    pub cnf: Cnf,
    pub is_abstract: HashSet<String>,
    pub retired: HashSet<String>,
    pub parent: HashMap<String, Option<String>>,
    pub children: HashMap<String, Vec<String>>,
    /// Mandatory members (`mandatory: true`, or the legacy `groupKind: mandatory`).
    pub mandatory: HashSet<String>,
    /// The package the root features live in, for a new Configuration's `featureModel:`.
    pub catalogue: String,
}

/// The [`FeatureSpace`] of `elements`; `None` when it declares no `FeatureDef`. The caller applies the size guard
/// ([`MAX_DEEP_FEATURES`]) before asking.
pub fn feature_space(elements: &[RawElement]) -> Option<FeatureSpace> {
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() {
        return None;
    }
    let enc = build_encoding(&fdefs);
    let (_, children) = feature_parents(&fdefs);
    let mandatory = fdefs.iter().filter(|e| is_mandatory_member(e)).map(|e| e.qualified_name.clone()).collect();
    Some(FeatureSpace {
        cnf: enc.cnf(),
        catalogue: feature_model_package(&enc),
        names: enc.names,
        var_of: enc.var_of,
        is_abstract: enc.is_abstract,
        retired: enc.retired,
        parent: enc.parent,
        children,
        mandatory,
    })
}

/// A feature rule that the open choices of a staged Configuration can break (`REQ-TRS-BT-041`).
#[derive(Debug, Clone, PartialEq)]
pub struct OpenRuleBreak {
    /// `parent`, `group`, `requires` or `excludes`.
    pub kind: &'static str,
    /// The feature that declares the rule (the child of a `parent` rule, the group of a `group`
    /// one).
    pub owner: String,
    /// The other feature of a two-feature rule.
    pub target: Option<String>,
    pub label: String,
    /// The features the rule names (a group and its children).
    pub features: Vec<String>,
    /// One combination of open features that breaks it: the free features the rule reads, directly
    /// or through a mandatory or abstract feature that follows them, sorted by qualified name.
    pub example: Vec<(String, bool)>,
}

/// The feature rules `validate` checks (`E217`–`E220`, `E244`: parent, group cardinality,
/// `requires:`, `excludes:`) that some values of the `free` features can break, each with one
/// example, found with the solver (`REQ-TRS-BT-041`). Every other feature keeps the value `fixed`
/// gives it (absent means deselected), except a mandatory member, which follows its parent (an
/// abstract one included), and a non-mandatory abstract feature with a child that can change (it
/// is selected exactly when a child is). The mandatory rule (`E216`) is never listed: a mandatory
/// member follows its parent, so no value of the free features breaks it. A rule that reads no free feature is left to `validate` and is not listed;
/// neither is one no value of the free features breaks. The other rules are not assumed to hold:
/// a flat values file can set any combination. Deterministic: the clause order follows the sorted
/// feature names, and one solver answers the rules in that order. Empty above
/// [`MAX_DEEP_FEATURES`].
pub fn breakable_feature_rules(elements: &[RawElement], fixed: &HashMap<String, bool>, free: &HashSet<String>) -> Vec<OpenRuleBreak> {
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() || free.is_empty() || fdefs.len() > MAX_DEEP_FEATURES {
        return Vec::new();
    }
    let enc = build_encoding(&fdefs);
    let (_, children) = feature_parents(&fdefs);
    let by_name: HashMap<&str, &RawElement> = fdefs.iter().map(|e| (e.qualified_name.as_str(), *e)).collect();
    let n = enc.names.len();
    let parent_of = |q: &str| enc.parent.get(q).cloned().flatten();
    // Which features can change: the free ones, then whatever follows them. A mandatory member is
    // never free on its own: it follows its parent (a root one is always selected).
    let mut var: Vec<bool> = enc.names.iter().map(|q| free.contains(q) && !is_mandatory_member(by_name[q.as_str()])).collect();
    // The features a dependent one follows.
    let mut definers: HashMap<usize, (bool, Vec<usize>)> = HashMap::new(); // (mandatory?, vars)
    loop {
        let mut changed = false;
        for (i, q) in enc.names.iter().enumerate() {
            if var[i] {
                continue;
            }
            let p = parent_of(q).and_then(|p| enc.var_of.get(&p).copied());
            if is_mandatory_member(by_name[q.as_str()]) {
                // A mandatory member follows its parent, and nothing else (an abstract one too).
                match p.filter(|&p| var[p]) {
                    Some(p) => definers.insert(i, (true, vec![p])),
                    None => continue,
                };
            } else if enc.is_abstract.contains(q) {
                let ch: Vec<usize> = children.get(q).into_iter().flatten().filter_map(|c| enc.var_of.get(c).copied()).collect();
                if !ch.iter().any(|&c| var[c]) {
                    continue;
                }
                definers.insert(i, (false, ch));
            } else {
                continue;
            }
            var[i] = true;
            changed = true;
        }
        if !changed {
            break;
        }
    }

    // The rules, each with the clauses that state it, in encoding order.
    struct Rule {
        kind: &'static str,
        owner: String,
        target: Option<String>,
        clauses: Vec<Vec<Lit>>,
    }
    let mut rules: Vec<Rule> = Vec::new();
    for c in &enc.cons {
        let (kind, target) = match c.kind {
            CKind::ChildParent => ("parent", parent_of(&c.owner)),
            // A mandatory member follows its parent, so a mandatory rule cannot break; a retired
            // feature is `E246` when selected, not a rule a values file breaks.
            CKind::Mandatory | CKind::Root | CKind::Retired => continue,
            CKind::GroupAtLeast | CKind::GroupAtMost => ("group", None),
            CKind::Requires | CKind::Excludes => {
                let other = c.clauses.first().and_then(|cl| cl.get(1)).map(|l| enc.names[l.var].clone());
                (if c.kind == CKind::Requires { "requires" } else { "excludes" }, other)
            }
        };
        match rules.iter_mut().find(|r| r.kind == kind && r.owner == c.owner && r.target == target) {
            Some(r) => r.clauses.extend(c.clauses.iter().cloned()),
            None => rules.push(Rule { kind, owner: c.owner.clone(), target, clauses: c.clauses.clone() }),
        }
    }
    rules.retain(|r| r.clauses.iter().flatten().any(|l| var[l.var]));
    if rules.is_empty() {
        return Vec::new();
    }

    // Definitions, then per rule a selector `b` with `b -> some clause of the rule is false`.
    let aux: usize = rules.iter().map(|r| 1 + r.clauses.len()).sum();
    let mut cnf = Cnf::new(n + aux);
    for (i, q) in enc.names.iter().enumerate() {
        match (var[i], definers.get(&i)) {
            (false, _) => cnf.add(vec![if fixed.get(q).copied().unwrap_or(false) { Lit::pos(i) } else { Lit::neg(i) }]),
            (true, Some((true, d))) => {
                cnf.add(vec![Lit::neg(i), Lit::pos(d[0])]);
                cnf.add(vec![Lit::pos(i), Lit::neg(d[0])]);
            }
            (true, Some((false, d))) => {
                let mut any = vec![Lit::neg(i)];
                any.extend(d.iter().map(|&c| Lit::pos(c)));
                cnf.add(any);
                for &c in d {
                    cnf.add(vec![Lit::pos(i), Lit::neg(c)]);
                }
            }
            (true, None) => {} // free
        }
    }
    let mut next = n;
    let mut selector: Vec<usize> = Vec::new();
    for r in &rules {
        let b = next;
        next += 1;
        let mut some = vec![Lit::neg(b)];
        for cl in &r.clauses {
            let t = next;
            next += 1;
            some.push(Lit::pos(t));
            for l in cl {
                cnf.add(vec![Lit::neg(t), Lit { var: l.var, neg: !l.neg }]);
            }
        }
        cnf.add(some);
        selector.push(b);
    }
    let mut solver = crate::solver::Solver::from_cnf(&cnf);

    let mut out = Vec::new();
    for (r, &b) in rules.iter().zip(&selector) {
        let Some(model) = solver.solve(&[Lit::pos(b)]) else { continue };
        let mut feats: Vec<String> = vec![r.owner.clone()];
        let label = match r.kind {
            "group" => {
                let e = by_name[r.owner.as_str()];
                let gk = e.frontmatter.group_kind.as_deref().unwrap_or("optional");
                let ch = children.get(&r.owner).cloned().unwrap_or_default();
                let card = group_card(gk, e.frontmatter.cardinality.as_deref(), ch.len());
                feats.extend(ch);
                format!("{gk} group '{}' selects {} of its children", r.owner, card_str(card))
            }
            "requires" => format!("'{}' requires '{}'", r.owner, r.target.as_deref().unwrap_or("")),
            "excludes" => format!("'{}' excludes '{}'", r.owner, r.target.as_deref().unwrap_or("")),
            _ => format!("'{}' is selected only with its parent '{}'", r.owner, r.target.as_deref().unwrap_or("")),
        };
        if let Some(t) = &r.target {
            feats.push(t.clone());
        }
        // The free features behind the rule's own.
        let mut support: Vec<usize> = feats.iter().filter_map(|q| enc.var_of.get(q).copied()).collect();
        let mut seen: HashSet<usize> = HashSet::new();
        let mut example: Vec<(String, bool)> = Vec::new();
        while let Some(v) = support.pop() {
            if !seen.insert(v) || !var[v] {
                continue;
            }
            match definers.get(&v) {
                Some((_, d)) => support.extend(d.iter().copied()),
                None => example.push((enc.names[v].clone(), model[v])),
            }
        }
        example.sort();
        out.push(OpenRuleBreak { kind: r.kind, owner: r.owner.clone(), target: r.target.clone(), label, features: feats, example });
    }
    out
}

/// Give every `Configuration` a value for each abstract feature (`REQ-TRS-FMED-004`).
///
/// An abstract feature is not a choice (a configuration that names one is `E238`), so its value
/// is **entailed** by the concrete features the configuration selects: on exactly when the
/// feature model forces it on given those choices (a selected child, a mandatory abstract
/// parent, a `requires:`), else off. For a configuration whose concrete choices already
/// contradict `requires:`/`excludes:` only the group structure is used (the clash is reported on
/// its own); if they break the structure too, the value falls back to "some feature below it is
/// selected" (`E225`). Values are fixed one at a time so together they form one real model. The values land in the
/// configuration's effective selection, so `appliesWhen:`, projection, the matrix and every other
/// reader see an abstract feature like any other.
pub fn derive_abstract_selections(elements: &mut [RawElement]) {
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if !fdefs.iter().any(|e| e.frontmatter.is_abstract == Some(true)) || fdefs.len() > MAX_DEEP_FEATURES {
        return;
    }
    let enc = build_encoding(&fdefs);
    let alias = crate::variability::feature_id_to_qname(elements);
    let tree = crate::feature_tree::feature_tree(elements);
    // Judged as if no feature were retired: a Configuration that selects one is `E246`.
    let structural: Vec<usize> = (0..enc.cons.len()).filter(|&i| !matches!(enc.cons[i].kind, CKind::Requires | CKind::Excludes | CKind::Retired)).collect();
    let mut full = crate::solver::Solver::from_cnf(&enc.cnf_subset(&enc.without_retired()));
    let mut relaxed = crate::solver::Solver::from_cnf(&enc.cnf_subset(&structural));
    let mut updates: Vec<(usize, std::collections::BTreeMap<String, bool>, Vec<String>)> = Vec::new();
    for (idx, e) in elements.iter().enumerate() {
        if !is(e, ElementType::Configuration) {
            continue;
        }
        let mut sel = crate::variability::canon_selection(&e.frontmatter.feature_selections(), &alias);
        // A configuration's own entries for abstract features are discarded: they are errors, not input.
        let mut assumptions: Vec<Lit> = enc
            .names
            .iter()
            .enumerate()
            .filter(|(_, n)| !enc.is_abstract.contains(*n))
            .map(|(i, n)| if sel.get(n).copied().unwrap_or(false) { Lit::pos(i) } else { Lit::neg(i) })
            .collect();
        // The whole model if the concrete choices fit it; else just its structure (the
        // `requires:`/`excludes:` clash is reported on its own); else nothing is entailed.
        let solver = if full.is_sat(&assumptions) {
            Some(&mut full)
        } else if relaxed.is_sat(&assumptions) {
            Some(&mut relaxed)
        } else {
            None
        };
        // Children before parents. Each value is fixed in turn (off unless the model forces it
        // on, given what is already fixed), so the result is one real model of the feature
        // model and never a set of values that are each right alone but wrong together.
        let mut derived: Vec<String> = Vec::new();
        let mut solver = solver;
        for n in tree.iter().rev().filter(|n| enc.is_abstract.contains(&n.qname)) {
            let var = enc.var_of[&n.qname];
            let on = match solver.as_deref_mut() {
                Some(sat) => {
                    let mut a = assumptions.clone();
                    a.push(Lit::neg(var));
                    let on = !sat.is_sat(&a);
                    assumptions.push(if on { Lit::pos(var) } else { Lit::neg(var) });
                    on
                }
                None => n.children.iter().any(|c| sel.get(c).copied().unwrap_or(false)),
            };
            sel.insert(n.qname.clone(), on);
            derived.push(n.qname.clone());
        }
        derived.sort();
        updates.push((idx, sel, derived));
    }
    for (idx, features, derived) in updates {
        let fm = &mut elements[idx].frontmatter;
        let parameter_bindings = fm.effective_parameter_bindings().cloned();
        // The tree closure is recomputed after this (`config_inherit::close_selections`); keep it
        // marked as implied meanwhile, except where an abstract value now stands.
        let mut implied = fm.implied_feature_selections();
        implied.retain(|q, _| !derived.contains(q));
        fm.inherited = Some(Box::new(crate::element::InheritedConfiguration { features, parameter_bindings, derived, implied }));
    }
}

/// The structural constraints a configuration's selection breaks. With abstract features the
/// selection is judged on its concrete features and the abstract ones are completed (a
/// configuration need not name them); without any it is checked as written. A feature in `open` is
/// unknown: a constraint counts only when no value of its open features satisfies it.
fn config_violations(enc: &Encoding, sel: &std::collections::BTreeMap<String, bool>, open: &HashSet<String>) -> Vec<String> {
    if !enc.is_abstract.is_empty() {
        return enc.abstract_completion_clash(sel, open).unwrap_or_default();
    }
    let assign: Vec<Option<bool>> =
        enc.names.iter().map(|n| if open.contains(n) { None } else { Some(sel.get(n).copied().unwrap_or(false)) }).collect();
    let mut violated: Vec<String> = Vec::new();
    for c in &enc.cons {
        if matches!(c.kind, CKind::Requires | CKind::Excludes | CKind::Retired) {
            continue;
        }
        // A clause is definitely false when every literal is: its variable is known and opposite.
        if c.clauses.iter().any(|cl| cl.iter().all(|l| assign[l.var] == Some(l.neg))) {
            violated.push(c.label.clone());
        }
    }
    violated
}

/// Every `Configuration` that is not a valid model of the structural constraints (`E225`), with
/// the constraints it breaks, judged with the open set `validate` uses (`REQ-TRS-CFGVAL-004`): a
/// staged Configuration with open features is left to `E758`; another with open features (a
/// `draft` one) is invalid only when no value of them fits.
fn invalid_configurations(enc: &Encoding, elements: &[RawElement]) -> Vec<(usize, Vec<String>)> {
    let ctx = crate::staging::StageContext::new(elements);
    let fnames: Vec<&str> = enc.names.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for (i, cfg) in elements.iter().enumerate().filter(|(_, e)| is(e, ElementType::Configuration)) {
        if cfg.frontmatter.feature_selections().is_empty() {
            continue; // W016, like `configuration_validity_findings`: nothing is selected, nothing is judged
        }
        // The same closed effective selection `validate` judges (`REQ-TRS-CFGVAL-009`).
        let sel = ctx.closed_selection(i);
        let open = open_set(elements, &ctx, i, &sel, &fnames);
        if !open.is_empty() && ctx.stage(i).is_some() {
            continue; // judged by E758 (a valid completion remains), not as a complete selection
        }
        let sel = enc.with_implied_ancestors(&sel);
        let open: HashSet<String> = open.into_iter().filter(|q| !sel.contains_key(q)).collect();
        let mut violated = config_violations(enc, &sel, &open);
        if !violated.is_empty() {
            violated.sort();
            violated.dedup();
            out.push((i, violated));
        }
    }
    out
}

/// The deep analysis as structured data for the browser (`REQ-TRS-FMED-002`):
/// whether the model is void, and for every feature its state (`dead`, `core`,
/// `falseOptional` or `normal`) with the constraints responsible as human
/// labels. `features` is keyed by qualified name. Reasons are computed only
/// for the features that need one (dead, false-optional) and for a void model.
pub fn analysis_json(elements: &[RawElement]) -> serde_json::Value {
    use serde_json::json;
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() {
        return json!({ "hasFeatureModel": false, "void": false, "skipped": null, "features": {}, "conflicts": [], "diagnoses": [], "invalidConfigurations": [], "counts": {"features": 0, "dead": 0, "core": 0, "falseOptional": 0} });
    }
    if fdefs.len() > MAX_DEEP_FEATURES {
        return json!({
            "hasFeatureModel": true, "void": false, "features": {}, "conflicts": [], "diagnoses": [], "invalidConfigurations": [],
            "skipped": format!("deep analysis skipped: {} features exceeds the limit of {}", fdefs.len(), MAX_DEEP_FEATURES),
            "counts": {"features": fdefs.len(), "dead": 0, "core": 0, "falseOptional": 0},
        });
    }
    let enc = build_encoding(&fdefs);
    let labels = |core: &[usize]| -> Vec<String> {
        let mut l: Vec<String> = core.iter().map(|&i| enc.cons[i].label.clone()).collect();
        l.sort();
        l.dedup();
        l
    };
    let mut sat = Probe::new(&enc.cnf());
    let mut features = serde_json::Map::new();
    let (mut dead, mut core_n, mut false_opt) = (0usize, 0usize, 0usize);

    if !sat.sat(&[]) {
        let conflicts = labels(&enc.unsat_core(&[]));
        for n in &enc.names {
            features.insert(n.clone(), json!({ "state": "dead", "reasons": ["the feature model is void"] }));
        }
        return json!({
            "hasFeatureModel": true, "void": true, "skipped": null, "features": features,
            "conflicts": conflicts, "diagnoses": enc.correction_sets(), "invalidConfigurations": [],
            "counts": {"features": enc.names.len(), "dead": enc.names.len(), "core": 0, "falseOptional": 0},
        });
    }

    let mut dead_set: HashSet<&str> = HashSet::new();
    // Without the lifecycle constraints, to tell a feature dead only because of a retirement.
    let mut unretired = (!enc.retired.is_empty()).then(|| Probe::new(&enc.cnf_subset(&enc.without_retired())));
    for (i, name) in enc.names.iter().enumerate() {
        if enc.retired.contains(name) {
            // ADR-SYS-FEATLIFE-001 decision 4: retired, so in no product, and not a defect.
            dead_set.insert(name.as_str());
            features.insert(name.clone(), json!({ "state": "retired", "reasons": [] }));
        } else if !sat.sat(&[Lit::pos(i)]) {
            dead_set.insert(name.as_str());
            dead += 1;
            let reasons = labels(&enc.unsat_core(&[Lit::pos(i)]));
            let by_retirement = unretired.as_mut().is_some_and(|u| u.sat(&[Lit::pos(i)]));
            features.insert(name.clone(), json!({ "state": "dead", "reasons": reasons, "byRetirement": by_retirement }));
        } else if !sat.sat(&[Lit::neg(i)]) {
            core_n += 1;
            features.insert(name.clone(), json!({ "state": "core", "core": true, "reasons": [] }));
        }
    }
    for name in &enc.optional {
        if dead_set.contains(name.as_str()) {
            continue;
        }
        let i = enc.var_of[name];
        let cond = match enc.parent.get(name).cloned().flatten() {
            Some(p) => vec![Lit::pos(enc.var_of[&p]), Lit::neg(i)],
            None => vec![Lit::neg(i)],
        };
        if !sat.sat(&cond) {
            false_opt += 1;
            let reasons = labels(&enc.unsat_core(&cond));
            // A false-optional feature is also core (selected in every product): state
            // names the defect, `core` keeps the fact.
            let core = features.get(name).is_some_and(|f| f["state"] == "core");
            features.insert(name.clone(), json!({ "state": "falseOptional", "core": core, "reasons": reasons }));
        }
    }
    for n in &enc.names {
        features.entry(n.clone()).or_insert_with(|| json!({ "state": "normal", "reasons": [] }));
    }

    let invalid: Vec<String> = invalid_configurations(&enc, elements).into_iter().map(|(i, _)| crate::staging::label(&elements[i])).collect();
    json!({
        "hasFeatureModel": true, "void": false, "skipped": null, "features": features,
        "conflicts": [], "diagnoses": [], "invalidConfigurations": invalid,
        "counts": {"features": enc.names.len(), "dead": dead, "core": core_n, "falseOptional": false_opt},
    })
}

/// Run the solver-backed deep analysis. Empty report when no feature model;
/// `skipped` set when the size guard trips.
pub fn check_feature_model_deep(elements: &[RawElement]) -> DeepReport {
    check_feature_model_deep_with(elements, &crate::cross_tier::CrossTier::none())
}

/// [`check_feature_model_deep`] with the lower tiers the model consolidates (`REQ-TRS-HPLE-006`):
/// each Configuration's consolidated selections are fixed facts, so `E225` also reports a
/// cross-tier `requires:`/`excludes:` it breaks. The lower trees are not explored: void, dead and
/// false-optional analysis covers the model's own features only.
pub fn check_feature_model_deep_with(elements: &[RawElement], cross: &crate::cross_tier::CrossTier) -> DeepReport {
    let mut rep = DeepReport::empty();
    let fdefs: Vec<&RawElement> =
        elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() {
        return rep;
    }
    if fdefs.len() > MAX_DEEP_FEATURES {
        rep.skipped = Some(format!(
            "deep analysis skipped: {} features exceeds the limit of {} (override not yet available)",
            fdefs.len(),
            MAX_DEEP_FEATURES
        ));
        return rep;
    }

    let enc = build_encoding(&fdefs);
    // Feature id→qname alias map: selections and appliesWhen operands keyed by a
    // FeatureDef's FEAT-* stable id are normalized to the qname-keyed variable
    // space the solver uses (REQ-TRS-ID-006).
    let feat_alias = crate::variability::feature_id_to_qname(elements);
    let sel_of = |cfg: &RawElement| {
        crate::variability::canon_selection(&cfg.frontmatter.feature_selections(), &feat_alias)
    };
    // One batsat solver primed with the full encoding, reused across all queries.
    let mut sat = crate::solver::Solver::from_cnf(&enc.cnf());
    let root_file = enc
        .names
        .first()
        .and_then(|n| enc.files.get(n))
        .cloned()
        .unwrap_or_default();
    let file_of = |n: &str| enc.files.get(n).cloned().unwrap_or_else(|| root_file.clone());

    // Void dominates: report once and stop (every feature is trivially dead).
    if !sat.is_sat(&[]) {
        rep.void = true;
        let core = enc.unsat_core(&[]);
        rep.diagnoses = enc.correction_sets();
        let fixes = if rep.diagnoses.is_empty() {
            String::new()
        } else {
            let opts: Vec<String> = rep
                .diagnoses
                .iter()
                .map(|m| format!("relax {{{}}}", m.join(", ")))
                .collect();
            format!(" Possible fixes: {}.", opts.join(" or "))
        };
        rep.findings.push(err("E223", &root_file, format!(
            "feature model is void (no valid configuration exists). Conflicting constraints: {}.{}",
            enc.core_labels(&core), fixes)));
        return rep;
    }

    // The feature model as if no feature were retired (ADR-SYS-FEATLIFE-001 decision 5): a feature
    // or element dead with the retirements but not without them is W241, not E224/W021.
    let mut unretired = (!enc.retired.is_empty()).then(|| crate::solver::Solver::from_cnf(&enc.cnf_subset(&enc.without_retired())));
    let retired_in = |core: &[usize]| -> String {
        let mut r: Vec<String> = core.iter().filter(|&&c| enc.cons[c].kind == CKind::Retired).map(|&c| format!("'{}'", enc.cons[c].owner)).collect();
        r.sort();
        r.dedup();
        r.join(", ")
    };

    // Dead / core per feature.
    for (i, name) in enc.names.iter().enumerate() {
        if enc.retired.contains(name) {
            continue; // retired: in no product by decision, never reported dead (decision 4)
        }
        if !sat.is_sat(&[Lit::pos(i)]) {
            rep.dead.push(name.clone());
            let core = enc.unsat_core(&[Lit::pos(i)]);
            if unretired.as_mut().is_some_and(|u| u.is_sat(&[Lit::pos(i)])) {
                rep.findings.push(warn("W241", &file_of(name), format!(
                    "feature '{}' is in no product because of the retirement of {} — retire it too (`status: retired`) or change the constraint. Cause: {}",
                    name, retired_in(&core), enc.core_labels(&core))));
            } else {
                rep.findings.push(err("E224", &file_of(name), format!(
                    "feature '{}' is dead — it can be selected in no valid configuration. Cause: {}",
                    name, enc.core_labels(&core))));
            }
        } else if !sat.is_sat(&[Lit::neg(i)]) {
            rep.core.push(name.clone());
        }
    }

    // False-optional: declared optional but forced whenever its parent is.
    for name in &enc.optional {
        if rep.dead.contains(name) {
            continue;
        }
        let i = enc.var_of[name];
        let cond = match enc.parent.get(name).cloned().flatten() {
            Some(p) => vec![Lit::pos(enc.var_of[&p]), Lit::neg(i)],
            None => vec![Lit::neg(i)],
        };
        if !sat.is_sat(&cond) {
            rep.false_optional.push(name.clone());
            rep.findings.push(warn("W018", &file_of(name), format!(
                "optional feature '{}' is false-optional — it is forced selected whenever its parent is",
                name)));
        }
    }

    // Configuration validity under full semantics (E225), excluding the requires/excludes
    // obligations (E219/E220). A Configuration that `validate`'s own structural codes
    // (E216/E217/E218/E244) already report stays listed as invalid but gets no E225 finding: the
    // finding is kept for what only the solver sees (REQ-TRS-CFGVAL-006).
    let direct: HashSet<String> = configuration_validity_findings(elements)
        .into_iter()
        .filter(|f| matches!(f.code, "E216" | "E217" | "E218" | "E244"))
        .map(|f| f.file)
        .collect();
    let mut invalid: std::collections::BTreeMap<usize, Vec<String>> = invalid_configurations(&enc, elements).into_iter().collect();
    for (i, _) in elements.iter().enumerate().filter(|(_, e)| is(e, ElementType::Configuration)) {
        let crossed: Vec<String> = cross.violations(elements, i).into_iter().map(|v| v.label).collect();
        if !crossed.is_empty() {
            invalid.entry(i).or_default().extend(crossed);
        }
    }
    for (i, violated) in invalid {
        let cfg = &elements[i];
        let id = crate::staging::label(cfg);
        rep.invalid_configs.push(id.clone());
        if !direct.contains(&cfg.file_path) {
            rep.findings.push(err("E225", &cfg.file_path, format!(
                "configuration '{}' is not a valid model of the feature model: {}",
                id, violated.join("; "))));
        }
    }

    // ── E758: a staged chain keeps a valid completion (REQ-TRS-BT-019) ───────
    // At each staged Configuration, the choices made up to its stage (its effective
    // selection restricted to features whose window opens no later) must leave at least one
    // valid configuration. The earliest Configuration in a chain to break that is the one
    // that closed the last valid completion; later ones inherit its choices and are not blamed.
    {
        let ctx = crate::staging::StageContext::new(elements);
        let fwin = crate::staging::feature_windows(elements);
        let assumptions = |i: usize, st: crate::binding_time::BindingTime| -> Vec<Lit> {
            ctx.effective_selection(i)
                .into_iter()
                .filter(|(feat, _)| fwin.get(feat).map_or(true, |w| w.earliest <= st))
                .filter_map(|(feat, on)| enc.var_of.get(&feat).map(|&v| if on { Lit::pos(v) } else { Lit::neg(v) }))
                .collect()
        };
        // Judged as if no feature were retired: selecting a retired feature is E246 (ADR-SYS-FEATLIFE-001).
        let sat: &mut crate::solver::Solver = match unretired.as_mut() {
            Some(u) => u,
            None => &mut sat,
        };
        for (i, cfg) in elements.iter().enumerate().filter(|(_, e)| is(e, ElementType::Configuration)) {
            let Some(st) = ctx.stage(i) else { continue };
            let lits = assumptions(i, st);
            if sat.is_sat(&lits) {
                continue;
            }
            let earlier_broke = ctx.ancestors(i).into_iter().any(|a| ctx.stage(a).is_some_and(|ast| !sat.is_sat(&assumptions(a, ast))));
            if earlier_broke {
                continue;
            }
            let mut labels: Vec<String> = enc.unsat_core(&lits).iter().map(|&c| enc.cons[c].label.clone()).collect();
            labels.sort();
            labels.dedup();
            rep.findings.push(err("E758", &cfg.file_path, format!(
                "Configuration '{}' (bindingStage {}) closes the last valid completion: no valid configuration agrees with the choices made up to this stage. Conflicting: {}",
                cfg.frontmatter.id.clone().unwrap_or_else(|| cfg.qualified_name.clone()), st.name(), labels.join("; "))));
        }
    }

    // Effective appliesWhen honours transitive package conditioning (REQ-TRS-VAR-006).
    // Operands keyed by a FEAT-* id are normalized to the FeatureDef qname so they
    // share the solver's qname-keyed variable space (REQ-TRS-ID-006).
    let pkgcond = crate::variability::package_conditions(elements);
    let elem_aw = |e: &RawElement| {
        crate::variability::effective_expr(e, &pkgcond)
            .map(|x| x.canonicalize(&|q: &str| crate::variability::canon_feature_ref(q, &feat_alias)))
    };

    // ── W021: dead elements (appliesWhen unsatisfiable under the feature model) ──
    // W241 instead when the element is dead only because of a retirement (ADR-SYS-FEATLIFE-001
    // decision 5), draft-suppressed; a FeatureDef's own death is reported above.
    let unretired_cnf = (!enc.retired.is_empty()).then(|| enc.cnf_subset(&enc.without_retired()));
    for e in elements {
        let Some(aw) = elem_aw(e) else { continue }; // only elements WITH appliesWhen
        let mut cnf = enc.cnf();
        let Some(lit) = tseitin(&aw, &enc.var_of, &mut cnf) else { continue };
        cnf.add(vec![lit]); // assert appliesWhen true
        if !crate::solver::is_sat(&cnf, &[]) {
            let by_retirement = unretired_cnf.as_ref().and_then(|base| {
                let mut c = base.clone();
                let l = tseitin(&aw, &enc.var_of, &mut c)?;
                c.add(vec![l]);
                Some(crate::solver::is_sat(&c, &[]))
            }) == Some(true);
            if !by_retirement {
                rep.findings.push(warn("W021", &e.file_path, format!(
                    "element '{}' is dead — its appliesWhen is unsatisfiable under the feature model (active in no valid configuration)",
                    disp(e))));
            } else if e.frontmatter.status.as_deref() != Some("draft") && !is(e, ElementType::FeatureDef) {
                let mut names: Vec<String> = aw.operands().into_iter().filter(|o| enc.retired.contains(o)).collect();
                names.sort();
                names.dedup();
                let names = if names.is_empty() { "a feature it depends on".to_string() } else { names.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ") };
                rep.findings.push(warn("W241", &e.file_path, format!(
                    "element '{}' is in no product because of the retirement of {} — remove the element or change its appliesWhen",
                    disp(e), names)));
            }
        }
    }

    // ── W253: an alternative group with two active entries, or none, in some valid product ──
    // (GH #601, REQ-TRS-VARVAL-003 #deep). Only groups with a gated entry; a plain duplicate is W252.
    for e in elements.iter().filter(|e| crate::variant_values::has_groups(&e.frontmatter)) {
        let owner = elem_aw(e);
        for g in crate::variant_values::groups(&e.frontmatter).into_iter().filter(|g| g.gated()) {
            let Ok(exprs) = g.members.iter().map(|m| crate::variant_values::gates_expr(&m.gates, &feat_alias)).collect::<Result<Vec<_>, _>>() else {
                continue; // a malformed gate is E209
            };
            // A fresh encoding with the owner asserted; `None` when an operand is no feature (E209).
            let base = || -> Option<Cnf> {
                let mut cnf = enc.cnf();
                if let Some(o) = &owner {
                    let l = tseitin(o, &enc.var_of, &mut cnf)?;
                    cnf.add(vec![l]);
                }
                Some(cnf)
            };
            let witness = |cnf: &Cnf| crate::solver::solve_model(cnf).map(|m| witness_str(&enc.names, enc.names.len(), &m)).unwrap_or_default();
            let label = |i: usize| crate::variant_values::member_label(&g, &g.members[i]);
            // two entries active together
            'pairs: for i in 0..exprs.len() {
                for j in i + 1..exprs.len() {
                    if exprs[i].is_none() && exprs[j].is_none() {
                        continue; // two ungated entries: always together, a duplicate
                    }
                    let Some(mut cnf) = base() else { break 'pairs };
                    let mut ok = true;
                    for x in [&exprs[i], &exprs[j]].into_iter().flatten() {
                        match tseitin(x, &enc.var_of, &mut cnf) {
                            Some(l) => cnf.add(vec![l]),
                            None => ok = false,
                        }
                    }
                    if ok && crate::solver::is_sat(&cnf, &[]) {
                        rep.findings.push(warn("W253", &e.file_path, format!(
                            "'{}': two `features:` entries named `{}` can be active in the same valid product — {} and {}. Witness: {}",
                            e.qualified_name, g.path(), label(i), label(j), witness(&cnf))));
                        break 'pairs;
                    }
                }
            }
            // no entry active while the element is
            if exprs.iter().all(Option::is_some) {
                if let Some(mut cnf) = base() {
                    let mut ok = true;
                    for x in exprs.iter().flatten() {
                        match tseitin(x, &enc.var_of, &mut cnf) {
                            Some(l) => cnf.add(vec![Lit { var: l.var, neg: !l.neg }]),
                            None => ok = false,
                        }
                    }
                    if ok && crate::solver::is_sat(&cnf, &[]) {
                        rep.findings.push(warn("W253", &e.file_path, format!(
                            "'{}': in a valid product the element is active and none of its `features:` entries named `{}` is ({}). Witness: {}",
                            e.qualified_name, g.path(), (0..exprs.len()).map(label).collect::<Vec<_>>().join(", "), witness(&cnf))));
                    }
                }
            }
        }
    }

    // ── E227/W020: global appliesWhen-implication along reference edges ──
    let resolver = crate::resolver::Resolver::new(elements);
    let base_vars = enc.names.len();
    for x in elements {
        let aw_x = elem_aw(x); // None ⇒ always active (true)
        for (kind, target) in crate::projection::outbound_refs(x) {
            // An Allocation inherits the gate of its endpoints (GH #234): it is inactive wherever an
            // endpoint is, so its endpoint references cannot escape.
            if is(x, ElementType::Allocation) && kind == crate::projection::RefKind::Structural {
                continue;
            }
            let Some(y) = resolver.resolve_ref(elements, &target) else { continue };
            let Some(aw_y) = elem_aw(y) else { continue }; // Y always active ⇒ implication holds
            let mut cnf = enc.cnf();
            if let Some(ax) = &aw_x {
                let Some(lx) = tseitin(ax, &enc.var_of, &mut cnf) else { continue };
                cnf.add(vec![lx]); // aw(X) true
            }
            let Some(ly) = tseitin(&aw_y, &enc.var_of, &mut cnf) else { continue };
            cnf.add(vec![Lit { var: ly.var, neg: !ly.neg }]); // ¬aw(Y)
            if crate::solver::is_sat(&cnf, &[]) {
                let witness = crate::solver::solve_model(&cnf)
                    .map(|m| witness_str(&enc.names, base_vars, &m))
                    .unwrap_or_default();
                match kind {
                    crate::projection::RefKind::Structural => rep.findings.push(err("E227", &x.file_path, format!(
                        "structural reference '{}' → '{}' can escape: a valid configuration activates the source without the target. Witness: {}",
                        disp(x), target, witness))),
                    crate::projection::RefKind::Traceability => rep.findings.push(warn("W020", &x.file_path, format!(
                        "traceability reference '{}' → '{}' can escape: a valid configuration activates the source without the target. Witness: {}",
                        disp(x), target, witness))),
                }
            }
        }
    }

    // ── W022: aggregate coverage (active in ≥1 configuration, covered in none) ──
    let configs: Vec<&RawElement> =
        elements.iter().filter(|e| is(e, ElementType::Configuration)).collect();
    if !configs.is_empty() {
        let is_draft = |e: &RawElement| e.frontmatter.status.as_deref() == Some("draft");
        let reqs: Vec<(&RawElement, Option<FeatureExpr>, Vec<String>)> = elements
            .iter()
            .filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::Requirement)) && !is_draft(e))
            .map(|e| {
                let mut keys = vec![e.qualified_name.clone()];
                if let Some(id) = &e.frontmatter.id {
                    keys.push(id.clone());
                }
                (e, elem_aw(e), keys)
            })
            .collect();
        let tcs: Vec<(Option<FeatureExpr>, Vec<String>)> = elements
            .iter()
            .filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::TestCase)) && !is_draft(e))
            .map(|e| (elem_aw(e), e.frontmatter.verifies.clone().unwrap_or_default()))
            .collect();
        for (re, rexpr, rkeys) in &reqs {
            let mut active_somewhere = false;
            let mut covered_somewhere = false;
            for cfg in &configs {
                let sel = sel_of(cfg);
                let selected = |q: &str| sel.get(q).copied().unwrap_or(false);
                let active = rexpr.as_ref().is_none_or(|e| e.eval(&selected));
                if !active {
                    continue;
                }
                active_somewhere = true;
                let covered = tcs.iter().any(|(texpr, ver)| {
                    let runs = texpr.as_ref().is_none_or(|e| e.eval(&selected));
                    runs && ver.iter().any(|v| rkeys.iter().any(|k| k == v))
                });
                if covered {
                    covered_somewhere = true;
                    break;
                }
            }
            if active_somewhere && !covered_somewhere {
                rep.findings.push(warn("W022", &re.file_path, format!(
                    "requirement '{}' is active in some configuration but covered in none",
                    disp(re))));
            }
        }
    }

    rep.dead.sort();
    rep.core.sort();
    rep.false_optional.sort();
    rep.invalid_configs.sort();
    rep
}

/// Display id for an element (stable id, else qualified name).
fn disp(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// Tseitin-encode a feature expression into a literal over the feature var space,
/// allocating fresh variables and adding defining clauses. `None` if an operand
/// is not a known feature variable.
fn tseitin(expr: &FeatureExpr, var_of: &HashMap<String, usize>, cnf: &mut Cnf) -> Option<Lit> {
    use FeatureExpr::*;
    let nl = |l: Lit| Lit { var: l.var, neg: !l.neg };
    match expr {
        Feat(q) => var_of.get(q).map(|&v| Lit::pos(v)),
        Not(e) => tseitin(e, var_of, cnf).map(nl),
        And(a, b) => {
            let la = tseitin(a, var_of, cnf)?;
            let lb = tseitin(b, var_of, cnf)?;
            let c = cnf.num_vars;
            cnf.num_vars += 1;
            let lc = Lit::pos(c);
            cnf.add(vec![nl(lc), la]);
            cnf.add(vec![nl(lc), lb]);
            cnf.add(vec![lc, nl(la), nl(lb)]);
            Some(lc)
        }
        Or(a, b) => {
            let la = tseitin(a, var_of, cnf)?;
            let lb = tseitin(b, var_of, cnf)?;
            let c = cnf.num_vars;
            cnf.num_vars += 1;
            let lc = Lit::pos(c);
            cnf.add(vec![nl(la), lc]);
            cnf.add(vec![nl(lb), lc]);
            cnf.add(vec![nl(lc), la, lb]);
            Some(lc)
        }
    }
}

/// Human-readable witness: the features selected (true) in a model, over the
/// feature variables only (indices `0..base`).
fn witness_str(names: &[String], base: usize, model: &[bool]) -> String {
    let on: Vec<&str> = (0..base.min(model.len()))
        .filter(|&i| model[i])
        .map(|i| names[i].as_str())
        .collect();
    if on.is_empty() {
        "(no features selected)".to_string()
    } else {
        on.join(", ")
    }
}

// ── Assisted configuration (REQ-TRS-FMA-008) ────────────────────────────────

pub enum ConfigureOutcome {
    /// No feature model present (dormant).
    Dormant,
    /// The named configuration was not found.
    NotFound,
    Report {
        satisfiable: bool,
        forced_true: Vec<String>,
        forced_false: Vec<String>,
        free: Vec<String>,
        explanation: Option<String>,
    },
}

/// Assisted configuration of a `Configuration` (`REQ-TRS-FMA-008`, `REQ-TRS-CFGVAL-010`): whether
/// its effective selection is a valid product, and which of its open features are forced or free.
///
/// Every feature of the closed effective selection (`ADR-SYS-CFGVAL-002`) is fixed, and every other
/// feature is deselected unless it is in the open set `validate` uses (`REQ-TRS-CFGVAL-004`: what a
/// `draft` Configuration does not name, what a staged one leaves to a later stage), so for a
/// complete Configuration `satisfiable` means valid. An abstract feature is completed, as for
/// `E225`. Forced and free features are reported over the open set only. A Configuration that
/// selects nothing (`W016`) is read as [`configure_open`] reads it.
pub fn configure(elements: &[RawElement], conf: &str) -> ConfigureOutcome {
    configure_with(elements, conf, false)
}

/// As [`configure`], but read as a partial assignment: the features the Configuration (or an
/// ancestor) names are fixed, and every other feature is open (`configure --open`).
pub fn configure_open(elements: &[RawElement], conf: &str) -> ConfigureOutcome {
    configure_with(elements, conf, true)
}

fn configure_with(elements: &[RawElement], conf: &str, open_world: bool) -> ConfigureOutcome {
    let fdefs: Vec<&RawElement> =
        elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() {
        return ConfigureOutcome::Dormant;
    }
    let idx = elements.iter().position(|e| {
        is(e, ElementType::Configuration)
            && (e.frontmatter.id.as_deref() == Some(conf) || e.qualified_name == conf)
    });
    let Some(idx) = idx else {
        return ConfigureOutcome::NotFound;
    };
    let cfg = &elements[idx];

    let enc = build_encoding(&fdefs);
    let feat_alias = crate::variability::feature_id_to_qname(elements);
    let mut assumptions: Vec<Lit> = Vec::new();
    let mut fixed: HashSet<usize> = HashSet::new();
    let open_world = open_world || cfg.frontmatter.feature_selections().is_empty();
    if open_world {
        for (feat, val) in crate::variability::canon_selection(&cfg.frontmatter.explicit_feature_selections(), &feat_alias) {
            if let Some(&v) = enc.var_of.get(&feat) {
                assumptions.push(if val { Lit::pos(v) } else { Lit::neg(v) });
                fixed.insert(v);
            }
        }
    } else {
        let ctx = crate::staging::StageContext::new(elements);
        let sel = ctx.closed_selection(idx);
        let fnames: Vec<&str> = enc.names.iter().map(String::as_str).collect();
        let open = open_set(elements, &ctx, idx, &sel, &fnames);
        for (v, name) in enc.names.iter().enumerate() {
            if open.contains(name) {
                continue;
            }
            fixed.insert(v);
            if enc.is_abstract.contains(name) {
                continue; // completed by the solver, as for E225
            }
            assumptions.push(if sel.get(name).copied().unwrap_or(false) { Lit::pos(v) } else { Lit::neg(v) });
        }
    }

    let mut sat = crate::solver::Solver::from_cnf(&enc.cnf());
    if !sat.is_sat(&assumptions) {
        let core = enc.unsat_core(&assumptions);
        return ConfigureOutcome::Report {
            satisfiable: false,
            forced_true: Vec::new(),
            forced_false: Vec::new(),
            free: Vec::new(),
            explanation: Some(enc.core_labels(&core)),
        };
    }

    let (mut forced_true, mut forced_false, mut free) = (Vec::new(), Vec::new(), Vec::new());
    for (i, name) in enc.names.iter().enumerate() {
        if fixed.contains(&i) {
            continue; // already chosen, not open
        }
        let mut a = assumptions.clone();
        a.push(Lit::neg(i));
        if !sat.is_sat(&a) {
            forced_true.push(name.clone());
            continue;
        }
        let mut a = assumptions.clone();
        a.push(Lit::pos(i));
        if !sat.is_sat(&a) {
            forced_false.push(name.clone());
        } else {
            free.push(name.clone());
        }
    }
    forced_true.sort();
    forced_false.sort();
    free.sort();
    ConfigureOutcome::Report {
        satisfiable: true,
        forced_true,
        forced_false,
        free,
        explanation: None,
    }
}

/// A solver that remembers the models it has found, so a question some earlier
/// model already answers ("can this feature be on while its parent is?") costs a
/// scan instead of a solve. Each satisfying answer witnesses every feature at
/// once, so a model of thousands of features needs a handful of solves rather
/// than two per feature (`REQ-TRS-FMED-007`).
struct Probe {
    sat: crate::solver::Solver,
    models: Vec<Vec<bool>>,
}

impl Probe {
    const KEEP: usize = 256;

    fn new(cnf: &Cnf) -> Probe {
        Probe { sat: crate::solver::Solver::from_cnf(cnf), models: Vec::new() }
    }

    fn witnessed(&self, assumptions: &[Lit]) -> bool {
        self.models.iter().any(|m| assumptions.iter().all(|l| m[l.var] != l.neg))
    }

    /// Satisfiable under `assumptions`?
    fn sat(&mut self, assumptions: &[Lit]) -> bool {
        if self.witnessed(assumptions) {
            return true;
        }
        match self.sat.solve(assumptions) {
            Some(m) => {
                if self.models.len() >= Probe::KEEP {
                    self.models.remove(0);
                }
                self.models.push(m);
                true
            }
            None => false,
        }
    }
}

// ── Interactive configuration (REQ-TRS-FMED-003) ─────────────────────────────

/// The package the feature definitions live in, for a new `Configuration`'s
/// `featureModel:`: the longest qualified-name prefix shared by every root feature.
fn feature_model_package(enc: &Encoding) -> String {
    let roots: Vec<&String> = enc.names.iter().filter(|n| enc.parent.get(*n).cloned().flatten().is_none()).collect();
    let Some(first) = roots.first() else { return String::new() };
    let mut prefix: Vec<&str> = first.split("::").collect();
    prefix.pop();
    for r in &roots[1..] {
        let segs: Vec<&str> = r.split("::").collect();
        let common = prefix.iter().zip(segs.iter()).take_while(|(a, b)| a == b).count();
        prefix.truncate(common);
    }
    prefix.join("::")
}

/// Count the valid products consistent with `assumptions`, enumerating up to
/// `cap` or until `budget` runs out. Returns the count and whether it is only a
/// lower bound.
fn count_products(enc: &Encoding, assumptions: &[Lit], cap: usize, budget: std::time::Duration) -> (usize, bool) {
    let mut cnf = enc.cnf();
    for a in assumptions {
        cnf.add(vec![*a]);
    }
    let mut sat = crate::solver::Solver::from_cnf(&cnf);
    let concrete = enc.concrete_vars();
    let start = std::time::Instant::now();
    let mut n = 0usize;
    // Products differ in their concrete features: abstract ones do not multiply them.
    while sat.next_model_projected(&concrete).is_some() {
        n += 1;
        if n >= cap || start.elapsed() > budget {
            return (n, true);
        }
    }
    (n, false)
}

/// Propagate a partial selection through the feature model (`REQ-TRS-FMED-003`).
///
/// `selection` maps a feature (qualified name or `FEAT-*` id) to the user's
/// choice. The result gives every feature one of `selected`/`deselected` (the
/// user's choices), `forcedOn`/`forcedOff` (implied by them and the model) or
/// `free`; whether the selection can still be completed; for one that cannot,
/// the smallest set of the user's choices that clash and the constraints they
/// clash with; the number of valid products that remain; and, when satisfiable,
/// one complete product (`completion`) consistent with the choices, which is what
/// "save as a Configuration" writes.
pub fn configure_selection(elements: &[RawElement], selection: &std::collections::BTreeMap<String, bool>) -> serde_json::Value {
    use serde_json::json;
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() {
        return json!({ "hasFeatureModel": false, "satisfiable": true, "features": {}, "conflict": null, "products": null, "completion": {}, "unknown": [], "skipped": null, "featureModel": "" });
    }
    if fdefs.len() > MAX_DEEP_FEATURES {
        return json!({ "hasFeatureModel": true, "satisfiable": true, "features": {}, "conflict": null, "products": null, "completion": {}, "unknown": [], "featureModel": "",
            "skipped": format!("configuration skipped: {} features exceeds the limit of {}", fdefs.len(), MAX_DEEP_FEATURES) });
    }
    let enc = build_encoding(&fdefs);
    let alias = crate::variability::feature_id_to_qname(elements);
    let mut chosen: Vec<(usize, bool)> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for (k, v) in selection {
        let q = crate::variability::canon_feature_ref(k, &alias);
        match enc.var_of.get(&q) {
            Some(&i) => chosen.push((i, *v)),
            None => unknown.push(k.clone()),
        }
    }
    chosen.sort();
    chosen.dedup();
    let lit = |(i, v): (usize, bool)| if v { Lit::pos(i) } else { Lit::neg(i) };
    let assumptions: Vec<Lit> = chosen.iter().map(|c| lit(*c)).collect();
    let mut sat = Probe::new(&enc.cnf());
    let package = feature_model_package(&enc);

    if !sat.sat(&assumptions) {
        // The smallest clashing subset of the user's choices, then the constraints they clash with.
        let mut keep = chosen.clone();
        let mut i = 0;
        while i < keep.len() {
            let trial: Vec<Lit> = keep.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| lit(*c)).collect();
            if !sat.sat(&trial) {
                keep.remove(i);
            } else {
                i += 1;
            }
        }
        let keep_lits: Vec<Lit> = keep.iter().map(|c| lit(*c)).collect();
        let core = enc.unsat_core(&keep_lits);
        let mut labels: Vec<String> = core.iter().map(|&c| enc.cons[c].label.clone()).collect();
        labels.sort();
        labels.dedup();
        let choices: Vec<serde_json::Value> = keep.iter().map(|(i, v)| json!({ "feature": enc.names[*i], "selected": v })).collect();
        let mut features = serde_json::Map::new();
        for (i, v) in &chosen {
            features.insert(enc.names[*i].clone(), json!({ "state": if *v { "selected" } else { "deselected" } }));
        }
        return json!({
            "hasFeatureModel": true, "satisfiable": false, "features": features,
            "conflict": { "choices": choices, "constraints": labels }, "products": { "count": 0, "capped": false },
            "completion": {}, "unknown": unknown, "skipped": null, "featureModel": package,
        });
    }

    let fixed: HashMap<usize, bool> = chosen.iter().cloned().collect();
    let mut features = serde_json::Map::new();
    for (i, name) in enc.names.iter().enumerate() {
        let state = match fixed.get(&i) {
            Some(true) => "selected",
            Some(false) => "deselected",
            None => {
                let mut a = assumptions.clone();
                a.push(Lit::neg(i));
                if !sat.sat(&a) {
                    "forcedOn"
                } else {
                    let mut a = assumptions.clone();
                    a.push(Lit::pos(i));
                    if !sat.sat(&a) { "forcedOff" } else { "free" }
                }
            }
        };
        features.insert(name.clone(), json!({ "state": state }));
    }
    let completion = {
        let mut cnf = enc.cnf();
        for a in &assumptions {
            cnf.add(vec![*a]);
        }
        let bits = crate::solver::solve_model(&cnf).unwrap_or_default();
        let mut m = serde_json::Map::new();
        for (i, n) in enc.names.iter().enumerate() {
            m.insert(n.clone(), json!(bits.get(i).copied().unwrap_or(false)));
        }
        m
    };
    // A large model gets a short budget: the count is a nicety, the propagation above is the answer.
    let budget = std::time::Duration::from_millis(if enc.names.len() > 300 { 120 } else { 400 });
    let (count, capped) = count_products(&enc, &assumptions, 10_000, budget);
    json!({
        "hasFeatureModel": true, "satisfiable": true, "features": features, "conflict": null,
        "products": { "count": count, "capped": capped }, "completion": completion,
        "unknown": unknown, "skipped": null, "featureModel": package,
    })
}

/// Why a feature is in the state a partial selection leaves it in, and what would have to change to select it
/// (`REQ-TRS-EXPLAIN-001`, GH #417). The causes are the user's own choices and the model's constraints, each
/// named by feature and file so a front end can link to it. Agrees with `feature-check --deep`: a constraint set
/// here is a minimal core of the same encoding that reports a void model's conflicts.
pub fn explain_feature(elements: &[RawElement], selection: &std::collections::BTreeMap<String, bool>, feature: &str) -> serde_json::Value {
    use serde_json::json;
    let fdefs: Vec<&RawElement> = elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() || fdefs.len() > MAX_DEEP_FEATURES {
        return json!({ "found": false, "hasFeatureModel": !fdefs.is_empty(), "feature": feature, "state": null, "because": null, "toSelect": null,
            "skipped": if fdefs.is_empty() { serde_json::Value::Null } else { json!(format!("explanation skipped: {} features exceeds the limit of {}", fdefs.len(), MAX_DEEP_FEATURES)) } });
    }
    let enc = build_encoding(&fdefs);
    let alias = crate::variability::feature_id_to_qname(elements);
    let target = crate::variability::canon_feature_ref(feature, &alias);
    let Some(&t) = enc.var_of.get(&target) else {
        return json!({ "found": false, "hasFeatureModel": true, "feature": feature, "state": null, "because": null, "toSelect": null, "skipped": null });
    };
    let mut chosen: Vec<(usize, bool)> = selection
        .iter()
        .filter_map(|(k, v)| enc.var_of.get(&crate::variability::canon_feature_ref(k, &alias)).map(|i| (*i, *v)))
        .collect();
    chosen.sort();
    chosen.dedup();
    let lit = |(i, v): (usize, bool)| if v { Lit::pos(i) } else { Lit::neg(i) };
    let mut sat = Probe::new(&enc.cnf());
    // The smallest subset of `from` that, with `extra`, cannot be satisfied (deletion-based, so minimal).
    let shrink = |sat: &mut Probe, from: &[(usize, bool)], extra: &[Lit]| -> Vec<(usize, bool)> {
        let mut keep = from.to_vec();
        let mut i = 0;
        while i < keep.len() {
            let trial: Vec<Lit> = keep.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| lit(*c)).chain(extra.iter().copied()).collect();
            if !sat.sat(&trial) {
                keep.remove(i);
            } else {
                i += 1;
            }
        }
        keep
    };
    let choice_json = |c: &(usize, bool)| json!({ "feature": enc.names[c.0], "selected": c.1, "file": enc.files.get(&enc.names[c.0]) });
    let constraints_json = |lits: &[Lit]| -> Vec<serde_json::Value> {
        let core = enc.unsat_core(lits);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for c in core {
            let con = &enc.cons[c];
            if !seen.insert(con.label.clone()) {
                continue;
            }
            let mut feats: Vec<String> = con.clauses.iter().flatten().filter(|l| l.var < enc.names.len()).map(|l| enc.names[l.var].clone()).collect();
            feats.sort();
            feats.dedup();
            out.push(json!({ "kind": con.kind.name(), "label": con.label, "owner": con.owner, "features": feats, "file": enc.files.get(&con.owner) }));
        }
        out.sort_by(|a, b| a["label"].as_str().cmp(&b["label"].as_str()));
        out
    };
    let all: Vec<Lit> = chosen.iter().map(|c| lit(*c)).collect();
    let own: Option<bool> = chosen.iter().find(|(i, _)| *i == t).map(|(_, v)| *v);
    let base = json!({ "found": true, "hasFeatureModel": true, "feature": enc.names[t], "file": enc.files.get(&enc.names[t]), "skipped": null });
    let mut out = base.as_object().unwrap().clone();

    // The choices clash among themselves: nothing about this feature can be said until that is resolved.
    if !sat.sat(&all) {
        let k = shrink(&mut sat, &chosen, &[]);
        let kl: Vec<Lit> = k.iter().map(|c| lit(*c)).collect();
        out.insert("state".into(), json!("conflict"));
        out.insert("because".into(), json!({ "choices": k.iter().map(&choice_json).collect::<Vec<_>>(), "constraints": constraints_json(&kl) }));
        out.insert("toSelect".into(), json!(null));
        return serde_json::Value::Object(out);
    }

    // Why it is in the state it is in.
    let others: Vec<(usize, bool)> = chosen.iter().filter(|(i, _)| *i != t).cloned().collect();
    let other_lits: Vec<Lit> = others.iter().map(|c| lit(*c)).collect();
    let can_on = {
        let mut a = all.clone();
        if own.is_none() {
            a.push(Lit::pos(t));
        }
        sat.sat(&a)
    };
    let can_off = {
        let mut a = all.clone();
        if own.is_none() {
            a.push(Lit::neg(t));
        }
        sat.sat(&a)
    };
    let state = match own {
        Some(true) => "selected",
        Some(false) => "deselected",
        None if !can_off => "forcedOn",
        None if !can_on => "forcedOff",
        None => "free",
    };
    let because = match state {
        "forcedOn" | "forcedOff" => {
            let against = if state == "forcedOn" { Lit::neg(t) } else { Lit::pos(t) };
            let k = shrink(&mut sat, &chosen, &[against]);
            let mut lits: Vec<Lit> = k.iter().map(|c| lit(*c)).collect();
            lits.push(against);
            json!({ "choices": k.iter().map(&choice_json).collect::<Vec<_>>(), "constraints": constraints_json(&lits) })
        }
        _ => json!(null),
    };

    // What would have to change to select it.
    let to_select = if state == "selected" {
        json!({ "needed": false })
    } else if sat.sat(&[other_lits.clone(), vec![Lit::pos(t)]].concat()) {
        // Possible once the user's own deselection is dropped (or nothing blocks it).
        json!({ "needed": true, "options": if own == Some(false) { vec![json!({ "drop": choice_json(&(t, false)), "note": "the feature is deselected by this choice alone" })] } else { vec![] } })
    } else {
        let k = shrink(&mut sat, &others, &[Lit::pos(t)]);
        if k.is_empty() {
            // Blocked by the model alone: it cannot be selected in any product.
            let constraints = constraints_json(&[Lit::pos(t)]);
            json!({ "needed": true, "options": [], "modelLevel": true, "constraints": constraints })
        } else {
            // K is minimal, so dropping any one of its choices makes the feature selectable.
            let options: Vec<_> = k.iter().map(|c| json!({ "drop": choice_json(c) })).collect();
            json!({ "needed": true, "options": options, "modelLevel": false })
        }
    };
    out.insert("state".into(), json!(state));
    out.insert("because".into(), because);
    out.insert("toSelect".into(), to_select);
    serde_json::Value::Object(out)
}

/// What a feature affects (`REQ-TRS-FMED-005`): the elements whose `appliesWhen:`
/// names it (their own, grouped by type; and those conditioned only through a
/// package that names it, counted per package), the configurations that select
/// or deselect it, the features that require or exclude it and that it requires
/// or excludes, and how much of the tree hangs below it. `found` is false when
/// `feature` names no feature.
pub fn impact_json(elements: &[RawElement], feature: &str) -> serde_json::Value {
    use serde_json::json;
    let tree = crate::feature_tree::feature_tree(elements);
    let alias = crate::variability::feature_id_to_qname(elements);
    let q = crate::variability::canon_feature_ref(feature, &alias).replace('/', "::");
    let Some(f) = tree.iter().find(|f| f.qname == q) else {
        return json!({ "found": false, "feature": feature });
    };
    let who = |e: &RawElement| json!({
        "qname": e.qualified_name,
        "id": e.frontmatter.id,
        "name": e.frontmatter.name.clone().unwrap_or_else(|| e.qualified_name.rsplit("::").next().unwrap_or("").to_string()),
    });

    let pkg = crate::variability::package_conditions(elements);
    let mut direct: std::collections::BTreeMap<String, Vec<serde_json::Value>> = std::collections::BTreeMap::new();
    let mut via: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for e in elements {
        if matches!(e.frontmatter.element_type, Some(ElementType::FeatureDef) | Some(ElementType::Configuration)) {
            continue;
        }
        let Some((value, source)) = crate::variability::effective_applies_when(e, &pkg) else { continue };
        let Ok(Some(expr)) = crate::variability::applies_when_expr(&value) else { continue };
        let names_it = expr.operands().iter().any(|o| crate::variability::canon_feature_ref(o, &alias) == q);
        if !names_it {
            continue;
        }
        match source {
            None => direct.entry(e.frontmatter.element_type.as_ref().map(|t| t.name().to_string()).unwrap_or_else(|| "Unknown".to_string())).or_default().push(who(e)),
            Some(p) => *via.entry(p).or_default() += 1,
        }
    }
    const SHOWN: usize = 50;
    let by_type: Vec<serde_json::Value> = direct
        .into_iter()
        .map(|(t, mut els)| {
            els.sort_by(|a, b| a["qname"].as_str().cmp(&b["qname"].as_str()));
            let count = els.len();
            els.truncate(SHOWN);
            json!({ "type": t, "count": count, "elements": els })
        })
        .collect();
    let direct_total: usize = by_type.iter().map(|t| t["count"].as_u64().unwrap_or(0) as usize).sum();
    let inherited: Vec<serde_json::Value> = via.iter().map(|(p, n)| json!({ "package": p, "elements": n })).collect();

    let sel = |c: &RawElement| crate::variability::canon_selection(&c.frontmatter.feature_selections(), &alias);
    let mut selected_by = Vec::new();
    let mut deselected_by = Vec::new();
    for c in elements.iter().filter(|e| is(e, ElementType::Configuration)) {
        match sel(c).get(&q) {
            Some(true) => selected_by.push(who(c)),
            Some(false) => deselected_by.push(who(c)),
            None => {}
        }
    }
    // Every configuration binding of one of this feature's parameters.
    let mut bindings: Vec<serde_json::Value> = Vec::new();
    for c in elements.iter().filter(|e| is(e, ElementType::Configuration)) {
        let Some(b) = c.frontmatter.parameter_bindings.as_ref().and_then(|v| v.as_mapping()) else { continue };
        for (k, v) in b {
            let Some((fq, param)) = k.as_str().and_then(|s| s.split_once('.')) else { continue };
            if crate::variability::canon_feature_ref(fq, &alias) == q {
                bindings.push(json!({ "configuration": who(c), "parameter": param, "value": v }));
            }
        }
    }
    let name_of = |qn: &String| tree.iter().find(|x| &x.qname == qn).map(|x| json!({ "qname": x.qname, "id": x.id, "name": x.name })).unwrap_or_else(|| json!({ "qname": qn }));
    let required_by: Vec<serde_json::Value> = tree.iter().filter(|x| x.requires.contains(&q)).map(|x| name_of(&x.qname)).collect();
    let excluded_by: Vec<serde_json::Value> = tree.iter().filter(|x| x.excludes.contains(&q)).map(|x| name_of(&x.qname)).collect();
    fn below(tree: &[crate::feature_tree::FeatureNode], q: &str) -> usize {
        tree.iter().filter(|x| x.parent.as_deref() == Some(q)).map(|x| 1 + below(tree, &x.qname)).sum()
    }
    json!({
        "found": true,
        "feature": { "qname": f.qname, "id": f.id, "name": f.name },
        "gates": { "direct": direct_total, "byType": by_type, "inheritedThroughPackages": inherited },
        "bindings": bindings,
        "selectedBy": selected_by,
        "deselectedBy": deselected_by,
        "requires": f.requires.iter().map(name_of).collect::<Vec<_>>(),
        "requiredBy": required_by,
        "excludes": f.excludes.iter().map(name_of).collect::<Vec<_>>(),
        "excludedBy": excluded_by,
        "children": f.children.len(),
        "descendants": below(&tree, &f.qname),
    })
}

/// Every stored `Configuration` with its selection in canonical (qualified-name)
/// form, for the configurator's "load" list.
pub fn configurations_json(elements: &[RawElement]) -> serde_json::Value {
    let alias = crate::variability::feature_id_to_qname(elements);
    let ctx = crate::staging::StageContext::new(elements);
    let mut out: Vec<serde_json::Value> = elements
        .iter()
        .enumerate()
        .filter(|(_, e)| is(e, ElementType::Configuration))
        .map(|(i, c)| {
            // The explicit entries: what the feature tree implies (ADR-SYS-CFGVAL-002) is not a choice
            // either, and the configurator shows it as forced.
            let mut sel = crate::variability::canon_selection(&c.frontmatter.explicit_feature_selections(), &alias);
            // Abstract features' values are derived, not choices: leave them out of what is loaded as choices.
            if let Some(inh) = &c.frontmatter.inherited {
                for d in &inh.derived {
                    sel.remove(d);
                }
            }
            serde_json::json!({
                "id": c.frontmatter.id,
                "qname": c.qualified_name,
                "name": c.frontmatter.name.clone().unwrap_or_else(|| c.qualified_name.clone()),
                "status": c.frontmatter.status,
                "selection": sel,
                // Where each entry comes from — own, inherited from an ancestor, or an override of an
                // ancestor's value (GH #626, `REQ-TRS-CFGVAL-017`) — as `configure --json` reports it.
                "derivedFrom": ctx.base(i).map(|b| crate::staging::label(&elements[b])),
                "provenance": crate::provenance::to_json(&crate::provenance::provenance(elements, i)),
            })
        })
        .collect();
    out.sort_by(|a, b| a["qname"].as_str().cmp(&b["qname"].as_str()));
    serde_json::Value::Array(out)
}

// ── Variant-space count / enumeration (REQ-TRS-FMA-009) ──────────────────────

pub enum EnumOutcome {
    Dormant,
    Skipped(String),
    /// Valid configurations (each a sorted list of selected feature qnames) and
    /// whether enumeration was truncated at the cap.
    Variants { configs: Vec<Vec<String>>, truncated: bool },
}

/// Default enumeration cap.
pub const MAX_ENUM: usize = 100_000;

pub fn enumerate_variants(elements: &[RawElement], cap: usize) -> EnumOutcome {
    let fdefs: Vec<&RawElement> =
        elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() {
        return EnumOutcome::Dormant;
    }
    if fdefs.len() > MAX_DEEP_FEATURES {
        return EnumOutcome::Skipped(format!(
            "variant analysis skipped: {} features exceeds the limit of {}",
            fdefs.len(),
            MAX_DEEP_FEATURES
        ));
    }
    let enc = build_encoding(&fdefs);
    let mut sat = crate::solver::Solver::from_cnf(&enc.cnf());
    let mut configs: Vec<Vec<String>> = Vec::new();
    let mut truncated = false;
    let concrete = enc.concrete_vars();
    while let Some(bits) = sat.next_model_projected(&concrete) {
        if configs.len() >= cap {
            truncated = true;
            break;
        }
        // A product is its concrete features; abstract ones are not part of what is built.
        let selected: Vec<String> = enc
            .names
            .iter()
            .enumerate()
            .filter(|(i, n)| bits[*i] && !enc.is_abstract.contains(*n))
            .map(|(_, n)| n.clone())
            .collect();
        configs.push(selected);
    }
    configs.sort();
    EnumOutcome::Variants { configs, truncated }
}

// ── Proof-carrying evidence (REQ-TRS-FMA-011, partial) ──────────────────────
// batsat 0.6.0 does not expose a solver-recorded DRAT refutation, so we emit the
// DIMACS CNF of each UNSAT formula (Φ for void, Φ∧F for a dead feature). That
// CNF is externally re-checkable as UNSAT by any solver; the DRAT *proof* itself
// is deferred pending a proof-recording solver.

fn dimacs(cnf: &Cnf) -> String {
    let mut s = format!("p cnf {} {}\n", cnf.num_vars, cnf.clauses.len());
    for cl in &cnf.clauses {
        for l in cl {
            let n = (l.var + 1) as i64;
            s.push_str(&format!("{} ", if l.neg { -n } else { n }));
        }
        s.push_str("0\n");
    }
    s
}

/// Write a DIMACS CNF for each UNSAT finding into `dir`; returns the filenames
/// written (empty when dormant, over the size guard, or the model is sound).
pub fn write_proofs(elements: &[RawElement], dir: &std::path::Path) -> std::io::Result<Vec<String>> {
    let fdefs: Vec<&RawElement> =
        elements.iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
    if fdefs.is_empty() || fdefs.len() > MAX_DEEP_FEATURES {
        return Ok(Vec::new());
    }
    crate::fsio::create_dir_all(dir)?;
    let enc = build_encoding(&fdefs);
    let cnf = enc.cnf();
    let mut sat = crate::solver::Solver::from_cnf(&cnf);
    let mut written = Vec::new();

    if !sat.is_sat(&[]) {
        crate::fsio::write(dir.join("void.cnf"), dimacs(&cnf))?;
        written.push("void.cnf".to_string());
        return Ok(written); // void dominates
    }
    for (i, name) in enc.names.iter().enumerate() {
        if enc.retired.contains(name) {
            continue; // in no product by decision (ADR-SYS-FEATLIFE-001), not a finding to prove
        }
        if !sat.is_sat(&[Lit::pos(i)]) {
            let mut c2 = cnf.clone();
            c2.add(vec![Lit::pos(i)]);
            let fname = format!("dead-{}.cnf", name.replace("::", "_"));
            crate::fsio::write(dir.join(&fname), dimacs(&c2))?;
            written.push(fname);
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::{eval_constraint_tri, Tri};

    fn tri(expr: &str, bound: &[(&str, f64)], open: &[(&str, (f64, f64))]) -> Option<Tri> {
        let resolve = |r: &str| -> Option<(f64, f64)> {
            bound.iter().find(|(n, _)| *n == r).map(|(_, v)| (*v, *v)).or_else(|| open.iter().find(|(n, _)| *n == r).map(|(_, i)| *i))
        };
        eval_constraint_tri(expr, &resolve)
    }

    #[test]
    fn partial_binding_is_violated_satisfied_or_undetermined() {
        let b_open = [("b", (0.0, 100.0))];
        // a = 12, b in 0..100: a + b is at least 12 > 10, whatever b becomes.
        assert_eq!(tri("a + b <= 10", &[("a", 12.0)], &b_open), Some(Tri::Violated));
        // a = 2: b can still make it hold or fail.
        assert_eq!(tri("a + b <= 10", &[("a", 2.0)], &b_open), Some(Tri::Undetermined));
        // a = 2, b in 0..5: always at most 7.
        assert_eq!(tri("a + b <= 10", &[("a", 2.0)], &[("b", (0.0, 5.0))]), Some(Tri::Satisfied));
        // Fully bound degenerates to ordinary evaluation.
        assert_eq!(tri("a + b <= 10", &[("a", 2.0), ("b", 3.0)], &[]), Some(Tri::Satisfied));
        assert_eq!(tri("a + b <= 10", &[("a", 9.0), ("b", 3.0)], &[]), Some(Tri::Violated));
    }

    #[test]
    fn every_comparison_and_arithmetic_operator_is_sound() {
        let r = [("x", (2.0, 4.0))];
        assert_eq!(tri("x > 4", &[], &r), Some(Tri::Violated));
        assert_eq!(tri("x >= 2", &[], &r), Some(Tri::Satisfied));
        assert_eq!(tri("x < 2", &[], &r), Some(Tri::Violated));
        assert_eq!(tri("x < 5", &[], &r), Some(Tri::Satisfied));
        assert_eq!(tri("x == 9", &[], &r), Some(Tri::Violated));
        assert_eq!(tri("x != 9", &[], &r), Some(Tri::Satisfied));
        assert_eq!(tri("x == 3", &[], &r), Some(Tri::Undetermined));
        assert_eq!(tri("2 * x - 1 >= 3", &[], &r), Some(Tri::Satisfied), "2x-1 in 3..7");
        assert_eq!(tri("x / 2 > 2", &[], &r), Some(Tri::Violated), "x/2 is at most 2, never above it");
        assert_eq!(tri("x / 2 > 1", &[], &r), Some(Tri::Undetermined), "x/2 in 1..2 straddles 1");
        assert_eq!(tri("-x < 0", &[], &r), Some(Tri::Satisfied));
        assert_eq!(tri("(x + 1) * 2 > 5", &[], &r), Some(Tri::Satisfied), "(x+1)*2 in 6..10");
    }

    #[test]
    fn unbounded_open_parameter_is_undetermined_not_violated() {
        let inf = [("p", (f64::NEG_INFINITY, f64::INFINITY))];
        assert_eq!(tri("p <= 10", &[], &inf), Some(Tri::Undetermined));
        assert_eq!(tri("p * 0 <= 10", &[], &inf), Some(Tri::Undetermined), "0 * inf must not become a false claim");
        assert_eq!(tri("1 / p > 0", &[], &[("p", (-1.0, 1.0))]), Some(Tri::Undetermined), "divisor may be zero");
        assert_eq!(tri("nonsense", &[], &[]), None);
        assert_eq!(tri("a + <= 3", &[("a", 1.0)], &[]), None);
    }
    use super::{eval_arith, eval_constraint, parse_range};

    // Resolver: A=4, B=2, C=1.5; anything else unresolved.
    fn r(q: &str) -> Option<f64> {
        match q {
            "F::T.A" => Some(4.0),
            "F::T.B" => Some(2.0),
            "F::T.C" => Some(1.5),
            _ => None,
        }
    }

    fn ec(expr: &str) -> Option<bool> {
        eval_constraint(expr, &r)
    }
    fn ea(expr: &str) -> Option<f64> {
        eval_arith(expr, &r)
    }

    #[test]
    fn range_inclusive_and_plain() {
        assert_eq!(parse_range("1..8"), Some((1.0, 8.0)));
        assert_eq!(parse_range("1..=8"), Some((1.0, 8.0)));
        assert_eq!(parse_range(" 1 ..= 8 "), Some((1.0, 8.0)));
        assert_eq!(parse_range("0.5..5.0"), Some((0.5, 5.0)));
        assert_eq!(parse_range("garbage"), None);
    }

    #[test]
    fn all_comparison_operators() {
        // A=4, B=2
        assert_eq!(ec("F::T.A >= 2"), Some(true));
        assert_eq!(ec("F::T.A >= 4"), Some(true));
        assert_eq!(ec("F::T.A >= 5"), Some(false));
        assert_eq!(ec("F::T.B <= 2"), Some(true));
        assert_eq!(ec("F::T.A <= 2"), Some(false));
        assert_eq!(ec("F::T.A > 4"), Some(false));
        assert_eq!(ec("F::T.A > 3"), Some(true));
        assert_eq!(ec("F::T.B < 3"), Some(true));
        assert_eq!(ec("F::T.B < 2"), Some(false));
        assert_eq!(ec("F::T.B == 2"), Some(true));
        assert_eq!(ec("F::T.A == 2"), Some(false));
        assert_eq!(ec("F::T.A != 2"), Some(true));
        assert_eq!(ec("F::T.B != 2"), Some(false));
    }

    #[test]
    fn ref_vs_ref_and_whitespace() {
        assert_eq!(ec("F::T.A >= F::T.B"), Some(true)); // 4 >= 2
        assert_eq!(ec("F::T.B>=F::T.A"), Some(false)); // 2 >= 4, no spaces
        assert_eq!(ec("  F::T.A  ==  F::T.A  "), Some(true));
    }

    #[test]
    fn arithmetic_precedence_and_parens() {
        assert_eq!(ea("2 + 3 * 4"), Some(14.0)); // * before +
        assert_eq!(ea("(2 + 3) * 4"), Some(20.0));
        assert_eq!(ea("F::T.A / 2.0 * 3.0"), Some(6.0)); // (4/2)*3
        assert_eq!(ea("F::T.A - F::T.B - 1"), Some(1.0)); // left-assoc: (4-2)-1
        assert_eq!(ea("-F::T.B + 5"), Some(3.0)); // unary minus
        assert_eq!(ea("(F::T.A + F::T.B) / 3"), Some(2.0));
    }

    #[test]
    fn constraint_with_arithmetic_rhs() {
        // budget A=4 >= (B/2)*3 = 3  → true ; >= (A/2)*3 = 6 → false
        assert_eq!(ec("F::T.A >= (F::T.B / 2.0) * 3.0"), Some(true));
        assert_eq!(ec("F::T.A >= (F::T.A / 2.0) * 3.0"), Some(false));
    }

    #[test]
    fn unresolved_and_malformed_yield_none() {
        assert_eq!(ec("F::T.A >= F::T.MISSING"), None); // unresolved ref
        assert_eq!(ec("F::T.MISSING > 0"), None);
        assert_eq!(ec("F::T.A"), None); // no comparison operator
        assert_eq!(ec("F::T.A >"), None); // empty rhs
        assert_eq!(ec("F::T.A > > 1"), None); // malformed
        assert_eq!(ea("F::T.A +"), None); // dangling operator
        assert_eq!(ea("(F::T.A"), None); // unbalanced paren
    }

    #[test]
    fn comparison_operator_chosen_at_depth_zero() {
        // The comparison split must ignore operators inside parentheses.
        // (A < 9) is arithmetic-nonsense but the top-level op is the second '>='.
        assert_eq!(ec("F::T.A >= 2"), Some(true));
        // two-char operator preferred over one-char prefix
        assert_eq!(ec("F::T.A <= 4"), Some(true));
    }
}

#[cfg(test)]
mod analysis_json_tests {
    use super::*;

    fn els(files: &[(&str, &str)]) -> Vec<RawElement> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!("syscribe-fa-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (p, c) in files {
            let path = dir.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, c).unwrap();
        }
        crate::walker::walk_model(&dir).unwrap()
    }

    const ROOT: &str = "---\ntype: FeatureDef\nid: FEAT-ROOT\nname: Root\nmandatory: true\n---\n";

    #[test]
    fn no_features_reports_no_model() {
        let e = els(&[("_index.md", "---\ntype: Package\nname: R\n---\n")]);
        let j = analysis_json(&e);
        assert_eq!(j["hasFeatureModel"], false);
    }

    #[test]
    fn dead_core_false_optional_and_normal_with_reasons() {
        // Root (mandatory) has A (mandatory, so core), B (optional), C (optional; Root requires C via B? no).
        // D excludes A, and A is core, so D is dead. E is optional but required by core A: false-optional.
        let e = els(&[
            ("_index.md", "---\ntype: Package\nname: R\n---\n"),
            ("F/_index.md", "---\ntype: Package\nname: F\n---\n"),
            ("F/Root.md", ROOT),
            ("F/Root/A.md", "---\ntype: FeatureDef\nid: FEAT-AAA\nname: A\nmandatory: true\nrequires: [FEAT-EEE]\n---\n"),
            ("F/Root/B.md", "---\ntype: FeatureDef\nid: FEAT-BBB\nname: B\n---\n"),
            ("F/Root/D.md", "---\ntype: FeatureDef\nid: FEAT-DDD\nname: D\nexcludes: [FEAT-AAA]\n---\n"),
            ("F/Root/E.md", "---\ntype: FeatureDef\nid: FEAT-EEE\nname: E\n---\n"),
        ]);
        let j = analysis_json(&e);
        assert_eq!(j["void"], false);
        let f = &j["features"];
        assert_eq!(f["F::Root"]["state"], "core");
        assert_eq!(f["F::Root::A"]["state"], "core");
        assert_eq!(f["F::Root::B"]["state"], "normal");
        assert_eq!(f["F::Root::D"]["state"], "dead");
        let why = f["F::Root::D"]["reasons"].to_string();
        assert!(why.contains("excludes"), "{why}");
        assert_eq!(f["F::Root::E"]["state"], "falseOptional");
        assert_eq!(j["counts"]["dead"], 1);
        assert_eq!(j["counts"]["core"], 3, "Root, A and E (forced by A)");
        assert_eq!(f["F::Root::E"]["core"], true, "false-optional is also core");
        assert_eq!(j["counts"]["falseOptional"], 1);
        assert_eq!(j["counts"]["features"], 5);
    }

    #[test]
    fn a_mandatory_feature_with_the_default_group_kind_is_not_false_optional() {
        // Regression: `mandatory: true` with `groupKind` left at its default was
        // reported as W018 because the check looked only at the group kind.
        let e = els(&[
            ("_index.md", "---\ntype: Package\nname: R\n---\n"),
            ("F/_index.md", "---\ntype: Package\nname: F\n---\n"),
            ("F/Root.md", ROOT),
            ("F/Root/Sub.md", "---\ntype: FeatureDef\nid: FEAT-SUB\nname: Sub\nmandatory: true\n---\n"),
        ]);
        let deep = check_feature_model_deep(&e);
        assert!(deep.false_optional.is_empty(), "{:?}", deep.false_optional);
        assert!(deep.findings.iter().all(|f| f.code != "W018"), "{:?}", deep.findings.iter().map(|f| &f.message).collect::<Vec<_>>());
        let j = analysis_json(&e);
        assert_eq!(j["features"]["F::Root::Sub"]["state"], "core");
    }

    fn small() -> Vec<RawElement> {
        els(&[
            ("_index.md", "---\ntype: Package\nname: R\n---\n"),
            ("F/_index.md", "---\ntype: Package\nname: F\n---\n"),
            ("F/Car.md", "---\ntype: FeatureDef\nid: FEAT-CAR\nname: Car\nmandatory: true\n---\n"),
            ("F/Car/Engine.md", "---\ntype: FeatureDef\nid: FEAT-ENGINE\nname: Engine\nmandatory: true\ngroupKind: alternative\n---\n"),
            ("F/Car/Engine/Petrol.md", "---\ntype: FeatureDef\nid: FEAT-PETROL\nname: Petrol\n---\n"),
            ("F/Car/Engine/Electric.md", "---\ntype: FeatureDef\nid: FEAT-ELECTRIC\nname: Electric\nrequires: [FEAT-CHARGER]\n---\n"),
            ("F/Car/Charger.md", "---\ntype: FeatureDef\nid: FEAT-CHARGER\nname: Charger\n---\n"),
            ("F/Car/Roof.md", "---\ntype: FeatureDef\nid: FEAT-ROOF\nname: Roof\n---\n"),
        ])
    }

    fn sel(pairs: &[(&str, bool)]) -> std::collections::BTreeMap<String, bool> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn an_empty_selection_leaves_the_forced_features_forced_and_counts_every_product() {
        let j = configure_selection(&small(), &sel(&[]));
        assert_eq!(j["satisfiable"], true);
        assert_eq!(j["features"]["F::Car"]["state"], "forcedOn");
        assert_eq!(j["features"]["F::Car::Engine"]["state"], "forcedOn");
        assert_eq!(j["features"]["F::Car::Roof"]["state"], "free");
        // Engine is XOR(Petrol, Electric); Electric requires Charger; Roof free:
        // (Petrol, Charger?, Roof?) = 4 and (Electric, Charger, Roof?) = 2 -> 6.
        assert_eq!(j["products"]["count"], 6, "{j}");
        assert_eq!(j["products"]["capped"], false);
        assert_eq!(j["featureModel"], "F");
    }

    #[test]
    fn a_choice_propagates_to_what_it_forces_and_forbids() {
        let j = configure_selection(&small(), &sel(&[("FEAT-ELECTRIC", true)]));
        assert_eq!(j["satisfiable"], true);
        assert_eq!(j["features"]["F::Car::Engine::Electric"]["state"], "selected");
        assert_eq!(j["features"]["F::Car::Charger"]["state"], "forcedOn", "Electric requires Charger");
        assert_eq!(j["features"]["F::Car::Engine::Petrol"]["state"], "forcedOff", "the alternative group allows one");
        assert_eq!(j["features"]["F::Car::Roof"]["state"], "free");
        assert_eq!(j["products"]["count"], 2);
        let c = &j["completion"];
        assert_eq!(c["F::Car::Charger"], true);
        assert_eq!(c["F::Car::Engine::Petrol"], false);
        assert_eq!(c["F::Car::Engine::Electric"], true);
    }

    #[test]
    fn a_conflicting_choice_names_the_clashing_choices_and_constraints_and_nothing_else() {
        let j = configure_selection(&small(), &sel(&[("F::Car::Roof", true), ("FEAT-ELECTRIC", true), ("F::Car::Charger", false)]));
        assert_eq!(j["satisfiable"], false);
        let choices: Vec<String> = j["conflict"]["choices"].as_array().unwrap().iter().map(|c| c["feature"].as_str().unwrap().to_string()).collect();
        assert_eq!(choices, vec!["F::Car::Charger", "F::Car::Engine::Electric"], "the roof choice is innocent: {j}");
        let why = j["conflict"]["constraints"].to_string();
        assert!(why.contains("requires"), "{why}");
        assert_eq!(j["products"]["count"], 0);
    }

    #[test]
    fn unknown_features_are_reported_and_ignored() {
        let j = configure_selection(&small(), &sel(&[("Nope", true)]));
        assert_eq!(j["unknown"], serde_json::json!(["Nope"]));
        assert_eq!(j["satisfiable"], true);
    }

    #[test]
    fn stored_configurations_are_listed_in_canonical_form() {
        let mut e = small();
        let conf = "---\ntype: Configuration\nid: CONF-ONE\nname: One\nstatus: draft\nfeatureModel: F\nfeatures:\n  FEAT-ROOF: true\n  F::Car::Charger: false\n---\n";
        let mut more = els(&[("_index.md", "---\ntype: Package\nname: R\n---\n"), ("C/CONF-ONE.md", conf)]);
        e.append(&mut more);
        let j = configurations_json(&e);
        let c = &j.as_array().unwrap()[0];
        assert_eq!(c["id"], "CONF-ONE");
        assert_eq!(c["selection"]["F::Car::Roof"], true, "a FEAT id key is canonicalised to the qualified name");
        assert_eq!(c["selection"]["F::Car::Charger"], false);
    }

    #[test]
    fn impact_lists_what_a_feature_gates_who_selects_it_and_what_depends_on_it() {
        let mut e = small();
        let mut more = els(&[
            ("_index.md", "---\ntype: Package\nname: R\n---\n"),
            ("P/_index.md", "---\ntype: Package\nname: P\nappliesWhen: FEAT-CHARGER\n---\n"),
            ("P/InPkg.md", "---\ntype: PartDef\nname: InPkg\n---\n"),
            ("P/Other.md", "---\ntype: PartDef\nname: Other\n---\n"),
            ("Q/Plug.md", "---\ntype: PartDef\nname: Plug\nappliesWhen: F::Car::Charger and not F::Car::Roof\n---\n"),
            ("Q/Req.md", "---\ntype: Requirement\nid: REQ-IMP-001\nname: R\nstatus: draft\nreqDomain: software\nappliesWhen: FEAT-CHARGER\n---\nText.\n"),
            ("Q/Unrelated.md", "---\ntype: PartDef\nname: Unrelated\nappliesWhen: F::Car::Roof\n---\n"),
            ("C/CONF-A-001.md", "---\ntype: Configuration\nid: CONF-A-001\nname: A\nstatus: draft\nfeatureModel: F\nfeatures:\n  F::Car::Charger: true\n---\n"),
            ("C/CONF-B-001.md", "---\ntype: Configuration\nid: CONF-B-001\nname: B\nstatus: draft\nfeatureModel: F\nfeatures:\n  FEAT-CHARGER: false\n---\n"),
        ]);
        e.append(&mut more);
        let j = impact_json(&e, "FEAT-CHARGER");
        assert_eq!(j["found"], true);
        assert_eq!(j["feature"]["qname"], "F::Car::Charger");
        assert_eq!(j["gates"]["direct"], 3, "the package that declares the condition, a part and a requirement: {j}");
        let types: Vec<String> = j["gates"]["byType"].as_array().unwrap().iter().map(|t| format!("{}:{}", t["type"].as_str().unwrap(), t["count"])).collect();
        assert_eq!(types, vec!["Package:1", "PartDef:1", "Requirement:1"], "{types:?}");
        assert_eq!(j["gates"]["inheritedThroughPackages"], serde_json::json!([{ "package": "P", "elements": 2 }]), "the package's two members, not the package itself: {j}");
        assert_eq!(j["selectedBy"][0]["id"], "CONF-A-001");
        assert_eq!(j["deselectedBy"][0]["id"], "CONF-B-001");
        assert_eq!(j["requiredBy"][0]["name"], "Electric", "{j}");
        assert_eq!(j["children"], 0);
        let car = impact_json(&e, "F::Car");
        assert_eq!(car["descendants"], 5);
        assert_eq!(impact_json(&e, "Nope")["found"], false);
    }

    #[test]
    fn a_void_model_names_the_conflict_and_offers_corrections() {
        let e = els(&[
            ("_index.md", "---\ntype: Package\nname: R\n---\n"),
            ("F/_index.md", "---\ntype: Package\nname: F\n---\n"),
            ("F/Root.md", "---\ntype: FeatureDef\nid: FEAT-ROOT\nname: Root\nmandatory: true\nexcludes: [FEAT-XXX]\n---\n"),
            ("F/Root/X.md", "---\ntype: FeatureDef\nid: FEAT-XXX\nname: X\nmandatory: true\n---\n"),
        ]);
        let j = analysis_json(&e);
        assert_eq!(j["void"], true, "{j}");
        assert!(!j["conflicts"].as_array().unwrap().is_empty(), "{j}");
        assert!(!j["diagnoses"].as_array().unwrap().is_empty(), "{j}");
    }

    fn w012_files(feature: &str) -> Vec<(&'static str, String)> {
        let conf = |id: &str| format!(
            "---\ntype: Configuration\nid: {id}\nname: C\nfeatureModel: F\nfeatures:\n  F::Root: true\n  F::Root::Prot: true\n---\n");
        vec![
            ("F/Root.md", ROOT.to_string()),
            ("F/Root/Prot.md", feature.to_string()),
            ("C/A.md", conf("CONF-AAA-001")),
            ("C/B.md", conf("CONF-BBB-001")),
        ]
    }

    fn codes_for(files: &[(&'static str, String)], code: &str) -> Vec<Finding> {
        let refs: Vec<(&str, &str)> = files.iter().map(|(p, c)| (*p, c.as_str())).collect();
        check_feature_model(&els(&refs)).into_iter().filter(|f| f.code == code).collect()
    }

    #[test]
    fn mandatory_group_with_optional_children_selected_everywhere_is_not_w012() {
        // REQ-TRS-FM-007 / GH #326: `mandatory: true` is membership, `groupKind: optional`
        // groups the children; being in every product is what mandatory means.
        let fs = w012_files("---\ntype: FeatureDef\nid: FEAT-PROT\nname: Prot\nmandatory: true\ngroupKind: optional\n---\n");
        assert!(codes_for(&fs, "W012").is_empty());
    }

    #[test]
    fn optional_feature_selected_everywhere_is_still_w012() {
        let fs = w012_files("---\ntype: FeatureDef\nid: FEAT-PROT\nname: Prot\ngroupKind: optional\n---\n");
        let w = codes_for(&fs, "W012");
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].message.contains("mandatory: true"), "{}", w[0].message);
    }

    #[test]
    fn mandatory_false_is_an_optional_member_for_w012() {
        let fs = w012_files("---\ntype: FeatureDef\nid: FEAT-PROT\nname: Prot\nmandatory: false\ngroupKind: optional\n---\n");
        assert_eq!(codes_for(&fs, "W012").len(), 1);
    }

    /// REQ-TRS-CFGVAL-002 — `cardinality:` is a multiplicity: an exact `"2"` is `2..2`, in the
    /// direct check and in the solver encoding alike; more required children than exist is no panic.
    #[test]
    fn cardinality_is_read_as_a_multiplicity_by_both_checks() {
        assert_eq!(group_card("or", Some("2"), 3), (2, Some(2)));
        assert_eq!(group_card("or", Some("2..*"), 3), (2, None));
        assert_eq!(group_card("or", Some("1..2"), 3), (1, Some(2)));
        assert_eq!(group_card("or", Some("*"), 3), (0, None));
        assert_eq!(group_card("alternative", None, 3), (1, Some(1)));
        assert_eq!(group_card("or", Some("bogus"), 3), (1, None));
        let fd = |extra: &str, id: &str, name: &str| format!("---\ntype: FeatureDef\nid: {id}\nname: {name}\n{extra}---\n");
        let fs = els(&[
            ("_index.md", "---\ntype: Package\nname: R\n---\n".to_string()),
            ("F/_index.md", "---\ntype: Package\nname: F\n---\n".to_string()),
            ("F/G.md", fd("groupKind: or\ncardinality: \"2\"\n", "FEAT-G", "G")),
            ("F/G/A.md", fd("", "FEAT-A", "A")),
            ("F/G/B.md", fd("", "FEAT-B", "B")),
            ("F/G/C.md", fd("", "FEAT-C", "C")),
            ("F/H.md", fd("groupKind: or\ncardinality: \"5\"\n", "FEAT-H", "H")),
            ("F/H/X.md", fd("", "FEAT-X", "X")),
        ].iter().map(|(p, c)| (*p, c.as_str())).collect::<Vec<_>>());
        let fs: Vec<RawElement> = fs.into_iter().filter(|e| is(e, ElementType::FeatureDef)).collect();
        let fdefs: Vec<&RawElement> = fs.iter().collect();
        let enc = build_encoding(&fdefs);
        let none = HashSet::new();
        let three = sel(&[("F::G", true), ("F::G::A", true), ("F::G::B", true), ("F::G::C", true)]);
        assert!(config_violations(&enc, &three, &none).iter().any(|v| v.contains("at most 2")), "{:?}", config_violations(&enc, &three, &none));
        let two = sel(&[("F::G", true), ("F::G::A", true), ("F::G::B", true)]);
        assert!(config_violations(&enc, &two, &none).is_empty());
        let h = sel(&[("F::H", true), ("F::H::X", true)]);
        assert!(config_violations(&enc, &h, &none).iter().any(|v| v.contains("at least 5")));
    }
}
