//! The requirement hover (GH #386, `REQ-TRS-LSP-051`): the normative text, the trace, and the
//! verification state in the vocabulary of `coverage tree` with the last recorded verdicts.
//!
//! Nothing is re-derived here: the state is `covtree::summary` over `matrix::requirement_rollup`, as
//! `coverage tree <req>` prints it; the trace is the index the type and call hierarchies walk (GH #385);
//! a TestCase's verdict is `query::tc_verdict` over the results sidecar, as `trace` shows it. With a
//! configuration selected, the coverage is that of its projection (`coverage tree --config`) and the
//! trace leaves out what is not active in it.

use std::collections::HashMap;

use syscribe_model::config::CoveragePolicy;
use syscribe_model::element::RawElement;
use syscribe_model::resolver::Resolver;
use syscribe_model::results::ResultsData;
use syscribe_model::validator::{validate_with_config, ValidationResult};

use super::store::LspStore;
use super::trace::{visible, Rel, TraceIndex};
use super::variant::View;
use crate::query::{tc_verdict, TcVerdict};

/// What the coverage of a requirement is computed from, once per reload and configuration.
pub(super) struct Coverage {
    /// The projected elements, with a configuration selected; else the store's are used.
    projected: Option<Vec<RawElement>>,
    resolver: Resolver,
    result: ValidationResult,
    states: HashMap<String, &'static str>,
    policy: CoveragePolicy,
    results: Option<ResultsData>,
    /// The selected configuration's label.
    label: Option<String>,
}

impl Coverage {
    /// Validate the model (the projection of `view`, if any) and roll its coverage up, as `coverage tree
    /// [--config]` does.
    pub(super) fn build(store: &LspStore, view: Option<&View>) -> Coverage {
        let projected = view.map(|v| syscribe_model::projection::project(&store.elements, &v.sel));
        let elements: &[RawElement] = projected.as_deref().unwrap_or(&store.elements);
        let resolver = Resolver::new(elements);
        let result = validate_with_config(elements, &store.config);
        let results = store.config.results.as_ref().map(|r| match view {
            // ADR-SYS-EVXFER-001: as `coverage tree --config`, with transferred evidence when `[results] transfer` is on.
            Some(v) => syscribe_model::evidence_transfer::Transfer::new(&store.elements, &store.config.transfer).effective_for_config(r, &v.label),
            None => r.clone(),
        });
        let states = crate::matrix::requirement_rollup(elements, results.as_ref());
        let policy = CoveragePolicy::load(&store.model_root);
        Coverage { projected, resolver, result, states, policy, results, label: view.map(|v| v.label.clone()) }
    }

    fn elements<'a>(&'a self, store: &'a LspStore) -> &'a [RawElement] {
        self.projected.as_deref().unwrap_or(&store.elements)
    }
}

/// The normative text: the body before the first `##` heading, its first `max` non-empty lines, and
/// whether there is more.
fn normative_lines(doc: &str, max: usize) -> (Vec<&str>, bool) {
    let mut lines: Vec<&str> = Vec::new();
    let mut more = false;
    for l in doc.lines() {
        if l.trim_start().starts_with("##") {
            break;
        }
        if l.trim().is_empty() {
            continue;
        }
        if lines.len() == max {
            more = true;
            break;
        }
        lines.push(l.trim_end());
    }
    (lines, more)
}

fn key(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

fn verdict_word(v: TcVerdict) -> &'static str {
    match v {
        TcVerdict::Pass => "pass",
        TcVerdict::Fail => "fail",
        TcVerdict::Waived => "waived",
        TcVerdict::Unknown => "no result",
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The hover section of the requirement `elem` (an element of the store), to follow the summary.
pub(super) fn section(store: &LspStore, cov: &Coverage, ix: &TraceIndex, view: Option<&View>, elem: &RawElement) -> String {
    let fm = &elem.frontmatter;
    let mut md = String::from("\n\n---\n\n");
    let (lines, more) = normative_lines(&elem.doc, 3);
    for l in &lines {
        md.push_str(&format!("> {l}\n"));
    }
    if more {
        md.push_str("> …\n");
    }
    if !lines.is_empty() {
        md.push('\n');
    }
    let fields: Vec<String> = [("reqDomain", fm.req_domain.as_deref()), ("reqClass", fm.req_class.as_deref())]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| format!("{k}: `{v}`")))
        .collect();
    if !fields.is_empty() {
        md.push_str(&format!("{}\n\n", fields.join(" · ")));
    }

    // The trace, as the hierarchies walk it.
    let i = store.resolver.by_qname.get(&elem.qualified_name).copied();
    let names = |edges: &[super::trace::Edge], rel: Option<Rel>| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in edges.iter().filter(|e| rel.is_none_or(|r| e.rel == r)).filter(|e| visible(store, view, e.other)) {
            let k = key(&store.elements[e.other]);
            if !out.contains(&k) {
                out.push(k);
            }
        }
        out
    };
    let ticked = |v: &[String]| v.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ");
    let (parents, children, satisfiers, verifiers) = match i {
        Some(i) => (
            // `derivedFrom:` only: the type hierarchy also carries `supertype:` edges (GH #385).
            names(ix.parents_of(i), Some(Rel::DerivedFrom)),
            names(ix.children_of(i), Some(Rel::DerivedFrom)).len(),
            names(ix.incoming_of(i), Some(Rel::Satisfies)),
            ix.incoming_of(i).iter().filter(|e| e.rel == Rel::Verifies && visible(store, view, e.other)).map(|e| e.other).fold(Vec::new(), |mut v, o| {
                if !v.contains(&o) {
                    v.push(o);
                }
                v
            }),
        ),
        None => (Vec::new(), 0, Vec::new(), Vec::new()),
    };
    let parents = if parents.is_empty() { "no parent".to_string() } else { format!("derived from {}", ticked(&parents)) };
    md.push_str(&format!("{parents} · {}\n\n", plural(children, "derived child", "derived children")));
    if satisfiers.is_empty() {
        md.push_str("satisfied by: none\n\n");
    } else {
        md.push_str(&format!("satisfied by: {}\n\n", ticked(&satisfiers)));
    }

    // The verification state, as `coverage tree` prints it.
    let s = crate::covtree::summary(elem, cov.elements(store), &cov.resolver, &cov.result, &cov.states, &cov.policy);
    let lens = cov.label.as_ref().map(|l| format!(" in `{l}`")).unwrap_or_default();
    if s.leaf {
        md.push_str(&format!("verification: **{}**{lens} ({})", s.own, plural(s.direct, "direct test", "direct tests")));
    } else {
        md.push_str(&format!(
            "verification: **{}**{lens} ({} of {} leaves verified, {} planned, {} uncovered; {}; rule: {})",
            s.verdict,
            s.verified,
            s.leaves,
            s.planned,
            s.uncovered,
            plural(s.direct, "direct test", "direct tests"),
            s.rule
        ));
    }
    if verifiers.is_empty() {
        md.push_str("\n\nno verifying test");
    }
    for o in verifiers {
        let tc = &store.elements[o];
        let mut what: Vec<&str> = Vec::new();
        if let Some(st) = tc.frontmatter.status.as_deref() {
            what.push(st);
        }
        if let Some(l) = tc.frontmatter.test_level.as_deref() {
            what.push(l);
        }
        // A global pass withheld from the selected Configuration says why (ADR-SYS-EVXFER-002).
        let held = cov.results.as_ref().and_then(|r| r.withheld.get(&syscribe_model::result_join::canonical(tc))).map(|w| format!(" ({})", w.suffix())).unwrap_or_default();
        md.push_str(&format!("\n- `{}` {}: {}{held}", key(tc), what.join(" · "), verdict_word(tc_verdict(tc, cov.results.as_ref()))));
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_normative_text_stops_at_the_first_heading() {
        let (l, more) = normative_lines("\nThe system shall a.\n\nAnd b.\n## Rationale\nx\n", 3);
        assert_eq!(l, ["The system shall a.", "And b."]);
        assert!(!more);
        let (l, more) = normative_lines("a\nb\nc\nd\n", 3);
        assert_eq!(l.len(), 3);
        assert!(more);
    }
}
