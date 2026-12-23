//! Runtime guards (`ADR-SYS-GEN-003`, `REQ-TRS-BT-050..052`, GH #620 item 2).
//!
//! A guard is a rule that the items a staged Configuration leaves open can still break, delivered to a
//! generator as a normalised expression tree so it can emit a runtime check without parsing Syscribe. The
//! rules and their status come from [`crate::late_bound::breakable`]; this module holds the tree:
//!
//! * [`G`], the closed node set of `ADR-SYS-GEN-003` decision 3 (`feature`, `param`, `lit`, `not`, `and`,
//!   `or`, `implies`, `count`, `cmp`, `arith`, `neg`), with feature and parameter leaves held by qualified
//!   name until [`G::to_json`] writes the stable `FEAT-*` ids;
//! * [`G::simplify`], which folds the decided values that closed items were replaced by, so the tree reads
//!   open items only (`40 + y <= 100` becomes `y <= 60`);
//! * [`from_expr`], which turns a parsed `parameterConstraints:` expression into a tree, converting a literal
//!   with a unit into the declared unit of the parameter it is compared with, and refusing (with a reason)
//!   what the node set cannot express: a function or calculation call, `if … then … else`, `%`, a string.
//!
//! A guard's `id` is the constraint's id, or for a feature rule `rule:<kind>:<FEAT-id>[:<FEAT-id>]`
//! ([`rule_id`]); `params check` names the same id on its findings, so a generated guard can be tested
//! against it.

use std::collections::HashMap;

use crate::expr::{Expr, Quantity, TempKind, Value};

/// A guard expression. Feature leaves hold a `FeatureDef` qualified name; parameter leaves the owning
/// feature's qualified name and the parameter name.
#[derive(Debug, Clone, PartialEq)]
pub enum G {
    Feature(String),
    Param(String, String),
    Bool(bool),
    Num(f64),
    Not(Box<G>),
    And(Vec<G>),
    Or(Vec<G>),
    Implies(Box<G>, Box<G>),
    /// The number of true members lies in `min..=max` (`max` `None`: unbounded).
    Count(Vec<G>, u64, Option<u64>),
    Cmp(&'static str, Box<G>, Box<G>),
    Arith(&'static str, Box<G>, Box<G>),
    Neg(Box<G>),
}

/// The stable guard id of a feature rule: `rule:<kind>:<owner>[:<target>]`, each feature by its `FEAT-*` id
/// (its qualified name when it has none). `owner` is the feature that declares the rule (the child of a
/// `parent` rule, the group of a `group` rule, the member of a `mandatory` rule).
pub fn rule_id(kind: &str, owner: &str, target: Option<&str>, id_of: &dyn Fn(&str) -> String) -> String {
    match target {
        Some(t) => format!("rule:{kind}:{}:{}", id_of(owner), id_of(t)),
        None => format!("rule:{kind}:{}", id_of(owner)),
    }
}

/// The `FEAT-*` id of each `FeatureDef`, by qualified name.
pub fn feature_ids(elements: &[crate::element::RawElement]) -> HashMap<String, String> {
    elements
        .iter()
        .filter(|e| e.frontmatter.element_type == Some(crate::element::ElementType::FeatureDef))
        .filter_map(|e| e.frontmatter.id.clone().map(|id| (e.qualified_name.clone(), id)))
        .collect()
}

fn num_json(n: f64) -> serde_json::Value {
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        (n as i64).into()
    } else {
        serde_json::Number::from_f64(n).map(serde_json::Value::Number).unwrap_or(serde_json::Value::Null)
    }
}

fn flip(op: &'static str) -> &'static str {
    match op {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        other => other, // == and != are symmetric
    }
}

/// A comparison of two numbers, as the constraint evaluator judges it (`feature_model::eval_constraint`).
fn compare(op: &str, a: f64, b: f64) -> Option<bool> {
    Some(match op {
        "<" => a < b,
        "<=" => a <= b,
        ">" => a > b,
        ">=" => a >= b,
        "==" => (a - b).abs() < f64::EPSILON,
        "!=" => (a - b).abs() >= f64::EPSILON,
        _ => return None,
    })
}

impl G {
    fn not(g: G) -> G {
        G::Not(Box::new(g))
    }

    /// Fold constants: decided booleans through `not`/`and`/`or`/`implies`/`count`, numbers through
    /// `arith`/`neg`/`cmp`, and a constant moved across a comparison (`c + x op k` → `x op k - c`).
    pub fn simplify(self) -> G {
        match self {
            G::Not(x) => match x.simplify() {
                G::Bool(b) => G::Bool(!b),
                G::Not(y) => *y,
                y => G::not(y),
            },
            G::And(xs) => {
                let mut out = Vec::new();
                for x in xs {
                    match x.simplify() {
                        G::Bool(true) => {}
                        G::Bool(false) => return G::Bool(false),
                        G::And(ys) => out.extend(ys),
                        y => out.push(y),
                    }
                }
                match out.len() {
                    0 => G::Bool(true),
                    1 => out.remove(0),
                    _ => G::And(out),
                }
            }
            G::Or(xs) => {
                let mut out = Vec::new();
                for x in xs {
                    match x.simplify() {
                        G::Bool(false) => {}
                        G::Bool(true) => return G::Bool(true),
                        G::Or(ys) => out.extend(ys),
                        y => out.push(y),
                    }
                }
                match out.len() {
                    0 => G::Bool(false),
                    1 => out.remove(0),
                    _ => G::Or(out),
                }
            }
            G::Implies(a, b) => match (a.simplify(), b.simplify()) {
                (G::Bool(false), _) | (_, G::Bool(true)) => G::Bool(true),
                (G::Bool(true), b) => b,
                (a, G::Bool(false)) => G::not(a).simplify(),
                (a, b) => G::Implies(Box::new(a), Box::new(b)),
            },
            G::Count(xs, lo, hi) => {
                let mut on = 0u64;
                let mut rest = Vec::new();
                for x in xs {
                    match x.simplify() {
                        G::Bool(true) => on += 1,
                        G::Bool(false) => {}
                        y => rest.push(y),
                    }
                }
                if hi.is_some_and(|h| h < on) {
                    return G::Bool(false);
                }
                let (lo, hi) = (lo.saturating_sub(on), hi.map(|h| h - on));
                let r = rest.len() as u64;
                if lo > r {
                    return G::Bool(false);
                }
                let hi = hi.filter(|h| *h < r);
                if lo == 0 && hi.is_none() {
                    return G::Bool(true);
                }
                G::Count(rest, lo, hi)
            }
            G::Neg(x) => match x.simplify() {
                G::Num(n) => G::Num(-n),
                G::Neg(y) => *y,
                y => G::Neg(Box::new(y)),
            },
            G::Arith(op, a, b) => match (op, a.simplify(), b.simplify()) {
                ("+", G::Num(x), G::Num(y)) => G::Num(x + y),
                ("-", G::Num(x), G::Num(y)) => G::Num(x - y),
                ("*", G::Num(x), G::Num(y)) => G::Num(x * y),
                ("/", G::Num(x), G::Num(y)) if y != 0.0 => G::Num(x / y),
                (op, a, b) => G::Arith(op, Box::new(a), Box::new(b)),
            },
            G::Cmp(op, a, b) => {
                let (mut op, mut a, mut b) = (op, a.simplify(), b.simplify());
                loop {
                    if let (G::Num(x), G::Num(y)) = (&a, &b) {
                        if let Some(r) = compare(op, *x, *y) {
                            return G::Bool(r);
                        }
                    }
                    // the constant on the right
                    if matches!(a, G::Num(_)) {
                        std::mem::swap(&mut a, &mut b);
                        op = flip(op);
                        continue;
                    }
                    let G::Num(k) = b else { break };
                    let moved = match a {
                        G::Arith("+", ref x, ref c) if matches!(**c, G::Num(_)) => Some((false, (**x).clone(), k - num(c))),
                        G::Arith("+", ref c, ref x) if matches!(**c, G::Num(_)) => Some((false, (**x).clone(), k - num(c))),
                        G::Arith("-", ref x, ref c) if matches!(**c, G::Num(_)) => Some((false, (**x).clone(), k + num(c))),
                        // c - x op k  ⇔  x flip(op) c - k
                        G::Arith("-", ref c, ref x) if matches!(**c, G::Num(_)) => Some((true, (**x).clone(), num(c) - k)),
                        _ => None,
                    };
                    match moved {
                        Some((flipped, x, k)) => {
                            if flipped {
                                op = flip(op);
                            }
                            a = x;
                            b = G::Num(k);
                        }
                        None => break,
                    }
                }
                G::Cmp(op, Box::new(a), Box::new(b))
            }
            leaf => leaf,
        }
    }

    /// The tree in the wire form of `ADR-SYS-GEN-003` decision 3, each feature by `id_of(qname)`.
    pub fn to_json(&self, id_of: &dyn Fn(&str) -> String) -> serde_json::Value {
        use serde_json::json;
        let all = |xs: &[G]| xs.iter().map(|x| x.to_json(id_of)).collect::<Vec<_>>();
        match self {
            G::Feature(q) => json!({"feature": id_of(q)}),
            G::Param(f, n) => json!({"param": {"feature": id_of(f), "name": n}}),
            G::Bool(b) => json!({"lit": b}),
            G::Num(n) => json!({"lit": num_json(*n)}),
            G::Not(x) => json!({"not": x.to_json(id_of)}),
            G::And(xs) => json!({"and": all(xs)}),
            G::Or(xs) => json!({"or": all(xs)}),
            G::Implies(a, b) => json!({"implies": [a.to_json(id_of), b.to_json(id_of)]}),
            G::Count(xs, lo, hi) => json!({"count": all(xs), "min": lo, "max": hi}),
            G::Cmp(op, a, b) => json!({"cmp": op, "args": [a.to_json(id_of), b.to_json(id_of)]}),
            G::Arith(op, a, b) => json!({"arith": op, "args": [a.to_json(id_of), b.to_json(id_of)]}),
            G::Neg(x) => json!({"neg": x.to_json(id_of)}),
        }
    }

    /// The feature (qualified name) and parameter (`<qname>.<param>`) leaves, in tree order.
    pub fn leaves(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<String>) {
        match self {
            G::Feature(q) => out.push(q.clone()),
            G::Param(f, n) => out.push(format!("{f}.{n}")),
            G::Bool(_) | G::Num(_) => {}
            G::Not(x) | G::Neg(x) => x.collect(out),
            G::And(xs) | G::Or(xs) | G::Count(xs, _, _) => xs.iter().for_each(|x| x.collect(out)),
            G::Implies(a, b) | G::Cmp(_, a, b) | G::Arith(_, a, b) => {
                a.collect(out);
                b.collect(out);
            }
        }
    }
}

fn num(g: &G) -> f64 {
    match g {
        G::Num(n) => *n,
        _ => 0.0,
    }
}

/// A tree with the unit it is in: the declared unit of a parameter (or of a sum of them), or, for a literal
/// written with a unit, the quantity still waiting for the unit of what it is compared with.
#[derive(Debug, Clone)]
pub struct Typed {
    pub g: G,
    pub unit: Option<String>,
    pub pending: Option<(Quantity, String)>,
}

impl Typed {
    pub fn plain(g: G) -> Typed {
        Typed { g, unit: None, pending: None }
    }

    pub fn with_unit(g: G, unit: Option<String>) -> Typed {
        Typed { g, unit: unit.filter(|u| !u.trim().is_empty()), pending: None }
    }
}

/// Express a pending unit literal in `unit`.
fn settle(t: Typed, unit: Option<&str>) -> Result<Typed, String> {
    let Some((q, text)) = t.pending else { return Ok(t) };
    let Some(unit) = unit else {
        return Err(format!("the literal `{text}` has a unit, and what it is compared with declares none"));
    };
    let v = crate::expr::to_unit(&q, unit).map_err(|e| format!("the literal `{text}` cannot be expressed in {unit}: {e}"))?;
    Ok(Typed::with_unit(G::Num(v), Some(unit.to_string())))
}

/// Bring both operands of a comparison or a sum to one unit: a literal with a unit takes the declared unit
/// of the other side.
fn align(a: Typed, b: Typed) -> Result<(Typed, Typed), String> {
    match (a.pending.is_some(), b.pending.is_some()) {
        (true, true) => Err("two literals with units are compared with each other".to_string()),
        (true, false) => {
            let u = b.unit.clone();
            Ok((settle(a, u.as_deref())?, b))
        }
        (false, true) => {
            let u = a.unit.clone();
            Ok((a, settle(b, u.as_deref())?))
        }
        (false, false) => Ok((a, b)),
    }
}

fn unit_text(q: &Quantity) -> String {
    format!("{} in SI base units", q.v)
}

/// Turn a parsed expression into a tree. `name` resolves a reference (a parameter, already substituted when
/// closed). Anything outside the node set is an error naming the construct.
pub fn from_expr(e: &Expr, name: &dyn Fn(&str) -> Result<Typed, String>) -> Result<Typed, String> {
    match e {
        Expr::Lit(Value::Num(q)) if q.dim == crate::units::Dim([0; 7]) && q.temp == TempKind::Neutral => Ok(Typed::plain(G::Num(q.v))),
        Expr::Lit(Value::Num(q)) => Ok(Typed { g: G::Num(q.v), unit: None, pending: Some((*q, unit_text(q))) }),
        Expr::Lit(Value::Bool(b)) => Ok(Typed::plain(G::Bool(*b))),
        Expr::Lit(Value::Str(s)) => Err(format!("the string literal '{s}'")),
        Expr::Name(n) => name(n),
        Expr::Unary("-", x) => {
            let t = from_expr(x, name)?;
            if t.pending.is_some() {
                return Err("a negated literal with a unit".to_string());
            }
            Ok(Typed { g: G::Neg(Box::new(t.g)), unit: t.unit, pending: None })
        }
        Expr::Unary("not", x) => Ok(Typed::plain(G::not(from_expr(x, name)?.g))),
        Expr::Unary(op, _) => Err(format!("the operator '{op}'")),
        Expr::Bin(op @ ("==" | "!=" | "<" | "<=" | ">" | ">="), a, b) => {
            let (a, b) = align(from_expr(a, name)?, from_expr(b, name)?)?;
            Ok(Typed::plain(G::Cmp(op, Box::new(a.g), Box::new(b.g))))
        }
        Expr::Bin(op @ ("+" | "-"), a, b) => {
            let (a, b) = align(from_expr(a, name)?, from_expr(b, name)?)?;
            let unit = a.unit.clone().or(b.unit.clone());
            Ok(Typed::with_unit(G::Arith(op, Box::new(a.g), Box::new(b.g)), unit))
        }
        Expr::Bin(op @ ("*" | "/"), a, b) => {
            let (a, b) = (from_expr(a, name)?, from_expr(b, name)?);
            if a.pending.is_some() || b.pending.is_some() {
                return Err(format!("a literal with a unit in a '{op}'"));
            }
            Ok(Typed::plain(G::Arith(op, Box::new(a.g), Box::new(b.g))))
        }
        Expr::Bin("and", a, b) => Ok(Typed::plain(G::And(vec![from_expr(a, name)?.g, from_expr(b, name)?.g]))),
        Expr::Bin("or", a, b) => Ok(Typed::plain(G::Or(vec![from_expr(a, name)?.g, from_expr(b, name)?.g]))),
        Expr::Bin(op, _, _) => Err(format!("the operator '{op}'")),
        Expr::If(..) => Err("an `if … then … else` expression".to_string()),
        Expr::Call(f, _) if f.contains("::") => Err(format!("the calculation call `{f}`")),
        Expr::Call(f, _) => Err(format!("the function `{f}`")),
    }
}

/// A feature expression (`appliesWhen:`) as a tree, each operand through `term`.
pub fn from_feature_expr(e: &crate::variability::FeatureExpr, term: &dyn Fn(&str) -> G) -> G {
    use crate::variability::FeatureExpr as F;
    match e {
        F::Feat(q) => term(q),
        F::Not(x) => G::not(from_feature_expr(x, term)),
        F::And(a, b) => G::And(vec![from_feature_expr(a, term), from_feature_expr(b, term)]),
        F::Or(a, b) => G::Or(vec![from_feature_expr(a, term), from_feature_expr(b, term)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(n: &str) -> G {
        G::Param("F".into(), n.into())
    }

    #[test]
    fn a_closed_operand_is_folded_across_the_comparison() {
        let g = G::Cmp("<=", Box::new(G::Arith("+", Box::new(G::Num(40.0)), Box::new(p("y")))), Box::new(G::Num(100.0)));
        assert_eq!(g.simplify(), G::Cmp("<=", Box::new(p("y")), Box::new(G::Num(60.0))));
        let g = G::Cmp("<", Box::new(G::Num(10.0)), Box::new(G::Arith("-", Box::new(G::Num(30.0)), Box::new(p("y")))));
        // 10 < 30 - y  ⇔  30 - y > 10  ⇔  y < 20
        assert_eq!(g.simplify(), G::Cmp("<", Box::new(p("y")), Box::new(G::Num(20.0))));
    }

    #[test]
    fn booleans_and_counts_fold() {
        let f = |q: &str| G::Feature(q.into());
        assert_eq!(G::Implies(Box::new(G::Bool(true)), Box::new(f("a"))).simplify(), f("a"));
        assert_eq!(G::Implies(Box::new(f("a")), Box::new(G::Bool(false))).simplify(), G::not(f("a")));
        assert_eq!(G::Not(Box::new(G::And(vec![G::Bool(true), f("a")]))).simplify(), G::not(f("a")));
        assert_eq!(G::Count(vec![G::Bool(true), f("a"), f("b")], 1, Some(1)).simplify(), G::Count(vec![f("a"), f("b")], 0, Some(0)));
        assert_eq!(G::Count(vec![G::Bool(true), G::Bool(true), f("a")], 1, Some(1)).simplify(), G::Bool(false));
        assert_eq!(G::Count(vec![f("a"), f("b")], 1, Some(5)).simplify(), G::Count(vec![f("a"), f("b")], 1, None));
        assert_eq!(G::Count(vec![G::Bool(true), f("a")], 1, None).simplify(), G::Bool(true));
    }

    #[test]
    fn a_unit_literal_takes_the_declared_unit() {
        let e = crate::expr::parse("F.d <= 2 km").unwrap();
        let name = |_: &str| Ok(Typed::with_unit(p("d"), Some("m".into())));
        assert_eq!(from_expr(&e, &name).unwrap().g, G::Cmp("<=", Box::new(p("d")), Box::new(G::Num(2000.0))));
        let none = |_: &str| Ok(Typed::plain(p("d")));
        assert!(from_expr(&e, &none).is_err());
        let e = crate::expr::parse("max(F.d, 3) <= 4").unwrap();
        assert!(from_expr(&e, &name).unwrap_err().contains("max"));
    }

    #[test]
    fn wire_form_uses_feature_ids() {
        let id = |q: &str| if q == "F" { "FEAT-F".to_string() } else { q.to_string() };
        let g = G::Implies(Box::new(G::Feature("F".into())), Box::new(G::Cmp(">=", Box::new(p("r")), Box::new(G::Num(5.0)))));
        assert_eq!(
            g.to_json(&id),
            serde_json::json!({"implies": [{"feature": "FEAT-F"}, {"cmp": ">=", "args": [{"param": {"feature": "FEAT-F", "name": "r"}}, {"lit": 5}]}]})
        );
    }
}
