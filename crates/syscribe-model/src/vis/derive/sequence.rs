//! The Sequence generator (`REQ-TRS-VIS-021`).
//!
//! Subject: an `ActionDef`/`Action` (or a `UseCaseDef`/`UseCase` with
//! `actors:`), or a `PartDef`/`Part` that `performs:` an action (`REQ-TRS-SEQ-001`:
//! the performed actions' steps in `performs:` order; a part with none is `W418`). Produces one `Lifeline` per participant in first-appearance
//! order — the subject first, then every element a `SendAction`'s `to:`
//! chain or a `SendAction`'s/`AcceptAction`'s `via:` chain resolves to (a
//! port chain resolves to the part that owns the port; an unresolved chain
//! becomes a dashed lifeline labelled by the chain text), then the subject's
//! `actors:` as `Actor` nodes — one `Message` edge per `SendAction`
//! (subject → participant) and `AcceptAction` (participant → subject) in
//! execution order (`successionConnections:` topological order when
//! declared, else declaration order, descending into `IfAction`
//! `then`/`else` and `LoopAction` `body`), one `Fragment` per `IfAction`
//! (`alt`) and `LoopAction` (`loop`) spanning the messages it contains, and
//! an `Activation` on the subject's lifeline spanning its messages.
//!
//! A sequence diagram's geometry is fixed by its order, so the generator
//! places everything itself: lifelines left to right at [`LIFELINE_PITCH`],
//! messages top to bottom at [`ROW_PITCH`] below the headers, fragments
//! around their span, the activation around the subject's messages — every
//! node carries a pin and every message edge its two horizontal waypoints
//! (source stem to target stem at the message's row), so every renderer
//! draws the graph with the `fixed` algorithm and no ELK run. Shape ids are
//! `derived_shape_id("<subject>::<participant|action>")`; the subject's own
//! lifeline is `derived_shape_id("<subject>")`.
//!
//! A `SendAction`/`PerformAction` that names an operation (`operation:`, `REQ-TRS-SEQ-002`) is a message
//! labelled with its signature and, for a synchronous operation with a return type, a dashed return.
//!
//! A `SendAction` with a `payload:` and no `operation:` is a signal, drawn as an `asyncMessage` (PI-SEQ-365#Q3); a
//! call's `timeout:` follows its label as `{timeout <d>}` (Q2); a `LoopAction` with `isParallel: true` is a `loop`
//! fragment labelled `[parallel]` before its guard (Q4).
//!
//! Scope: no create or destroy messages (no model field declares them); a nested `PerformAction` without
//! `operation:` is a step in the order but is not expanded into its definition's messages.

use std::collections::HashMap;

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;

use super::super::ir::{derived_shape_id, stereotype_for_type, DiagramGraph, Edge, EdgeKind, Node, NodeKind, Point, Rect};
use super::super::manifest::Issue;
use super::{display_name, features_of, map_str, short_name, w418, yaml_strings, FeatureRole, Filters};

/// The mark that labels a parallel loop's fragment before its guard (`REQ-TRS-SEQ-004`, PI-SEQ-365#Q4).
const PARALLEL: &str = "[parallel]";

/// Horizontal distance between two lifeline headers' left edges.
pub const LIFELINE_PITCH: f64 = 200.0;
/// A lifeline header box.
pub const HEADER_W: f64 = 120.0;
pub const HEADER_H: f64 = 40.0;
/// An actor's header: the name on top, the stick figure beneath.
pub const ACTOR_H: f64 = 56.0;
/// Vertical distance between two consecutive messages.
pub const ROW_PITCH: f64 = 48.0;
/// Gap between the tallest header and the first row.
const FIRST_GAP: f64 = 16.0;
/// Room a fragment reserves above its first row for its keyword tab.
const FRAGMENT_HEAD: f64 = 36.0;
/// Room a fragment keeps below its last row.
const FRAGMENT_FOOT: f64 = 12.0;
/// Clearance between a fragment's box and the stems of the messages it spans.
const FRAGMENT_PAD_X: f64 = 24.0;
/// Room an operand after the first reserves under its divider for its guard (`REQ-TRS-SEQ-004`).
const OPERAND_HEAD: f64 = 24.0;
/// Extra clearance of an outer fragment around a nested one.
const FRAGMENT_NEST: f64 = 16.0;
/// Half-width of a fragment that spans no message (centred on the subject).
const FRAGMENT_EMPTY_HALF_W: f64 = 60.0;
/// The activation bar's width and its reach above/below the subject's messages.
pub const ACTIVATION_W: f64 = 12.0;
const ACTIVATION_PAD: f64 = 8.0;
/// A self-message's loop: how far right it reaches and how tall it is.
const SELF_MESSAGE_W: f64 = 40.0;
const SELF_MESSAGE_H: f64 = 16.0;

/// A participant of the interaction: the subject, a resolved element or
/// usage, or an unresolved chain.
#[derive(Debug, Clone)]
struct Participant<'a> {
    /// What identifies the participant across messages: the element's
    /// qualified name, `<subject>::<usage>` for an inline part usage of the
    /// subject, or the chain text when unresolved.
    key: String,
    label: String,
    element: Option<&'a RawElement>,
    /// The stereotype shown in the header: the element's type, or `part`
    /// for an inline usage.
    stereotype: Option<String>,
    element_type: Option<String>,
    resolved: bool,
    kind: NodeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MessageKind {
    Send,
    Accept,
    /// On the subject's own lifeline: a timer (`REQ-TRS-SEQ-005`).
    Own,
}

/// One step of the subject's behaviour, in execution order.
#[derive(Debug, Clone)]
enum Step {
    Message {
        name: String,
        kind: MessageKind,
        label: String,
        /// The `to:`/`via:` chain, when declared.
        chain: Option<String>,
        /// The label of the return that follows the call (a synchronous operation that hands something back).
        ret: Option<String>,
        /// A call of an asynchronous operation, or a signal send: an open arrowhead (`REQ-TRS-SEQ-003`, PI-SEQ-365#Q3).
        is_async: bool,
    },
    Fragment {
        name: String,
        /// `alt`, `opt`, `break`, `loop` or `par`.
        operator: &'static str,
        /// `(guard, steps)` per operand; the first operand's guard labels the fragment, each later one an
        /// [`NodeKind::Operand`] under a divider (`REQ-TRS-SEQ-004`).
        operands: Vec<(String, Vec<Step>)>,
    },
}

/// What a `performs:` entry names: a string, or a map's `typedBy:` (`type:`), else — GH #568, `perform action
/// drive :> Drive;` — its first `subsets:` target.
fn performed_ref(p: &serde_yaml::Value) -> Option<&str> {
    match p {
        serde_yaml::Value::String(s) => Some(s.as_str()),
        serde_yaml::Value::Mapping(m) => map_str(m, "typedBy").or_else(|| map_str(m, "type")).or_else(|| {
            match m.get(serde_yaml::Value::String("subsets".into())) {
                Some(serde_yaml::Value::String(s)) => Some(s.as_str()),
                Some(serde_yaml::Value::Sequence(q)) => q.first().and_then(serde_yaml::Value::as_str),
                _ => None,
            }
        }),
        _ => None,
    }
}

/// The `ActionDef`s/`Action`s a part performs, in declaration order: its own `performs:` entries (see
/// [`performed_ref`]), else — for a `Part` usage — its `typedBy` definition's. A reference is resolved from the
/// part's namespace outwards first (an ingested `subsets: [Drive]` is written relative to it). Entries that
/// resolve to no action are skipped.
fn performed_actions<'a>(part: &'a RawElement, elements: &'a [RawElement], resolver: &Resolver) -> Vec<&'a RawElement> {
    let own: Vec<&serde_yaml::Value> = part.frontmatter.performs.iter().flatten().collect();
    let source: &RawElement = if own.is_empty() && part.frontmatter.element_type == Some(ElementType::Part) {
        yaml_strings(part.frontmatter.typed_by.as_ref()).first().and_then(|t| resolver.resolve_ref(elements, t)).unwrap_or(part)
    } else {
        part
    };
    source
        .frontmatter
        .performs
        .iter()
        .flatten()
        .filter_map(performed_ref)
        .filter_map(|r| resolver.resolve_scoped_ref(elements, &source.qualified_name, r).or_else(|| resolver.resolve_ref(elements, r)))
        .filter(|a| matches!(a.frontmatter.element_type, Some(ElementType::ActionDef | ElementType::Action)))
        .collect()
}

/// The sub-actions an action contributes: its own, else — an `Action` usage with none (`action takePicture :
/// TakePicture;`) — its definition's.
fn action_steps<'a>(a: &'a RawElement, elements: &'a [RawElement], resolver: &Resolver) -> &'a RawElement {
    if a.frontmatter.sub_actions.is_none() && a.frontmatter.element_type == Some(ElementType::Action) {
        yaml_strings(a.frontmatter.typed_by.as_ref()).first().and_then(|t| resolver.resolve_ref(elements, t)).unwrap_or(a)
    } else {
        a
    }
}

pub fn generate(
    graph: &mut DiagramGraph,
    subject: &RawElement,
    elements: &[RawElement],
    resolver: &Resolver,
    filters: &Filters,
    issues: &mut Vec<Issue>,
) {
    let Some(st) = subject.frontmatter.element_type.as_ref() else { return };
    let is_part = matches!(st, ElementType::PartDef | ElementType::Part);
    // A part's behaviour is the actions it performs (REQ-TRS-SEQ-001): its `performs:`, else its definition's.
    let performed: Vec<&RawElement> = if is_part { performed_actions(subject, elements, resolver) } else { Vec::new() };
    if is_part && performed.is_empty() {
        issues.push(w418(format!(
            "`subject` '{}' is a {} that performs no action — add `performs:` naming an ActionDef, or use an ActionDef as the subject",
            subject.qualified_name,
            st.name()
        )));
        return;
    }
    if !is_part && !matches!(st, ElementType::ActionDef | ElementType::Action | ElementType::UseCaseDef | ElementType::UseCase) {
        issues.push(w418(format!(
            "`subject` '{}' is a {} — a Sequence subject must be an ActionDef or Action, a UseCaseDef/UseCase with `actors`, or a PartDef/Part that `performs:` an action",
            subject.qualified_name,
            st.name()
        )));
        return;
    }
    let sq = subject.qualified_name.as_str();

    // ── the behaviour, in execution order ───────────────────────────────
    // A usage without its own sub-actions shows its definition's.
    let behaviour: &RawElement = if subject.frontmatter.sub_actions.is_none() && matches!(st, ElementType::Action | ElementType::UseCase) {
        yaml_strings(subject.frontmatter.typed_by.as_ref()).first().and_then(|t| resolver.resolve_ref(elements, t)).unwrap_or(subject)
    } else {
        subject
    };
    // REQ-TRS-SEQ-003 — a part subject (and a usage's definition) is the caller a self-call is made by
    let callers: Vec<&RawElement> = if is_part {
        let def = (*st == ElementType::Part)
            .then(|| yaml_strings(subject.frontmatter.typed_by.as_ref()).first().and_then(|t| resolver.resolve_ref(elements, t)))
            .flatten();
        std::iter::once(subject).chain(def).collect()
    } else {
        Vec::new()
    };
    let ctx = Ctx { elements, resolver, subject: sq, callers };
    let top = |a: &RawElement| match a.frontmatter.sub_actions.as_deref() {
        Some(list) => ordered_steps(list, a.frontmatter.succession_connections.as_deref(), a.frontmatter.control_nodes.as_deref(), true, &ctx),
        None => Vec::new(),
    };
    let steps: Vec<Step> = if is_part {
        // each performed action's own steps, the actions in the order `performs:` declares them
        performed.iter().map(|a| action_steps(a, elements, resolver)).flat_map(top).collect()
    } else {
        top(behaviour)
    };

    // ── participants, in first-appearance order ─────────────────────────
    let mut participants: Vec<Participant> = vec![Participant {
        key: sq.to_string(),
        label: display_name(subject),
        element: Some(subject),
        stereotype: Some(stereotype_for_type(st)),
        element_type: Some(st.name().to_string()),
        resolved: true,
        kind: NodeKind::Lifeline,
    }];
    let mut chain_keys: HashMap<String, String> = HashMap::new();
    fn visit<'a>(
        steps: &[Step],
        subject: &'a RawElement,
        elements: &'a [RawElement],
        resolver: &Resolver,
        participants: &mut Vec<Participant<'a>>,
        chain_keys: &mut HashMap<String, String>,
    ) {
        for s in steps {
            match s {
                Step::Message { chain, .. } => {
                    let Some(chain) = chain else { continue };
                    if chain_keys.contains_key(chain) {
                        continue;
                    }
                    let p = resolve_participant(chain, subject, elements, resolver);
                    chain_keys.insert(chain.clone(), p.key.clone());
                    if !participants.iter().any(|q| q.key == p.key) {
                        participants.push(p);
                    }
                }
                Step::Fragment { operands, .. } => {
                    for (_, children) in operands {
                        visit(children, subject, elements, resolver, participants, chain_keys);
                    }
                }
            }
        }
    }
    visit(&steps, subject, elements, resolver, &mut participants, &mut chain_keys);
    for a in subject.frontmatter.actors.as_deref().unwrap_or(&[]) {
        let p = match resolver.resolve_ref(elements, a) {
            Some(e) => Participant {
                key: e.qualified_name.clone(),
                label: display_name(e),
                element: Some(e),
                stereotype: None,
                element_type: e.frontmatter.element_type.as_ref().map(|t| t.name().to_string()),
                resolved: true,
                kind: NodeKind::Actor,
            },
            None => Participant { key: a.clone(), label: a.clone(), element: None, stereotype: None, element_type: None, resolved: false, kind: NodeKind::Actor },
        };
        if !participants.iter().any(|q| q.key == p.key) {
            participants.push(p);
        }
    }

    // ── filters (the subject is never filtered) ─────────────────────────
    let candidates: Vec<(String, String)> = participants.iter().skip(1).map(|p| (p.key.clone(), short_name(&p.key).to_string())).collect();
    filters.unmatched_issues(&candidates, issues);
    let kept: Vec<Participant> = participants
        .iter()
        .enumerate()
        .filter(|(i, p)| *i == 0 || filters.keeps(&p.key, short_name(&p.key)))
        .map(|(_, p)| p.clone())
        .collect();
    let index_of = |key: &str| kept.iter().position(|p| p.key == key);

    // ── lifelines ───────────────────────────────────────────────────────
    let header_h = |p: &Participant| if p.kind == NodeKind::Actor { ACTOR_H } else { HEADER_H };
    let id_of = |p: &Participant| {
        if p.key == sq {
            derived_shape_id(sq)
        } else if p.key.starts_with(&format!("{sq}::")) {
            derived_shape_id(&p.key)
        } else {
            derived_shape_id(&format!("{sq}::{}", p.key))
        }
    };
    let stem_x = |i: usize| i as f64 * LIFELINE_PITCH + HEADER_W / 2.0;
    for (i, p) in kept.iter().enumerate() {
        graph.nodes.push(Node {
            id: id_of(p),
            element_ref: p.key.clone(),
            resolved: p.resolved,
            element_type: p.element_type.clone(),
            kind: p.kind,
            label: p.label.clone(),
            stereotype: p.stereotype.clone(),
            parent: None,
            direction: None,
            side: None,
            lines: Vec::new(),
            is_abstract: p.element.map(|e| e.frontmatter.is_abstract.unwrap_or(false)).unwrap_or(false),
            pin: Some(Rect { x: i as f64 * LIFELINE_PITCH, y: 0.0, w: Some(HEADER_W), h: Some(header_h(p)) }),
            // A lifeline header names its participant and nothing more: the
            // applied-stereotype banners of `REQ-TRS-VIS-012` belong to the
            // block views, and would not fit the fixed header.
            banners: Vec::new(),
            stereo: None,
            feature: None,
            mark: None,
            flow: None,
            faded: false,
        });
    }
    let tallest = kept.iter().map(header_h).fold(0.0, f64::max);

    // ── rows, fragments and messages ────────────────────────────────────
    struct Placed {
        edges: Vec<Edge>,
        /// `(node, absolute box)` per fragment, outer before inner.
        fragments: Vec<(Node, Rect)>,
        first_row: Option<f64>,
        last_row: Option<f64>,
        counters: HashMap<String, usize>,
    }
    struct Walker<'w> {
        sq: &'w str,
        chain_keys: &'w HashMap<String, String>,
        index_of: &'w dyn Fn(&str) -> Option<usize>,
        stem_x: &'w dyn Fn(usize) -> f64,
        cursor: f64,
        out: Placed,
    }
    impl Walker<'_> {
        fn unique(&mut self, base: String) -> String {
            let n = self.out.counters.entry(base.clone()).or_insert(0);
            *n += 1;
            if *n == 1 {
                base
            } else {
                format!("{base}-{n}")
            }
        }

        /// Walk `steps`, returning the horizontal extent `(min x, max x)` of
        /// the stems the kept messages and nested fragments reach.
        fn walk(&mut self, steps: &[Step], parent: Option<&str>) -> Option<(f64, f64)> {
            let mut extent: Option<(f64, f64)> = None;
            let widen = |lo: f64, hi: f64, extent: &mut Option<(f64, f64)>| {
                *extent = Some(match extent {
                    Some((a, b)) => (a.min(lo), b.max(hi)),
                    None => (lo, hi),
                });
            };
            for s in steps {
                match s {
                    Step::Message { name, kind, label, chain, ret, is_async } => {
                        let other = match kind {
                            MessageKind::Own => Some(0),
                            _ => chain.as_deref().and_then(|c| self.chain_keys.get(c)).and_then(|k| (self.index_of)(k)),
                        };
                        // A message whose participant is filtered out (or
                        // never resolved to a column) draws nothing.
                        let Some(other) = other else { continue };
                        let (src, tgt) = match kind {
                            MessageKind::Send | MessageKind::Own => (0usize, other),
                            MessageKind::Accept => (other, 0usize),
                        };
                        let y = self.cursor + ROW_PITCH / 2.0;
                        self.cursor += ROW_PITCH;
                        let (sx, tx) = ((self.stem_x)(src), (self.stem_x)(tgt));
                        let waypoints = if src == tgt {
                            vec![
                                Point { x: sx, y },
                                Point { x: sx + SELF_MESSAGE_W, y },
                                Point { x: sx + SELF_MESSAGE_W, y: y + SELF_MESSAGE_H },
                                Point { x: sx, y: y + SELF_MESSAGE_H },
                            ]
                        } else {
                            vec![Point { x: sx, y }, Point { x: tx, y }]
                        };
                        widen(sx.min(tx), sx.max(tx), &mut extent);
                        if self.out.first_row.is_none() {
                            self.out.first_row = Some(y);
                        }
                        self.out.last_row = Some(y + if src == tgt { SELF_MESSAGE_H } else { 0.0 });
                        let id = self.unique(format!("e-{}", &derived_shape_id(&format!("{}::{name}", self.sq))[2..]));
                        // The ends are column indices for now; the caller,
                        // which knows the lifeline ids, swaps them in.
                        self.out.edges.push(Edge {
                            id,
                            element_ref: Some(format!("{}::{name}", self.sq)),
                            source: format!("#{src}"),
                            target: format!("#{tgt}"),
                            kind: if *is_async { EdgeKind::AsyncMessage } else { EdgeKind::Message },
                            label: Some(label.clone()),
                            waypoints: Some(waypoints),
                            flow: None,
                            faded: false,
                        });
                        // REQ-TRS-SEQ-002 — the return of a synchronous call, on the next row, back to the subject
                        if let (Some(ret), true) = (ret, src != tgt) {
                            let y2 = self.cursor + ROW_PITCH / 2.0;
                            self.cursor += ROW_PITCH;
                            self.out.last_row = Some(y2);
                            let id = self.unique(format!("e-{}", &derived_shape_id(&format!("{}::{name}::return", self.sq))[2..]));
                            self.out.edges.push(Edge {
                                id,
                                element_ref: Some(format!("{}::{name}", self.sq)),
                                source: format!("#{tgt}"),
                                target: format!("#{src}"),
                                kind: EdgeKind::Return,
                                label: Some(ret.clone()),
                                waypoints: Some(vec![Point { x: tx, y: y2 }, Point { x: sx, y: y2 }]),
                                flow: None,
                                faded: false,
                            });
                        }
                    }
                    Step::Fragment { name, operator, operands } => {
                        let top = self.cursor + 4.0;
                        self.cursor += FRAGMENT_HEAD + 4.0;
                        let id = self.unique(derived_shape_id(&format!("{}::{name}", self.sq)));
                        let guard = |g: &str| match g.strip_prefix(PARALLEL) {
                            Some(rest) if rest.trim().is_empty() => PARALLEL.to_string(),
                            Some(rest) => format!("{PARALLEL} [{}]", rest.trim()),
                            None if g.is_empty() => String::new(),
                            None => format!("[{g}]"),
                        };
                        // Reserve the slot so the fragment precedes what it contains.
                        let slot = self.out.fragments.len();
                        self.out.fragments.push((
                            fragment_node(id.clone(), format!("{}::{name}", self.sq), NodeKind::Fragment, guard(operands.first().map(|o| o.0.as_str()).unwrap_or("")), Some(operator.to_string()), parent),
                            Rect { x: 0.0, y: top, w: None, h: None },
                        ));
                        let mut inner: Option<(f64, f64)> = None;
                        // REQ-TRS-SEQ-004 — each later operand starts under a divider labelled with its guard
                        let mut dividers: Vec<(usize, f64)> = Vec::new();
                        for (k, (g, children)) in operands.iter().enumerate() {
                            if k > 0 {
                                let y = self.cursor + 4.0;
                                self.cursor += OPERAND_HEAD;
                                dividers.push((self.out.fragments.len(), y));
                                self.out.fragments.push((
                                    fragment_node(format!("{id}-op{}", k + 1), format!("{}::{name}", self.sq), NodeKind::Operand, guard(g), None, Some(&id)),
                                    Rect { x: 0.0, y, w: None, h: None },
                                ));
                            }
                            if let Some((a, b)) = self.walk(children, Some(&id)) {
                                inner = Some(match inner {
                                    Some((x, y)) => (x.min(a), y.max(b)),
                                    None => (a, b),
                                });
                            }
                        }
                        let bottom = self.cursor + 4.0;
                        self.cursor += FRAGMENT_FOOT;
                        let (lo, hi) = match inner {
                            Some((a, b)) => (a - FRAGMENT_PAD_X, b + FRAGMENT_PAD_X),
                            None => {
                                let cx = (self.stem_x)(0);
                                (cx - FRAGMENT_EMPTY_HALF_W, cx + FRAGMENT_EMPTY_HALF_W)
                            }
                        };
                        self.out.fragments[slot].1 = Rect { x: lo, y: top, w: Some(hi - lo), h: Some(bottom - top) };
                        for (j, &(at, y)) in dividers.iter().enumerate() {
                            let end = dividers.get(j + 1).map(|d| d.1).unwrap_or(bottom);
                            self.out.fragments[at].1 = Rect { x: lo, y, w: Some(hi - lo), h: Some(end - y) };
                        }
                        widen(lo - FRAGMENT_NEST, hi + FRAGMENT_NEST, &mut extent);
                    }
                }
            }
            extent
        }
    }
    let subject_id = derived_shape_id(sq);
    let mut walker = Walker {
        sq,
        chain_keys: &chain_keys,
        index_of: &index_of,
        stem_x: &stem_x,
        cursor: tallest + FIRST_GAP,
        out: Placed { edges: Vec::new(), fragments: Vec::new(), first_row: None, last_row: None, counters: HashMap::new() },
    };
    walker.walk(&steps, None);
    let Placed { mut edges, fragments, first_row, last_row, .. } = walker.out;

    // ── the activation on the subject's lifeline (parent-relative pin) ──
    if let (Some(first), Some(last)) = (first_row, last_row) {
        let y = first - ACTIVATION_PAD;
        graph.nodes.push(Node {
            id: format!("{subject_id}-activation"),
            element_ref: sq.to_string(),
            resolved: true,
            element_type: None,
            kind: NodeKind::Activation,
            label: String::new(),
            stereotype: None,
            parent: Some(subject_id.clone()),
            direction: None,
            side: None,
            lines: Vec::new(),
            is_abstract: false,
            pin: Some(Rect { x: (HEADER_W - ACTIVATION_W) / 2.0, y, w: Some(ACTIVATION_W), h: Some(last + ACTIVATION_PAD - y) }),
            banners: Vec::new(),
            stereo: None,
            feature: None,
            mark: None,
            flow: None,
            faded: false,
        });
    }

    // ── fragments: absolute boxes made parent-relative ──────────────────
    let abs: HashMap<String, Rect> = fragments.iter().map(|(n, r)| (n.id.clone(), *r)).collect();
    for (mut node, r) in fragments {
        let (px, py) = node.parent.as_deref().and_then(|p| abs.get(p)).map(|p| (p.x, p.y)).unwrap_or((0.0, 0.0));
        node.pin = Some(Rect { x: r.x - px, y: r.y - py, w: r.w, h: r.h });
        graph.nodes.push(node);
    }

    // ── messages: column indices → lifeline ids ─────────────────────────
    let ids: Vec<String> = kept.iter().map(id_of).collect();
    for e in &mut edges {
        let col = |s: &str| s.strip_prefix('#').and_then(|n| n.parse::<usize>().ok()).and_then(|i| ids.get(i).cloned()).unwrap_or_default();
        e.source = col(&e.source);
        e.target = col(&e.target);
    }
    graph.edges.extend(edges);
}

/// One line of a text writer's sequence script (`REQ-TRS-SEQ-004`): a fragment opening (its operator and its first
/// operand's guard), a divider before a later operand (its guard), a fragment's end, or a message (an edge index).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptItem {
    Open { operator: String, guard: String },
    Divider { operator: String, guard: String },
    End,
    Message(usize),
}

/// The order a text writer (PlantUML, Mermaid) emits a sequence graph in. A derived graph's fragments and operands
/// are interleaved with its messages by their rows (every derived node is pinned, every message has waypoints); a
/// hand-listed graph is its edges in declaration order, with no fragments, as before.
pub fn script(graph: &DiagramGraph) -> Vec<ScriptItem> {
    let messages = (0..graph.edges.len()).map(ScriptItem::Message);
    if !graph.derived {
        return messages.collect();
    }
    let is_box = |n: &Node| matches!(n.kind, NodeKind::Fragment | NodeKind::Operand);
    let abs = |id: &str| -> Option<Rect> {
        let mut n = graph.node(id)?;
        let mut r = n.pin?;
        for _ in 0..graph.nodes.len() {
            let Some(p) = n.parent.as_deref().and_then(|p| graph.node(p)).filter(|p| is_box(p)) else { break };
            let pp = p.pin?;
            r.x += pp.x;
            r.y += pp.y;
            n = p;
        }
        Some(r)
    };
    let strip1 = |l: &str| l.strip_prefix('[').and_then(|x| x.strip_suffix(']')).unwrap_or(l).to_string();
    // a parallel loop's `[parallel]` mark stays bracketed: `loop [parallel] n < 4` (PI-SEQ-365#Q4)
    let strip = |l: &str| match l.strip_prefix(PARALLEL) {
        Some(rest) => format!("{PARALLEL} {}", strip1(rest.trim())).trim_end().to_string(),
        None => strip1(l),
    };
    // (y, rank, tie-break, item): opens before dividers before messages before ends at one y; among opens the
    // taller (outer) first, among ends the shorter (inner) first.
    let mut items: Vec<(f64, u8, f64, ScriptItem)> = Vec::new();
    for n in graph.nodes.iter().filter(|n| is_box(n)) {
        let Some(r) = abs(&n.id) else { continue };
        let h = r.h.unwrap_or(0.0);
        let operator = |n: &Node| n.stereotype.clone().unwrap_or_default();
        match n.kind {
            NodeKind::Fragment => {
                items.push((r.y, 0, -h, ScriptItem::Open { operator: operator(n), guard: strip(&n.label) }));
                items.push((r.y + h, 3, h, ScriptItem::End));
            }
            _ => {
                let op = n.parent.as_deref().and_then(|p| graph.node(p)).map(operator).unwrap_or_default();
                items.push((r.y, 1, 0.0, ScriptItem::Divider { operator: op, guard: strip(&n.label) }));
            }
        }
    }
    for (i, e) in graph.edges.iter().enumerate() {
        let y = e.waypoints.as_ref().and_then(|w| w.first()).map(|p| p.y).unwrap_or(f64::MAX);
        items.push((y, 2, i as f64, ScriptItem::Message(i)));
    }
    items.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.total_cmp(&b.2)));
    items.into_iter().map(|t| t.3).collect()
}

/// Place a hand-listed `Sequence` diagram (`REQ-TRS-VIS-025`): pin every shape
/// and give every message waypoints, with the geometry the generator uses, so
/// a manifest diagram without a `layout:` is drawn like a derived one instead
/// of being piled at the origin. A graph that already carries any pin is the
/// author's and is left alone.
///
/// Order is the order the author listed: columns are the root lifeline/actor
/// shapes in declaration order, rows are the edges whose two ends resolve to a
/// column (directly or through `parent:`) in declaration order. Fragment spans
/// and activation spans are inferred (see below) because a manifest does not
/// record them.
pub fn place_manifest(graph: &mut DiagramGraph) {
    if graph.nodes.iter().any(|n| n.pin.is_some()) {
        return;
    }
    let is_column = |n: &Node| n.parent.is_none() && matches!(n.kind, NodeKind::Lifeline | NodeKind::Actor);
    let columns: Vec<usize> = graph.nodes.iter().enumerate().filter(|(_, n)| is_column(n)).map(|(i, _)| i).collect();
    if columns.is_empty() {
        return;
    }
    let col_of = |graph: &DiagramGraph, id: &str| -> Option<usize> {
        let mut cur = graph.node(id)?;
        for _ in 0..graph.nodes.len() {
            if let Some(c) = columns.iter().position(|&i| graph.nodes[i].id == cur.id) {
                return Some(c);
            }
            cur = graph.node(cur.parent.as_deref()?)?;
        }
        None
    };
    let header_h = |graph: &DiagramGraph, c: usize| if graph.nodes[columns[c]].kind == NodeKind::Actor { ACTOR_H } else { HEADER_H };
    let tallest = (0..columns.len()).map(|c| header_h(graph, c)).fold(0.0, f64::max);
    let stem_x = |c: usize| c as f64 * LIFELINE_PITCH + HEADER_W / 2.0;

    // Messages: edges with both ends on a column, in declaration order.
    struct Msg {
        edge: usize,
        src: usize,
        tgt: usize,
    }
    let msgs: Vec<Msg> = graph
        .edges
        .iter()
        .enumerate()
        .filter_map(|(i, e)| Some(Msg { edge: i, src: col_of(graph, &e.source)?, tgt: col_of(graph, &e.target)? }))
        .collect();

    // Fragment spans over the message indices, from `ref`: a message belongs to a
    // fragment when its edge `ref` equals the fragment's or lies under it.
    let under = |r: &str, base: &str| r == base || r.strip_prefix(base).is_some_and(|rest| rest.starts_with("::"));
    struct Frag {
        node: usize,
        span: Option<(usize, usize)>,
        level: usize,
    }
    let mut frags: Vec<Frag> = graph
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == NodeKind::Fragment && n.parent.is_none())
        .map(|(i, n)| {
            let hits: Vec<usize> = msgs
                .iter()
                .enumerate()
                .filter(|(_, m)| graph.edges[m.edge].element_ref.as_deref().is_some_and(|r| under(r, &n.element_ref)))
                .map(|(k, _)| k)
                .collect();
            Frag { node: i, span: hits.first().zip(hits.last()).map(|(a, b)| (*a, *b)), level: 0 }
        })
        .collect();
    // Nesting level: 0 for an innermost fragment, 1 + the deepest inside it otherwise.
    let strictly_inside = |inner: (usize, usize), outer: (usize, usize)| outer.0 <= inner.0 && inner.1 <= outer.1 && inner != outer;
    for _ in 0..frags.len() {
        for i in 0..frags.len() {
            let Some(si) = frags[i].span else { continue };
            let deepest = frags
                .iter()
                .filter_map(|g| g.span.filter(|&sg| strictly_inside(sg, si)).map(|_| g.level + 1))
                .max()
                .unwrap_or(0);
            frags[i].level = deepest;
        }
    }

    // Rows. A fragment starting at a message reserves room above it for its
    // tab (outer fragments first, so inner ones sit lower); one ending at a
    // message reserves room below it (inner first).
    let n = msgs.len();
    let mut starts: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut ends: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (fi, f) in frags.iter().enumerate() {
        if let Some((a, b)) = f.span {
            starts[a].push(fi);
            ends[b].push(fi);
        }
    }
    for list in starts.iter_mut() {
        list.sort_by_key(|&fi| std::cmp::Reverse(frags[fi].level));
    }
    for list in ends.iter_mut() {
        list.sort_by_key(|&fi| frags[fi].level);
    }
    let mut cursor = tallest + FIRST_GAP;
    let mut row_y = vec![0.0; n];
    let mut row_bottom = vec![0.0; n];
    let mut frag_top: Vec<f64> = vec![0.0; frags.len()];
    let mut frag_bottom: Vec<f64> = vec![0.0; frags.len()];
    for k in 0..n {
        for &fi in &starts[k] {
            frag_top[fi] = cursor + 4.0;
            cursor += FRAGMENT_HEAD + 4.0;
        }
        row_y[k] = cursor + ROW_PITCH / 2.0;
        cursor += ROW_PITCH;
        row_bottom[k] = row_y[k] + if msgs[k].src == msgs[k].tgt { SELF_MESSAGE_H } else { 0.0 };
        for (j, &fi) in ends[k].iter().enumerate() {
            frag_bottom[fi] = row_bottom[k].max(cursor) + 4.0 + j as f64 * FRAGMENT_FOOT;
        }
        cursor += FRAGMENT_FOOT * ends[k].len() as f64;
    }
    let content_bottom = cursor.max(tallest + FIRST_GAP);

    // Pins: columns. A lifeline header names its participant and nothing more
    // (as in the derived generator): the applied-stereotype banners belong to the
    // block views and would overflow the fixed header.
    for (c, &i) in columns.iter().enumerate() {
        let h = header_h(graph, c);
        graph.nodes[i].pin = Some(Rect { x: c as f64 * LIFELINE_PITCH, y: 0.0, w: Some(HEADER_W), h: Some(h) });
        graph.nodes[i].banners.clear();
    }
    // A message the author did not label is labelled by the last segment of its
    // `ref` (the action it stands for), as the PlantUML writer already does.
    for m in &msgs {
        let e = &mut graph.edges[m.edge];
        if e.label.is_none() {
            e.label = e.element_ref.as_deref().map(|r| short_name(r).to_string()).filter(|l| !l.is_empty());
        }
    }
    // Waypoints: one horizontal run per message (a self message loops).
    for (k, m) in msgs.iter().enumerate() {
        let (sx, tx, y) = (stem_x(m.src), stem_x(m.tgt), row_y[k]);
        graph.edges[m.edge].waypoints = Some(if m.src == m.tgt {
            vec![
                Point { x: sx, y },
                Point { x: sx + SELF_MESSAGE_W, y },
                Point { x: sx + SELF_MESSAGE_W, y: y + SELF_MESSAGE_H },
                Point { x: sx, y: y + SELF_MESSAGE_H },
            ]
        } else {
            vec![Point { x: sx, y }, Point { x: tx, y }]
        });
    }
    // Activations: the rows touching the lifeline, shared out between its
    // activations in declaration order.
    for (c, &ci) in columns.iter().enumerate() {
        let acts: Vec<usize> = graph
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == NodeKind::Activation && a.parent.as_deref() == Some(graph.nodes[ci].id.as_str()))
            .map(|(i, _)| i)
            .collect();
        let rows: Vec<usize> = msgs.iter().enumerate().filter(|(_, m)| m.src == c || m.tgt == c).map(|(k, _)| k).collect();
        for (j, &ai) in acts.iter().enumerate() {
            let (lo, hi) = (j * rows.len() / acts.len(), (j + 1) * rows.len() / acts.len());
            let chunk = if lo < hi { &rows[lo..hi] } else { &rows[..] };
            let rect = match (chunk.first(), chunk.last()) {
                (Some(&a), Some(&b)) => {
                    let y = row_y[a] - ACTIVATION_PAD;
                    Rect { x: (HEADER_W - ACTIVATION_W) / 2.0, y, w: Some(ACTIVATION_W), h: Some(row_bottom[b] + ACTIVATION_PAD - y) }
                }
                _ => Rect { x: (HEADER_W - ACTIVATION_W) / 2.0, y: tallest + FIRST_GAP, w: Some(ACTIVATION_W), h: Some(ROW_PITCH) },
            };
            graph.nodes[ai].pin = Some(rect);
        }
    }
    // Fragments: absolute boxes around their messages, wider the more they contain.
    for (fi, f) in frags.iter().enumerate() {
        let rect = match f.span {
            Some((a, b)) => {
                let lo = (a..=b).map(|k| stem_x(msgs[k].src).min(stem_x(msgs[k].tgt))).fold(f64::INFINITY, f64::min);
                let hi = (a..=b).map(|k| stem_x(msgs[k].src).max(stem_x(msgs[k].tgt))).fold(f64::NEG_INFINITY, f64::max);
                let pad = FRAGMENT_PAD_X + FRAGMENT_NEST * f.level as f64;
                Rect { x: lo - pad, y: frag_top[fi], w: Some(hi - lo + 2.0 * pad), h: Some(frag_bottom[fi] - frag_top[fi]) }
            }
            None => {
                let cx = stem_x(0);
                Rect { x: cx - FRAGMENT_EMPTY_HALF_W, y: tallest + FIRST_GAP, w: Some(2.0 * FRAGMENT_EMPTY_HALF_W), h: Some(FRAGMENT_HEAD) }
            }
        };
        graph.nodes[f.node].pin = Some(rect);
    }
    // Everything else (a note or label, a stray child) is pinned too, so the
    // whole IR is: roots in a row below the diagram, children at their parent's origin.
    let mut x = 0.0;
    for node in graph.nodes.iter_mut().filter(|n| n.pin.is_none()) {
        node.pin = Some(if node.parent.is_none() {
            let r = Rect { x, y: content_bottom + 24.0, w: None, h: None };
            x += LIFELINE_PITCH;
            r
        } else {
            Rect { x: 0.0, y: 0.0, w: None, h: None }
        });
    }
}

/// What the step builders need besides the action: the model, and the part whose behaviour is drawn (a part
/// subject and, for a `Part` usage, its definition), for self-calls (`REQ-TRS-SEQ-003`).
struct Ctx<'a> {
    elements: &'a [RawElement],
    resolver: &'a Resolver,
    /// The subject's qualified name.
    subject: &'a str,
    /// The part subject and its definition; empty for an action or use-case subject.
    callers: Vec<&'a RawElement>,
}

const CONTROL_KINDS: [&str; 4] = ["ForkNode", "JoinNode", "DecisionNode", "MergeNode"];

fn kind_of(v: &serde_yaml::Value) -> Option<&str> {
    v.as_mapping().and_then(|m| map_str(m, "kind"))
}

/// The sub-actions of `list` as steps in execution order: the `successionConnections:` topological order (ties and
/// unmentioned steps in declaration order, a cycle broken in declaration order, a succession through a control node
/// ordering the steps on either side of it) at the top level, declaration order inside `then`/`else`/`body`. At the
/// top level a `ForkNode` or `DecisionNode` with two or more branches groups its branches' steps into a `par` or
/// `alt` fragment (`REQ-TRS-SEQ-004`). Only `SendAction`, `AcceptAction`, `IfAction` and `LoopAction` (and an
/// operation call) yield a step.
fn ordered_steps(list: &[serde_yaml::Value], successions: Option<&[serde_yaml::Value]>, controls: Option<&[serde_yaml::Value]>, top: bool, ctx: &Ctx) -> Vec<Step> {
    let successions = successions.filter(|_| top);
    let order: Vec<usize> = match successions {
        Some(s) => topological_order(list, s),
        None => (0..list.len()).collect(),
    };
    let splits = match successions {
        Some(s) => splits(list, s, controls.unwrap_or(&[]), &order),
        None => Vec::new(),
    };
    let mut emitted = vec![false; splits.len()];
    let mut out = Vec::new();
    for &i in &order {
        if let Some(k) = splits.iter().position(|sp| sp.operands.iter().any(|(_, m)| m.contains(&i))) {
            if !emitted[k] {
                emitted[k] = true;
                let sp = &splits[k];
                let operands = sp
                    .operands
                    .iter()
                    .map(|(guard, members)| (guard.clone(), members.iter().filter_map(|&j| list[j].as_mapping().and_then(|m| entry_step(m, ctx))).collect()))
                    .collect();
                out.push(Step::Fragment { name: sp.name.clone(), operator: sp.operator, operands });
            }
            continue;
        }
        let Some(m) = list[i].as_mapping() else { continue };
        out.extend(entry_step(m, ctx));
    }
    out
}

/// A fork or decision whose branches become the operands of a fragment.
struct Split {
    name: String,
    /// `par` or `alt`.
    operator: &'static str,
    /// `(guard, member indices in execution order)` per branch.
    operands: Vec<(String, Vec<usize>)>,
}

/// The forks (`par`) and decisions (`alt`) of an action with two or more branches (`REQ-TRS-SEQ-004`). A branch is
/// the sub-actions reached from one of the node's successors through successions, stopping at any control node,
/// minus what another branch also reaches; a step is in at most one split (the first declared).
fn splits(list: &[serde_yaml::Value], successions: &[serde_yaml::Value], controls: &[serde_yaml::Value], order: &[usize]) -> Vec<Split> {
    let name_of = |v: &serde_yaml::Value| v.as_mapping().and_then(|m| map_str(m, "name")).map(str::to_string);
    let index = |n: &str| list.iter().position(|v| name_of(v).as_deref() == Some(n) && !kind_of(v).is_some_and(|k| CONTROL_KINDS.contains(&k)));
    let nodes: Vec<(String, &str)> = controls
        .iter()
        .chain(list.iter())
        .filter_map(|v| Some((name_of(v)?, kind_of(v).filter(|k| matches!(*k, "ForkNode" | "DecisionNode"))?)))
        .collect();
    let pairs: Vec<(String, String, Option<String>)> = successions
        .iter()
        .filter_map(|v| v.as_mapping())
        .filter_map(|m| {
            let root = |k: &str| map_str(m, k).map(|x| x.trim().split('.').next().unwrap_or("").to_string());
            Some((root("after")?, root("before")?, map_str(m, "guard").map(|g| g.trim().to_string())))
        })
        .collect();
    let pos = |i: usize| order.iter().position(|&j| j == i).unwrap_or(usize::MAX);
    let mut claimed: Vec<bool> = vec![false; list.len()];
    let mut out = Vec::new();
    for (name, kind) in nodes {
        let heads: Vec<(usize, String)> = pairs
            .iter()
            .filter(|(a, _, _)| *a == name)
            .filter_map(|(_, b, g)| Some((index(b)?, g.clone().unwrap_or_default())))
            .filter(|(i, _)| !claimed[*i])
            .collect();
        if heads.len() < 2 {
            continue;
        }
        let reach: Vec<Vec<usize>> = heads
            .iter()
            .map(|&(h, _)| {
                let mut seen = vec![h];
                let mut work = vec![h];
                while let Some(x) = work.pop() {
                    let Some(xn) = name_of(&list[x]) else { continue };
                    for (_, b, _) in pairs.iter().filter(|(a, _, _)| *a == xn) {
                        if let Some(j) = index(b).filter(|j| !seen.contains(j) && !claimed[*j]) {
                            seen.push(j);
                            work.push(j);
                        }
                    }
                }
                seen
            })
            .collect();
        let operands: Vec<(String, Vec<usize>)> = heads
            .iter()
            .enumerate()
            .map(|(k, (_, g))| {
                let mut members: Vec<usize> = reach[k].iter().copied().filter(|i| reach.iter().enumerate().all(|(o, r)| o == k || !r.contains(i))).collect();
                members.sort_by_key(|&i| pos(i));
                let guard = if kind == "DecisionNode" { g.clone() } else { String::new() };
                (guard, members)
            })
            .filter(|(_, m)| !m.is_empty())
            .collect();
        if operands.len() < 2 {
            continue;
        }
        for (_, m) in &operands {
            for &i in m {
                claimed[i] = true;
            }
        }
        out.push(Split { name, operator: if kind == "ForkNode" { "par" } else { "alt" }, operands });
    }
    out
}

/// One sub-action as a step (module doc), or `None` for a kind that draws nothing.
fn entry_step(m: &serde_yaml::Mapping, ctx: &Ctx) -> Option<Step> {
    let name = map_str(m, "name")?;
    let payload = map_str(m, "payload").map(|p| short_name(p).to_string());
    if let Some(step) = operation_call(m, name, ctx) {
        return Some(step);
    }
    let branch = |key: &str| match m.get(serde_yaml::Value::String(key.into())) {
        Some(serde_yaml::Value::Sequence(seq)) if !seq.is_empty() => Some(seq),
        _ => None,
    };
    match map_str(m, "kind") {
        Some("SendAction") => {
            let label = match &payload {
                Some(p) => format!("{name}({p})"),
                None => name.to_string(),
            };
            Some(Step::Message {
                name: name.to_string(),
                kind: MessageKind::Send,
                label,
                chain: map_str(m, "to").or_else(|| map_str(m, "via")).map(str::to_string),
                ret: None,
                // PI-SEQ-365#Q3 — a payload send is a signal: asynchronous, an open arrowhead
                is_async: payload.is_some(),
            })
        }
        Some("AcceptAction") => {
            let trigger_map = m.get(serde_yaml::Value::String("trigger".into())).and_then(|t| t.as_mapping());
            let trigger_kind = trigger_map.and_then(|t| map_str(t, "kind")).unwrap_or("");
            let trigger = trigger_map.and_then(|t| match trigger_kind {
                "message" => map_str(t, "payload").map(|p| short_name(p).to_string()),
                "timeOut" => map_str(t, "when").map(|w| format!("after {w}")),
                "at" => map_str(t, "when").map(|w| format!("at {w}")),
                "change" => map_str(t, "condition").map(|c| format!("when {c}")),
                _ => None,
            });
            let after = map_str(m, "after").map(str::trim).filter(|a| !a.is_empty());
            let via = map_str(m, "via").map(str::to_string);
            // REQ-TRS-SEQ-005 — waiting for time only, with no port: a self-message on the subject
            let timer_only = via.is_none() && payload.is_none() && (after.is_some() || matches!(trigger_kind, "timeOut" | "at"));
            if timer_only {
                let what = trigger.or_else(|| after.map(|a| format!("after {a}")))?;
                return Some(Step::Message { name: name.to_string(), kind: MessageKind::Own, label: format!("{name}({what})"), chain: None, ret: None, is_async: false });
            }
            let mut label = match payload.or(trigger) {
                Some(p) => format!("{name}({p})"),
                None => name.to_string(),
            };
            // REQ-TRS-SEQ-005 — a timeout on a message accept is a timing constraint on the message
            if let Some(a) = after {
                label.push_str(&format!(" {{timeout {a}}}"));
            }
            Some(Step::Message { name: name.to_string(), kind: MessageKind::Accept, label, chain: via, ret: None, is_async: false })
        }
        Some("IfAction") => {
            let cond = map_str(m, "condition").unwrap_or("").to_string();
            let then_list = branch("then");
            let then = then_list.map(|seq| ordered_steps(seq, None, None, false, ctx)).unwrap_or_default();
            // REQ-TRS-SEQ-004 — alt with an else operand, opt without, break when the then branch terminates
            let operator;
            let mut operands = vec![(cond, then)];
            match branch("else") {
                Some(seq) => {
                    operator = "alt";
                    operands.push(("else".to_string(), ordered_steps(seq, None, None, false, ctx)));
                }
                None => {
                    let terminates = then_list.and_then(|seq| seq.last()).and_then(kind_of) == Some("TerminateAction");
                    operator = if terminates { "break" } else { "opt" };
                }
            }
            Some(Step::Fragment { name: name.to_string(), operator, operands })
        }
        Some("LoopAction") => {
            let children = match m.get(serde_yaml::Value::String("body".into())) {
                Some(serde_yaml::Value::Sequence(seq)) => ordered_steps(seq, None, None, false, ctx),
                _ => Vec::new(),
            };
            let condition = match (map_str(m, "loopKind"), map_str(m, "condition")) {
                (Some("for"), _) => match (map_str(m, "variable"), map_str(m, "sequence")) {
                    (Some(v), Some(s)) => format!("for {v} in {s}"),
                    (_, Some(s)) => format!("for {s}"),
                    _ => String::new(),
                },
                (Some("until"), Some(c)) => format!("until {c}"),
                (_, Some(c)) => c.to_string(),
                _ => String::new(),
            };
            // PI-SEQ-365#Q4 — a parallel loop stays a loop, labelled `[parallel]` before its guard (no `par` wrapper)
            let parallel = m.get(serde_yaml::Value::String("isParallel".into())).and_then(serde_yaml::Value::as_bool) == Some(true);
            let condition = if parallel { format!("{PARALLEL} {condition}").trim_end().to_string() } else { condition };
            Some(Step::Fragment { name: name.to_string(), operator: "loop", operands: vec![(condition, children)] })
        }
        _ => None,
    }
}

/// A `SendAction`/`PerformAction` that names an operation (`REQ-TRS-SEQ-002`, `-003`): a message labelled with the
/// operation's signature to the participant `to:`/`via:` names, else to the component that provides the operation
/// (the subject itself — a self-call — when it does, else the one part that does, else the owner); an asynchronous
/// call is an open arrow with no return; a synchronous one returns its return type and `out`/`inout` parameters.
/// `None` when `operation:` is absent or does not resolve (the sub-action is then drawn as before).
fn operation_call(m: &serde_yaml::Mapping, name: &str, ctx: &Ctx) -> Option<Step> {
    use serde_yaml::Value as Y;
    if !matches!(map_str(m, "kind"), Some("SendAction" | "PerformAction")) {
        return None;
    }
    let (elements, resolver) = (ctx.elements, ctx.resolver);
    let (owner, op) = crate::operations::find_operation(elements, resolver, map_str(m, "operation")?).ok()?;
    let op_name = op.get("name").and_then(Y::as_str)?;
    let param = |p: &serde_yaml::Mapping| -> Option<String> {
        let n = map_str(p, "name")?;
        Some(match map_str(p, "typedBy").or_else(|| map_str(p, "type")) {
            Some(t) => format!("{n}: {}", short_name(t)),
            None => n.to_string(),
        })
    };
    let declared: Vec<&serde_yaml::Mapping> = op.get("parameters").and_then(Y::as_sequence).into_iter().flatten().filter_map(Y::as_mapping).collect();
    let direction = |p: &serde_yaml::Mapping| map_str(p, "direction").unwrap_or("in").to_string();
    let params: Vec<String> = declared.iter().filter(|p| matches!(direction(p).as_str(), "in" | "inout")).filter_map(|p| param(p)).collect();
    let outs: Vec<String> = declared.iter().filter(|p| matches!(direction(p).as_str(), "out" | "inout")).filter_map(|p| param(p)).collect();
    let returns = op.get("returnType").and_then(Y::as_str).map(|t| short_name(t).to_string());
    let mut label = format!("{op_name}({}){}", params.join(", "), returns.as_ref().map(|t| format!(": {t}")).unwrap_or_default());
    // PI-SEQ-365#Q2 — a call's time limit, drawn as an accept's `after:` is (REQ-TRS-SEQ-005)
    let timeout = match m.get(Y::String("timeout".into())) {
        Some(Y::String(t)) => Some(t.trim().to_string()),
        Some(Y::Number(n)) => Some(n.to_string()),
        _ => None,
    };
    if let Some(t) = timeout.filter(|t| !t.is_empty()) {
        label.push_str(&format!(" {{timeout {t}}}"));
    }
    let is_async = op.get("isAsync").and_then(Y::as_bool) == Some(true);
    let errors: Vec<String> = match op.get("errors") {
        Some(Y::String(e)) => vec![short_name(e).to_string()],
        Some(Y::Sequence(q)) => q.iter().filter_map(Y::as_str).map(|e| short_name(e).to_string()).collect(),
        _ => Vec::new(),
    };
    let handed_back: Vec<String> = returns.into_iter().chain(outs).collect();
    let ret = (!is_async && !handed_back.is_empty()).then(|| {
        let r = handed_back.join(", ");
        if errors.is_empty() {
            r
        } else {
            format!("{r} ! {}", errors.join(", "))
        }
    });
    let chain = match map_str(m, "to").or_else(|| map_str(m, "via")) {
        Some(c) => c.to_string(),
        None => provider(owner, ctx),
    };
    Some(Step::Message { name: name.to_string(), kind: MessageKind::Send, label, chain: Some(chain), ret, is_async })
}

/// Who receives a call of an operation `owner` declares (`REQ-TRS-SEQ-003`), by the rule `REQ-TRS-ARCH-009` uses: the
/// subject when the part it stands for provides it; else, unless the owner is itself a part, the one part in the
/// model that provides it; else the owner.
fn provider(owner: &RawElement, ctx: &Ctx) -> String {
    use crate::operations::provides;
    let (elements, resolver) = (ctx.elements, ctx.resolver);
    if ctx.callers.iter().any(|c| provides(c, owner, elements, resolver)) {
        return ctx.subject.to_string();
    }
    if !matches!(owner.frontmatter.element_type, Some(ElementType::PartDef | ElementType::Part)) {
        let mut found = elements
            .iter()
            .filter(|e| matches!(e.frontmatter.element_type, Some(ElementType::PartDef | ElementType::Part)))
            .filter(|e| provides(e, owner, elements, resolver));
        if let (Some(only), None) = (found.next(), found.next()) {
            return only.qualified_name.clone();
        }
    }
    owner.qualified_name.clone()
}

/// Kahn's algorithm over the `after`/`before` pairs that name two different entries of `list` — directly, or through
/// a chain of names that are not entries (control nodes) — always taking the lowest declaration index among the
/// ready entries; whatever a cycle leaves is appended in declaration order.
fn topological_order(list: &[serde_yaml::Value], successions: &[serde_yaml::Value]) -> Vec<usize> {
    let name_of = |v: &serde_yaml::Value| v.as_mapping().and_then(|m| map_str(m, "name")).map(str::to_string);
    let names: Vec<Option<String>> = list.iter().map(name_of).collect();
    let is_entry = |n: &str, i: usize| names[i].as_deref() == Some(n) && !kind_of(&list[i]).is_some_and(|k| CONTROL_KINDS.contains(&k));
    let index = |n: &str| (0..list.len()).find(|&i| is_entry(n, i));
    let pairs: Vec<(String, String)> = successions
        .iter()
        .filter_map(|s| s.as_mapping())
        .filter_map(|m| Some((map_str(m, "after")?.trim().to_string(), map_str(m, "before")?.trim().to_string())))
        .collect();
    // the entries reached from `b`: itself if it is one, else through the names that are not entries
    let reached = |b: &str| -> Vec<usize> {
        let mut out = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        let mut work = vec![b.to_string()];
        while let Some(x) = work.pop() {
            if seen.contains(&x) {
                continue;
            }
            seen.push(x.clone());
            match index(&x) {
                Some(i) => out.push(i),
                None => work.extend(pairs.iter().filter(|(a, _)| *a == x).map(|(_, b)| b.clone())),
            }
        }
        out
    };
    let mut indeg = vec![0usize; list.len()];
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); list.len()];
    for (a, b) in &pairs {
        let Some(a) = index(a) else { continue };
        for b in reached(b) {
            if a == b || succ[a].contains(&b) {
                continue;
            }
            succ[a].push(b);
            indeg[b] += 1;
        }
    }
    let mut done = vec![false; list.len()];
    let mut out = Vec::with_capacity(list.len());
    while out.len() < list.len() {
        match (0..list.len()).find(|&i| !done[i] && indeg[i] == 0) {
            Some(i) => {
                done[i] = true;
                out.push(i);
                for &b in &succ[i] {
                    // A predecessor emitted to break a cycle may already be at zero.
                    indeg[b] = indeg[b].saturating_sub(1);
                }
            }
            None => {
                // A cycle: break it at the first undone entry.
                let i = (0..list.len()).find(|&i| !done[i]).expect("some entry is undone");
                done[i] = true;
                indeg[i] = 0;
                out.push(i);
                for &b in &succ[i] {
                    indeg[b] = indeg[b].saturating_sub(1);
                }
            }
        }
    }
    out
}

/// A fragment or operand node; its pin is filled in once its span is known.
fn fragment_node(id: String, element_ref: String, kind: NodeKind, label: String, stereotype: Option<String>, parent: Option<&str>) -> Node {
    Node {
        id,
        element_ref,
        resolved: true,
        element_type: None,
        kind,
        label,
        stereotype,
        parent: parent.map(str::to_string),
        direction: None,
        side: None,
        lines: Vec::new(),
        is_abstract: false,
        pin: None,
        banners: Vec::new(),
        stereo: None,
        feature: None,
        mark: None,
        flow: None,
        faded: false,
    }
}

fn is_part_like(e: &RawElement) -> bool {
    matches!(e.frontmatter.element_type, Some(ElementType::PartDef) | Some(ElementType::Part) | Some(ElementType::ItemDef) | Some(ElementType::Item))
}

fn element_participant(e: &RawElement) -> Participant<'_> {
    let et = e.frontmatter.element_type.as_ref();
    Participant {
        key: e.qualified_name.clone(),
        label: display_name(e),
        element: Some(e),
        stereotype: et.map(stereotype_for_type),
        element_type: et.map(|t| t.name().to_string()),
        resolved: true,
        kind: NodeKind::Lifeline,
    }
}

/// Whether `e` performs `subject` (a `performs:` entry typed by it or, GH #568, subsetting it).
fn performs(e: &RawElement, subject: &RawElement) -> bool {
    e.frontmatter.performs.as_deref().unwrap_or(&[]).iter().any(|p| performed_ref(p) == Some(subject.qualified_name.as_str()))
}

/// Resolve a `to:`/`via:` feature chain to its participant (module doc):
/// a model reference (a port element resolving to its owner), an inline
/// feature of the subject (a part usage, or a port — owned by the subject
/// itself), a port name owned by a part in the model (one that performs the
/// subject first), else the chain itself, unresolved.
fn resolve_participant<'a>(chain: &str, subject: &'a RawElement, elements: &'a [RawElement], resolver: &Resolver) -> Participant<'a> {
    let norm = chain.trim().replace('.', "::");
    let segments: Vec<&str> = norm.split("::").filter(|s| !s.is_empty()).collect();

    // 1. The whole chain names an element.
    if let Some(e) = resolver.resolve_ref(elements, &norm) {
        if matches!(e.frontmatter.element_type, Some(ElementType::PortDef) | Some(ElementType::Port)) {
            if let Some(owner) = e.qualified_name.rsplit_once("::").and_then(|(o, _)| resolver.resolve_ref(elements, o)) {
                return element_participant(owner);
            }
        }
        return element_participant(e);
    }

    // 2. The first segment is an inline feature of the subject.
    if let Some(first) = segments.first() {
        let feats = features_of(subject, elements, resolver);
        if let Some(f) = feats.iter().find(|f| f.name == *first) {
            match f.role {
                FeatureRole::Part => {
                    let def = f.typed_by.as_deref().and_then(|t| resolver.resolve_ref(elements, t));
                    let label = match def {
                        Some(d) => format!("{} : {}", f.name, display_name(d)),
                        None => f.name.clone(),
                    };
                    return Participant {
                        key: format!("{}::{}", subject.qualified_name, f.name),
                        label,
                        element: def,
                        stereotype: Some("part".to_string()),
                        element_type: Some("Part".to_string()),
                        resolved: true,
                        kind: NodeKind::Lifeline,
                    };
                }
                FeatureRole::Port => return element_participant(subject),
                _ => {}
            }
        }
        // 3. A prefix names an element and the rest a port it owns; or a lone
        //    port name owned by a part in the model (a performer first).
        if segments.len() >= 2 {
            let (owner, port) = (segments[..segments.len() - 1].join("::"), segments[segments.len() - 1]);
            if let Some(e) = resolver.resolve_ref(elements, &owner) {
                if features_of(e, elements, resolver).iter().any(|f| f.name == port && f.role == FeatureRole::Port) {
                    return element_participant(e);
                }
            }
        } else {
            let owners: Vec<&RawElement> = elements
                .iter()
                .filter(|e| is_part_like(e))
                .filter(|e| features_of(e, elements, resolver).iter().any(|f| f.name == *first && f.role == FeatureRole::Port))
                .collect();
            if let Some(e) = owners.iter().find(|e| performs(e, subject)).or_else(|| owners.first()) {
                return element_participant(e);
            }
        }
    }

    // 4. Unresolved: a dashed lifeline named by the chain text.
    Participant { key: chain.trim().to_string(), label: chain.trim().to_string(), element: None, stereotype: None, element_type: None, resolved: false, kind: NodeKind::Lifeline }
}

#[cfg(test)]
mod tests {
    use super::super::testkit::*;
    use super::*;

    fn edges_of(g: &DiagramGraph) -> Vec<(String, String, String)> {
        g.edges.iter().map(|e| (e.source.clone(), e.target.clone(), e.label.clone().unwrap_or_default())).collect()
    }

    #[test]
    fn participants_appear_in_execution_order_subject_first_then_actors() {
        let d = diagram("Sequence", "Flow::Startup", |_| {});
        let (g, issues) = derive_it(&d);
        assert!(issues.is_empty(), "{issues:?}");
        let lifelines: Vec<(&str, NodeKind, &str, bool)> = g
            .nodes
            .iter()
            .filter(|n| matches!(n.kind, NodeKind::Lifeline | NodeKind::Actor))
            .map(|n| (n.id.as_str(), n.kind, n.label.as_str(), n.resolved))
            .collect();
        assert_eq!(
            lifelines,
            vec![
                ("s-flow-startup", NodeKind::Lifeline, "Startup", true),
                // awaitReady via statusIn: the port's owner, Controller (it performs Startup).
                ("s-flow-startup-flow-controller", NodeKind::Lifeline, "Controller", true),
                // sendPower to Flow::Motor.
                ("s-flow-startup-flow-motor", NodeKind::Lifeline, "Motor", true),
                // coolDown to fan.ctrl: nothing owns it.
                ("s-flow-startup-fan-ctrl", NodeKind::Lifeline, "fan.ctrl", false),
                ("s-flow-startup-flow-operator", NodeKind::Actor, "Operator", true),
            ]
        );
        assert_eq!(g.node("s-flow-startup").unwrap().stereotype.as_deref(), Some("action def"));
        assert_eq!(g.node("s-flow-startup-flow-controller").unwrap().stereotype.as_deref(), Some("part def"));
        assert!(g.node("s-flow-startup-fan-ctrl").unwrap().stereotype.is_none());
    }

    #[test]
    fn messages_follow_the_successions_and_descend_into_branches_and_bodies() {
        let d = diagram("Sequence", "Flow::Startup", |_| {});
        let (g, _) = derive_it(&d);
        // Declaration order is spinUp, sendPower, awaitReady, checkTemp, pollLoop,
        // finish; the successions reorder to spinUp, awaitReady, sendPower,
        // pollLoop, checkTemp, finish.
        assert_eq!(
            edges_of(&g),
            vec![
                ("s-flow-startup-flow-controller".into(), "s-flow-startup".into(), "awaitReady(Ready)".into()),
                ("s-flow-startup".into(), "s-flow-startup-flow-motor".into(), "sendPower(PowerCmd)".into()),
                ("s-flow-startup".into(), "s-flow-startup-flow-controller".into(), "poll(Poll)".into()),
                ("s-flow-startup".into(), "s-flow-startup-fan-ctrl".into(), "coolDown(Cool)".into()),
                ("s-flow-startup".into(), "s-flow-startup-flow-motor".into(), "proceed(Go)".into()),
            ]
        );
        // the accept is a message; every send carries a payload, a signal, so is asynchronous (PI-SEQ-365#Q3)
        assert_eq!(g.edges[0].kind, EdgeKind::Message);
        assert!(g.edges[1..].iter().all(|e| e.kind == EdgeKind::AsyncMessage));
        assert_eq!(g.edges[0].id, "e-flow-startup-awaitready");
        assert_eq!(g.edges[0].element_ref.as_deref(), Some("Flow::Startup::awaitReady"));
        // Rows: tallest header 56 (an actor) + 16, then a row per message with
        // a fragment head before `poll` and `coolDown`.
        let ys: Vec<f64> = g.edges.iter().map(|e| e.waypoints.as_ref().unwrap()[0].y).collect();
        assert!(ys.windows(2).all(|w| w[1] > w[0]), "rows descend: {ys:?}");
        assert_eq!(ys[0], 56.0 + 16.0 + 24.0);
        assert_eq!(ys[1], ys[0] + ROW_PITCH);
    }

    #[test]
    fn fragments_span_their_messages_and_the_activation_spans_the_subjects() {
        let d = diagram("Sequence", "Flow::Startup", |_| {});
        let (g, _) = derive_it(&d);
        let frags: Vec<(&str, &str, &str)> = g
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Fragment)
            .map(|n| (n.id.as_str(), n.stereotype.as_deref().unwrap_or(""), n.label.as_str()))
            .collect();
        assert_eq!(frags, vec![("s-flow-startup-pollloop", "loop", "[not ready]"), ("s-flow-startup-checktemp", "alt", "[temp > 90]")]);
        let lp = g.node("s-flow-startup-pollloop").unwrap().pin.unwrap();
        let poll = &g.edges[2].waypoints.as_ref().unwrap();
        // The loop box encloses its one message horizontally and vertically.
        assert!(lp.x < poll[0].x.min(poll[1].x) && lp.x + lp.w.unwrap() > poll[0].x.max(poll[1].x));
        assert!(lp.y < poll[0].y && lp.y + lp.h.unwrap() > poll[0].y);
        let alt = g.node("s-flow-startup-checktemp").unwrap().pin.unwrap();
        let cool = &g.edges[3].waypoints.as_ref().unwrap();
        let go = &g.edges[4].waypoints.as_ref().unwrap();
        assert!(alt.x < cool[1].x.min(go[1].x) - 20.0 && alt.x + alt.w.unwrap() > cool[1].x.max(go[1].x) + 20.0);
        assert!(alt.y < cool[0].y && alt.y + alt.h.unwrap() > go[0].y);
        assert!(alt.y > lp.y + lp.h.unwrap(), "fragments do not overlap");
        // The activation sits on the subject's lifeline, parent-relative, from the first to the last row.
        let act = g.node("s-flow-startup-activation").unwrap();
        assert_eq!(act.kind, NodeKind::Activation);
        assert_eq!(act.parent.as_deref(), Some("s-flow-startup"));
        let ap = act.pin.unwrap();
        assert_eq!(ap.x, (HEADER_W - ACTIVATION_W) / 2.0);
        let first = g.edges[0].waypoints.as_ref().unwrap()[0].y;
        let last = g.edges[4].waypoints.as_ref().unwrap()[0].y;
        assert_eq!(ap.y, first - 8.0);
        assert_eq!(ap.y + ap.h.unwrap(), last + 8.0);
    }

    #[test]
    fn everything_is_pinned_and_messages_run_horizontally_between_stems() {
        let d = diagram("Sequence", "Flow::Startup", |_| {});
        let (g, _) = derive_it(&d);
        assert!(g.is_fully_pinned());
        assert_eq!(g.layout_hints.algorithm, crate::vis::ir::LayoutAlgorithm::Fixed);
        for (i, n) in g.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Lifeline | NodeKind::Actor)).enumerate() {
            let p = n.pin.unwrap();
            assert_eq!((p.x, p.y, p.w), (i as f64 * LIFELINE_PITCH, 0.0, Some(HEADER_W)));
            assert_eq!(p.h, Some(if n.kind == NodeKind::Actor { ACTOR_H } else { HEADER_H }));
        }
        for e in &g.edges {
            let w = e.waypoints.as_ref().expect("waypoints");
            assert_eq!(w.len(), 2);
            assert_eq!(w[0].y, w[1].y);
            let col = |id: &str| g.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Lifeline | NodeKind::Actor)).position(|n| n.id == id).unwrap();
            assert_eq!(w[0].x, col(&e.source) as f64 * LIFELINE_PITCH + HEADER_W / 2.0);
            assert_eq!(w[1].x, col(&e.target) as f64 * LIFELINE_PITCH + HEADER_W / 2.0);
        }
    }

    #[test]
    fn filters_drop_a_participant_and_its_messages_and_name_strays() {
        let d = diagram("Sequence", "Flow::Startup", |fm| {
            fm.exclude = Some(vec!["Flow::Controller".into(), "Ghost".into()]);
        });
        let (g, issues) = derive_it(&d);
        assert!(g.node("s-flow-startup-flow-controller").is_none());
        assert!(g.edges.iter().all(|e| !e.source.contains("controller") && !e.target.contains("controller")));
        assert_eq!(g.edges.len(), 3);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].code, "W417");
        assert!(issues[0].message.contains("'Ghost'"));
        // Short names match too; the subject is never filtered.
        let d = diagram("Sequence", "Flow::Startup", |fm| fm.include = Some(vec!["Motor".into()]));
        let (g, issues) = derive_it(&d);
        assert!(issues.is_empty(), "{issues:?}");
        let ids: Vec<&str> = g.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Lifeline | NodeKind::Actor)).map(|n| n.id.as_str()).collect();
        assert_eq!(ids, vec!["s-flow-startup", "s-flow-startup-flow-motor"]);
        assert_eq!(g.edges.len(), 2);
    }

    #[test]
    fn wrong_subject_type_is_w418() {
        let d = diagram("Sequence", "Sys::Engine", |_| {});
        let (g, issues) = derive_it(&d);
        assert!(g.nodes.is_empty());
        assert_eq!(issues[0].code, "W418");
        assert!(issues[0].message.contains("PartDef"));
    }

    #[test]
    fn a_subject_without_messages_has_a_lone_lifeline_and_no_activation() {
        let d = diagram("Sequence", "Sys::Startup", |_| {});
        let (g, issues) = derive_it(&d);
        assert!(issues.is_empty());
        assert_eq!(g.nodes.len(), 1);
        assert_eq!(g.nodes[0].kind, NodeKind::Lifeline);
        assert!(g.edges.is_empty());
        assert!(g.is_fully_pinned());
    }

    #[test]
    fn topological_order_breaks_ties_and_cycles_by_declaration() {
        let list = yaml_list("- {name: a}\n- {name: b}\n- {name: c}\n- {name: d}\n");
        let s = yaml_list("- {after: c, before: a}\n- {after: start, before: c}\n- {after: d, before: d}\n");
        assert_eq!(topological_order(&list, &s), vec![1, 2, 0, 3]);
        // A cycle a ⇄ b: the ready entries go first, then the cycle is broken
        // at its first declared entry.
        let cyc = yaml_list("- {after: a, before: b}\n- {after: b, before: a}\n");
        assert_eq!(topological_order(&list, &cyc), vec![2, 3, 0, 1]);
    }
}
