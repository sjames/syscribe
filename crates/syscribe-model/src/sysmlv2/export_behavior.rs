//! Export of `ActionDef`/`Action` and `StateDef`/`State` bodies as SysML v2 text
//! (`REQ-TRS-SYSMLV2-056`..`-058`, `ADR-SYS-SYSMLV2-002` addendum).
//!
//! The writer is held to one rule: it only emits a statement that the real ingestion
//! converters (`REQ-TRS-SYSMLV2-018`/`-019`) read back as the *same* native value. Every
//! top-level entry is generated in the grammar ingestion accepts, then re-parsed through
//! [`super::ingest::probe_action_body`]/[`super::ingest::probe_state_body`]; an entry whose
//! probe differs (unknown fields, a hand-chosen name where ingestion synthesizes one, text that
//! is not valid SysML v2) becomes `//` comment lines instead of an approximation.

use std::collections::HashMap;

use serde_yaml::{Mapping, Value};

use super::export::{esc_single, sysml_ident};
use super::ingest::{canonical_expression, probe_action_body, probe_part_body, probe_state_body, ActionHost};
use crate::element::RawFrontmatter;

type Refs<'a> = &'a dyn Fn(&str) -> String;

fn key(k: &str) -> Value {
    Value::String(k.to_string())
}

fn get<'a>(m: &'a Mapping, k: &str) -> Option<&'a Value> {
    m.get(key(k))
}

fn text<'a>(m: &'a Mapping, k: &str) -> Option<&'a str> {
    get(m, k).and_then(Value::as_str)
}

/// A scalar field as text: hand-authored YAML may write `value: 10` (a number) where ingestion
/// always stores the expression text as a string; both mean the same source text.
fn scalar(m: &Mapping, k: &str) -> Option<String> {
    match get(m, k)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Every key of `m` is one of `allowed` (anything else cannot be read back).
fn only_keys(m: &Mapping, allowed: &[&str]) -> bool {
    m.keys().all(|k| k.as_str().is_some_and(|k| allowed.contains(&k)))
}

/// A dotted feature-chain name (`a.b`) with each segment quoted when needed.
fn chain(name: &str) -> String {
    super::export::qualified(name)
}

fn comment(pad: &str, what: &str, label: &str, reason: &str) -> String {
    let label = label.replace('\n', " ");
    format!("{pad}// {what} not exported ({reason}): {label}\n")
}

/// Number of `// … not exported (…): …` comment lines in generated behaviour text (the format
/// [`comment`] writes), for the export report (`REQ-TRS-SYSMLV2-072`).
pub(super) fn count_degraded(text: &str) -> usize {
    text.lines().filter(|l| l.trim_start().starts_with("// ") && l.contains(" not exported (")).count()
}

fn describe(v: &Value) -> String {
    match v.as_mapping() {
        Some(m) => {
            let name = text(m, "name").unwrap_or("?");
            let kind = text(m, "kind").map(|k| format!("{k} ")).unwrap_or_default();
            format!("{kind}{name}")
        }
        None => "non-mapping entry".to_string(),
    }
}

/// Keys whose value is expression text that ingestion re-renders (`and` becomes `&&`, a bare number
/// becomes its text, …). `REQ-TRS-SYSMLV2-068`.
const EXPRESSION_KEYS: &[&str] = &["guard", "condition", "untilCondition", "value", "sequence", "target"];

/// A plain (possibly qualified or dotted) name, as opposed to an expression (`REQ-TRS-SYSMLV2-096`).
fn is_plain_ref(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == ':')
}

/// The canonical form of a native value for the read-back comparison: expression fields in the
/// rendering ingestion produces, and an `accept:` mapping holding only `payload:` as the plain
/// string (`REQ-TRS-SYSMLV2-067`/`-068`). Applied to both sides, so only genuinely different
/// content still degrades.
fn canon(v: &Value) -> Value {
    match v {
        Value::Mapping(m) => {
            let mut out = Mapping::new();
            // `a.b := v` and `target: a, referent: b` are one statement (`REQ-TRS-SYSMLV2-079`).
            let split = (m.get(key("kind")).and_then(Value::as_str) == Some("AssignmentAction") && m.get(key("referent")).is_none())
                .then(|| m.get(key("target")).and_then(Value::as_str).and_then(super::ingest::split_feature_chain))
                .flatten();
            for (k, val) in m {
                if let Some((t, r)) = &split {
                    match k.as_str() {
                        Some("target") => {
                            out.insert(k.clone(), Value::String(t.clone()));
                            out.insert(key("referent"), Value::String(r.clone()));
                            continue;
                        }
                        _ => {}
                    }
                }
                let name = k.as_str().unwrap_or("");
                let nv = if EXPRESSION_KEYS.contains(&name) {
                    match val {
                        Value::String(_) | Value::Number(_) | Value::Bool(_) => {
                            let raw = match val {
                                Value::String(s) => s.clone(),
                                other => scalar_text(other),
                            };
                            Value::String(canonical_expression(&raw).unwrap_or(raw))
                        }
                        other => canon(other),
                    }
                } else if name == "accept" {
                    match val {
                        Value::Mapping(am) if am.len() == 1 && am.get(key("payload")).is_some_and(Value::is_string) => {
                            am.get(key("payload")).cloned().unwrap_or(Value::Null)
                        }
                        other => canon(other),
                    }
                } else {
                    canon(val)
                };
                out.insert(k.clone(), nv);
            }
            Value::Mapping(out)
        }
        Value::Sequence(seq) => Value::Sequence(seq.iter().map(canon).collect()),
        other => other.clone(),
    }
}

fn scalar_text(v: &Value) -> String {
    match v {
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn canon_list(list: &[Value]) -> Vec<Value> {
    list.iter().map(canon).collect()
}

/// `@SyscribeStep { k = 'v'; … }` for the extension fields of one step (`REQ-TRS-SYSMLV2-069`/`-070`).
fn step_annotation(fields: &[(&str, String)], pad: &str) -> String {
    if fields.is_empty() {
        return String::new();
    }
    let mut s = format!("{pad}@SyscribeStep {{\n");
    for (k, v) in fields {
        // `via` is a reserved word in the 0.58+ grammar, so a key is written as a SysML name.
        s.push_str(&format!("{pad}    {} = '{}';\n", sysml_ident(k), esc_single(v)));
    }
    s.push_str(&format!("{pad}}}\n"));
    s
}

// ── Actions ────────────────────────────────────────────────────────────────

/// Per-body counters for the names ingestion synthesizes (`if_1`, `while_2`, …).
#[derive(Default)]
struct Counters(HashMap<&'static str, u32>);

impl Counters {
    fn expected(&self, kind: &'static str) -> String {
        format!("{kind}_{}", self.0.get(kind).copied().unwrap_or(0) + 1)
    }
    fn bump(&mut self, kind: &'static str) {
        *self.0.entry(kind).or_insert(0) += 1;
    }
}

/// Generate a nested body (loop/if branch): text plus the entries actually kept.
fn action_list(list: &[Value], pad: &str, r: Refs) -> (String, Vec<Value>) {
    let mut counters = Counters::default();
    let mut out = String::new();
    let mut kept = Vec::new();
    for v in list {
        match action_entry(v, &mut counters, pad, r) {
            Ok((t, k)) => {
                out.push_str(&t);
                kept.push(k);
            }
            Err(reason) => out.push_str(&comment(pad, "subAction", &describe(v), &reason)),
        }
    }
    (out, kept)
}

fn nested(m: &Mapping, k: &str, pad: &str, r: Refs) -> Result<(String, Vec<Value>), String> {
    match get(m, k) {
        None => Ok((String::new(), Vec::new())),
        Some(Value::Sequence(seq)) => Ok(action_list(seq, &format!("{pad}    "), r)),
        Some(_) => Err(format!("`{k}` is not a list")),
    }
}

fn with_list(mut m: Mapping, k: &str, kept: Vec<Value>) -> Value {
    if !kept.is_empty() {
        m.insert(key(k), Value::Sequence(kept));
    }
    Value::Mapping(m)
}

/// The keyword (with its trailing space) a parameter's usage kind (`type:`, GH #569,
/// `REQ-TRS-SYSMLV2-106`) is written with: `in item fuel : Fuel;`. `None` for a kind an action
/// parameter cannot be written as.
pub(super) fn parameter_kind_keyword(kind: &str) -> Option<&'static str> {
    match kind.trim() {
        "Item" => Some("item "),
        "Part" => Some("part "),
        "Attribute" => Some("attribute "),
        _ => None,
    }
}

/// One `subActions:` entry as statement text and the value ingestion must give back.
fn action_entry(v: &Value, c: &mut Counters, pad: &str, r: Refs) -> Result<(String, Value), String> {
    let m = v.as_mapping().ok_or("not a mapping")?;
    let name = text(m, "name").filter(|n| !n.is_empty()).ok_or("no name")?;
    let kind = text(m, "kind").ok_or("no kind")?;
    let mut base = Mapping::new();
    base.insert(key("name"), key(name));
    base.insert(key("kind"), key(kind));

    // Kinds whose name ingestion synthesizes: the bare statement when the name is exactly the
    // positional one, otherwise the named-step wrapper `action <name> { <stmt> }`
    // (REQ-TRS-SYSMLV2-060/-061), which leaves the synthesized-name counters untouched.
    // An entry with `@SyscribeStep` extras is always written as the wrapper, which owns the annotation.
    // `REQ-TRS-SYSMLV2-079`: `referent` and `until` are native statements now; only `valueKind` of an
    // assign still travels in the (deprecated) annotation; GH #572 adds a loop's `isParallel`.
    let has_extras = get(m, "valueKind").is_some() || (kind == "LoopAction" && get(m, "isParallel") == Some(&Value::Bool(true)));
    let bare_for = |c: &Counters, k: &'static str| !has_extras && name == c.expected(k);
    let inner_pad = |bare: bool| if bare { pad.to_string() } else { format!("{pad}    ") };
    let wrap = |bare: bool, stmt: String, ann: String| -> String {
        if bare {
            stmt
        } else {
            format!("{pad}action {} {{\n{stmt}{ann}{pad}}}\n", sysml_ident(name))
        }
    };

    match kind {
        // GH #572 (`REQ-TRS-SYSMLV2-109`): a call of an operation.
        "PerformAction" | "SendAction" if get(m, "operation").is_some() => {
            let s = call_entry(m, name, kind, &mut base, pad, r)?;
            Ok((s, Value::Mapping(base)))
        }
        "PerformAction" => {
            if !only_keys(m, &["name", "kind", "typedBy", "multiplicity", "subsets", "parameters"]) {
                return Err("unsupported fields".into());
            }
            let mut s = format!("{pad}action {}", sysml_ident(name));
            if let Some(t) = text(m, "typedBy") {
                s.push_str(&format!(" : {}", r(t)));
                base.insert(key("typedBy"), key(t));
            }
            // GH #569 (`REQ-TRS-SYSMLV2-107`): `action n : T [m] :> S;`, read back as the same
            // `multiplicity:` text.
            if let Some(x) = scalar(m, "multiplicity") {
                s.push_str(&format!(" [{x}]"));
                base.insert(key("multiplicity"), key(&x));
            }
            // GH #568 (`REQ-TRS-SYSMLV2-107`): `action n :> S;`, read back as the same `subsets:`.
            match get(m, "subsets") {
                None => {}
                Some(Value::Sequence(ss)) if !ss.is_empty() => {
                    let names: Vec<&str> = ss.iter().map(Value::as_str).collect::<Option<_>>().ok_or("`subsets` entry is not a name")?;
                    s.push_str(&format!(" :> {}", names.iter().map(|n| r(n)).collect::<Vec<_>>().join(", ")));
                    base.insert(key("subsets"), Value::Sequence(ss.clone()));
                }
                Some(Value::String(one)) => {
                    s.push_str(&format!(" :> {}", r(one)));
                    base.insert(key("subsets"), Value::Sequence(vec![key(one)]));
                }
                Some(_) => return Err("`subsets` is not a list of names".into()),
            }
            // GH #557 (`REQ-TRS-SYSMLV2-103`): the step's directed parameters as its body. The
            // caller's read-back check rejects any that ingestion would not read back identically.
            match get(m, "parameters") {
                None => s.push_str(";\n"),
                Some(Value::Sequence(ps)) => {
                    s.push_str(" {\n");
                    let mut norm = Vec::new();
                    for p in ps {
                        let pm = p.as_mapping().ok_or("parameter is not a mapping")?;
                        if !only_keys(pm, &["name", "type", "direction", "typedBy", "multiplicity", "value"]) {
                            return Err("unsupported parameter fields".into());
                        }
                        let pn = text(pm, "name").ok_or("parameter has no name")?;
                        let dir = match text(pm, "direction") {
                            Some(d @ ("in" | "out" | "inout")) => d,
                            _ => return Err("parameter has no in/out/inout direction".into()),
                        };
                        // GH #569 (`REQ-TRS-SYSMLV2-106`): `type:` is the parameter's usage kind.
                        let kw = match text(pm, "type") {
                            None => "",
                            Some(k) => parameter_kind_keyword(k).ok_or("parameter `type` is not Item, Part or Attribute")?,
                        };
                        // An attribute parameter is read back with no `type:` (the default kind).
                        let mut nm = pm.clone();
                        if text(pm, "type").map(str::trim) == Some("Attribute") {
                            nm.remove(key("type"));
                        }
                        norm.push(Value::Mapping(nm));
                        s.push_str(&format!("{pad}    {dir} {kw}{}", sysml_ident(pn)));
                        if let Some(x) = scalar(pm, "multiplicity") {
                            s.push_str(&format!("[{x}]"));
                        }
                        if let Some(t) = text(pm, "typedBy") {
                            s.push_str(&format!(" : {}", r(t)));
                        }
                        if let Some(v) = scalar(pm, "value") {
                            s.push_str(&format!(" = {v}"));
                        }
                        s.push_str(";\n");
                    }
                    s.push_str(&format!("{pad}}}\n"));
                    base.insert(key("parameters"), Value::Sequence(norm));
                }
                Some(_) => return Err("`parameters` is not a list".into()),
            }
            Ok((s, Value::Mapping(base)))
        }
        "AcceptAction" | "SendAction" => {
            let accept = kind == "AcceptAction";
            let allowed: &[&str] = if accept {
                &["name", "kind", "payload", "via", "trigger", "after"]
            } else {
                &["name", "kind", "payload", "via", "to", "timeout"]
            };
            if !only_keys(m, allowed) {
                return Err("unsupported fields".into());
            }
            // `REQ-TRS-SYSMLV2-078`: a payload-less accept with a time/change trigger is
            // `accept after|when|at <e>;` (or `action <n> accept ...;` for a hand-chosen name).
            // GH #572 (`REQ-TRS-SYSMLV2-109`): `after:` with no payload is the native time trigger
            // `action <n> accept after <d>`, the duration as authored kept in `@SyscribeStep`.
            if accept && get(m, "payload").is_none() && get(m, "after").is_some() {
                if get(m, "trigger").is_some() || get(m, "via").is_some() {
                    return Err("`after` beside a trigger or `via` with no payload".into());
                }
                let after = scalar(m, "after").ok_or("`after` is not a duration")?;
                base.insert(key("after"), key(&after));
                let ann = step_annotation(&[("after", after.clone())], &format!("{pad}    "));
                let s = format!("{pad}action {} accept after {} {{\n{ann}{pad}}}\n", sysml_ident(name), sysml_quantity(&after));
                return Ok((s, Value::Mapping(base)));
            }
            if accept && get(m, "payload").is_none() {
                let tm = get(m, "trigger").and_then(Value::as_mapping).ok_or("no payload")?;
                let (kw, field) = match text(tm, "kind") {
                    Some("timeOut") => ("after", "when"),
                    Some("change") => ("when", "condition"),
                    Some("at") => ("at", "when"),
                    _ => return Err("trigger has no native syntax".into()),
                };
                if !only_keys(tm, &["kind", field]) || get(m, "via").is_some() {
                    return Err("unsupported trigger".into());
                }
                let e = scalar(tm, field).ok_or("trigger has no expression")?;
                let bare = name == c.expected("accept");
                if bare {
                    c.bump("accept");
                }
                let mut tv = Mapping::new();
                tv.insert(key("kind"), key(text(tm, "kind").unwrap_or_default()));
                tv.insert(key(field), key(&e));
                base.insert(key("trigger"), Value::Mapping(tv));
                let s = if bare {
                    format!("{pad}accept {kw} {e};\n")
                } else {
                    format!("{pad}action {} accept {kw} {e};\n", sysml_ident(name))
                };
                return Ok((s, Value::Mapping(base)));
            }
            let payload = text(m, "payload").ok_or("no payload")?;
            let mut extras: Vec<(&str, String)> = Vec::new();
            let mut tail = String::new();
            if let Some(v) = get(m, "via") {
                let via = v.as_str().ok_or("`via` is not text")?;
                tail.push_str(&format!(" via {}", chain(via)));
                base.insert(key("via"), key(via));
            }
            if let Some(v) = get(m, "to") {
                let to = v.as_str().ok_or("`to` is not text")?;
                tail.push_str(&format!(" to {}", chain(to)));
                base.insert(key("to"), key(to));
            }
            // A trigger beside a payload has no SysML syntax: the deprecated annotation carries it.
            if let Some(t) = get(m, "trigger") {
                let tm = t.as_mapping().filter(|tm| only_keys(tm, &["kind", "condition"])).ok_or("unsupported trigger")?;
                let (k, c) = (text(tm, "kind").ok_or("trigger has no kind")?, scalar(tm, "condition").ok_or("trigger has no condition")?);
                extras.push(("triggerKind", k.to_string()));
                extras.push(("triggerCondition", c.clone()));
                let mut tv = Mapping::new();
                tv.insert(key("kind"), key(k));
                tv.insert(key("condition"), key(&c));
                base.insert(key("trigger"), Value::Mapping(tv));
            }
            // GH #572: an accept's time limit (`after:`) and a signal send's `timeout:` (ignored by
            // the format without `operation:`, `W938`, but kept) have no SysML syntax beside a payload.
            for k in ["after", "timeout"] {
                if get(m, k).is_some() {
                    let x = scalar(m, k).ok_or_else(|| format!("`{k}` is not a duration"))?;
                    extras.push((k, x.clone()));
                    base.insert(key(k), key(&x));
                }
            }
            let kw = if accept { "accept" } else { "send" };
            let mut s = format!("{pad}{kw} ");
            // `REQ-TRS-SYSMLV2-096`: a payload that is an expression (`new Cmd()`) is written as that
            // expression, unquoted, when ingestion renders it back identically; a quoted name otherwise.
            if payload == name && !is_plain_ref(name) && canonical_expression(name).as_deref() == Some(name) {
                s.push_str(name);
            } else {
                s.push_str(&sysml_ident(name));
                if payload != name {
                    s.push_str(&format!(" : {}", r(payload)));
                }
            }
            s.push_str(&tail);
            if extras.is_empty() {
                s.push_str(";\n");
            } else {
                s.push_str(&format!(" {{\n{}{pad}}}\n", step_annotation(&extras, &format!("{pad}    "))));
            }
            base.insert(key("payload"), key(payload));
            Ok((s, Value::Mapping(base)))
        }
        "AssignmentAction" => {
            if !only_keys(m, &["name", "kind", "target", "value", "referent", "valueKind"]) {
                return Err("unsupported fields".into());
            }
            let bare = bare_for(c, "assign");
            let (t, v) = (scalar(m, "target").ok_or("no target")?, scalar(m, "value").ok_or("no value")?);
            base.insert(key("target"), key(&t));
            base.insert(key("value"), key(&v));
            let mut extras: Vec<(&str, String)> = Vec::new();
            let mut lhs = t.clone();
            if let Some(x) = get(m, "referent") {
                let x = x.as_str().ok_or("`referent` is not text")?;
                lhs = format!("{t}.{x}");
                base.insert(key("referent"), key(x));
            }
            if let Some(x) = get(m, "valueKind") {
                let x = x.as_str().ok_or("`valueKind` is not text")?;
                extras.push(("valueKind", x.to_string()));
                base.insert(key("valueKind"), key(x));
            }
            if bare {
                c.bump("assign");
            }
            let stmt = format!("{}assign {lhs} := {v};\n", inner_pad(bare));
            let ann = step_annotation(&extras, &inner_pad(bare));
            Ok((wrap(bare, stmt, ann), Value::Mapping(base)))
        }
        "TerminateAction" => {
            if !only_keys(m, &["name", "kind", "target"]) {
                return Err("unsupported fields".into());
            }
            let bare = bare_for(c, "terminate");
            if bare {
                c.bump("terminate");
            }
            let ip = inner_pad(bare);
            match text(m, "target") {
                Some(t) => {
                    base.insert(key("target"), key(t));
                    Ok((wrap(bare, format!("{ip}terminate {};\n", chain(t)), String::new()), Value::Mapping(base)))
                }
                None => Ok((wrap(bare, format!("{ip}terminate;\n"), String::new()), Value::Mapping(base))),
            }
        }
        "LoopAction" => {
            // GH #572 (`REQ-TRS-SYSMLV2-109`): no `loopKind` is the format's default, `while`; it is
            // written as `while c { }` (or `loop { }` with no condition), read back with the kind spelled out.
            let loop_kind = match text(m, "loopKind") {
                Some(k) => k,
                None if get(m, "loopKind").is_some() => return Err("`loopKind` is not text".into()),
                None if get(m, "condition").is_some() => "while",
                None => "loop",
            };
            let (allowed, kind_key, head): (&[&str], &'static str, String) = match loop_kind {
                // `REQ-TRS-SYSMLV2-089`: `while c { } until d;` keeps both conditions.
                "while" => (
                    &["name", "kind", "loopKind", "condition", "untilCondition", "body"],
                    "while",
                    format!("while {}", scalar(m, "condition").ok_or("no condition")?),
                ),
                "loop" => (&["name", "kind", "loopKind", "body"], "loop", "loop".to_string()),
                // `REQ-TRS-SYSMLV2-079`: `loop { } until <c>;` (0.57); `condition` goes after the body.
                "until" => (&["name", "kind", "loopKind", "condition", "body"], "loop", "loop".to_string()),
                "for" => (
                    &["name", "kind", "loopKind", "variable", "sequence", "body"],
                    "for",
                    format!(
                        "for {} in {}",
                        sysml_ident(text(m, "variable").ok_or("no variable")?),
                        scalar(m, "sequence").ok_or("no sequence")?
                    ),
                ),
                other => return Err(format!("unknown loopKind '{other}'")),
            };
            if !m.keys().all(|k| k.as_str().is_some_and(|k| allowed.contains(&k) || k == "isParallel")) {
                return Err("unsupported fields".into());
            }
            // `isParallel: true` has no SysML syntax: `@SyscribeStep` on the named-step wrapper.
            let ann_fields: Vec<(&str, String)> = match get(m, "isParallel") {
                None | Some(Value::Bool(false)) => Vec::new(),
                Some(Value::Bool(true)) => {
                    base.insert(key("isParallel"), Value::Bool(true));
                    vec![("isParallel", "true".to_string())]
                }
                Some(_) => return Err("`isParallel` is not a boolean".into()),
            };
            let bare = bare_for(c, kind_key);
            let ip = inner_pad(bare);
            base.insert(key("loopKind"), key(loop_kind));
            for k in ["condition", "untilCondition", "variable", "sequence"] {
                if let Some(t) = scalar(m, k) {
                    base.insert(key(k), key(&t));
                }
            }
            let (body, kept) = nested(m, "body", &ip, r)?;
            if bare {
                c.bump(kind_key);
            }
            let until = match loop_kind {
                "until" => format!(" until {};", scalar(m, "condition").ok_or("no condition")?),
                "while" => scalar(m, "untilCondition").map(|u| format!(" until {u};")).unwrap_or_default(),
                _ => String::new(),
            };
            let ann = step_annotation(&ann_fields, &ip);
            Ok((wrap(bare, format!("{ip}{head} {{\n{body}{ip}}}{until}\n"), ann), with_list(base, "body", kept)))
        }
        "IfAction" => {
            if !only_keys(m, &["name", "kind", "condition", "then", "else"]) {
                return Err("unsupported fields".into());
            }
            let bare = bare_for(c, "if");
            let ip = inner_pad(bare);
            let cond = scalar(m, "condition").ok_or("no condition")?;
            base.insert(key("condition"), key(&cond));
            let (then_t, then_k) = nested(m, "then", &ip, r)?;
            let mut s = format!("{ip}if {cond} {{\n{then_t}{ip}}}");
            let mut out = with_list(base, "then", then_k);
            if get(m, "else").is_some() {
                let (else_t, else_k) = nested(m, "else", &ip, r)?;
                s.push_str(&format!(" else {{\n{else_t}{ip}}}"));
                if let Value::Mapping(om) = &mut out {
                    if !else_k.is_empty() {
                        om.insert(key("else"), Value::Sequence(else_k));
                    }
                }
            }
            s.push('\n');
            if bare {
                c.bump("if");
            }
            Ok((wrap(bare, s, String::new()), out))
        }
        other => Err(format!("unsupported kind '{other}'")),
    }
}

/// GH #572: the format's quantity `2 s` as SysML's `2 [s]`; any other text unchanged.
fn sysml_quantity(t: &str) -> String {
    match t.trim().split_once(' ') {
        Some((num, unit)) if num.parse::<f64>().is_ok() && !unit.trim().is_empty() && !unit.trim().contains(char::is_whitespace) => {
            format!("{num} [{}]", super::export::sysml_unit(unit.trim()))
        }
        _ => t.to_string(),
    }
}

/// GH #572 (`REQ-TRS-SYSMLV2-109`): a `SendAction`/`PerformAction` that calls an operation. A perform is
/// `action <n> : <op> { in <arg> = <v>; … }`, a send `send <n> : <op|payload> [via p] [to t] { … }`; the
/// `operation:` itself, a perform's `to`/`via` and `timeout:` travel in `@SyscribeStep`, which ingestion
/// folds back (it drops the typing/payload type that restates the operation and the arguments' `in`).
fn call_entry(m: &Mapping, name: &str, kind: &str, base: &mut Mapping, pad: &str, r: Refs) -> Result<String, String> {
    let send = kind == "SendAction";
    let allowed: &[&str] = if send {
        &["name", "kind", "operation", "parameters", "payload", "via", "to", "timeout"]
    } else {
        &["name", "kind", "operation", "parameters", "typedBy", "via", "to", "timeout"]
    };
    if !only_keys(m, allowed) {
        return Err("unsupported fields".into());
    }
    let op = text(m, "operation").filter(|o| !o.trim().is_empty()).ok_or("`operation` is not a name")?;
    base.insert(key("operation"), key(op));
    let mut extras: Vec<(&str, String)> = vec![("operation", op.to_string())];
    let mut s = if send {
        let payload = text(m, "payload");
        let mut s = format!("{pad}send {} : {}", sysml_ident(name), r(payload.unwrap_or(op)));
        if let Some(p) = payload {
            base.insert(key("payload"), key(p));
        }
        for k in ["via", "to"] {
            if let Some(v) = get(m, k) {
                let v = v.as_str().ok_or_else(|| format!("`{k}` is not text"))?;
                s.push_str(&format!(" {k} {}", chain(v)));
                base.insert(key(k), key(v));
            }
        }
        s
    } else {
        let typed = text(m, "typedBy");
        if let Some(t) = typed {
            base.insert(key("typedBy"), key(t));
        }
        for k in ["to", "via"] {
            if let Some(v) = get(m, k) {
                let v = v.as_str().ok_or_else(|| format!("`{k}` is not text"))?;
                extras.push((k, v.to_string()));
                base.insert(key(k), key(v));
            }
        }
        format!("{pad}action {} : {}", sysml_ident(name), r(typed.unwrap_or(op)))
    };
    if get(m, "timeout").is_some() {
        let t = scalar(m, "timeout").ok_or("`timeout` is not a duration")?;
        extras.push(("timeout", t.clone()));
        base.insert(key("timeout"), key(&t));
    }
    s.push_str(" {\n");
    match get(m, "parameters") {
        None => {}
        Some(Value::Sequence(ps)) => {
            let mut norm = Vec::new();
            for p in ps {
                let pm = p.as_mapping().ok_or("argument is not a mapping")?;
                if !only_keys(pm, &["name", "value"]) {
                    return Err("unsupported argument fields".into());
                }
                let an = text(pm, "name").ok_or("argument has no name")?;
                let mut nm = Mapping::new();
                nm.insert(key("name"), key(an));
                s.push_str(&format!("{pad}    in {}", sysml_ident(an)));
                if get(pm, "value").is_some() {
                    let v = scalar(pm, "value").ok_or("argument value is not a scalar")?;
                    s.push_str(&format!(" = {}", sysml_quantity(&v)));
                    nm.insert(key("value"), key(&v));
                }
                s.push_str(";\n");
                norm.push(Value::Mapping(nm));
            }
            base.insert(key("parameters"), Value::Sequence(norm));
        }
        Some(_) => return Err("`parameters` is not a list".into()),
    }
    s.push_str(&step_annotation(&extras, &format!("{pad}    ")));
    s.push_str(&format!("{pad}}}\n"));
    Ok(s)
}

/// `variables:` (GH #582, an `ActionDef`/`Action` only), `subActions:`/`controlNodes:`/
/// `successionConnections:` of an `ActionDef`/`Action`, or (GH #581, `REQ-TRS-SYSMLV2-113`) of a
/// case-like element, each only as the `host`'s body reads it back; and the labels of the
/// `variables:` entries it could not write, which the caller reports as dropped.
pub(super) fn action_body(fm: &RawFrontmatter, host: ActionHost, pad: &str, r: Refs) -> (String, Vec<String>) {
    // GH #582 (`REQ-TRS-SYSMLV2-115`): an executable action's data, declared before its steps. A
    // case has no `variables:` (§8.12), so the caller reports any as an unexported field.
    let (mut out, var_drops) = match host {
        ActionHost::ActionDef | ActionHost::Action => variables_text(fm, pad, VariableHost::Action(host)),
        ActionHost::Case => (String::new(), Vec::new()),
    };
    let mut counters = Counters::default();
    // Names of top-level entries written as comments: a succession must not reference them.
    let mut dropped: Vec<String> = Vec::new();
    for v in fm.sub_actions.as_deref().unwrap_or(&[]) {
        let verdict = verify_action_entry(v, host, r).and_then(|()| {
            let (t, _) = action_entry(v, &mut counters, pad, r)?;
            Ok(t)
        });
        match verdict {
            Ok(t) => out.push_str(&t),
            Err(reason) => {
                dropped.extend(v.as_mapping().and_then(|m| text(m, "name")).map(str::to_string));
                out.push_str(&comment(pad, "subAction", &describe(v), &reason));
            }
        }
    }
    for v in fm.control_nodes.as_deref().unwrap_or(&[]) {
        let verdict = (|| -> Result<String, String> {
            let m = v.as_mapping().ok_or("not a mapping")?;
            if !only_keys(m, &["name", "kind", "parameters"]) {
                return Err("unsupported fields".into());
            }
            let kw = match text(m, "kind") {
                Some("ForkNode") => "fork",
                Some("JoinNode") => "join",
                Some("DecisionNode") => "decide",
                Some("MergeNode") => "merge",
                _ => return Err("unknown control node kind".into()),
            };
            let name = text(m, "name").ok_or("no name")?;
            // `REQ-TRS-SYSMLV2-090`: the node's pins as its body; a parameter with no `direction`
            // is an `in` one, which is what ingestion reads back.
            let (line, expected) = match get(m, "parameters") {
                None => (format!("{kw} {};\n", chain(name)), v.clone()),
                Some(Value::Sequence(ps)) => {
                    let mut s = format!("{kw} {} {{\n", chain(name));
                    let mut norm = Vec::new();
                    for p in ps {
                        let pm = p.as_mapping().ok_or("parameter is not a mapping")?;
                        if !only_keys(pm, &["name", "direction", "typedBy"]) {
                            return Err("unsupported parameter fields".into());
                        }
                        let pn = text(pm, "name").ok_or("parameter has no name")?;
                        let dir = match text(pm, "direction") {
                            Some("out") => "out",
                            Some("inout") => "inout",
                            None | Some("in") => "in",
                            Some(_) => return Err("unknown parameter direction".into()),
                        };
                        s.push_str(&format!("{pad}    {dir} {}", sysml_ident(pn)));
                        let mut nm = pm.clone();
                        if let Some(t) = text(pm, "typedBy") {
                            s.push_str(&format!(" : {}", r(t)));
                        }
                        s.push_str(";\n");
                        nm.insert(key("direction"), key(dir));
                        norm.push(Value::Mapping(nm));
                    }
                    s.push_str(&format!("{pad}}}\n"));
                    let mut em = m.clone();
                    em.insert(key("parameters"), Value::Sequence(norm));
                    (s, Value::Mapping(em))
                }
                Some(_) => return Err("`parameters` is not a list".into()),
            };
            let p = probe_action_body(host, &line).ok_or("does not parse")?;
            if p.control_nodes == vec![expected] && p.sub_actions.is_empty() && p.successions.is_empty() {
                Ok(format!("{pad}{line}"))
            } else {
                Err("does not read back identically".into())
            }
        })();
        match verdict {
            Ok(t) => out.push_str(&t),
            Err(reason) => {
                dropped.extend(v.as_mapping().and_then(|m| text(m, "name")).map(str::to_string));
                out.push_str(&comment(pad, "controlNode", &describe(v), &reason));
            }
        }
    }
    // GH #568 (`REQ-TRS-SYSMLV2-105`): a `succession flow from a.x to b.y` (written with the element's
    // `flowConnections:`) also reads back as the succession `{after: a, before: b}`; that succession is
    // left out here once per such flow, so it is not read back twice.
    let mut implied: Vec<(String, String)> = fm
        .flow_connections
        .iter()
        .flatten()
        .filter_map(Value::as_mapping)
        .filter(|m| text(m, "kind") == Some("succession"))
        .filter_map(|m| {
            let step = |k: &str| text(m, k).and_then(|c| c.split_once('.')).map(|(s, _)| s.to_string());
            Some((step("from")?, step("to")?))
        })
        .collect();
    for v in fm.succession_connections.as_deref().unwrap_or(&[]) {
        if let Some(m) = v.as_mapping().filter(|m| only_keys(m, &["after", "before"])) {
            if let (Some(a), Some(b)) = (text(m, "after"), text(m, "before")) {
                if let Some(at) = implied.iter().position(|(x, y)| x == a && y == b) {
                    implied.remove(at);
                    continue;
                }
            }
        }
        let verdict = (|| -> Result<String, String> {
            let m = v.as_mapping().ok_or("not a mapping")?;
            let line = succession_line(m, &dropped, r)?;
            let p = probe_action_body(host, &line).ok_or("does not parse")?;
            if canon_list(&p.successions) == canon_list(&[v.clone()]) && p.sub_actions.is_empty() && p.control_nodes.is_empty() {
                Ok(format!("{pad}{line}"))
            } else {
                Err("does not read back identically".into())
            }
        })();
        match verdict {
            Ok(t) => out.push_str(&t),
            Err(reason) => out.push_str(&comment(pad, "successionConnection", &describe_succession(v), &reason)),
        }
    }
    (out, var_drops)
}

/// One `successionConnections:` entry as a `first`/`succession` statement (no indentation).
/// `REQ-TRS-SYSMLV2-074`: a guarded succession is `first a if <guard> then b;`.
/// `REQ-TRS-SYSMLV2-081`: an own name and multiplicities are `succession n [m] first [x] a then [y] b;`.
/// `REQ-TRS-SYSMLV2-091`: an own type is `succession n : T first a then b;`.
fn succession_line(m: &Mapping, dropped: &[String], r: Refs) -> Result<String, String> {
    if !only_keys(m, &["name", "typedBy", "after", "before", "guard", "multiplicity", "afterMultiplicity", "beforeMultiplicity"]) {
        return Err("unsupported fields".into());
    }
    let (a, b) = (text(m, "after").ok_or("no after")?, text(m, "before").ok_or("no before")?);
    // REQ-TRS-SYSMLV2-062: never reference a step this body did not export.
    if let Some(gone) = [a, b].into_iter().find(|n| dropped.iter().any(|d| d == n)) {
        return Err(format!("endpoint '{gone}' was not exported"));
    }
    let name = text(m, "name").map(sysml_ident);
    let typed = text(m, "typedBy").map(|t| format!(": {} ", r(t)));
    let mult = |k: &str| scalar(m, k).map(|x| format!("[{x}] "));
    let (sm, am, bm) = (mult("multiplicity"), mult("afterMultiplicity"), mult("beforeMultiplicity"));
    let decl = |sm: Option<String>| format!("succession {}{}{}", name.clone().map(|n| format!("{n} ")).unwrap_or_default(), typed.clone().unwrap_or_default(), sm.unwrap_or_default());
    Ok(match scalar(m, "guard") {
        Some(_) if sm.is_some() || am.is_some() || bm.is_some() => return Err("guarded succession with multiplicities".into()),
        Some(g) => {
            let head = if name.is_some() || typed.is_some() { decl(None) } else { String::new() };
            format!("{head}first {} if {g} then {};\n", chain(a), chain(b))
        }
        None => {
            let head = if name.is_some() || typed.is_some() || sm.is_some() { decl(sm) } else { String::new() };
            format!("{head}first {}{} then {}{};\n", am.unwrap_or_default(), chain(a), bm.unwrap_or_default(), chain(b))
        }
    })
}

/// `REQ-TRS-SYSMLV2-092`: the `successionConnections:` of a `PartDef`/`Part` as structural
/// `first`/`succession` statements, each only when a `part def`/`part` body reads it back identically.
pub(super) fn part_successions(fm: &RawFrontmatter, is_usage: bool, pad: &str, r: Refs) -> String {
    let mut out = String::new();
    for v in fm.succession_connections.as_deref().unwrap_or(&[]) {
        let verdict = (|| -> Result<String, String> {
            let m = v.as_mapping().ok_or("not a mapping")?;
            let line = succession_line(m, &[], r)?;
            let p = probe_part_body(is_usage, &line).ok_or("does not parse")?;
            if canon_list(&p) == canon_list(&[v.clone()]) {
                Ok(format!("{pad}{line}"))
            } else {
                Err("does not read back identically".into())
            }
        })();
        match verdict {
            Ok(t) => out.push_str(&t),
            Err(reason) => out.push_str(&comment(pad, "successionConnection", &describe_succession(v), &reason)),
        }
    }
    out
}

/// Read-back check for one top-level entry, in isolation: it is first in its body, so a
/// synthesized name is `<kind>_1` on both sides. Nested bodies compare verbatim.
fn verify_action_entry(v: &Value, host: ActionHost, r: Refs) -> Result<(), String> {
    let (txt, kept) = action_entry(v, &mut Counters::default(), "", r)?;
    let probed = probe_action_body(host, &txt).ok_or("does not parse")?;
    if canon_list(&probed.sub_actions) == canon_list(&[kept]) && probed.control_nodes.is_empty() && probed.successions.is_empty() {
        Ok(())
    } else {
        Err("does not read back identically".to_string())
    }
}

// ── States ─────────────────────────────────────────────────────────────────

/// `entry`/`do`/`exit action n;` lines for a state-like mapping or the element itself.
fn behaviour_lines(entry: Option<&Value>, doa: Option<&Value>, exit: Option<&Value>, pad: &str) -> Result<String, String> {
    let mut s = String::new();
    for (kw, v) in [("entry", entry), ("do", doa), ("exit", exit)] {
        let Some(v) = v else { continue };
        // GH #579 (`REQ-TRS-SYSMLV2-114`): an executable send map is `entry send new T(…) via p;`.
        if let Some(m) = v.as_mapping().filter(|m| get(m, "send").is_some()) {
            s.push_str(&format!("{pad}{kw} {};\n", send_text(m)?));
            continue;
        }
        let n = v.as_str().filter(|n| !n.is_empty()).ok_or_else(|| format!("{kw}Action is not a plain action name"))?;
        // A declaration takes a simple name (`entry action boot;`); a qualified name is written as
        // the reference form (`entry M::Open;`), which the 0.58+ grammar requires and the reader
        // maps back to the same `entryAction` value.
        if n.contains("::") {
            s.push_str(&format!("{pad}{kw} {};\n", super::export::qualified(n)));
        } else {
            s.push_str(&format!("{pad}{kw} action {};\n", super::export::qualified(n)));
        }
    }
    Ok(s)
}

/// GH #579 (`REQ-TRS-SYSMLV2-114`): the format's expression text in SysML v2 spelling, where a unit
/// after a number is bracketed (`230 SI::V` is `230 [SI::V]`) and a feature-parameter placeholder
/// `{{Features::P.x}}` is the feature reference `Features::P.x` (a unit after it bracketed too);
/// everything else is kept as written. Ingestion's `format_expression` is the inverse of the unit
/// spelling; a placeholder comes back from the `@SyscribeStep` text.
fn sysml_expr(src: &str) -> String {
    const KEYWORDS: &[&str] = &["and", "or", "not", "true", "false", "if", "then", "else"];
    let cs: Vec<char> = src.chars().collect();
    let ident_start = |c: char| c.is_alphabetic() || c == '_' || c == 'µ';
    // The end of the name starting at `i` (`a.b` and `A::B` continue one name, as the format's lexer reads it).
    let name_end = |mut i: usize| {
        loop {
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == 'µ') {
                i += 1;
            }
            if i + 1 < cs.len() && cs[i] == '.' && ident_start(cs[i + 1]) {
                i += 1;
            } else if i + 2 < cs.len() && cs[i] == ':' && cs[i + 1] == ':' && ident_start(cs[i + 2]) {
                i += 2;
            } else {
                return i;
            }
        }
    };
    // A unit name right after a value (`2 s`, `{{F.t}} ms`) is bracketed (`2 [s]`); a keyword is not a unit.
    let unit_after = |out: &mut String, i: usize| -> usize {
        let mut j = i;
        while j < cs.len() && cs[j].is_whitespace() {
            j += 1;
        }
        if j < cs.len() && ident_start(cs[j]) {
            let e = name_end(j);
            let unit: String = cs[j..e].iter().collect();
            if !KEYWORDS.contains(&unit.as_str()) {
                out.push_str(&format!(" [{unit}]"));
                return e;
            }
        }
        i
    };
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '\'' || c == '"' {
            let close = (i + 1..cs.len()).find(|&j| cs[j] == c).unwrap_or(cs.len() - 1);
            out.extend(&cs[i..=close]);
            i = close + 1;
        } else if let Some(close) = (c == '{' && cs.get(i + 1) == Some(&'{')).then(|| placeholder_end(&cs, i + 2)).flatten() {
            // GH #579 owner decision: a feature-parameter placeholder `{{Features::P.x}}` is the
            // feature reference `Features::P.x` (a qualified name, then the parameter by feature
            // chaining); the authored text travels in `@SyscribeStep`.
            let path: String = cs[i + 2..close].iter().collect();
            out.push_str(path.trim());
            i = unit_after(&mut out, close + 2);
        } else if ident_start(c) {
            let e = name_end(i);
            out.extend(&cs[i..e]);
            i = e;
        } else if c.is_ascii_digit() || (c == '.' && cs.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            if i < cs.len() && (cs[i] == 'e' || cs[i] == 'E') {
                let mut j = i + 1;
                if j < cs.len() && (cs[j] == '+' || cs[j] == '-') {
                    j += 1;
                }
                if j < cs.len() && cs[j].is_ascii_digit() {
                    while j < cs.len() && cs[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            out.extend(&cs[start..i]);
            i = unit_after(&mut out, i);
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The index of the `}}` closing a placeholder whose path starts at `from`, when the path is a plain
/// (qualified, dotted) name: `{{Features::GridProfile.clearingMs}}`.
fn placeholder_end(cs: &[char], from: usize) -> Option<usize> {
    let close = (from..cs.len().saturating_sub(1)).find(|&j| cs[j] == '}' && cs[j + 1] == '}')?;
    let path: String = cs[from..close].iter().collect();
    is_plain_ref(path.trim()).then_some(close)
}

/// GH #579 (`REQ-TRS-SYSMLV2-114`): an executable send `{send: T, via: p, payload: {k: e}}` as
/// `send new T(k = e) via p`.
fn send_text(m: &Mapping) -> Result<String, String> {
    if !only_keys(m, &["send", "via", "payload"]) {
        return Err("unsupported send fields".into());
    }
    let event = text(m, "send").filter(|e| is_plain_ref(e)).ok_or("`send` is not a name")?;
    let mut args = Vec::new();
    match get(m, "payload") {
        None => {}
        Some(Value::Mapping(pm)) => {
            for (k, v) in pm {
                let k = k.as_str().ok_or("payload key is not a name")?;
                let v = match v {
                    Value::String(s) => s.clone(),
                    _ => return Err("payload value is not expression text".into()),
                };
                args.push(format!("{} = {}", sysml_ident(k), sysml_expr(&v)));
            }
        }
        Some(_) => return Err("`payload` is not a mapping".into()),
    }
    let mut s = format!("send new {event}({})", args.join(", "));
    if let Some(v) = get(m, "via") {
        s.push_str(&format!(" via {}", chain(v.as_str().ok_or("`via` is not text")?)));
    }
    Ok(s)
}

fn effect_text(v: &Value, r: Refs) -> Result<String, String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Mapping(m) if get(m, "send").is_some() => send_text(m),
        Value::Mapping(m) => {
            if !only_keys(m, &["name", "typedBy"]) {
                return Err("unsupported effect fields".into());
            }
            let name = text(m, "name").ok_or("effect has no name")?;
            Ok(match text(m, "typedBy") {
                Some(t) => format!("action {} : {}", sysml_ident(name), r(t)),
                None => format!("action {}", sysml_ident(name)),
            })
        }
        _ => Err("unsupported effect".into()),
    }
}

/// The trigger after `accept`. GH #579 (`REQ-TRS-SYSMLV2-114`): `{payload, via, as}` is `as : payload
/// via p`; `{after: d}`/`{when: c}` are the native time and change triggers, the authored text in `ann`.
fn accept_text(v: &Value, ann: &mut Vec<(&'static str, String)>) -> Result<String, String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Mapping(m) if get(m, "after").is_some() || get(m, "when").is_some() => {
            let k = if get(m, "after").is_some() { "after" } else { "when" };
            if m.len() != 1 {
                return Err(format!("`{k}` beside another trigger field"));
            }
            let e = scalar(m, k).ok_or_else(|| format!("`{k}` is not an expression"))?;
            ann.push((k, e.clone()));
            Ok(format!("{k} {}", sysml_expr(&e)))
        }
        Value::Mapping(m) => {
            if !only_keys(m, &["payload", "via", "as"]) {
                return Err("unsupported accept fields".into());
            }
            let p = text(m, "payload").ok_or("accept has no payload")?;
            let mut s = match text(m, "as") {
                Some(b) => format!("{} : {p}", sysml_ident(b)),
                None if get(m, "as").is_some() => return Err("`as` is not a name".into()),
                None => p.to_string(),
            };
            if let Some(via) = get(m, "via") {
                s.push_str(&format!(" via {}", chain(via.as_str().ok_or("`via` is not text")?)));
            }
            Ok(s)
        }
        _ => Err("unsupported accept".into()),
    }
}

/// The `do` clause of a transition: its `effect:` and, GH #579 (`REQ-TRS-SYSMLV2-114`), its `assign:`
/// statements, run after the effect as the executable machine runs them. One assignment alone is
/// `do assign x := e`; a send with assignments, or several assignments, is `do action { send …; then
/// assign …; then assign …; }`. The authored `assign:` text goes in `ann`.
fn do_text(m: &Mapping, pad: &str, r: Refs, ann: &mut Vec<(&'static str, String)>) -> Result<Option<String>, String> {
    let effect = get(m, "effect").map(|e| effect_text(e, r)).transpose()?;
    let Some(src) = scalar(m, "assign") else { return Ok(effect) };
    if get(m, "effect").is_some_and(|e| e.as_mapping().is_none_or(|em| get(em, "send").is_none())) {
        return Err("an effect action beside `assign:`".into());
    }
    let stmts = crate::expr::split_statements(&src).map_err(|e| format!("`assign:` {e}"))?;
    if stmts.is_empty() {
        return Err("`assign:` has no statement".into());
    }
    ann.push(("assign", src.clone()));
    let mut lines: Vec<String> = effect.into_iter().collect();
    lines.extend(stmts.iter().map(|(n, e)| format!("assign {} := {}", chain(n), sysml_expr(e.trim()))));
    if lines.len() == 1 {
        return Ok(lines.pop());
    }
    let inner = format!("{pad}    ");
    let mut s = String::from("action {\n");
    for (i, l) in lines.iter().enumerate() {
        s.push_str(&format!("{inner}{}{l};\n", if i == 0 { "" } else { "then " }));
    }
    s.push_str(&format!("{pad}}}"));
    Ok(Some(s))
}

/// GH #649 (`REQ-TRS-SMVAR-004`): the `appliesWhen:` of a sub-state or a transition as the annotation
/// its body carries. Only a condition written as one string has this form.
fn feature_annotation(m: &Mapping) -> Result<Option<String>, String> {
    match get(m, "appliesWhen") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(c)) => Ok(Some(format!("@SyscribeFeature {{ featureId = '{}'; }}", esc_single(c)))),
        Some(_) => Err("`appliesWhen` is not a single condition".into()),
    }
}

/// One `transitions:` entry as text. `own`: the substate a nested transition belongs to (its source
/// is implicit and the shorthand form is used); a top-level transition must name its source.
fn transition_text(v: &Value, own: Option<&str>, pad: &str, r: Refs) -> Result<String, String> {
    let m = v.as_mapping().ok_or("not a mapping")?;
    if !only_keys(m, &["source", "target", "accept", "guard", "effect", "assign", "internal", "appliesWhen"]) {
        return Err("unsupported fields".into());
    }
    let condition = feature_annotation(m)?;
    let mut ann: Vec<(&'static str, String)> = Vec::new();
    // GH #579: SysML v2 has no internal transition; it is written as a transition back to its own
    // source with `internal = 'true'` in the annotation, and read back with no `target:`.
    let internal = match get(m, "internal") {
        None => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("`internal` is not a boolean".into()),
    };
    let target = if internal {
        if get(m, "target").is_some() {
            return Err("an internal transition with a target".into());
        }
        ann.push(("internal", "true".to_string()));
        text(m, "source").or(own).ok_or("internal transition has no source")?
    } else {
        text(m, "target").ok_or("no target")?
    };
    let mut s = String::new();
    match (text(m, "source"), own) {
        (Some(src), _) => s.push_str(&format!("transition first {} ", chain(src))),
        (None, Some(_)) => {}
        (None, None) => return Err("top-level transition has no source".into()),
    }
    if let Some(a) = get(m, "accept") {
        s.push_str(&format!("accept {} ", accept_text(a, &mut ann)?));
    }
    if let Some(g) = scalar(m, "guard") {
        let native = sysml_expr(&g);
        // A guard written in another spelling (a bracketed unit) keeps its authored text.
        if native != g {
            ann.push(("guard", g.clone()));
        }
        s.push_str(&format!("if {native} "));
    }
    if let Some(d) = do_text(m, pad, r, &mut ann)? {
        s.push_str(&format!("do {d} "));
    }
    s.push_str(&format!("then {}", chain(target)));
    if ann.is_empty() && condition.is_none() {
        s.push(';');
    } else {
        let inner = format!("{pad}    ");
        let gate = condition.map(|c| format!("{inner}{c}\n")).unwrap_or_default();
        s.push_str(&format!(" {{\n{gate}{}{pad}}}", step_annotation(&ann, &inner)));
    }
    Ok(format!("{pad}{s}\n"))
}

/// A substate entry: statement text (state + its sibling markers) and the value to expect.
fn substate(v: &Value, pad: &str, r: Refs) -> Result<(String, String, Value), String> {
    let m = v.as_mapping().ok_or("not a mapping")?;
    if !only_keys(
        m,
        &["name", "typedBy", "entryAction", "doAction", "exitAction", "subStates", "transitions", "isInitial", "isFinal", "appliesWhen"],
    ) {
        return Err("unsupported fields".into());
    }
    let condition = feature_annotation(m)?;
    let name = text(m, "name").filter(|n| !n.is_empty()).ok_or("no name")?;
    let inner = format!("{pad}    ");
    let mut head = format!("{pad}state {}", sysml_ident(name));
    let mut kept = Mapping::new();
    kept.insert(key("name"), key(name));
    if let Some(t) = text(m, "typedBy") {
        head.push_str(&format!(" : {}", r(t)));
        kept.insert(key("typedBy"), key(t));
    }
    let mut body = String::new();
    if let Some(c) = condition {
        body.push_str(&format!("{inner}{c}\n"));
        kept.insert(key("appliesWhen"), get(m, "appliesWhen").cloned().unwrap_or(Value::Null));
    }
    body.push_str(&behaviour_lines(get(m, "entryAction"), get(m, "doAction"), get(m, "exitAction"), &inner)?);
    for (k, kk) in [("entryAction", "entryAction"), ("doAction", "doAction"), ("exitAction", "exitAction")] {
        if let Some(a) = get(m, k) {
            kept.insert(key(kk), a.clone());
        }
    }
    let (subs, kept_subs) = match get(m, "subStates") {
        Some(Value::Sequence(seq)) => state_list(seq, &inner, r),
        None => (String::new(), Vec::new()),
        Some(_) => return Err("`subStates` is not a list".into()),
    };
    body.push_str(&subs);
    if !kept_subs.is_empty() {
        kept.insert(key("subStates"), Value::Sequence(kept_subs));
    }
    let mut kept_tr = Vec::new();
    match get(m, "transitions") {
        Some(Value::Sequence(seq)) => {
            for t in seq {
                match verify_nested_transition(t, name, r).and_then(|()| transition_text(t, Some(name), &inner, r)) {
                    Ok(txt) => {
                        body.push_str(&txt);
                        kept_tr.push(t.clone());
                    }
                    Err(reason) => body.push_str(&comment(&inner, "transition", &describe_transition(t), &reason)),
                }
            }
        }
        None => {}
        Some(_) => return Err("`transitions` is not a list".into()),
    }
    if !kept_tr.is_empty() {
        kept.insert(key("transitions"), Value::Sequence(kept_tr));
    }
    let mut markers = String::new();
    if get(m, "isInitial").and_then(Value::as_bool) == Some(true) {
        markers.push_str(&format!("{pad}then {};\n", chain(name)));
        kept.insert(key("isInitial"), Value::Bool(true));
    }
    if get(m, "isFinal").and_then(Value::as_bool) == Some(true) {
        // SysML v2 has no `final s;` member (the 0.59+ parser rejects it): a final substate is
        // one with a completion transition to `done`, which the reader maps back to `isFinal`.
        markers.push_str(&format!("{pad}transition first {} then done;\n", chain(name)));
        kept.insert(key("isFinal"), Value::Bool(true));
    }
    let stmt = if body.is_empty() { format!("{head};\n") } else { format!("{head} {{\n{body}{pad}}}\n") };
    Ok((stmt, markers, Value::Mapping(kept)))
}

fn describe_succession(v: &Value) -> String {
    match v.as_mapping() {
        Some(m) => format!("{} -> {}", text(m, "after").unwrap_or("?"), text(m, "before").unwrap_or("?")),
        None => "non-mapping entry".to_string(),
    }
}

fn describe_transition(v: &Value) -> String {
    match v.as_mapping() {
        Some(m) => format!("{} -> {}", text(m, "source").unwrap_or("(implicit)"), text(m, "target").unwrap_or("?")),
        None => "non-mapping entry".to_string(),
    }
}

/// A nested list of substates: statements, then all their sibling markers (kept entries only).
fn state_list(list: &[Value], pad: &str, r: Refs) -> (String, Vec<Value>) {
    let mut out = String::new();
    let mut markers = String::new();
    let mut kept = Vec::new();
    for v in list {
        match substate(v, pad, r) {
            Ok((stmt, mk, k)) => {
                out.push_str(&stmt);
                markers.push_str(&mk);
                kept.push(k);
            }
            Err(reason) => out.push_str(&comment(pad, "subState", &describe(v), &reason)),
        }
    }
    out.push_str(&markers);
    (out, kept)
}

/// GH #579 (`REQ-TRS-SYSMLV2-115`): one `variables:` entry `{name, value, typedBy?, unit?}` as an
/// attribute usage of the machine or (GH #582) action, `attribute x [: T] = <value> [[unit]] {
/// @SyscribeStep { variable = 'true'; … } }`. The annotation marks it as the executable machine's or
/// action's variable (ingestion reads only a marked attribute back as `variables:`) and carries `unit`
/// and, with `with_value`, the authored value text.
fn variable_text(v: &Value, pad: &str, with_value: bool) -> Result<String, String> {
    let m = v.as_mapping().ok_or("not a mapping")?;
    if !only_keys(m, &["name", "value", "typedBy", "unit"]) {
        return Err("unsupported fields".into());
    }
    let name = text(m, "name").filter(|n| !n.is_empty()).ok_or("no name")?;
    let value = scalar(m, "value").ok_or("no value")?;
    let unit = match get(m, "unit") {
        None => None,
        Some(u) => Some(u.as_str().filter(|u| is_plain_ref(u)).ok_or("`unit` is not a unit name")?),
    };
    let mut s = format!("{pad}attribute {}", sysml_ident(name));
    if let Some(t) = get(m, "typedBy") {
        s.push_str(&format!(" : {}", chain(t.as_str().filter(|t| is_plain_ref(t)).ok_or("`typedBy` is not a name")?)));
    }
    let native = sysml_expr(&value);
    let native = match unit {
        Some(u) if value.trim().parse::<f64>().is_ok() => format!("{native} [{u}]"),
        Some(u) => format!("({native}) [{u}]"),
        None => native,
    };
    let mut ann: Vec<(&str, String)> = vec![("variable", "true".to_string())];
    if with_value {
        ann.push(("value", value.clone()));
    }
    if let Some(u) = unit {
        ann.push(("unit", u.to_string()));
    }
    s.push_str(&format!(" = {native} {{\n{}{pad}}}\n", step_annotation(&ann, &format!("{pad}    "))));
    Ok(s)
}

/// A `variables:` entry with its scalars as text, the form ingestion reads back (`value: 0` is `"0"`).
fn variable_as_read(v: &Value) -> Value {
    match v {
        Value::Mapping(m) => Value::Mapping(
            m.iter()
                .map(|(k, x)| (k.clone(), match x {
                    Value::Number(_) | Value::Bool(_) => Value::String(scalar_text(x)),
                    other => other.clone(),
                }))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The body whose `variables:` are written as marked attributes (GH #579, GH #582): what
/// [`verified_variable`] parses a variable's text inside to check it reads back.
#[derive(Clone, Copy)]
enum VariableHost {
    /// A `state def` (also used for a `state` usage, as the rest of the state body is).
    State,
    /// An `action def` or `action` usage.
    Action(ActionHost),
}

impl VariableHost {
    /// The `variables:` ingestion reads out of `body` in this host, `None` when it does not parse or
    /// reads anything else out of it as well.
    fn read_back(self, body: &str) -> Option<Vec<Value>> {
        match self {
            VariableHost::State => probe_state_body(body).filter(|p| p.sub_states.is_empty() && p.transitions.is_empty()).map(|p| p.variables),
            VariableHost::Action(host) => probe_action_body(host, body)
                .filter(|p| p.sub_actions.is_empty() && p.control_nodes.is_empty() && p.successions.is_empty())
                .map(|p| p.variables),
        }
    }
}

/// A variable's attribute text, the authored value annotated only when the native text does not read
/// back as it; `Err` when neither form reads back identically.
fn verified_variable(v: &Value, pad: &str, host: VariableHost) -> Result<String, String> {
    let want = vec![variable_as_read(v)];
    for with_value in [false, true] {
        let line = variable_text(v, "", with_value)?;
        if host.read_back(&line).ok_or("does not parse")? == want {
            return variable_text(v, pad, with_value);
        }
    }
    Err("does not read back identically".into())
}

/// The `variables:` of a machine or action (GH #579, GH #582, `REQ-TRS-SYSMLV2-115`) as marked
/// attribute usages, and the labels (`variables[<name>]`) of the entries that could not be written,
/// each reported as `// dropped: <label> on <qname>` by the caller.
fn variables_text(fm: &RawFrontmatter, pad: &str, host: VariableHost) -> (String, Vec<String>) {
    let (mut attrs, mut dropped) = (String::new(), Vec::new());
    for (i, v) in fm.variables.as_deref().unwrap_or(&[]).iter().enumerate() {
        match verified_variable(v, pad, host) {
            Ok(t) => attrs.push_str(&t),
            Err(_) => {
                let label = v.as_mapping().and_then(|m| text(m, "name")).map_or_else(|| i.to_string(), str::to_string);
                dropped.push(format!("variables[{label}]"));
            }
        }
    }
    (attrs, dropped)
}

/// GH #579 (`REQ-TRS-SYSMLV2-115`): the `initialEffect:` of an executable machine. SysML v2 gives the
/// initial transition no effect (`EntryTransitionMember` is `then S;` or `if g then S;`, and the 0.62
/// parser reads only `then S;`), so the map travels in `@SyscribeStep { initialEffect = '<JSON>'; }`
/// beside that `then`, read back exactly.
fn initial_effect_text(v: &Value, pad: &str) -> Result<String, String> {
    if !v.is_mapping() {
        return Err("not a mapping".into());
    }
    let json = serde_json::to_string(v).map_err(|e| format!("not representable: {e}"))?;
    let p = probe_state_body(&step_annotation(&[("initialEffect", json.clone())], "")).ok_or("does not parse")?;
    if p.initial_effect.as_ref() == Some(v) {
        Ok(step_annotation(&[("initialEffect", json)], pad))
    } else {
        Err("does not read back identically".into())
    }
}

/// The `variables:` and `initialEffect:` of a `StateDef`/`State` (GH #579, `REQ-TRS-SYSMLV2-115`):
/// the attribute text, the `initialEffect` annotation, and the field labels that could not be written,
/// each reported as `// dropped: <label> on <qname>` by the caller.
fn state_data(fm: &RawFrontmatter, pad: &str) -> (String, String, Vec<String>) {
    let (attrs, mut dropped) = variables_text(fm, pad, VariableHost::State);
    let initial = match fm.initial_effect.as_ref() {
        None => String::new(),
        Some(v) => initial_effect_text(v, pad).unwrap_or_else(|_| {
            dropped.push("initialEffect".to_string());
            String::new()
        }),
    };
    (attrs, initial, dropped)
}

/// `variables:`/`entryAction:`/`doAction:`/`exitAction:`/`subStates:`/`initialEffect:`/`transitions:`
/// of a `StateDef`/`State`, and the labels of the `variables:`/`initialEffect:` parts it could not
/// write (GH #579), which the caller reports as dropped.
pub(super) fn state_body(fm: &RawFrontmatter, pad: &str, r: Refs) -> (String, Vec<String>) {
    let (attrs, initial, dropped) = state_data(fm, pad);
    let mut out = attrs;
    for (kw, v) in [("entry", &fm.entry_action), ("do", &fm.do_action), ("exit", &fm.exit_action)] {
        let Some(v) = v else { continue };
        let line = behaviour_lines(
            (kw == "entry").then_some(v),
            (kw == "do").then_some(v),
            (kw == "exit").then_some(v),
            "",
        );
        match line {
            Ok(l) => {
                let p = probe_state_body(&l);
                let got = p.as_ref().and_then(|p| match kw {
                    "entry" => p.entry.clone(),
                    "do" => p.do_action.clone(),
                    _ => p.exit.clone(),
                });
                if got.as_ref() == Some(v) {
                    out.push_str(&format!("{pad}{l}"));
                } else {
                    out.push_str(&comment(pad, &format!("{kw}Action"), &describe_scalar(v), "does not read back identically"));
                }
            }
            Err(reason) => out.push_str(&comment(pad, &format!("{kw}Action"), &describe_scalar(v), &reason)),
        }
    }
    // Substates: verify each top-level one (with its markers) in isolation.
    let mut markers = String::new();
    for v in fm.sub_states.as_deref().unwrap_or(&[]) {
        let verdict = verify_substate(v, r).and_then(|()| substate(v, pad, r).map(|(stmt, mk, _)| (stmt, mk)));
        match verdict {
            Ok((stmt, mk)) => {
                out.push_str(&stmt);
                markers.push_str(&mk);
            }
            Err(reason) => out.push_str(&comment(pad, "subState", &describe(v), &reason)),
        }
    }
    out.push_str(&markers);
    // The initial transition's effect, next to its `then S;`.
    out.push_str(&initial);
    for t in fm.transitions.as_deref().unwrap_or(&[]) {
        let verdict = verify_transition(t, r).and_then(|()| transition_text(t, None, pad, r));
        match verdict {
            Ok(l) => out.push_str(&l),
            Err(reason) => out.push_str(&comment(pad, "transition", &describe_transition(t), &reason)),
        }
    }
    (out, dropped)
}

fn verify_substate(v: &Value, r: Refs) -> Result<(), String> {
    let (stmt, mk, kept) = substate(v, "", r)?;
    let p = probe_state_body(&format!("{stmt}{mk}")).ok_or("does not parse")?;
    if canon_list(&p.sub_states) == canon_list(&[kept]) && p.transitions.is_empty() && p.entry.is_none() && p.do_action.is_none() && p.exit.is_none() {
        Ok(())
    } else {
        Err("does not read back identically".to_string())
    }
}

/// GH #579: a nested transition is checked on its own, inside a state of its source's name, so one
/// that does not read back is a comment and not its whole substate.
fn verify_nested_transition(t: &Value, state: &str, r: Refs) -> Result<(), String> {
    let line = transition_text(t, Some(state), "", r)?;
    let p = probe_state_body(&format!("state {} {{\n{line}}}\n", sysml_ident(state))).ok_or("does not parse")?;
    let got = p.sub_states.first().and_then(|s| s.get("transitions")).and_then(Value::as_sequence).cloned().unwrap_or_default();
    if p.sub_states.len() == 1 && canon_list(&got) == canon_list(&[t.clone()]) {
        Ok(())
    } else {
        Err("does not read back identically".to_string())
    }
}

fn verify_transition(t: &Value, r: Refs) -> Result<(), String> {
    let line = transition_text(t, None, "", r)?;
    let p = probe_state_body(&line).ok_or("does not parse")?;
    if canon_list(&p.transitions) == canon_list(&[t.clone()]) && p.sub_states.is_empty() {
        Ok(())
    } else {
        Err("does not read back identically".to_string())
    }
}

fn describe_scalar(v: &Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_else(|| format!("{v:?}"))
}
