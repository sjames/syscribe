//! Executable Gherkin scenarios for composites (REQ-TRS-SYSCOMP-001): the closed vocabulary of a part-qualified
//! step language, and running a scenario against a [`SystemModel`] to a verdict.
//!
//! * `Given <part> is in state <State>` · `Given <part>.<variable> is <expression>`
//! * `When <part> receives <Event> [via <port>] [with <field> = <expression>, …]` · `When <part>.<variable> becomes <expression>` · `When <duration> elapses`
//! * `Then <part> is in state <State>` · `Then <expression over <part>.<variable>>` · `Then <part> sent <Event> [via <port>]` · `Then <part> did not send <Event> [via <port>]`
//! * `Given|When fault <id> is injected` · `When fault <id> is cleared` (REQ-TRS-FAULT-001: an `FMEAEntry` or `FaultTreeEvent` with an `injection:`)
//! * `Then <part> ran action <A> [once | twice | <n> time[s]]` · `Then <part> did not run action <A>` ·
//!   `Then <part> ran the actions <A>, <B> in this order`, each `[since the start]`, and the unqualified forms of
//!   [`crate::sm_scen`], whose action is looked up in every part (GH #635)
//! * `Then <name> holds` · `Then within <duration>: <property>` · `Then always <property>` · `Then from now on <property>` ·
//!   `Then never <property>` (GH #342), where a property is an expression or `<name> holds` for a `Where <name> is …`

use std::collections::BTreeSet;

use crate::expr::{self, Value};
use crate::sm_run::Options;
use crate::sm_scen::{find_unquoted, split_top, Clause, GStep, Kw, RanCheck, Scenario, Status, Verdict};
use crate::system_run::{System, SystemModel};

#[derive(Debug, Clone, PartialEq)]
pub enum SCmd {
    InState(String, String),
    Set(String, String, String),
    Receive { part: String, event: String, via: Option<String>, fields: Vec<(String, String)> },
    Elapse(String),
    ExpectState(String, String),
    Expect(String),
    Sent { part: String, event: String, via: Option<String>, negate: bool },
    /// Inject (`true`) or clear (`false`) the fault of an FMEA row or fault-tree event.
    Fault { id: String, inject: bool },
    /// A property checked now or over the rest of the run (GH #342).
    Holds { when: Temporal, prop: PropRef },
    /// An action step (GH #635): over the actions `part`'s machine ran, or, with no part, the one part whose machine
    /// runs the named actions.
    Ran { part: Option<String>, names: Vec<String>, check: RanCheck, since_start: bool },
}

/// When a property must hold (GH #342).
#[derive(Debug, Clone, PartialEq)]
pub enum Temporal {
    /// At this instant (`Then <name> holds`).
    Now,
    /// At some settled instant no later than the duration from now, and at every settled instant after that.
    Within(String),
    /// At every settled instant from now on (`always`, `from now on`).
    Always,
    /// At no settled instant from now on.
    Never,
}

/// A property: an expression, or a named one (`Where <name> is …`).
#[derive(Debug, Clone, PartialEq)]
pub enum PropRef {
    Expr(String),
    Named(String),
}

impl PropRef {
    fn parse(t: &str) -> Result<PropRef, String> {
        let t = t.trim();
        let lower = t.to_ascii_lowercase();
        if let Some(name) = lower.strip_suffix(" holds").map(|_| t[..t.len() - " holds".len()].trim()) {
            if name.is_empty() {
                return Err("`<name> holds` needs a name".into());
            }
            return Ok(PropRef::Named(name.to_string()));
        }
        expr::parse(t).map(|_| PropRef::Expr(t.to_string())).map_err(|e| format!("`{t}` is not an expression or `<name> holds`: {e}"))
    }
}

/// `within <duration>: <property>`, or `within <duration> <name> holds` (the longest prefix that is an expression is
/// the duration).
fn parse_within(rest: &str) -> Result<SCmd, String> {
    if let Some(i) = find_unquoted(rest, ":") {
        let d = rest[..i].trim();
        expr::parse(d).map_err(|e| format!("`{d}` is not a duration: {e}"))?;
        return Ok(SCmd::Holds { when: Temporal::Within(d.to_string()), prop: PropRef::parse(&rest[i + 1..])? });
    }
    let words: Vec<&str> = rest.split_whitespace().collect();
    for k in (1..words.len()).rev() {
        let d = words[..k].join(" ");
        if expr::parse(&d).is_ok() {
            if let Ok(prop @ PropRef::Named(_)) = PropRef::parse(&words[k..].join(" ")) {
                return Ok(SCmd::Holds { when: Temporal::Within(d), prop });
            }
        }
    }
    Err("`within <duration>: <property>` or `within <duration> <name> holds`".into())
}

fn word(s: &str) -> bool {
    !s.is_empty() && !s.contains(char::is_whitespace)
}

fn qualified(s: &str) -> Option<(String, String)> {
    let (p, v) = s.split_once('.')?;
    (word(p) && word(v)).then(|| (p.to_string(), v.to_string()))
}

/// A part-qualified action step (GH #635): `<part> ran action <A> [<count>]`, `<part> did not run action <A>` or
/// `<part> ran the actions <A>, <B> in this order`, each `[since the start]`. `None` when `t` is not one, `Err` when it
/// is one but malformed.
pub(crate) fn parse_part_ran(kw: Kw, t: &str) -> Option<Result<SCmd, String>> {
    use crate::sm_scen::{action_name_ok, parse_action_list, parse_ran_count, strip_since_start};
    let lower = t.to_ascii_lowercase();
    // `ran action` is a word of its own (`ran actions A, B` is not the single form)
    let ends_word = |i: usize, f: &str| f.ends_with(' ') || lower[i + f.len()..].chars().next().is_none_or(char::is_whitespace);
    let (i, form) = [" did not run action", " ran the actions ", " ran action"].iter().find_map(|f| find_unquoted(&lower, f).filter(|i| ends_word(*i, f)).map(|i| (i, *f)))?;
    Some((|| {
        if kw != Kw::Then {
            return Err("`<part> ran action <A>` / `did not run action` / `ran the actions <A>, <B> in this order` are Then steps".to_string());
        }
        let part = t[..i].trim();
        if !word(part) {
            return Err(format!("'{part}' is not a part name"));
        }
        let (body, since_start) = strip_since_start(&t[i + form.len()..]);
        let body = body.trim();
        let part = Some(part.to_string());
        match form {
            " ran the actions " => {
                let Some(rest) = body.to_ascii_lowercase().strip_suffix(" in this order").map(|r| &body[..r.len()]) else {
                    return Err("`<part> ran the actions <A>, <B>[, …] in this order [since the start]`".into());
                };
                Ok(SCmd::Ran { part, names: parse_action_list(rest, "<part> ran the actions … in this order", "<part> ran action <A>")?, check: RanCheck::InOrder, since_start })
            }
            _ => {
                let (n, tail) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
                if n.contains(',') {
                    return Err("one action per step; for an order write `<part> ran the actions <A>, <B> in this order`".into());
                }
                if !action_name_ok(n) {
                    return Err("`<part> ran action <A>` needs an action name".into());
                }
                if form == " did not run action" {
                    if !tail.trim().is_empty() {
                        return Err(format!("`<part> did not run action <A> [since the start]`: unexpected `{}`", tail.trim()));
                    }
                    return Ok(SCmd::Ran { part, names: vec![n.to_string()], check: RanCheck::NotRun, since_start });
                }
                Ok(SCmd::Ran { part, names: vec![n.to_string()], check: parse_ran_count(tail)?, since_start })
            }
        }
    })())
}

/// The one part whose machine runs every action of `names` (an action step with no part, GH #635), or why there is
/// none: no part runs one of them, they are run by different parts, or more than one part runs them all.
fn part_running(model: &SystemModel, names: &[String]) -> Result<usize, String> {
    use crate::sm_scen::{action_catalog, action_hits, short_name};
    let parts: Vec<(usize, Vec<(String, Vec<String>)>)> = model.machines.iter().enumerate().filter_map(|(i, m)| m.as_ref().map(|m| (i, action_catalog(m)))).collect();
    let name_of = |i: usize| model.spec.instances[i].name.as_str();
    let runs = |n: &str| -> Vec<&str> { parts.iter().filter(|(_, c)| !action_hits(c, n).is_empty()).map(|(i, _)| name_of(*i)).collect() };
    let all: Vec<usize> = parts.iter().filter(|(_, c)| names.iter().all(|n| !action_hits(c, n).is_empty())).map(|(i, _)| *i).collect();
    let (what, form) = if names.len() == 1 { (format!("'{}'", names[0]), format!("<part> ran action {}", names[0])) } else { (format!("the actions {}", names.join(", ")), format!("<part> ran the actions {} in this order", names.join(", "))) };
    match all.as_slice() {
        [one] => Ok(*one),
        [] => match names.iter().find(|n| runs(n).is_empty()) {
            Some(n) => Err(format!(
                "no part runs action '{n}'; {}",
                if parts.is_empty() {
                    "no part has a state machine".to_string()
                } else {
                    parts.iter().map(|(i, c)| format!("{} runs {}", name_of(*i), if c.is_empty() { "no action".to_string() } else { c.iter().map(|(id, _)| short_name(c, id)).collect::<Vec<_>>().join(", ") })).collect::<Vec<_>>().join("; ")
                }
            )),
            None => Err(format!(
                "{what} are not run by one part ({}); an order is judged within one part: write `{form}`",
                names.iter().map(|n| format!("{n}: {}", runs(n).join(", "))).collect::<Vec<_>>().join("; ")
            )),
        },
        many => Err(format!("{what} {} run by {} parts: {}; write `{form}`", if names.len() == 1 { "is" } else { "are" }, many.len(), many.iter().map(|i| name_of(*i)).collect::<Vec<_>>().join(", "))),
    }
}

/// Parse one step; `Err` is the reason it is outside the vocabulary (`E886`).
pub fn parse_step(kw: Kw, text: &str) -> Result<SCmd, String> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("fault ") && (lower.ends_with(" is injected") || lower.ends_with(" is cleared")) {
        let rest = t["fault ".len()..].trim();
        let rl = rest.to_ascii_lowercase();
        for (suffix, inject) in [(" is injected", true), (" is cleared", false)] {
            if let Some(id) = rl.strip_suffix(suffix).map(|_| rest[..rest.len() - suffix.len()].trim()) {
                if !word(id) {
                    return Err(format!("'{id}' is not a fault id"));
                }
                return match (inject, kw) {
                    (_, Kw::Then) => Err("`fault … is injected/cleared` is a Given or When step".into()),
                    (false, Kw::Given) => Err("`fault … is cleared` is a When step".into()),
                    _ => Ok(SCmd::Fault { id: id.to_string(), inject }),
                };
            }
        }
        return Err("`fault <id> is injected` or `fault <id> is cleared`".into());
    }
    for (head, when) in [("within ", None), ("always ", Some(Temporal::Always)), ("from now on ", Some(Temporal::Always)), ("never ", Some(Temporal::Never))] {
        if lower.starts_with(head) {
            if kw != Kw::Then {
                return Err(format!("`{}` is a Then step", head.trim()));
            }
            let rest = &t[head.len()..];
            return match when {
                None => parse_within(rest),
                Some(when) => Ok(SCmd::Holds { when, prop: PropRef::parse(rest)? }),
            };
        }
    }
    if let Some(r) = parse_part_ran(kw, t) {
        return r;
    }
    match crate::sm_scen::parse_ran(kw, t) {
        Some(Ok(crate::sm_scen::Cmd::Ran { names, check, since_start })) => return Ok(SCmd::Ran { part: None, names, check, since_start }),
        Some(Err(e)) => return Err(e),
        _ => {}
    }
    if kw == Kw::Then && lower.ends_with(" holds") {
        return Ok(SCmd::Holds { when: Temporal::Now, prop: PropRef::parse(t)? });
    }
    if let Some(i) = find_unquoted(&lower, " is in state ") {
        let (part, state) = (t[..i].trim(), t[i + " is in state ".len()..].trim().trim_matches(['"', '\'']).replace('/', "."));
        if !word(part) || state.is_empty() {
            return Err("`is in state` is `<part> is in state <State>`".into());
        }
        return match kw {
            Kw::Given => Ok(SCmd::InState(part.to_string(), state)),
            Kw::Then => Ok(SCmd::ExpectState(part.to_string(), state)),
            Kw::When => Err("`is in state` is a Given or Then step".into()),
        };
    }
    for suffix in [" elapses", " elapse"] {
        if kw == Kw::When && lower.ends_with(suffix) {
            let d = t[..t.len() - suffix.len()].trim();
            return expr::parse(d).map(|_| SCmd::Elapse(d.to_string())).map_err(|e| format!("`{d}` is not a duration: {e}"));
        }
    }
    if let Some(i) = find_unquoted(&lower, " receives ") {
        if kw != Kw::When {
            return Err("`receives` is a When step".into());
        }
        let part = t[..i].trim();
        if !word(part) {
            return Err(format!("'{part}' is not a part name"));
        }
        let mut rest = t[i + " receives ".len()..].trim();
        let (event, tail) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        if event.is_empty() {
            return Err("`receives` needs an event".into());
        }
        rest = tail.trim();
        let mut via = None;
        if let Some(r) = rest.strip_prefix("via ") {
            let (p, tail) = r.trim().split_once(char::is_whitespace).unwrap_or((r.trim(), ""));
            if p.is_empty() {
                return Err("`via` needs a port".into());
            }
            via = Some(p.to_string());
            rest = tail.trim();
        }
        let mut fields = Vec::new();
        if !rest.is_empty() {
            let Some(list) = rest.strip_prefix("with ") else { return Err(format!("expected `with <field> = <expression>`, got `{rest}`")) };
            for f in split_top(list) {
                let Some((k, v)) = f.split_once('=') else { return Err(format!("payload `{f}` is not <field> = <expression>")) };
                expr::parse(v.trim()).map_err(|e| format!("payload value `{}`: {e}", v.trim()))?;
                fields.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        return Ok(SCmd::Receive { part: part.to_string(), event: event.to_string(), via, fields });
    }
    for (sep, negate) in [(" did not send ", true), (" sent ", false)] {
        if let Some(i) = find_unquoted(&lower, sep) {
            if kw != Kw::Then {
                return Err("`sent` / `did not send` are Then steps".into());
            }
            let part = t[..i].trim();
            let mut it = t[i + sep.len()..].split_whitespace();
            let (Some(event), true) = (it.next(), word(part)) else { return Err("`<part> sent <Event> [via <port>]`".into()) };
            let via = match (it.next(), it.next(), it.next()) {
                (None, _, _) => None,
                (Some("via"), Some(p), None) => Some(p.to_string()),
                _ => return Err("expected `via <port>` after the event".into()),
            };
            return Ok(SCmd::Sent { part: part.to_string(), event: event.to_string(), via, negate });
        }
    }
    if let Some(i) = find_unquoted(&lower, " becomes ") {
        if kw != Kw::When {
            return Err("`becomes` is a When step".into());
        }
        let (var, e) = (t[..i].trim(), t[i + " becomes ".len()..].trim());
        let Some((p, v)) = qualified(var) else { return Err(format!("'{var}' is not `<part>.<variable>`")) };
        return expr::parse(e).map(|_| SCmd::Set(p, v, e.to_string())).map_err(|x| format!("`{e}`: {x}"));
    }
    match kw {
        Kw::Given => {
            if let Some(i) = find_unquoted(&lower, " is ") {
                let (var, e) = (t[..i].trim(), t[i + 4..].trim());
                if let Some((p, v)) = qualified(var) {
                    return expr::parse(e).map(|_| SCmd::Set(p, v, e.to_string())).map_err(|x| format!("`{e}`: {x}"));
                }
            }
            Err("a Given step is `<part> is in state <State>` or `<part>.<variable> is <expression>`".into())
        }
        Kw::Then => expr::parse(t).map(|_| SCmd::Expect(t.to_string())).map_err(|e| format!("`{t}` is not an expression: {e}")),
        Kw::When => Err("a When step is `<part> receives <Event> [via <port>] [with …]`, `<part>.<variable> becomes <expression>` or `<duration> elapses`".into()),
    }
}

/// `E886` findings of a composite TestCase body: `(line, message)` for each step outside the vocabulary.
pub fn vocabulary_findings(doc: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for sc in crate::sm_scen::extract_scenarios(doc) {
        if sc.steps.is_empty() {
            out.push((0, format!("scenario '{}': the scenario has no steps", sc.title)));
        }
        for (line, e) in &sc.prop_errors {
            if seen.insert((*line, String::new())) {
                out.push((*line, format!("scenario '{}': {e}", sc.title)));
            }
        }
        for st in &sc.steps {
            if seen.insert((st.line, st.text.clone())) {
                match parse_step(st.kw, &st.text) {
                    Err(e) => out.push((st.line, format!("scenario '{}': step `{}` is outside the executable vocabulary: {e}", sc.title, st.text))),
                    Ok(SCmd::Holds { prop: PropRef::Named(n), .. }) if !sc.props.iter().any(|p| p.name.eq_ignore_ascii_case(&n)) => {
                        out.push((st.line, format!("scenario '{}': step `{}` names no property: there is no `Where {n} is <expression>`", sc.title, st.text)))
                    }
                    Ok(_) => {}
                }
            }
        }
    }
    out
}

/// REQ-TRS-DATA-004 (GH #571): `E935` findings of a composite TestCase body, `(line, message)`, for each literal value of
/// a `<part> receives <Event> via <port> with <field> = <value>` step that lies outside the `range:` of the
/// `AttributeDef` typing that field of the event's `ItemDef` (the port typed by a `PortDef`). Without `via` the port, and
/// so the field's type, is not known, and the step is not checked; nor is a value that is an expression.
pub fn payload_range_findings(elements: &[crate::element::RawElement], resolver: &crate::resolver::Resolver, spec: &crate::system::SystemSpec, doc: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut ctx: Option<crate::port_types::Ctx> = None;
    for sc in crate::sm_scen::extract_scenarios(doc) {
        for st in &sc.steps {
            let Ok(SCmd::Receive { part, event, via: Some(port), fields }) = parse_step(st.kw, &st.text) else { continue };
            if fields.is_empty() {
                continue;
            }
            let Some(def) = spec.instance(&part).and_then(|i| resolver.resolve_ref(elements, &spec.instances[i].def)) else { continue };
            let ctx = ctx.get_or_insert_with(|| crate::port_types::Ctx::new(elements));
            let Some(known) = crate::port_types::port_event_fields(elements, resolver, ctx, def, &port, &event) else { continue };
            for (k, v) in &fields {
                let Some(why) = known.iter().find(|f| &f.name == k).and_then(|f| f.range_violation(elements, resolver, v)) else { continue };
                // an outline's rows repeat the step's line with different values
                if seen.insert((st.line, k.clone(), v.clone())) {
                    out.push((st.line, format!("{part} receives {event} via {port}: payload '{k}': {why}")));
                }
            }
        }
    }
    out
}

/// Run one scenario on a fresh system.
pub fn run_system_scenario(model: &SystemModel, sc: &Scenario, opts: &Options) -> Verdict {
    run_system_scenario_faulted(model, sc, opts, &[])
}

/// A property checked at every settled instant from the step that set it to the end of the run (GH #342).
struct Monitor {
    prop: PropRef,
    kind: MKind,
}

enum MKind {
    /// Reached no later than `deadline`, and kept from then on.
    Within { deadline: f64, dur: String, reached: Option<f64> },
    Always,
    Never,
}

fn eval_bool(sys: &System, src: &str, what: &str) -> Result<bool, String> {
    match sys.eval_qualified(src)? {
        Value::Bool(b) => Ok(b),
        v => Err(format!("{what} is a {}, not a boolean", v.kind())),
    }
}

/// Evaluate a property now: whether it holds, and what was checked (the clause in force for a named property). A
/// degraded clause is added to `used` only when it carried the verdict: it holds while the full property does not.
/// `degradable` is false for `never`, where a weaker property would make the check stricter: the full property
/// judges it.
fn eval_prop(sys: &System, sc: &Scenario, prop: &PropRef, degradable: bool, used: &mut BTreeSet<String>) -> Result<(bool, String), String> {
    match prop {
        PropRef::Expr(e) => {
            let what = format!("`{e}`");
            Ok((eval_bool(sys, e, &what)?, what))
        }
        PropRef::Named(n) => {
            let Some(p) = sc.props.iter().find(|p| p.name.eq_ignore_ascii_case(n)) else {
                return Err(format!("no property '{n}' (`Where {n} is <expression>`)"));
            };
            let full_what = format!("'{}' (`{}`)", p.name, p.expr);
            let clause = if degradable { Some(p.clause(&sys.active_faults())?) } else { None };
            match clause {
                Some(Clause::Degraded(x)) => {
                    let what = format!("'{}' as degraded by `{}` (`{}`)", p.name, x.label(), x.expr);
                    let holds = eval_bool(sys, &x.expr, &what)?;
                    if holds && !eval_bool(sys, &p.expr, &full_what)? {
                        used.insert(format!("'{}': {}", p.name, x.label()));
                    }
                    Ok((holds, what))
                }
                _ => Ok((eval_bool(sys, &p.expr, &full_what)?, full_what)),
            }
        }
    }
}

fn secs(t: f64) -> String {
    format!("{} s", crate::sm_run::quantise(t))
}

/// Check every monitor at the instant the system has settled at.
fn check(sys: &System, sc: &Scenario, monitors: &mut [Monitor], used: &mut BTreeSet<String>) -> Result<(), (Status, String)> {
    let now = sys.time();
    for m in monitors.iter_mut() {
        let (holds, what) = eval_prop(sys, sc, &m.prop, !matches!(m.kind, MKind::Never), used).map_err(|e| (Status::Error, e))?;
        let fail = |msg: String| Err((Status::Fail, msg));
        match &mut m.kind {
            MKind::Within { deadline, dur, reached } => match (*reached, holds) {
                (None, true) => *reached = Some(now),
                (None, false) if now >= *deadline - 1e-9 => return fail(format!("{what} is not reached within {dur} (by t = {})", secs(*deadline))),
                (Some(at), false) => return fail(format!("{what} was reached at t = {} but no longer holds at t = {}", secs(at), secs(now))),
                _ => {}
            },
            MKind::Always if !holds => return fail(format!("{what} does not hold at t = {}", secs(now))),
            MKind::Never if holds => return fail(format!("{what} holds at t = {}, and must never", secs(now))),
            _ => {}
        }
    }
    Ok(())
}

/// Advance the clock, checking the monitors at every settled instant; stops at the first violation.
fn advance_checked(sys: &mut System, sc: &Scenario, by: f64, monitors: &mut [Monitor], used: &mut BTreeSet<String>) -> Result<(), (Status, String)> {
    let mut failed = None;
    sys.advance_with(by, &mut |s| match check(s, sc, monitors, used) {
        Ok(()) => true,
        Err(e) => {
            failed = Some(e);
            false
        }
    });
    match failed {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Run one scenario on a fresh system with the faults of `faults` (analysis element ids) injected before its first step.
pub fn run_system_scenario_faulted(model: &SystemModel, sc: &Scenario, opts: &Options, faults: &[String]) -> Verdict {
    let mut sys = System::new(model, opts.clone());
    let injected: Result<(), String> = faults.iter().try_for_each(|f| sys.inject(f).map_err(|e| format!("injecting {f}: {e}")));
    let steps: Vec<String> = sc.steps.iter().map(|s: &GStep| format!("{} {}", match s.kw { Kw::Given => "Given", Kw::When => "When", Kw::Then => "Then" }, s.text)).collect();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut monitors: Vec<Monitor> = Vec::new();
    let done = |sys: &System, used: &BTreeSet<String>, status: Status, message: Option<String>| Verdict {
        degraded: used.iter().cloned().collect(),
        scenario: sc.title.clone(),
        outline: sc.outline.clone(),
        status,
        message,
        steps: steps.clone(),
        trace: sys
            .trace()
            .into_iter()
            .map(|(part, mut s)| {
                s.cause = format!("[{part}] {}", s.cause);
                s
            })
            .collect(),
        coverage: Default::default(),
        act_coverage: Default::default(),
        part_coverage: sys.part_coverage(),
        plants: sys.plant_provenance(),
        messages: sys.fault_events().iter().cloned().chain(sys.messages().iter().map(|m| sys.describe(m))).collect(),
    };
    if let Err(e) = injected {
        return done(&sys, &used, Status::Error, Some(e));
    }
    if let Some(e) = sys.error() {
        return done(&sys, &used, Status::Error, Some(e));
    }
    if sc.steps.is_empty() {
        return done(&sys, &used, Status::Error, Some("the scenario has no steps".into()));
    }
    // the actions an action step judges (GH #635), per part: those run since the first of the latest consecutive When
    // steps (the whole run before the first When)
    let (mut window, mut opened_by, mut prev_kw): (Vec<usize>, Option<usize>, Option<Kw>) = (Vec::new(), None, None);
    for (i, st) in sc.steps.iter().enumerate() {
        let label = format!("step {} (`{}`)", i + 1, steps[i]);
        if st.kw == Kw::When && prev_kw != Some(Kw::When) {
            window = (0..model.spec.instances.len()).map(|p| sys.ran_of(p).len()).collect();
            opened_by = Some(i);
        }
        prev_kw = Some(st.kw);
        let cmd = match parse_step(st.kw, &st.text) {
            Ok(c) => c,
            Err(e) => return done(&sys, &used, Status::Error, Some(format!("{label}: {e}"))),
        };
        let eval = |sys: &System, src: &str| sys.eval_qualified(src);
        let applied: Result<(), String> = match &cmd {
            SCmd::InState(p, s) => {
                sys.force(p, s);
                Ok(())
            }
            SCmd::Set(p, v, e) => eval(&sys, e).map(|val| sys.set(p, v, val)),
            SCmd::Receive { part, event, via, fields } => fields
                .iter()
                .map(|(k, v)| eval(&sys, v).map(|x| (k.clone(), x)))
                .collect::<Result<Vec<_>, _>>()
                .map(|p| {
                    let p: Vec<(&str, Value)> = p.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                    sys.receive(part, via.as_deref(), event, &p);
                }),
            SCmd::Elapse(d) => match eval(&sys, d) {
                Ok(Value::Num(q)) if expr::unit_scale("s").map(|x| x.1) == Some(q.dim) && q.v >= 0.0 => {
                    if let Err((status, m)) = advance_checked(&mut sys, sc, q.v, &mut monitors, &mut used) {
                        return done(&sys, &used, status, Some(format!("{label}: {m}")));
                    }
                    Ok(())
                }
                Ok(v) => Err(format!("`{d}` is a {}, not a non-negative duration", v.kind())),
                Err(e) => Err(e),
            },
            SCmd::ExpectState(p, s) => match sys.holds_state(p, s) {
                Ok(true) => Ok(()),
                Ok(false) => return done(&sys, &used, Status::Fail, Some(format!("{label}: expected {p} in state {s}, it is in {}", sys.active(p).unwrap_or_default().join(", ")))),
                Err(e) => Err(e),
            },
            SCmd::Expect(e) => match eval(&sys, e) {
                Ok(Value::Bool(true)) => Ok(()),
                Ok(Value::Bool(false)) => return done(&sys, &used, Status::Fail, Some(format!("{label}: `{e}` is false"))),
                Ok(v) => Err(format!("`{e}` is a {}, not a boolean", v.kind())),
                Err(x) => Err(x),
            },
            SCmd::Fault { id, inject } => if *inject { sys.inject(id) } else { sys.clear_fault(id) },
            SCmd::Holds { when: Temporal::Now, prop } => match eval_prop(&sys, sc, prop, true, &mut used) {
                Ok((true, _)) => Ok(()),
                Ok((false, what)) => return done(&sys, &used, Status::Fail, Some(format!("{label}: {what} does not hold"))),
                Err(e) => return done(&sys, &used, Status::Error, Some(format!("{label}: {e}"))),
            },
            SCmd::Holds { when: Temporal::Within(d), prop } => match eval(&sys, d) {
                Ok(Value::Num(q)) if expr::unit_scale("s").map(|x| x.1) == Some(q.dim) && q.v >= 0.0 => {
                    monitors.push(Monitor { prop: prop.clone(), kind: MKind::Within { deadline: sys.time() + q.v, dur: d.clone(), reached: None } });
                    let checked = check(&sys, sc, &mut monitors, &mut used).and_then(|_| advance_checked(&mut sys, sc, q.v, &mut monitors, &mut used));
                    if let Err((status, m)) = checked {
                        return done(&sys, &used, status, Some(format!("{label}: {m}")));
                    }
                    Ok(())
                }
                Ok(v) => Err(format!("`{d}` is a {}, not a non-negative duration", v.kind())),
                Err(e) => Err(e),
            },
            SCmd::Holds { when, prop } => {
                monitors.push(Monitor { prop: prop.clone(), kind: if *when == Temporal::Never { MKind::Never } else { MKind::Always } });
                Ok(())
            }
            SCmd::Ran { part, names, check, since_start } => {
                let pi = match part {
                    Some(p) => sys.part(p),
                    None => part_running(model, names),
                };
                match pi.and_then(|pi| model.machines[pi].as_ref().map(|m| (pi, m)).ok_or_else(|| format!("part '{}' has no state machine", model.spec.instances[pi].name))) {
                    Err(e) => Err(e),
                    Ok((pi, m)) => {
                        let pname = &model.spec.instances[pi].name;
                        let (log, what) = match (since_start, opened_by) {
                            (false, Some(w)) => (&sys.ran_of(pi)[window.get(pi).copied().unwrap_or(0)..], format!("since `{}`", steps[w])),
                            _ => (sys.ran_of(pi), "since the start".to_string()),
                        };
                        match crate::sm_scen::judge_ran(m, log, &what, names, *check) {
                            Ok(None) => Ok(()),
                            Ok(Some(why)) => return done(&sys, &used, Status::Fail, Some(format!("{label}: {pname}: {why}"))),
                            Err(e) => Err(format!("part '{pname}': {e}")),
                        }
                    }
                }
            }
            SCmd::Sent { part, event, via, negate } => match model.spec.instance(part) {
                None => Err(format!("no part '{part}'")),
                Some(pi) => {
                    let hit = sys.messages().iter().any(|m| m.from == pi && m.event == *event && via.as_ref().is_none_or(|v| m.from_port.as_deref() == Some(v.as_str())));
                    if hit == *negate {
                        let what = if *negate { "sent it" } else { "did not send it" };
                        return done(&sys, &used, Status::Fail, Some(format!("{label}: {part} {what}")));
                    }
                    Ok(())
                }
            },
        };
        if let Err(e) = applied {
            return done(&sys, &used, Status::Error, Some(format!("{label}: {e}")));
        }
        if let Some(e) = sys.error() {
            return done(&sys, &used, Status::Error, Some(format!("{label}: run error: {e}")));
        }
        // every settled instant counts, including the one a step leaves the system in
        if let Err((status, m)) = check(&sys, sc, &mut monitors, &mut used) {
            return done(&sys, &used, status, Some(format!("{label}: {m}")));
        }
    }
    done(&sys, &used, Status::Pass, None)
}

/// The fault ids named by `fault … is injected/cleared` steps of a TestCase body, with their lines (for `E937`).
pub fn fault_ids_in(doc: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for sc in crate::sm_scen::extract_scenarios(doc) {
        for st in &sc.steps {
            if let Ok(SCmd::Fault { id, .. }) = parse_step(st.kw, &st.text) {
                if seen.insert((st.line, id.clone())) {
                    out.push((st.line, id));
                }
            }
        }
        // the faults an `Except under` clause names must be faults of the composite too (GH #342)
        for x in sc.props.iter().flat_map(|p| &p.excepts) {
            for id in &x.faults {
                if seen.insert((x.line, id.clone())) {
                    out.push((x.line, id.clone()));
                }
            }
        }
    }
    out
}
