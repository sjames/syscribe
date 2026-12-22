//! PlanningItem priority (GH #622, `ADR-SYS-PLANITEM-002`, `REQ-TRS-PLANITEM-011..012`).
//!
//! A `PlanningItem` may carry `priority: urgent | high | medium | low` (GitHub's default Priority field,
//! lowercased); absent ranks as `medium`. A value outside the four is `E729` (checked in the validator).
//! On a software `PartDef`/`Part` the same key is the integer scheduling priority (`REQ-TRS-BUD-004`) —
//! this module never reads it there.
//!
//! The *effective* priority of an open item is the highest own priority of the item and of every open
//! item that waits on it, directly or transitively. It is computed here and never written. Item W waits
//! on item B when B is an open PlanningItem named in W's `blockedBy:`, when B is an open child of W, or
//! when W's `blockedBy:` names an unmet element that is not a PlanningItem and B is an open PlanningItem
//! whose `achieves:` names it. A met blocker, an unresolved entry and a cited question raise nothing.

use std::collections::{HashMap, VecDeque};

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;

/// A priority level, least pressing first so that `max` is the most pressing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Low,
    Medium,
    High,
    Urgent,
}

/// The four values, most pressing first (the order `E729`, `--priority` and the field spec list them in).
pub const LEVELS: &[&str] = &["urgent", "high", "medium", "low"];

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Urgent => "urgent",
            Level::High => "high",
            Level::Medium => "medium",
            Level::Low => "low",
        }
    }

    pub fn parse(s: &str) -> Option<Level> {
        match s {
            "urgent" => Some(Level::Urgent),
            "high" => Some(Level::High),
            "medium" => Some(Level::Medium),
            "low" => Some(Level::Low),
            _ => None,
        }
    }
}

fn is_pi(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::PlanningItem)
}

fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

fn raw_text(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_yaml::to_string(other).map(|s| s.trim().to_string()).unwrap_or_default(),
    }
}

/// The own priority of a PlanningItem: `Ok(None)` when absent, `Err(raw)` when not one of the four.
pub fn own(e: &RawElement) -> Result<Option<Level>, String> {
    match &e.frontmatter.priority {
        None => Ok(None),
        Some(serde_yaml::Value::String(s)) => Level::parse(s).map(Some).ok_or_else(|| s.clone()),
        Some(v) => Err(raw_text(v)),
    }
}

/// The own priority as it ranks: absent or malformed is `medium`.
pub fn own_rank(e: &RawElement) -> Level {
    own(e).ok().flatten().unwrap_or(Level::Medium)
}

/// The nearest valid value for a bad one: common synonyms from other trackers first (`normal`, `P0`–`P3`,
/// Jira's `highest`/`lowest`), then a small edit distance.
pub fn suggestion(raw: &str) -> Option<&'static str> {
    let w = raw.trim().to_lowercase();
    let syn = match w.as_str() {
        "normal" | "p2" | "moderate" | "default" => Some("medium"),
        "p0" | "highest" | "critical" | "blocker" | "asap" => Some("urgent"),
        "p1" | "major" | "important" => Some("high"),
        "p3" | "p4" | "lowest" | "minor" | "trivial" => Some("low"),
        _ => None,
    };
    syn.or_else(|| Level::parse(&w).map(Level::name)).or_else(|| crate::hints::nearest(&w, LEVELS))
}

/// The `E729` message for a bad value.
pub fn e729_message(raw: &str) -> String {
    let hint = suggestion(raw).map(|s| format!(" (did you mean '{s}'?)")).unwrap_or_default();
    format!("PlanningItem priority '{raw}' is not one of {}{hint}; an absent priority ranks as medium", LEVELS.join(", "))
}

/// One item's priority as `next`, `list`, `steps`, `show` and `context` report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effective {
    /// The written value, `None` when absent (or malformed, `E729`).
    pub own: Option<Level>,
    pub effective: Level,
    /// The nearest open item whose own priority is the effective one, when higher than the own one.
    pub raised_by: Option<String>,
    /// The items from `raised_by` to this item, this item not included.
    pub raised_via: Option<Vec<String>>,
}

impl Effective {
    fn plain(e: &RawElement) -> Self {
        let own = own(e).ok().flatten();
        Effective { own, effective: own.unwrap_or(Level::Medium), raised_by: None, raised_via: None }
    }

    /// The `priority`/`effectivePriority`/`raisedBy`/`raisedVia` JSON fields.
    pub fn json_fields(&self) -> [(&'static str, serde_json::Value); 4] {
        [
            ("priority", serde_json::json!(self.own.map(Level::name))),
            ("effectivePriority", serde_json::json!(self.effective.name())),
            ("raisedBy", serde_json::json!(self.raised_by)),
            ("raisedVia", serde_json::json!(self.raised_via)),
        ]
    }

    /// `urgent, raised by PI-X` or `high`.
    pub fn short(&self) -> String {
        match &self.raised_by {
            Some(by) => format!("{}, raised by {by}", self.effective.name()),
            None => self.effective.name().to_string(),
        }
    }
}

/// The effective priority of every PlanningItem, keyed by qualified name.
#[derive(Debug, Clone, Default)]
pub struct Priorities {
    map: HashMap<String, Effective>,
}

impl Priorities {
    /// The item's priority; an item not computed (not a PlanningItem) gets its own value.
    pub fn of(&self, e: &RawElement) -> Effective {
        self.map.get(&e.qualified_name).cloned().unwrap_or_else(|| Effective::plain(e))
    }
}

fn is_open(e: &RawElement) -> bool {
    e.frontmatter.status.as_deref() != Some("done")
}

/// Compute the effective priority of every PlanningItem (`REQ-TRS-PLANITEM-012`).
pub fn compute(elements: &[RawElement]) -> Priorities {
    let resolver = Resolver::new(elements);
    compute_with(elements, &resolver)
}

pub fn compute_with(elements: &[RawElement], resolver: &Resolver) -> Priorities {
    // Open PlanningItems, sorted by label so every walk is deterministic.
    let mut open: Vec<&RawElement> = elements.iter().filter(|e| is_pi(e) && is_open(e)).collect();
    open.sort_by_key(|e| label(e));
    let index: HashMap<&str, usize> = open.iter().enumerate().map(|(i, e)| (e.qualified_name.as_str(), i)).collect();
    // Open items whose `achieves:` names each element (by qualified name).
    let mut achievers: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, e) in open.iter().enumerate() {
        for a in e.frontmatter.achieves.iter().flatten() {
            if let Some(t) = resolver.resolve_ref(elements, a) {
                achievers.entry(t.qualified_name.as_str()).or_default().push(i);
            }
        }
    }
    // waited_by[b] = the waiters w (w waits on b).
    let mut waited_by: Vec<Vec<usize>> = vec![Vec::new(); open.len()];
    for (w, e) in open.iter().enumerate() {
        for b in e.frontmatter.blocked_by.iter().flatten() {
            if crate::questions::cited(b).is_some() {
                continue; // answering a question is not work `next` offers
            }
            let Some(t) = resolver.resolve_ref(elements, b) else { continue };
            if is_pi(t) {
                if let Some(&bi) = index.get(t.qualified_name.as_str()) {
                    waited_by[bi].push(w);
                }
            } else if !crate::workflow::blocker_met(t) {
                for &bi in achievers.get(t.qualified_name.as_str()).into_iter().flatten() {
                    waited_by[bi].push(w);
                }
            }
        }
        if let Some(p) = e.frontmatter.parent.as_deref().and_then(|p| resolver.resolve_ref(elements, p)) {
            if let Some(&pi) = index.get(p.qualified_name.as_str()) {
                waited_by[w].push(pi); // the parent waits on this open child
            }
        }
    }
    for v in &mut waited_by {
        v.sort_unstable();
        v.dedup();
    }
    let own: Vec<Level> = open.iter().map(|e| own_rank(e)).collect();
    let labels: Vec<String> = open.iter().map(|e| label(e)).collect();

    let mut map: HashMap<String, Effective> = HashMap::new();
    for e in elements.iter().filter(|e| is_pi(e) && !is_open(e)) {
        map.insert(e.qualified_name.clone(), Effective::plain(e));
    }
    for (b, e) in open.iter().enumerate() {
        // Breadth-first over "waited on by" edges: distance and the next item toward `b`.
        let mut dist: Vec<Option<usize>> = vec![None; open.len()];
        let mut toward: Vec<usize> = vec![usize::MAX; open.len()];
        dist[b] = Some(0);
        let mut queue = VecDeque::from([b]);
        let mut best = own[b];
        while let Some(x) = queue.pop_front() {
            best = best.max(own[x]);
            for &w in &waited_by[x] {
                if dist[w].is_none() {
                    dist[w] = Some(dist[x].unwrap_or(0) + 1);
                    toward[w] = x;
                    queue.push_back(w);
                }
            }
        }
        let mut eff = Effective { own: own_of(e), effective: best, raised_by: None, raised_via: None };
        if best > own[b] {
            // The nearest origin at the effective level, ties broken by id.
            let origin = (0..open.len())
                .filter(|&i| own[i] == best)
                .filter_map(|i| dist[i].map(|d| (d, &labels[i], i)))
                .min()
                .map(|(_, _, i)| i);
            if let Some(o) = origin {
                let mut via = Vec::new();
                let mut x = o;
                while x != b && x != usize::MAX {
                    via.push(labels[x].clone());
                    x = toward[x];
                }
                eff.raised_by = Some(labels[o].clone());
                eff.raised_via = Some(via);
            }
        }
        map.insert(e.qualified_name.clone(), eff);
    }
    Priorities { map }
}

fn own_of(e: &RawElement) -> Option<Level> {
    own(e).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions_cover_other_trackers_and_typos() {
        assert_eq!(suggestion("normal"), Some("medium"));
        assert_eq!(suggestion("P0"), Some("urgent"));
        assert_eq!(suggestion("Highest"), Some("urgent"));
        assert_eq!(suggestion("hgh"), Some("high"));
        assert_eq!(suggestion("Urgent"), Some("urgent"));
        assert_eq!(suggestion("whenever"), None);
        assert!(e729_message("normal").contains("did you mean 'medium'"));
    }

    #[test]
    fn levels_order_most_pressing_highest() {
        assert!(Level::Urgent > Level::High && Level::High > Level::Medium && Level::Medium > Level::Low);
        for l in LEVELS {
            assert_eq!(Level::parse(l).map(Level::name), Some(*l));
        }
    }
}
