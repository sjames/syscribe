//! Unrecognised keys inside a `subStates:` or `transitions:` entry (REQ-TRS-SCHEMA-004, GH #642).
//!
//! Like a `features:` entry (`feature_keys`), a sub-state and a transition stay untyped YAML maps that each
//! consumer reads by key, so a misspelled or unsupported key inside one was dropped with no finding. The case
//! that matters most is `appliesWhen:` on a transition, written by analogy with a `features:` or `connections:`
//! entry: it is not read, so the transition stays in every product. This module names those keys; the validator
//! reports them as `W047`.

use crate::element::{ElementType, RawFrontmatter};
use serde_yaml::Value;

/// The keys a `subStates:` entry may carry (§8.8.2).
pub const SUBSTATE_KEYS: &[&str] =
    &["name", "typedBy", "isInitial", "isFinal", "isParallel", "entryAction", "doAction", "exitAction", "subStates", "transitions"];

/// The keys a `transitions:` entry may carry (§8.8.3), with the deprecated aliases `from`/`to`/`trigger`
/// (`W075` reports those).
pub const TRANSITION_KEYS: &[&str] = &["name", "source", "target", "accept", "guard", "effect", "assign", "internal", "from", "to", "trigger"];

/// Which kind of entry holds the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    SubState,
    Transition,
}

/// One unrecognised key and the entry that holds it, named so that an author can find it: a sub-state by its
/// dotted path (`outer.inner`), a transition by its endpoints and position (`open → closed (transitions[1] of
/// sub-state 'open')`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unknown {
    pub holder: Holder,
    pub entry: String,
    pub key: String,
}

/// The unrecognised keys of every `subStates:` and `transitions:` entry of a `StateDef`/`State`, nested
/// sub-states included, in document order. Other element types are not checked.
pub fn unknown(fm: &RawFrontmatter) -> Vec<Unknown> {
    if !matches!(fm.element_type, Some(ElementType::StateDef) | Some(ElementType::State)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(subs) = &fm.sub_states {
        sub_states(subs, "", &mut out);
    }
    if let Some(ts) = &fm.transitions {
        transitions(ts, None, &mut out);
    }
    out
}

fn text<'a>(m: &'a serde_yaml::Mapping, key: &str) -> Option<&'a str> {
    m.get(Value::from(key)).and_then(Value::as_str)
}

fn sub_states(entries: &[Value], prefix: &str, out: &mut Vec<Unknown>) {
    for (i, e) in entries.iter().enumerate() {
        let Value::Mapping(m) = e else { continue };
        let label = text(m, "name").map(str::to_string).unwrap_or_else(|| format!("#{}", i + 1));
        let path = if prefix.is_empty() { label } else { format!("{prefix}.{label}") };
        for k in m.keys().filter_map(Value::as_str) {
            if !SUBSTATE_KEYS.contains(&k) {
                out.push(Unknown { holder: Holder::SubState, entry: path.clone(), key: k.to_string() });
            }
        }
        if let Some(Value::Sequence(ts)) = m.get(Value::from("transitions")) {
            transitions(ts, Some(&path), out);
        }
        if let Some(Value::Sequence(nested)) = m.get(Value::from("subStates")) {
            sub_states(nested, &path, out);
        }
    }
}

fn transitions(entries: &[Value], owner: Option<&str>, out: &mut Vec<Unknown>) {
    for (i, e) in entries.iter().enumerate() {
        let Value::Mapping(m) = e else { continue };
        let keys: Vec<&str> = m.keys().filter_map(Value::as_str).filter(|k| !TRANSITION_KEYS.contains(k)).collect();
        if keys.is_empty() {
            continue;
        }
        let source = owner.or_else(|| text(m, "source")).or_else(|| text(m, "from")).unwrap_or("?");
        let target = text(m, "target").or_else(|| text(m, "to")).unwrap_or(if m.get(Value::from("internal")).and_then(Value::as_bool) == Some(true) {
            "(internal)"
        } else {
            "?"
        });
        let place = match owner {
            Some(o) => format!("transitions[{i}] of sub-state '{o}'"),
            None => format!("transitions[{i}]"),
        };
        let entry = format!("{source} → {target} ({place})");
        for k in keys {
            out.push(Unknown { holder: Holder::Transition, entry: entry.clone(), key: k.to_string() });
        }
    }
}

/// The `W047` message for one unrecognised sub-state or transition key.
pub fn message(u: &Unknown) -> String {
    let (what, section, field) = match u.holder {
        Holder::SubState => (format!("subStates: entry '{}'", u.entry), "§8.8.2", "sub-state"),
        Holder::Transition => (format!("transition {}", u.entry), "§8.8.3", "transition"),
    };
    let key = u.key.as_str();
    if key == "appliesWhen" {
        // GH #642: written by analogy with a `features:`/`connections:` entry, which may carry it (§9.10).
        return format!(
            "unrecognized key 'appliesWhen' in {what} — a {field} cannot be conditioned on a feature: the key is \
             ignored and the {field} stays in every product, under `--config` too. Put the optional behaviour in a \
             StateDef of its own, exhibited by a part of its own, and gate those elements with `appliesWhen:`"
        );
    }
    if u.holder == Holder::Transition {
        if matches!(key, "after" | "when" | "done" | "payload" | "via" | "as") {
            return format!(
                "unrecognized key '{key}' in {what} — '{key}' belongs inside the transition's `accept:` map \
                 (`accept: {{{key}: …}}`, {section}); here it is ignored"
            );
        }
        if key == "send" {
            return format!(
                "unrecognized key 'send' in {what} — 'send' belongs inside the transition's `effect:` map \
                 (`effect: {{send: …}}`, {section}); here it is ignored"
            );
        }
    }
    format!(
        "unrecognized key '{key}' in {what} — not a {field} field ({section}), so it is ignored; check the spelling, or \
         move author-defined data under the element's `custom_fields:`"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fm(yaml: &str) -> RawFrontmatter {
        serde_yaml::from_str(yaml).unwrap()
    }

    const DOOR: &str = "
type: StateDef
name: Door
subStates:
  - name: open
    isInitial: true
    transitions:
      - {target: closed, accept: Button}
      - {target: closed, accept: {after: 5 min}, appliesWhen: Features::AutoClose}
  - name: closed
    transitions:
      - {target: open, accept: Button}
";

    /// TC-TRS-SCHEMA-004: `appliesWhen:` on a nested transition is named with its endpoints and position.
    #[test]
    fn applies_when_on_a_transition_is_reported_with_the_workaround() {
        let u = unknown(&fm(DOOR));
        assert_eq!(u.len(), 1, "{u:?}");
        assert_eq!((u[0].holder, u[0].key.as_str()), (Holder::Transition, "appliesWhen"));
        assert_eq!(u[0].entry, "open → closed (transitions[1] of sub-state 'open')");
        let m = message(&u[0]);
        assert!(m.contains("cannot be conditioned on a feature") && m.contains("stays in every product") && m.contains("StateDef of its own"), "{m}");
    }

    /// TC-TRS-SCHEMA-004: every documented key, the executable extensions and the deprecated aliases are accepted.
    #[test]
    fn recognised_keys_raise_nothing() {
        let y = "
type: StateDef
name: M
isParallel: true
subStates:
  - name: a
    typedBy: Other
    isInitial: true
    isParallel: true
    entryAction: X::E
    doAction: {send: Ping, via: p}
    exitAction: X::Q
    subStates:
      - name: inner
        isFinal: true
    transitions:
      - {name: t1, target: b, accept: {payload: Go, via: p, as: m}, guard: 'x > 1', effect: {send: Pong}, assign: 'x := 0'}
      - {internal: true, accept: {when: 'x > 2'}}
  - name: b
transitions:
  - {source: b, target: a, accept: Back}
  - {from: b, to: a, trigger: Old}
";
        assert_eq!(unknown(&fm(y)), Vec::new());
    }

    /// TC-TRS-SCHEMA-004: sub-state keys by dotted path, top-level transitions, and misplaced trigger keys.
    #[test]
    fn unknown_keys_are_named_by_their_entry() {
        let y = "
type: State
name: M
subStates:
  - name: outer
    bogus: 1
    appliesWhen: Features::X
    subStates:
      - name: inner
        wibble: 2
        transitions:
          - {target: outer, after: 5 s}
transitions:
  - {source: outer, target: outer, priority: 3}
  - {source: outer, internal: true, send: Ping}
";
        let u = unknown(&fm(y));
        let got: Vec<(Holder, &str, &str)> = u.iter().map(|u| (u.holder, u.entry.as_str(), u.key.as_str())).collect();
        assert_eq!(
            got,
            [
                (Holder::SubState, "outer", "bogus"),
                (Holder::SubState, "outer", "appliesWhen"),
                (Holder::SubState, "outer.inner", "wibble"),
                (Holder::Transition, "outer.inner → outer (transitions[0] of sub-state 'outer.inner')", "after"),
                (Holder::Transition, "outer → outer (transitions[0])", "priority"),
                (Holder::Transition, "outer → (internal) (transitions[1])", "send"),
            ]
        );
        assert!(message(&u[0]).contains("not a sub-state field (§8.8.2)"), "{}", message(&u[0]));
        assert!(message(&u[1]).contains("a sub-state cannot be conditioned on a feature"), "{}", message(&u[1]));
        assert!(message(&u[3]).contains("belongs inside the transition's `accept:` map"), "{}", message(&u[3]));
        assert!(message(&u[4]).contains("not a transition field (§8.8.3)"), "{}", message(&u[4]));
        assert!(message(&u[5]).contains("belongs inside the transition's `effect:` map"), "{}", message(&u[5]));
    }

    /// TC-TRS-SCHEMA-004: only a `StateDef`/`State` is checked.
    #[test]
    fn other_element_types_are_not_checked() {
        assert_eq!(unknown(&fm("type: PartDef\nname: P\ntransitions:\n  - {target: a, bogus: 1}\n")), Vec::new());
    }
}
