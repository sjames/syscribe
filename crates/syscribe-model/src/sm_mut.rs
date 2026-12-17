//! Mutation analysis of state-machine scenarios (REQ-TRS-SMMUT-001, GH #282): seed one fault at a time
//! into the IR (never the model files) and re-run the scenarios; scenarios that cannot tell a mutant from the
//! original are not testing that part of the machine.

use serde::Serialize;

use crate::expr::{format_number, Expr, Value};
use crate::ir::{Action, IrExpr, Machine, NameRef, Origin, Trigger};

trait IntoTimer {
    fn into_timer(self) -> Option<f64>;
}

impl IntoTimer for Trigger {
    fn into_timer(self) -> Option<f64> {
        if let Trigger::Timer { delay_seconds, delay: None } = self { Some(delay_seconds) } else { None }
    }
}
use crate::sm_run::{Coverage, Options};
use crate::sm_scen::{run_scenario, Scenario, Status};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Elem {
    Transition(usize),
    State(usize),
}

pub struct Mutant {
    pub id: usize,
    pub operator: &'static str,
    pub description: String,
    pub origin: Origin,
    pub(crate) elem: Elem,
    pub machine: Machine,
    /// A `literal-shift` that moves the bound of `variable OP literal` (GH #315): what [`equivalent_on_grid`] checks.
    pub(crate) bound: Option<BoundShift>,
}

/// The bound of `var OP from` moved to `var OP to` (a mirrored `from OP var` is stored as `var OP' from`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BoundShift {
    pub var: usize,
    pub op: &'static str,
    pub from: f64,
    pub to: f64,
}

pub(crate) fn rebuild(old: &IrExpr, ast: Expr) -> IrExpr {
    IrExpr { src: ast.to_source(), refs: old.refs.clone(), ast }
}

fn swap_rel(op: &str) -> Option<&'static str> {
    Some(match op {
        "<" => "<=",
        "<=" => "<",
        ">" => ">=",
        ">=" => ">",
        "==" => "!=",
        "!=" => "==",
        _ => return None,
    })
}

fn conjuncts<'a>(e: &'a Expr, out: &mut Vec<&'a Expr>) {
    match e {
        Expr::Bin("and", a, b) => {
            conjuncts(a, out);
            conjuncts(b, out);
        }
        _ => out.push(e),
    }
}

/// `subject OP literal` as the set of numbers it admits: (subject, lower, lower inclusive, upper, upper inclusive);
/// `==` is the point interval, `!=` is not an interval and gives `None`.
fn interval(e: &Expr) -> Option<(&Expr, f64, bool, f64, bool)> {
    let Expr::Bin(op, a, b) = e else { return None };
    let (subject, v, op) = match (&**a, &**b) {
        (s, Expr::Lit(Value::Num(q))) => (s, q.v, *op),
        (Expr::Lit(Value::Num(q)), s) => (s, q.v, match *op { "<" => ">", "<=" => ">=", ">" => "<", ">=" => "<=", o => o }),
        _ => return None,
    };
    let inf = f64::INFINITY;
    Some(match op {
        "<" => (subject, -inf, false, v, false),
        "<=" => (subject, -inf, false, v, true),
        ">" => (subject, v, false, inf, false),
        ">=" => (subject, v, true, inf, false),
        "==" => (subject, v, true, v, true),
        _ => return None,
    })
}

/// The operator that states `a OP b` as `b OP' a`.
fn mirror_rel(op: &str) -> Option<&'static str> {
    Some(match op {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        "==" => "==",
        "!=" => "!=",
        _ => return None,
    })
}

/// The operator whose comparison holds exactly when `op`'s does not (on comparable operands).
fn complement_rel(op: &str) -> Option<&'static str> {
    Some(match op {
        "<" => ">=",
        "<=" => ">",
        ">" => "<=",
        ">=" => "<",
        "==" => "!=",
        "!=" => "==",
        _ => return None,
    })
}

/// True when no value can satisfy both guards: some conjunct of one and some conjunct of the other bound the same
/// expression to intervals that do not meet (`x <= 850` / `x > 850`), or compare the same two operands with
/// complementary operators (`s.p >= p` / `s.p < p`, `x == y` / `x != y`, also mirrored: `p > s.p` / `s.p >= p`). Both
/// guards are evaluated on the same state, so they cannot both hold; swapping two transitions with such guards cannot
/// change a run, so it is not a mutant (GH #315). Anything else, `or` included, is not recognised and stays a mutant.
pub(crate) fn provably_disjoint(a: &Expr, b: &Expr) -> bool {
    let (mut ca, mut cb) = (Vec::new(), Vec::new());
    conjuncts(a, &mut ca);
    conjuncts(b, &mut cb);
    ca.iter().any(|x| {
        cb.iter().any(|y| {
            if let (Expr::Bin(o1, l1, r1), Expr::Bin(o2, l2, r2)) = (x, y) {
                if let (Some(not1), Some(m2)) = (complement_rel(o1), mirror_rel(o2)) {
                    if (l1 == l2 && r1 == r2 && not1 == *o2) || (l1 == r2 && r1 == l2 && not1 == m2) {
                        return true;
                    }
                }
            }
            match (interval(x), interval(y)) {
                (Some((s1, lo1, li1, hi1, hi1i)), Some((s2, lo2, li2, hi2, hi2i))) if s1 == s2 => {
                    let below = hi1 < lo2 || (hi1 == lo2 && !(hi1i && li2));
                    let above = hi2 < lo1 || (hi2 == lo1 && !(hi2i && li1));
                    below || above
                }
                _ => false,
            }
        })
    })
}

/// Every single-point relational-operator and literal mutation of an expression.
pub(crate) fn expr_mutations(e: &Expr) -> Vec<(&'static str, String, Expr)> {
    let mut out = Vec::new();
    match e {
        Expr::Bin(op, a, b) => {
            if let Some(new) = swap_rel(op) {
                out.push(("relational-operator", format!("`{op}` → `{new}` in `{}`", e.to_source()), Expr::Bin(new, a.clone(), b.clone())));
            }
            for (o, d, na) in expr_mutations(a) {
                out.push((o, d, Expr::Bin(op, Box::new(na), b.clone())));
            }
            for (o, d, nb) in expr_mutations(b) {
                out.push((o, d, Expr::Bin(op, a.clone(), Box::new(nb))));
            }
        }
        Expr::Unary(op, a) => {
            for (o, d, na) in expr_mutations(a) {
                out.push((o, d, Expr::Unary(op, Box::new(na))));
            }
        }
        Expr::If(c, a, b) => {
            for (o, d, n) in expr_mutations(c) {
                out.push((o, d, Expr::If(Box::new(n), a.clone(), b.clone())));
            }
            for (o, d, n) in expr_mutations(a) {
                out.push((o, d, Expr::If(c.clone(), Box::new(n), b.clone())));
            }
            for (o, d, n) in expr_mutations(b) {
                out.push((o, d, Expr::If(c.clone(), a.clone(), Box::new(n))));
            }
        }
        Expr::Call(f, args) => {
            for i in 0..args.len() {
                for (o, d, n) in expr_mutations(&args[i]) {
                    let mut na = args.clone();
                    na[i] = n;
                    out.push((o, d, Expr::Call(f.clone(), na)));
                }
            }
        }
        Expr::Lit(Value::Num(q)) => {
            let text = format_number(q.v);
            let decimals = text.split('.').nth(1).map(|d| d.trim_end_matches(|c: char| !c.is_ascii_digit()).len()).unwrap_or(0);
            let delta = 10f64.powi(-(decimals as i32));
            for sign in [1.0, -1.0] {
                let mut nq = *q;
                nq.v += sign * delta;
                out.push(("literal-shift", format!("literal {} → {}", format_number(q.v), format_number(nq.v)), Expr::Lit(Value::Num(nq))));
            }
        }
        _ => {}
    }
    out
}

/// Generate the mutants of a machine, deterministically, in a fixed operator order.
pub fn generate(m: &Machine) -> Vec<Mutant> {
    let mut out: Vec<Mutant> = Vec::new();
    let mut add = |operator: &'static str, description: String, origin: Origin, elem: Elem, machine: Machine| {
        let id = out.len();
        out.push(Mutant { id, operator, description, origin, elem, machine, bound: None });
        id
    };
    let mut bounds: Vec<(usize, BoundShift)> = Vec::new();
    let describe = |t: usize| {
        let tr = &m.transitions[t];
        format!("t{t} {} → {}", m.states[tr.source].path, tr.target.map(|x| m.states[x].path.as_str()).unwrap_or("(internal)"))
    };
    for tr in &m.transitions {
        let t = tr.id;
        let origin = tr.origin.clone();
        let d = describe(t);
        // conditions: guard and `when`
        let mut conds: Vec<(bool, &IrExpr)> = Vec::new(); // (is_guard, expr)
        if let Some(g) = &tr.guard {
            conds.push((true, g));
        }
        if let Trigger::Change { cond } = &tr.trigger {
            conds.push((false, cond));
        }
        for (is_guard, e) in conds {
            let what = if is_guard { "guard" } else { "when" };
            let set = |mm: &mut Machine, n: IrExpr| {
                if is_guard {
                    mm.transitions[t].guard = Some(n);
                } else {
                    mm.transitions[t].trigger = Trigger::Change { cond: n };
                }
            };
            let mut mm = m.clone();
            set(&mut mm, rebuild(e, Expr::Unary("not", Box::new(e.ast.clone()))));
            add("negate-condition", format!("negate the {what} `{}` of {d}", e.src), origin.clone(), Elem::Transition(t), mm);
            for (op, desc, ast) in expr_mutations(&e.ast) {
                let bound = if op == "literal-shift" { shifted_bound(e, &e.ast, &ast) } else { None };
                let mut mm = m.clone();
                set(&mut mm, rebuild(e, ast));
                let id = add(op, format!("{desc} ({what} of {d})"), origin.clone(), Elem::Transition(t), mm);
                if let Some(b) = bound {
                    bounds.push((id, b));
                }
            }
        }
        // retarget within the target's region
        if let (false, Some(target)) = (tr.internal, tr.target) {
            for alt in m.states.iter().filter(|s| s.parent == m.states[target].parent && s.id != target) {
                let mut mm = m.clone();
                mm.transitions[t].target = Some(alt.id);
                add("retarget", format!("retarget {d} to {}", alt.path), origin.clone(), Elem::Transition(t), mm);
            }
        }
        // remove the transition
        {
            let mut mm = m.clone();
            mm.transitions[t].trigger = Trigger::Event { name: "\u{0}removed".into(), bind: None };
            mm.transitions[t].guard = None;
            add("remove-transition", format!("remove {d}"), origin.clone(), Elem::Transition(t), mm);
        }
        // actions
        for (i, a) in tr.actions.iter().enumerate() {
            let mut mm = m.clone();
            mm.transitions[t].actions.remove(i);
            add("remove-action", format!("remove action {} of {d}", action_text(m, a)), origin.clone(), Elem::Transition(t), mm);
            if let Action::Assign { var, expr } = a {
                let mut mm = m.clone();
                mm.transitions[t].actions[i] = self_assign(m, *var, expr);
                add("assign-self", format!("assign {} to itself instead of `{}` ({d})", m.variables[*var].name, expr.src), origin.clone(), Elem::Transition(t), mm);
            }
        }
        // a timer whose delay is an expression: scale the value read when it is armed (ADR-SYS-AFTER-001)
        if let Trigger::Timer { delay: Some(e), .. } = &tr.trigger {
            for (f, label) in [(0.5, "0.5"), (2.0, "2")] {
                let mut mm = m.clone();
                let ast = Expr::Bin("*", Box::new(e.ast.clone()), Box::new(Expr::Lit(crate::expr::Value::Num(crate::expr::Quantity { v: f, dim: crate::units::Dim([0; 7]), temp: crate::expr::TempKind::Neutral }))));
                mm.transitions[t].trigger = Trigger::Timer { delay_seconds: 0.0, delay: Some(rebuild(e, ast)) };
                add("scale-after", format!("scale the delay `{}` of {d} by {label}", e.src), origin.clone(), Elem::Transition(t), mm);
            }
        }
        // timers
        if let Trigger::Timer { delay_seconds, .. } = tr.trigger.clone().into_timer().filter(|d| *d != 0.0).map(|d| Trigger::Timer { delay_seconds: d, delay: None }).unwrap_or(Trigger::Eventless) {
            for (f, label) in [(0.5, "0.5"), (2.0, "2")] {
                let mut mm = m.clone();
                mm.transitions[t].trigger = Trigger::Timer { delay_seconds: delay_seconds * f, delay: None };
                add("scale-after", format!("scale the delay of {d} by {label}"), origin.clone(), Elem::Transition(t), mm);
            }
        }
    }
    // swap the order of two transitions of one source with the same trigger, unless their guards cannot both hold
    for (i, j, disjoint) in swap_pairs(m) {
        if !disjoint {
            let a = &m.transitions[i];
            let mut mm = m.clone();
            mm.transitions.swap(i, j);
            for (k, t) in mm.transitions.iter_mut().enumerate() {
                t.id = k;
            }
            add("swap-order", swap_description(m, i, j), a.origin.clone(), Elem::Transition(i), mm);
        }
    }
    // the sends inside an activity a transition or state runs are the messages between machines (GH #510): losing one
    // is the interesting fault, and it belongs to whatever runs the activity
    let mut lose_sends = |what: String, origin: &Origin, elem: Elem, acts: &[Action]| {
        for a in acts {
            let Action::Behavior { target, .. } = a else { continue };
            let Some(prog) = m.behaviors.get(target) else { continue };
            for (uid, name, event) in prog.sends() {
                let mut mm = m.clone();
                mm.behaviors.insert(target.clone(), prog.without_send(uid));
                add("remove-send", format!("lose the send `{name}` ({event}) of `{target}`, run by {what}"), origin.clone(), elem, mm);
            }
        }
    };
    for tr in &m.transitions {
        let d = format!("t{} {} → {}", tr.id, m.states[tr.source].path, tr.target.map(|x| m.states[x].path.as_str()).unwrap_or("(internal)"));
        lose_sends(d, &tr.origin, Elem::Transition(tr.id), &tr.actions);
    }
    for s in &m.states {
        lose_sends(format!("the entry of {}", s.path), &s.origin, Elem::State(s.id), &s.entry);
        lose_sends(format!("the exit of {}", s.path), &s.origin, Elem::State(s.id), &s.exit);
    }
    // state entry / exit actions
    for s in &m.states {
        for (which, list) in [("entry", &s.entry), ("exit", &s.exit)] {
            for (i, a) in list.iter().enumerate() {
                let mut mm = m.clone();
                if which == "entry" {
                    mm.states[s.id].entry.remove(i);
                } else {
                    mm.states[s.id].exit.remove(i);
                }
                add("remove-action", format!("remove {which} action {} of {}", action_text(m, a), s.path), s.origin.clone(), Elem::State(s.id), mm);
                if let Action::Assign { var, expr } = a {
                    let mut mm = m.clone();
                    let n = self_assign(m, *var, expr);
                    if which == "entry" {
                        mm.states[s.id].entry[i] = n;
                    } else {
                        mm.states[s.id].exit[i] = n;
                    }
                    add("assign-self", format!("assign {} to itself instead of `{}` ({which} of {})", m.variables[*var].name, expr.src, s.path), s.origin.clone(), Elem::State(s.id), mm);
                }
            }
        }
    }
    for (id, b) in bounds {
        out[id].bound = Some(b);
    }
    out
}

/// The pairs of transitions of one source with the same trigger, as `(i, j, guards provably disjoint)`.
fn swap_pairs(m: &Machine) -> Vec<(usize, usize, bool)> {
    let mut out = Vec::new();
    for i in 0..m.transitions.len() {
        for j in i + 1..m.transitions.len() {
            let (a, b) = (&m.transitions[i], &m.transitions[j]);
            let same = a.source == b.source
                && match (&a.trigger, &b.trigger) {
                    (Trigger::Event { name: x, .. }, Trigger::Event { name: y, .. }) => x == y,
                    (Trigger::Eventless, Trigger::Eventless) => true,
                    _ => false,
                };
            if same {
                out.push((i, j, matches!((&a.guard, &b.guard), (Some(g), Some(h)) if provably_disjoint(&g.ast, &h.ast))));
            }
        }
    }
    out
}

fn swap_description(m: &Machine, i: usize, j: usize) -> String {
    format!("swap the order of t{i} and t{j} of {}", m.states[m.transitions[i].source].path)
}

/// A mutation that was not generated because it provably cannot change a run (GH #315).
#[derive(Debug, Clone, Serialize)]
pub struct Skipped {
    pub operator: &'static str,
    pub description: String,
    pub origin: Origin,
    pub reason: &'static str,
}

/// The `swap-order` mutations left out because the two guards cannot both hold.
pub fn skipped(m: &Machine) -> Vec<Skipped> {
    swap_pairs(m)
        .into_iter()
        .filter(|p| p.2)
        .map(|(i, j, _)| Skipped { operator: "swap-order", description: swap_description(m, i, j), origin: m.transitions[i].origin.clone(), reason: "guards disjoint" })
        .collect()
}

// ── equivalent literal shifts on a stepped variable (GH #315 b) ─────────────────────────────────────────────────────

/// The values a numeric variable can hold, flow-insensitively over every write the analysis knows of: `offset + k·step`
/// for an integer `k` (`step` 0: the one value `offset`), or [`Grid::Any`] when some write is not understood.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Grid {
    /// No value yet (the identity of [`Grid::join`]).
    Empty,
    On { step: i128, offset: i128 },
    Any,
}

/// Integers up to 2^53 are exact in an `f64`; the analysis assumes the run's arithmetic stays within them.
const EXACT: i128 = 1 << 53;

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Grid {
    fn on(step: i128, offset: i128) -> Grid {
        let step = step.abs();
        if step > EXACT || offset.abs() > EXACT {
            return Grid::Any;
        }
        Grid::On { step, offset: if step > 0 { offset.rem_euclid(step) } else { offset } }
    }

    fn of_number(v: f64) -> Grid {
        if v.is_finite() && v.fract() == 0.0 && v.abs() <= EXACT as f64 {
            Grid::on(0, v as i128)
        } else {
            Grid::Any
        }
    }

    fn of_value(v: &Value) -> Grid {
        match v {
            Value::Num(q) if q.temp == crate::expr::TempKind::Neutral => Grid::of_number(q.v),
            _ => Grid::Any,
        }
    }

    /// The smallest grid holding the values of both.
    fn join(self, o: Grid) -> Grid {
        match (self, o) {
            (Grid::Empty, x) | (x, Grid::Empty) => x,
            (Grid::On { step: s1, offset: o1 }, Grid::On { step: s2, offset: o2 }) => Grid::on(gcd(gcd(s1, s2), o1 - o2), o1),
            _ => Grid::Any,
        }
    }

    /// Whether `v` is one of the grid's values.
    fn holds(self, v: f64) -> bool {
        match self {
            Grid::Empty => false,
            Grid::Any => true,
            Grid::On { step, offset } => {
                if !(v.is_finite() && v.fract() == 0.0 && v.abs() <= EXACT as f64) {
                    return false;
                }
                let v = v as i128;
                if step == 0 {
                    v == offset
                } else {
                    (v - offset).rem_euclid(step) == 0
                }
            }
        }
    }

    /// Whether a grid value lies in the interval from `lo` to `hi` (`lo <= hi`) with the given end inclusions.
    fn meets(self, lo: f64, lo_in: bool, hi: f64, hi_in: bool) -> bool {
        let inside = |v: f64| (v > lo || (lo_in && v == lo)) && (v < hi || (hi_in && v == hi));
        if !(lo.abs() <= EXACT as f64 && hi.abs() <= EXACT as f64) {
            return true;
        }
        match self {
            Grid::Empty => false,
            Grid::Any => true,
            Grid::On { step: 0, offset } => inside(offset as f64),
            Grid::On { step, offset } => {
                // the first grid value at or after `lo`, then the one after it when `lo` itself is excluded
                let k = ((lo - offset as f64) / step as f64).floor() as i128;
                let mut v = offset + k * step;
                while (v as f64) < lo {
                    v += step;
                }
                if v as f64 == lo && !lo_in {
                    v += step;
                }
                inside(v as f64)
            }
        }
    }
}

/// The abstract value of an expression whose names `name` resolves: sums, differences, products, negation, `if`, `min`,
/// `max` and `abs` of grid values stay on a grid; anything else (division, other functions, a non-integer literal, a
/// temperature, an event field) is [`Grid::Any`].
fn abstract_value(e: &Expr, name: &dyn Fn(&str) -> Grid) -> Grid {
    let on = |g: Grid| match g {
        Grid::On { step, offset } => Some((step, offset)),
        _ => None,
    };
    let strict = |a: Grid, b: Grid, f: &dyn Fn((i128, i128), (i128, i128)) -> Grid| match (a, b) {
        (Grid::Empty, _) | (_, Grid::Empty) => Grid::Empty,
        _ => match (on(a), on(b)) {
            (Some(x), Some(y)) => f(x, y),
            _ => Grid::Any,
        },
    };
    match e {
        Expr::Lit(v) => Grid::of_value(v),
        Expr::Name(n) => name(n),
        Expr::Unary("-", a) => match abstract_value(a, name) {
            Grid::On { step, offset } => Grid::on(step, -offset),
            g => g,
        },
        Expr::Bin(op @ ("+" | "-"), a, b) => strict(abstract_value(a, name), abstract_value(b, name), &|(s1, o1), (s2, o2)| Grid::on(gcd(s1, s2), if *op == "+" { o1 + o2 } else { o1 - o2 })),
        // (s1·k1 + o1)(s2·k2 + o2) = s1·s2·k1·k2 + s1·o2·k1 + o1·s2·k2 + o1·o2
        Expr::Bin("*", a, b) => strict(abstract_value(a, name), abstract_value(b, name), &|(s1, o1), (s2, o2)| Grid::on(gcd(gcd(s1 * s2, s1 * o2), o1 * s2), o1 * o2)),
        Expr::If(_, a, b) => abstract_value(a, name).join(abstract_value(b, name)),
        Expr::Call(f, args) if (f == "min" || f == "max") && !args.is_empty() => args.iter().fold(Grid::Empty, |g, a| g.join(abstract_value(a, name))),
        Expr::Call(f, args) if f == "abs" && args.len() == 1 => match abstract_value(&args[0], name) {
            g @ Grid::On { step, offset } => g.join(Grid::on(step, -offset)),
            g => g,
        },
        _ => Grid::Any,
    }
}

/// The grid of every variable of the machine, over every write a single-machine run can make: the initial value and
/// every `assign` (transitions, entry, exit, initial effect). A variable a scenario sets from outside (`Given <var> is
/// <expr>`, an environment input) or an executable behaviour writes back (`out`/`inout`) is [`Grid::Any`]; so is one
/// written by an expression the analysis does not understand. A composite, whose bindings and plants also write
/// variables, is not analysed.
pub(crate) fn variable_grids(m: &Machine, scenarios: &[crate::sm_scen::Scenario]) -> Vec<Grid> {
    let mut grid: Vec<Grid> = m.variables.iter().map(|v| Grid::of_value(&v.value)).collect();
    let slot_of = |n: &str| m.variables.iter().position(|v| v.name == n);
    for prog in m.behaviors.values() {
        for s in prog.defs.first().map(|d| &d.slots[..]).unwrap_or_default().iter().filter(|s| s.kind == "out" || s.kind == "inout") {
            if let Some(i) = slot_of(&s.name) {
                grid[i] = Grid::Any;
            }
        }
    }
    // (slot, expression, the IR expression whose refs resolve its names)
    let mut writes: Vec<(usize, &Expr, &IrExpr)> = Vec::new();
    let mut acts: Vec<&Action> = m.initial_actions.iter().collect();
    for t in &m.transitions {
        acts.extend(t.actions.iter());
    }
    for s in &m.states {
        acts.extend(s.entry.iter().chain(s.exit.iter()));
    }
    for a in acts {
        if let Action::Assign { var, expr } = a {
            writes.push((*var, &expr.ast, expr));
        }
    }
    // a variable a scenario writes from outside (`Given <var> is <expr>`) is an environment input: the scenarios show
    // some of its values, not all the values it can take
    for st in scenarios.iter().flat_map(|sc| sc.steps.iter()) {
        if let Ok(crate::sm_scen::Cmd::Set(var, _)) = crate::sm_scen::parse_step(st.kw, &st.text) {
            if let Some(i) = slot_of(&var) {
                grid[i] = Grid::Any;
            }
        }
    }
    // a descending chain: every change divides a step or reaches Any, so this settles; the cap is a safety net
    for _ in 0..10_000 {
        let mut changed = false;
        for (i, e, ir) in &writes {
            let resolve = |n: &str| -> Grid {
                match ir.refs.iter().find(|r| r.name == n) {
                    Some(r) if ir.refs.iter().filter(|x| x.name == n).all(|x| x.kind == "var" && x.slot == r.slot) => r.slot.map_or(Grid::Any, |s| grid[s]),
                    _ => Grid::Any,
                }
            };
            let next = grid[*i].join(abstract_value(e, &resolve));
            if next != grid[*i] {
                grid[*i] = next;
                changed = true;
            }
        }
        if !changed {
            return grid;
        }
    }
    vec![Grid::Any; m.variables.len()]
}

/// `var OP literal` (or `literal OP var`) in `orig` whose literal `new` moved: the one place the two trees differ.
fn shifted_bound(ir: &IrExpr, orig: &Expr, new: &Expr) -> Option<BoundShift> {
    let var = |n: &str| -> Option<usize> {
        let mut refs = ir.refs.iter().filter(|r| r.name == n);
        let r = refs.next()?;
        (r.kind == "var" && refs.all(|x| x.kind == "var" && x.slot == r.slot)).then_some(r.slot).flatten()
    };
    let num = |e: &Expr| match e {
        Expr::Lit(Value::Num(q)) if q.temp == crate::expr::TempKind::Neutral => Some(q.v),
        _ => None,
    };
    match (orig, new) {
        (Expr::Bin(op, a, b), Expr::Bin(op2, a2, b2)) if op == op2 => {
            if let (Some(rel), Expr::Name(x), Expr::Name(x2), Some(from), Some(to)) = (swap_rel(op).map(|_| *op), &**a, &**a2, num(b), num(b2)) {
                if x == x2 && from != to {
                    return var(x).map(|v| BoundShift { var: v, op: rel, from, to });
                }
            }
            if let (Some(rel), Expr::Name(x), Expr::Name(x2), Some(from), Some(to)) = (mirror_rel(op), &**b, &**b2, num(a), num(a2)) {
                if x == x2 && from != to {
                    return var(x).map(|v| BoundShift { var: v, op: rel, from, to });
                }
            }
            if a == a2 {
                shifted_bound(ir, b, b2)
            } else if b == b2 {
                shifted_bound(ir, a, a2)
            } else {
                None
            }
        }
        (Expr::Unary(op, a), Expr::Unary(op2, a2)) if op == op2 => shifted_bound(ir, a, a2),
        (Expr::If(c, a, b), Expr::If(c2, a2, b2)) => {
            if a == a2 && b == b2 {
                shifted_bound(ir, c, c2)
            } else if c == c2 && b == b2 {
                shifted_bound(ir, a, a2)
            } else if c == c2 && a == a2 {
                shifted_bound(ir, b, b2)
            } else {
                None
            }
        }
        (Expr::Call(f, xs), Expr::Call(f2, ys)) if f == f2 && xs.len() == ys.len() => {
            let mut diff = xs.iter().zip(ys).filter(|(x, y)| x != y);
            match (diff.next(), diff.next()) {
                (Some((x, y)), None) => shifted_bound(ir, x, y),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Why `var OP from` and `var OP to` select the same values of the variable's grid, or `None` when some grid value
/// lies between them (or the grid is unknown). `<=`/`>` differ on `(lo, hi]`, `<`/`>=` on `[lo, hi)`, `==`/`!=` at
/// the two points.
pub(crate) fn equivalent_on_grid(b: &BoundShift, grid: Grid, name: &str) -> Option<String> {
    if !(b.from.abs() <= EXACT as f64 && b.to.abs() <= EXACT as f64) {
        // beyond exact integers (or not a number): claim nothing
        return None;
    }
    let (lo, hi) = (b.from.min(b.to), b.from.max(b.to));
    let differs = match b.op {
        "<=" | ">" => grid.meets(lo, false, hi, true),
        "<" | ">=" => grid.meets(lo, true, hi, false),
        "==" | "!=" => grid.holds(b.from) || grid.holds(b.to),
        _ => true,
    };
    let Grid::On { step, offset } = grid else { return None };
    if differs {
        return None;
    }
    let values = if step == 0 { format!("only the value {offset}") } else if offset == 0 { format!("only multiples of {step}") } else { format!("only values {offset} + k·{step}") };
    Some(format!("{name} takes {values}; `{name} {op} {}` and `{name} {op} {}` select the same ones", format_number(b.from), format_number(b.to), op = b.op))
}

fn action_text(m: &Machine, a: &Action) -> String {
    match a {
        Action::Assign { var, expr } => format!("`{} := {}`", m.variables[*var].name, expr.src),
        Action::Behavior { target, .. } => format!("`{target}`"),
        Action::Send { event, .. } => format!("`send {event}`"),
    }
}

fn self_assign(m: &Machine, var: usize, _old: &IrExpr) -> Action {
    let name = m.variables[var].name.clone();
    Action::Assign { var, expr: IrExpr { src: name.clone(), refs: vec![NameRef { name: name.clone(), kind: "var", slot: Some(var) }], ast: Expr::Name(name) } }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MutantResult {
    pub id: usize,
    pub operator: &'static str,
    pub description: String,
    pub origin: Origin,
    pub fate: &'static str,
    pub killed_by: Option<String>,
    pub closest: Option<String>,
    /// For an `equivalentSuspect`: why the mutant cannot change a run (GH #315).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equivalent: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Uncovered {
    pub states: Vec<String>,
    pub transitions: Vec<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MutReport {
    pub machine: String,
    pub machine_hash: String,
    pub scenarios: usize,
    pub score: f64,
    pub killed: usize,
    pub survived: usize,
    pub not_exercised: usize,
    /// Survivors that provably select the same values as the original (a literal shift between two values of a stepped
    /// variable, GH #315); not counted in the score.
    pub equivalent_suspect: usize,
    /// Mutations not generated because they provably cannot change a run (GH #315).
    pub skipped: Vec<Skipped>,
    pub mutants: Vec<MutantResult>,
    pub uncovered: Uncovered,
}

pub(crate) fn trace_distance(a: &[crate::sm_run::Step], b: &[crate::sm_run::Step]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x != y).count() + a.len().abs_diff(b.len())
}

/// Run the mutation analysis. `Err` when a scenario does not pass on the unmutated machine.
pub fn analyse(m: &Machine, scenarios: &[Scenario], opts: &Options) -> Result<MutReport, String> {
    let base: Vec<_> = scenarios.iter().map(|s| run_scenario(m, s, opts)).collect();
    if let Some(v) = base.iter().find(|v| v.status != Status::Pass) {
        return Err(format!("scenario '{}' does not pass on the unmutated machine: {}", v.scenario, v.message.clone().unwrap_or_default()));
    }
    let mut cov = Coverage::default();
    base.iter().for_each(|v| cov.merge(&v.coverage));
    let covered = |e: Elem| match e {
        Elem::Transition(t) => cov.transitions.contains(&t) || cov.conds.contains_key(&(t, 0)) || cov.conds.contains_key(&(t, 1)),
        Elem::State(s) => cov.states.contains(&s),
    };
    let (mut killed, mut survived, mut equiv, mut suspect) = (0, 0, 0, 0);
    let mut results = Vec::new();
    let grids = variable_grids(m, scenarios);
    for mu in generate(m) {
        let mut killer = None;
        let mut closest: Option<(usize, String)> = None;
        for (i, sc) in scenarios.iter().enumerate() {
            let v = run_scenario(&mu.machine, sc, opts);
            if v.status != Status::Pass {
                killer = Some(sc.title.clone());
                break;
            }
            let d = trace_distance(&v.trace, &base[i].trace);
            if d > 0 && closest.as_ref().is_none_or(|c| d > c.0) {
                closest = Some((d, sc.title.clone()));
            }
        }
        let equivalent = mu.bound.and_then(|b| equivalent_on_grid(&b, grids[b.var], &m.variables[b.var].name));
        let (fate, killed_by, closest) = match killer {
            Some(k) => {
                killed += 1;
                ("killed", Some(k), None)
            }
            None if closest.is_none() && !covered(mu.elem) => {
                equiv += 1;
                ("notExercised", None, None)
            }
            // only a survivor whose traces are identical to the original's on every scenario: a run that differed would
            // contradict the equivalence
            None if closest.is_none() && equivalent.is_some() => {
                suspect += 1;
                ("equivalentSuspect", None, None)
            }
            None => {
                survived += 1;
                ("survived", None, closest.map(|c| c.1))
            }
        };
        let equivalent = if fate == "equivalentSuspect" { equivalent } else { None };
        results.push(MutantResult { id: mu.id, operator: mu.operator, description: mu.description, origin: mu.origin, fate, killed_by, closest, equivalent });
    }
    let score = if killed + survived == 0 { 100.0 } else { 100.0 * killed as f64 / (killed + survived) as f64 };
    Ok(MutReport {
        machine: m.machine.clone(),
        machine_hash: m.hash.clone(),
        scenarios: scenarios.len(),
        score,
        killed,
        survived,
        not_exercised: equiv,
        equivalent_suspect: suspect,
        skipped: skipped(m),
        mutants: results,
        uncovered: Uncovered {
            states: m.states.iter().filter(|s| !cov.states.contains(&s.id)).map(|s| s.path.clone()).collect(),
            transitions: m.transitions.iter().filter(|t| !cov.transitions.contains(&t.id)).map(|t| t.id).collect(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{abstract_value, equivalent_on_grid, provably_disjoint, BoundShift, Grid};
    use crate::expr::parse;

    fn on(step: i128, offset: i128) -> Grid {
        Grid::on(step, offset)
    }

    fn eq(op: &'static str, from: f64, to: f64, g: Grid) -> bool {
        equivalent_on_grid(&BoundShift { var: 0, op, from, to }, g, "x").is_some()
    }

    #[test]
    fn complementary_comparisons_of_the_same_operands_are_disjoint() {
        // GH #315 (a): the operands need not be literals
        assert!(disjoint("s.p >= p", "s.p < p"));
        assert!(disjoint("s.p <= p", "s.p > p"));
        assert!(disjoint("p > s.p", "s.p >= p"), "mirrored");
        assert!(disjoint("x == y", "y != x"), "mirrored equality");
        assert!(disjoint("v <= 850 and s.p > b", "v <= 850 and s.p <= b"));
        assert!(!disjoint("s.p >= p", "s.p <= p"), "both hold when equal");
        assert!(!disjoint("s.p > p", "s.p < q"), "different operands");
        assert!(!disjoint("s.p > p", "p > s.p + 0"), "not syntactically the same operand");
    }

    #[test]
    fn a_shift_is_equivalent_only_when_no_grid_value_lies_between_the_bounds() {
        // GH #315 (b): x in {…, 800, 850, 900, …}
        let g = on(50, 0);
        // `<=` and `>` differ on (lo, hi]
        assert!(eq("<=", 850.0, 851.0, g), "x <= 851 adds nothing: 851 is not a grid value");
        assert!(!eq("<=", 850.0, 849.0, g), "x <= 849 drops 850");
        assert!(eq(">", 850.0, 851.0, g));
        assert!(!eq(">", 850.0, 849.0, g), "x > 849 adds 850");
        // `<` and `>=` differ on [lo, hi)
        assert!(!eq("<", 850.0, 851.0, g), "x < 851 adds 850");
        assert!(eq("<", 850.0, 849.0, g), "x < 849 drops nothing: 849 is not a grid value");
        assert!(eq(">=", 850.0, 849.0, g), "x >= 849 adds nothing: 849 is not a grid value");
        assert!(!eq(">=", 850.0, 851.0, g), "x >= 851 drops 850");
        // ==/!= differ at the two points
        assert!(!eq("==", 850.0, 851.0, g));
        assert!(eq("!=", 849.0, 848.0, g));
        // a bound off the grid: neither direction reaches a grid value
        assert!(eq("<=", 875.0, 876.0, g) && eq("<=", 875.0, 874.0, g) && eq("<", 875.0, 876.0, g) && eq("<", 875.0, 874.0, g));
        // an offset grid: x in {…, 825, 875, …}
        assert!(eq("<=", 850.0, 851.0, on(50, 25)) && eq("<=", 850.0, 849.0, on(50, 25)));
        assert!(!eq("<=", 875.0, 874.0, on(50, 25)));
        // a constant and a step of 1
        assert!(eq("<", 850.0, 851.0, on(0, 7)) && !eq("<", 8.0, 7.0, on(0, 7)));
        assert!(!eq("<=", 850.0, 851.0, on(1, 0)));
        // a decimal shift between two integers
        assert!(eq("<=", 0.5, 0.6, on(1, 0)) && !eq("<=", 0.9, 1.0, on(1, 0)));
        // negative bounds
        assert!(eq("<=", -850.0, -849.0, g) && !eq("<=", -850.0, -851.0, g));
        // an unknown variable is never equivalent, nor is a bound beyond exact integers
        assert!(!eq("<=", 850.0, 851.0, Grid::Any));
        assert!(!eq("==", 1e300, 1e300 + 1e284, g) && !eq("<=", f64::NAN, 1.0, g));
    }

    #[test]
    fn arithmetic_keeps_values_on_the_grid_and_anything_else_is_unknown() {
        let vars = |n: &str| match n {
            "x" => on(50, 0),
            "d" => on(2, 1),
            _ => Grid::Any,
        };
        let a = |src: &str| abstract_value(&parse(src).unwrap(), &vars);
        assert_eq!(a("x + 50"), on(50, 0));
        assert_eq!(a("x - 25"), on(50, 25));
        assert_eq!(a("x + d * 5"), on(10, 5), "d is odd: d·5 ∈ 5 + 10k");
        assert_eq!(a("0 - d"), on(2, 1));
        assert_eq!(a("-x"), on(50, 0));
        assert_eq!(a("x * d"), on(50, 0));
        assert_eq!(a("if d > 0 then 100 else 250"), on(150, 100));
        assert_eq!(a("max(x, 125)"), on(25, 0));
        assert_eq!(a("abs(x - 25)"), on(50, 25));
        assert_eq!(a("x / 2"), Grid::Any);
        assert_eq!(a("x + 0.5"), Grid::Any);
        assert_eq!(a("x + s.p"), Grid::Any);
        assert_eq!(on(50, 0).join(on(0, 7)), on(1, 0));
        assert_eq!(on(0, 200).join(on(0, 600)), on(400, 200));
    }

    fn disjoint(a: &str, b: &str) -> bool {
        provably_disjoint(&parse(a).unwrap(), &parse(b).unwrap())
    }

    #[test]
    fn complementary_guards_are_disjoint_overlapping_or_unrelated_ones_are_not() {
        // GH #315
        assert!(disjoint("x <= 850", "x > 850"));
        assert!(disjoint("x < 5", "x >= 5"));
        assert!(disjoint("x == 1", "x != 1"));
        assert!(disjoint("x == 1", "x == 2"));
        assert!(disjoint("850 < x", "x <= 850"));
        assert!(disjoint("a > 0 and x <= 850", "x > 850 and b > 0"));
        assert!(!disjoint("x <= 850", "x >= 850"), "both hold at 850");
        assert!(!disjoint("x < 5", "x > 3"));
        assert!(!disjoint("x <= 850", "y > 850"), "different subjects");
        assert!(!disjoint("a > 0", "b > 0"));
        assert!(!disjoint("x <= 850 or y", "x > 850"), "an or is not a conjunct");
    }
}
