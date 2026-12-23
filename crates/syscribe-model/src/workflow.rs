//! Picking the next piece of work and judging whether an item may be called done (GH #485,
//! `REQ-TRS-NEXT-001`, `REQ-TRS-DONE-001`): the harness-independent half of the agent loop. A
//! harness — Claude Code, Codex, an editor agent — asks `syscribe next` what to work on and
//! `syscribe done <PI>` whether it may stop, instead of each re-deriving both from the model.
//!
//! This module holds the pure selection logic over the elements; the command layer adds the checks
//! that need the CLI crate (the stereotype gates, `trace-code`, the agent policy).

use std::collections::HashSet;

use crate::element::{ElementType, RawElement};
use crate::resolver::Resolver;

/// A PlanningItem an agent may take.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: String,
    pub qualified_name: String,
    pub name: String,
    pub status: String,
    pub achieves: Vec<String>,
    /// `in_progress` and unclaimed: work that was started and left, so it is offered first.
    pub resumable: bool,
    /// Things to know before starting: open questions an agent may answer, overlap with active work.
    pub hazards: Vec<String>,
    /// An expired claim on the item, as `(claimedBy, claimedAt)`: `claim` takes it over (GH #485).
    pub expired_claim: Option<(String, String)>,
    /// What taking the item means: work a leaf, or close a composite whose steps are all done (GH #604).
    pub kind: CandidateKind,
    /// Own and effective priority, with what raised it (GH #622, `REQ-TRS-PLANITEM-012`).
    pub priority: crate::priority::Effective,
    /// A recurring item's occurrence (`ADR-SYS-RECUR-001` D7): its state and next due date as of the run's date.
    pub due: Option<DueNote>,
}

/// The current occurrence of a recurring PlanningItem, as `next` orders by it.
#[derive(Debug, Clone, PartialEq)]
pub struct DueNote {
    pub state: crate::recurrence::State,
    pub next_due: Option<crate::recurrence::Date>,
    /// 0 overdue or never done, 1 due, 2 soon (`crate::recurrence::next_rank`).
    pub rank: u8,
}

/// What an offered item asks of the agent (GH #604, `REQ-TRS-NEXT-002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    /// A leaf: do the work.
    Work,
    /// A composite whose `steps` step(s) are all `done`: close it (`done <PI>`) or add steps.
    Close { steps: usize },
}

impl CandidateKind {
    /// The stable machine-readable name (`kind` in `next --json`).
    pub fn name(&self) -> &'static str {
        match self {
            CandidateKind::Work => "work",
            CandidateKind::Close { .. } => "close",
        }
    }

    /// The prose for a person, `None` for plain work.
    pub fn note(&self) -> Option<String> {
        match self {
            CandidateKind::Work => None,
            CandidateKind::Close { steps } => Some(format!("composite: all {steps} step(s) done — close it or add steps")),
        }
    }
}

/// Why an item is not offered, as a stable machine-readable kind (GH #604, `REQ-TRS-NEXT-002`); the prose
/// is in [`Skipped::reason`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipKind {
    /// Its status is neither `todo` nor `in_progress` (nor `done`, which is not listed).
    Status,
    /// A live claim by someone.
    Claimed,
    /// A composite with steps not yet done: work the steps.
    OpenSteps,
    /// An unmet `blockedBy:` entry.
    Blocked,
    /// An open question reserved to a person.
    WaitingOnPerson,
    /// A recurring item not yet within its window, or whose recurrence has ended (`ADR-SYS-RECUR-001` D7).
    NotDue,
}

impl SkipKind {
    /// The stable machine-readable name (`kind` in `next --json`).
    pub fn name(&self) -> &'static str {
        match self {
            SkipKind::Status => "status",
            SkipKind::Claimed => "claimed",
            SkipKind::OpenSteps => "openSteps",
            SkipKind::Blocked => "blocked",
            SkipKind::WaitingOnPerson => "waitingOnPerson",
            SkipKind::NotDue => "notDue",
        }
    }
}

/// A PlanningItem that is not offered, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub id: String,
    pub kind: SkipKind,
    pub reason: String,
    /// Own and effective priority, with what raised it (GH #622).
    pub priority: crate::priority::Effective,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NextReport {
    /// Offered work, best first: effective priority (GH #622), then resumable items, then by id.
    pub candidates: Vec<Candidate>,
    pub skipped: Vec<Skipped>,
}

pub fn is_planning_item(e: &RawElement) -> bool {
    e.frontmatter.element_type == Some(ElementType::PlanningItem)
}

pub fn label(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// Whether `blocker` no longer holds an item back: a PlanningItem that is `done`, an ADR that is
/// `accepted`, a Requirement that is `implemented`/`verified`, anything else carrying a closing status.
pub fn blocker_met(e: &RawElement) -> bool {
    let status = e.frontmatter.status.as_deref().unwrap_or("");
    match e.frontmatter.element_type {
        Some(ElementType::PlanningItem) => status == "done",
        Some(ElementType::ADR) => status == "accepted",
        Some(ElementType::Requirement) => matches!(status, "implemented" | "verified"),
        _ => matches!(status, "done" | "accepted" | "verified" | "released" | "active"),
    }
}

/// The `blockedBy:` entries of `item` that still hold it back, as `ref (why)`. A cited question (`PI-X#Q1`,
/// GH #595) holds it back while `open`; once `answered` or `deferred` it no longer does.
pub fn unmet_blockers(elements: &[RawElement], resolver: &Resolver, item: &RawElement) -> Vec<String> {
    let mut out = Vec::new();
    for b in item.frontmatter.blocked_by.iter().flatten() {
        // A cited question (GH #595) holds the item back until it is answered or deferred.
        match crate::questions::resolve_cited(elements, resolver, b) {
            Some(Ok((_, q))) if crate::questions::is_settled(&q) => continue,
            Some(Ok(_)) => {
                out.push(format!("{b} (open question)"));
                continue;
            }
            Some(Err(_)) => {
                out.push(format!("{b} (unresolved)"));
                continue;
            }
            None => {}
        }
        match resolver.resolve_ref(elements, b) {
            None => out.push(format!("{b} (unresolved)")),
            Some(t) if !blocker_met(t) => out.push(format!("{b} ({})", t.frontmatter.status.as_deref().unwrap_or("no status"))),
            Some(_) => {}
        }
    }
    out
}

/// The direct child PlanningItems of `item`.
pub fn children<'a>(elements: &'a [RawElement], item: &RawElement) -> Vec<&'a RawElement> {
    let keys: HashSet<&str> = item.frontmatter.id.iter().map(String::as_str).chain([item.qualified_name.as_str()]).collect();
    elements.iter().filter(|e| is_planning_item(e) && e.frontmatter.parent.as_deref().is_some_and(|p| keys.contains(p))).collect()
}

/// How long a claim holds and the time to judge it at (GH #485, [`crate::claim_lease`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lease {
    pub ttl: i64,
    pub now: i64,
}

impl Lease {
    /// The `[agents] claim_ttl` of the model at `model_root`, judged now.
    pub fn for_model(model_root: &std::path::Path) -> Self {
        Lease { ttl: crate::claim_lease::ttl_config(model_root), now: crate::claim_lease::now() }
    }
}

fn is_active(e: &RawElement, lease: Lease) -> bool {
    is_planning_item(e)
        && (e.frontmatter.status.as_deref() == Some("in_progress") || crate::claim_lease::live_claimant(e, lease.ttl, lease.now).is_some())
}

/// The open questions of `item`, as `(reference, answerable by an agent)`.
fn open_questions(item: &RawElement, default_human: bool) -> Vec<(String, bool)> {
    crate::questions::parse(item)
        .0
        .into_iter()
        .filter(|q| q.status == "open")
        .map(|q| (q.reference(), q.effective_answer_by(default_human) == "any"))
        .collect()
}

/// Every PlanningItem sorted into offered work and skipped, with the reason for each skip.
/// `default_human` is `[agents] human_only_answers` (a question's own `answerBy:` wins). A claim
/// older than `lease.ttl` no longer holds its item (GH #485): the item is offered, marked.
pub fn next(elements: &[RawElement], default_human: bool, lease: Lease) -> NextReport {
    next_as_of(elements, default_human, lease, None)
}

/// [`next`] with the recurrence of each PlanningItem judged as of `due.as_of` (`ADR-SYS-RECUR-001` D7): a recurring
/// item is offered only when it is overdue, due, soon or never done, and within an effective priority such items come
/// before the rest (overdue first). Priority itself is never raised by the clock. `None`: recurrence is ignored.
pub fn next_as_of(elements: &[RawElement], default_human: bool, lease: Lease, due: Option<&crate::recurrence::AgendaContext>) -> NextReport {
    let resolver = Resolver::new(elements);
    let no_chains = std::collections::HashMap::new();
    let priorities = crate::priority::compute_with(elements, &resolver);
    let active: Vec<&RawElement> = elements.iter().filter(|e| is_active(e, lease)).collect();
    let mut report = NextReport::default();
    for item in elements.iter().filter(|e| is_planning_item(e)) {
        let id = label(item);
        let status = item.frontmatter.status.clone().unwrap_or_default();
        let priority = priorities.of(item);
        let mut skip = |kind: SkipKind, reason: String| report.skipped.push(Skipped { id: id.clone(), kind, reason, priority: priority.clone() });
        if status == "done" {
            continue;
        }
        if status != "todo" && status != "in_progress" {
            skip(SkipKind::Status, format!("status {status}"));
            continue;
        }
        // A recurring item has nothing to do until its occurrence is within its window.
        let mut due_note = None;
        if let Some(ctx) = due {
            if let Some(a) = crate::recurrence::evaluate(item, elements, &no_chains, ctx).into_iter().find(|a| !a.is_expiry()) {
                match crate::recurrence::next_rank(a.state) {
                    Some(rank) => due_note = Some(DueNote { state: a.state, next_due: a.next_due, rank }),
                    None => {
                        let when = a.next_due.map(|d| format!(", next due {d}")).unwrap_or_default();
                        skip(SkipKind::NotDue, format!("recurs: {}{when} as of {}", a.state.name(), ctx.as_of));
                        continue;
                    }
                }
            }
        }
        let claim = crate::claim_lease::claim(item, lease.ttl, lease.now);
        if let Some(crate::claim_lease::Claim::Live { by, .. }) = &claim {
            skip(SkipKind::Claimed, format!("claimed by {by}"));
            continue;
        }
        let expired_claim = match claim {
            Some(crate::claim_lease::Claim::Expired { by, at }) => Some((by.to_string(), at.to_string())),
            _ => None,
        };
        // A composite is worked through its steps; once every step is done it is offered as work to
        // close (GH #604): `done <PI>` judges it, or more steps are added.
        let kids = children(elements, item);
        let kind = if kids.is_empty() {
            CandidateKind::Work
        } else {
            let open = kids.iter().filter(|k| k.frontmatter.status.as_deref() != Some("done")).count();
            if open > 0 {
                skip(SkipKind::OpenSteps, format!("composite: work its {open} open step(s)"));
                continue;
            }
            CandidateKind::Close { steps: kids.len() }
        };
        let blockers = unmet_blockers(elements, &resolver, item);
        if !blockers.is_empty() {
            skip(SkipKind::Blocked, format!("blocked by {}", blockers.join(", ")));
            continue;
        }
        let questions = open_questions(item, default_human);
        let for_person: Vec<&str> = questions.iter().filter(|(_, any)| !any).map(|(r, _)| r.as_str()).collect();
        if !for_person.is_empty() {
            skip(SkipKind::WaitingOnPerson, format!("waiting on a person: {}", for_person.join(", ")));
            continue;
        }
        let mut hazards: Vec<String> = questions.iter().map(|(r, _)| format!("open question {r} (an agent may answer it)")).collect();
        if let Some((by, at)) = &expired_claim {
            hazards.push(format!("expired claim by {by} (claimed {at}); `claim` takes it over"));
        }
        let mine: HashSet<&str> = item.frontmatter.achieves.iter().flatten().map(String::as_str).collect();
        for other in active.iter().filter(|o| o.qualified_name != item.qualified_name) {
            let shared: Vec<&str> = other.frontmatter.achieves.iter().flatten().map(String::as_str).filter(|a| mine.contains(a)).collect();
            if !shared.is_empty() {
                hazards.push(format!("overlaps active {} by achieves {} (W311)", label(other), shared.join(", ")));
            }
        }
        report.candidates.push(Candidate {
            id,
            qualified_name: item.qualified_name.clone(),
            name: item.frontmatter.name.clone().unwrap_or_default(),
            resumable: status == "in_progress",
            status,
            achieves: item.frontmatter.achieves.clone().unwrap_or_default(),
            hazards,
            expired_claim,
            kind,
            priority,
            due: due_note,
        });
    }
    // GH #622 (`REQ-TRS-PLANITEM-013`): the most pressing first; within a level, resumable then id.
    // ADR-SYS-RECUR-001 D7: within a level, a due recurring item (overdue first) before the rest.
    let due_rank = |c: &Candidate| c.due.as_ref().map(|d| d.rank).unwrap_or(3);
    report.candidates.sort_by(|a, b| {
        b.priority
            .effective
            .cmp(&a.priority.effective)
            .then_with(|| due_rank(a).cmp(&due_rank(b)))
            .then_with(|| b.resumable.cmp(&a.resumable))
            .then_with(|| a.id.cmp(&b.id))
    });
    report.skipped.sort_by(|a, b| a.id.cmp(&b.id));
    report
}
