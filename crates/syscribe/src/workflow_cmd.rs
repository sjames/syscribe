//! `syscribe next` and `syscribe done <PI>` (GH #485, `REQ-TRS-NEXT-001`, `REQ-TRS-DONE-001`): the two calls
//! any agent harness needs around its own loop — what to work on, and whether it may stop.
//!
//! Both are read-only. They compose what the model already knows: claims, blockers, questions, the
//! agent policy, the evidence rule (`E719`/`W310`), `validate`, the stereotype gates and `trace-code`.

use std::path::Path;

use serde_json::{json, Value};
use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::resolver::Resolver;
use syscribe_model::validator::{validate_with_config, Severity};
use syscribe_model::workflow::{self, label};

pub const NEXT_USAGE: &str = "Usage: syscribe -m <root> next [--limit N] [--as-of YYYY-MM-DD] [--json]";
pub const DONE_USAGE: &str = "Usage: syscribe -m <root> done <PI-id> [--json]";

// ── next ─────────────────────────────────────────────────────────────────────

/// The `next` report as JSON (shared with the MCP tool).
pub fn next_json(model_root: &Path, elements: &[RawElement], config: &ValidateConfig, as_of: syscribe_model::recurrence::Date, limit: usize) -> Value {
    let policy = syscribe_model::agent_policy::load(model_root);
    // ADR-SYS-RECUR-001 D7: recurring items are judged as of `as_of` (default: the local date).
    let ctx = syscribe_model::recurrence::AgendaContext {
        user_types: &config.user_types,
        due: &config.due,
        results: config.results.as_ref(),
        users: &config.users,
        as_of,
        within: None,
    };
    let report = workflow::next_as_of(elements, syscribe_model::agent_policy::default_human(policy.as_ref()), workflow::Lease::for_model(model_root), Some(&ctx));
    let shown: Vec<Value> = report
        .candidates
        .iter()
        .take(limit)
        .map(|c| {
            let mut v = json!({
                "id": c.id, "qualifiedName": c.qualified_name, "name": c.name, "status": c.status,
                "resumable": c.resumable, "achieves": c.achieves, "hazards": c.hazards,
                "expiredClaim": c.expired_claim.as_ref().map(|(by, at)| json!({"by": by, "at": at})),
                // GH #604: `work` a leaf, or `close` a composite whose steps are all done.
                "kind": c.kind.name(),
                "stepsDone": match c.kind { workflow::CandidateKind::Close { steps } => Some(steps), workflow::CandidateKind::Work => None },
                "note": c.kind.note(),
                "brief": format!("syscribe -m {} context {}", model_root.display(), c.id),
                // ADR-SYS-RECUR-001: a recurring item's current occurrence, null otherwise.
                "due": c.due.as_ref().map(|d| json!({"state": d.state.name(), "nextDue": d.next_due.map(|x| x.to_string())})),
            });
            with_priority(&mut v, &c.priority);
            v
        })
        .collect();
    json!({
        "schemaVersion": "1.0",
        "next": shown.first().cloned().unwrap_or(Value::Null),
        "candidates": shown,
        "candidateCount": report.candidates.len(),
        "asOf": as_of.to_string(),
        "skipped": report
            .skipped
            .iter()
            .map(|s| {
                let mut v = json!({"id": s.id, "kind": s.kind.name(), "reason": s.reason});
                with_priority(&mut v, &s.priority);
                v
            })
            .collect::<Vec<_>>(),
    })
}

/// Add `priority`, `effectivePriority`, `raisedBy` and `raisedVia` (GH #622, `REQ-TRS-PLANITEM-013`).
fn with_priority(v: &mut Value, p: &syscribe_model::priority::Effective) {
    if let Some(o) = v.as_object_mut() {
        for (k, x) in p.json_fields() {
            o.insert(k.to_string(), x);
        }
    }
}

pub fn cmd_next(model_root: &Path, elements: &[RawElement], config: &ValidateConfig, args: &[String]) -> i32 {
    let json_out = args.iter().any(|a| a == "--json");
    let mut limit = 5usize;
    let mut as_of = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {}
            "--as-of" => match args.get(i + 1).map(|v| syscribe_model::recurrence::parse_as_of(v)) {
                Some(Ok(d)) => {
                    as_of = Some(d);
                    i += 1;
                }
                Some(Err(m)) => {
                    eprintln!("next: --as-of {m}\n{NEXT_USAGE}");
                    return 1;
                }
                None => {
                    eprintln!("next: --as-of needs a date\n{NEXT_USAGE}");
                    return 1;
                }
            },
            "--limit" => match args.get(i + 1).and_then(|v| v.parse::<usize>().ok()).filter(|n| *n > 0) {
                Some(n) => {
                    limit = n;
                    i += 1;
                }
                None => {
                    eprintln!("next: --limit expects a positive integer\n{NEXT_USAGE}");
                    return 1;
                }
            },
            other => {
                eprintln!("next: unexpected argument '{other}'\n{NEXT_USAGE}");
                return 1;
            }
        }
        i += 1;
    }
    let doc = next_json(model_root, elements, config, as_of.unwrap_or_else(syscribe_model::recurrence::local_today), limit);
    if json_out {
        println!("{}", serde_json::to_string_pretty(&doc).unwrap());
        return if doc["next"].is_null() { 2 } else { 0 };
    }
    let cands = doc["candidates"].as_array().cloned().unwrap_or_default();
    if cands.is_empty() {
        println!("Nothing to take: no unclaimed, unblocked PlanningItem is waiting.");
    } else {
        println!("# Next\n");
        for (k, c) in cands.iter().enumerate() {
            // GH #622: the effective priority beside the status, and what raised it.
            let raised = c["raisedBy"].as_str().map(|by| format!(", raised by {by}")).unwrap_or_default();
            println!(
                "{}. {} — {}  [{}{}, {}{}]",
                k + 1,
                c["id"].as_str().unwrap_or(""),
                c["name"].as_str().unwrap_or(""),
                c["status"].as_str().unwrap_or(""),
                if c["resumable"] == true { ", resumable" } else { "" },
                c["effectivePriority"].as_str().unwrap_or("medium"),
                raised
            );
            if let (Some(st), Some(d)) = (c["due"]["state"].as_str(), c["due"]["nextDue"].as_str()) {
                println!("     ~ recurring: {st}, due {d} (log it with `set {} completion.add`)", c["id"].as_str().unwrap_or(""));
            }
            if let Some(note) = c["note"].as_str() {
                println!("     > {note} (`done {}` says whether it may be closed)", c["id"].as_str().unwrap_or(""));
            }
            for h in c["hazards"].as_array().into_iter().flatten() {
                println!("     ! {}", h.as_str().unwrap_or(""));
            }
        }
        let n = doc["candidateCount"].as_u64().unwrap_or(0) as usize;
        if n > cands.len() {
            println!("\n({} more; raise --limit)", n - cands.len());
        }
        println!("\nBrief:  {}", cands[0]["brief"].as_str().unwrap_or(""));
        println!("Claim:  syscribe -m {} claim {} --by <you>", model_root.display(), cands[0]["id"].as_str().unwrap_or(""));
    }
    let skipped = doc["skipped"].as_array().cloned().unwrap_or_default();
    if !skipped.is_empty() {
        println!("\n## Not offered\n");
        for s in &skipped {
            println!("- {} — {}", s["id"].as_str().unwrap_or(""), s["reason"].as_str().unwrap_or(""));
        }
    }
    if cands.is_empty() {
        2
    } else {
        0
    }
}

// ── done ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Pass,
    Fail,
    /// Not applicable (nothing configured), neither a pass nor a block.
    Skip,
    /// Satisfied, but a person must act (the policy reserves `done` for one).
    Handoff,
}

impl Verdict {
    fn name(&self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::Fail => "fail",
            Verdict::Skip => "skip",
            Verdict::Handoff => "handoff",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Check {
    pub name: &'static str,
    pub verdict: Verdict,
    pub detail: String,
    /// What a failed check misses, one entry each, when it is a list (the unmet acceptance criteria, GH #624);
    /// `done --json` lists each in `missing`. Empty: the detail is the one entry.
    pub missing: Vec<String>,
}

fn check(name: &'static str, verdict: Verdict, detail: impl Into<String>) -> Check {
    Check { name, verdict, detail: detail.into(), missing: Vec::new() }
}

/// Run the done gate for `item_ref`; `Err` is an unknown or non-PlanningItem reference.
/// `handoff` says why the caller cannot set `done` itself (the CLI asks the agent policy about this invocation; the MCP
/// server assumes an agent), or `None` when it may.
pub fn done_checks(
    model_root: &Path,
    elements: &[RawElement],
    config: &ValidateConfig,
    item_ref: &str,
    handoff: &dyn Fn(&RawElement) -> Option<String>,
) -> Result<(String, Vec<Check>), String> {
    let resolver = Resolver::new(elements);
    let item = resolver
        .resolve_ref(elements, item_ref)
        .filter(|e| workflow::is_planning_item(e))
        .ok_or_else(|| format!("'{item_ref}' is not a PlanningItem of the model"))?;
    let id = label(item);
    let mut out: Vec<Check> = Vec::new();

    // Steps: a composite is done when every step is.
    let kids = workflow::children(elements, item);
    let open: Vec<String> = kids.iter().filter(|k| k.frontmatter.status.as_deref() != Some("done")).map(|k| label(k)).collect();
    out.push(if kids.is_empty() {
        check("steps", Verdict::Skip, "no child items")
    } else if open.is_empty() {
        check("steps", Verdict::Pass, format!("all {} step(s) are done", kids.len()))
    } else {
        check("steps", Verdict::Fail, format!("{} step(s) not done: {}", open.len(), open.join(", ")))
    });

    // Questions: an open decision is unfinished work.
    let policy = syscribe_model::agent_policy::load(model_root);
    let default_human = syscribe_model::agent_policy::default_human(policy.as_ref());
    let open_qs: Vec<String> = syscribe_model::questions::parse(item)
        .0
        .into_iter()
        .filter(|q| q.status == "open")
        .map(|q| format!("{}{}", q.reference(), if q.effective_answer_by(default_human) == "human" { " (for a person)" } else { "" }))
        .collect();
    out.push(if open_qs.is_empty() { check("questions", Verdict::Pass, "none open") } else { check("questions", Verdict::Fail, format!("open: {}", open_qs.join(", "))) });

    // Blockers.
    let unmet = workflow::unmet_blockers(elements, &resolver, item);
    out.push(if unmet.is_empty() { check("blockers", Verdict::Pass, "none unmet") } else { check("blockers", Verdict::Fail, format!("unmet: {}", unmet.join(", "))) });

    // Evidence, validate: judge the model as it would be with the item done. A recurring item (ADR-SYS-RECUR-001 D7)
    // is never set done for an occurrence — `done` would end the recurrence — so it is judged as it is.
    let recurring = is_recurring(item);
    let mut candidate: Vec<RawElement> = elements.to_vec();
    if let Some(c) = candidate.iter_mut().find(|e| e.qualified_name == item.qualified_name).filter(|_| !recurring) {
        c.frontmatter.status = Some("done".to_string());
    }
    let findings = validate_with_config(&candidate, config).findings;
    let mine: Vec<String> = findings
        .iter()
        .filter(|f| f.file == item.file_path && matches!(f.code, "E719" | "W310"))
        .map(|f| format!("{}: {}", f.code, f.message))
        .collect();
    out.push(if recurring {
        check("evidence", Verdict::Skip, "recurring: an occurrence is logged with its evidence by `completion.add`, not proven by `done`")
    } else if mine.is_empty() {
        check("evidence", Verdict::Pass, "the item and its requirements are evidenced")
    } else {
        check("evidence", Verdict::Fail, mine.join("; "))
    });
    // Acceptance criteria (GH #624, REQ-TRS-PLANITEM-017 #done): every criterion the item declares is met.
    let evals = syscribe_model::acceptance::evaluate_with_config(item, elements, &resolver, config);
    out.push(if evals.is_empty() {
        check("acceptance", Verdict::Skip, "no acceptance criteria")
    } else {
        let unmet: Vec<String> = evals
            .iter()
            .filter(|x| x.state == syscribe_model::acceptance::State::Unmet)
            .map(|x| format!("{} (\"{}\") {}", x.criterion.id, x.criterion.text, x.why_unmet()))
            .collect();
        if unmet.is_empty() {
            check("acceptance", Verdict::Pass, syscribe_model::acceptance::pass_summary(&evals))
        } else {
            let mut c = check(
                "acceptance",
                Verdict::Fail,
                format!("{} of {} unmet: {} — `set {id} evidence.add ref=<id> criterion=<A…>`", unmet.len(), evals.len(), unmet.join("; ")),
            );
            c.missing = unmet;
            c
        }
    });
    // The evidence and acceptance rules have their own lines above; do not count them twice.
    let errors: Vec<_> = findings.iter().filter(|f| f.severity == Severity::Error && !(f.file == item.file_path && matches!(f.code, "E719" | "E737"))).collect();
    out.push(if errors.is_empty() {
        check("validate", Verdict::Pass, "no errors")
    } else {
        check(
            "validate",
            Verdict::Fail,
            format!("{} error(s): {}", errors.len(), errors.iter().take(3).map(|f| format!("{} {}", f.code, f.file)).collect::<Vec<_>>().join("; ")),
        )
    });

    // The stereotype gates.
    let conds = syscribe_model::tagged_values::load_gate_conditions(model_root);
    let gate = crate::query::meta_gate_hits(elements, elements.iter(), &conds)
        .map(|h| h.into_iter().map(|(c, q)| format!("{c} on {q}")).collect::<Vec<_>>())
        .and_then(|mut h| crate::covtree::coverage_gates(elements, config, model_root).map(|c| {
            h.extend(c);
            h
        }));
    out.push(match gate {
        Ok(h) if h.is_empty() => check("gates", Verdict::Pass, "no stereotype gate tripped"),
        Ok(h) => check("gates", Verdict::Fail, format!("tripped: {}", h.join("; "))),
        Err(m) => check("gates", Verdict::Fail, m),
    });

    // trace-code, when configured.
    out.push(if syscribe_model::trace_code::TraceCodeConfig::load(model_root).is_none() {
        check("trace-code", Verdict::Skip, "no [traceCode] table")
    } else {
        match crate::tracecode::analyse_local(model_root, elements, config, None) {
            Ok(r) if r.clean() => check("trace-code", Verdict::Pass, "every code unit is named or baselined"),
            Ok(r) => check("trace-code", Verdict::Fail, format!("{} new untraced unit(s), {} stale baseline entr(ies)", r.new_untraced().count(), r.stale.len())),
            Err(e) => check("trace-code", Verdict::Fail, e),
        }
    });

    // A recurring item logs the occurrence rather than ending the recurrence (ADR-SYS-RECUR-001 D7).
    if recurring {
        out.push(check("occurrence", Verdict::Pass, format!("recurring: log this occurrence with `set {id} completion.add`, not by setting the status done (which ends the recurrence)")));
        return Ok((id, out));
    }
    // May this invocation set `done`?
    out.push(match handoff(item) {
        Some(why) => check("status", Verdict::Handoff, why),
        None => check("status", Verdict::Pass, "this invocation may set status done"),
    });
    Ok((id, out))
}

/// A PlanningItem with a well-formed `recurs:` (ADR-SYS-RECUR-001): it logs occurrences instead of being set done.
pub fn is_recurring(item: &RawElement) -> bool {
    item.frontmatter.recurs.as_ref().is_some_and(|v| syscribe_model::recurrence::parse_recurs(v).is_ok())
}

/// `ready`: no check failed. A handoff is a pass that needs a person.
pub fn ready(checks: &[Check]) -> bool {
    !checks.iter().any(|c| c.verdict == Verdict::Fail)
}

pub fn done_json(id: &str, checks: &[Check]) -> Value {
    json!({
        "schemaVersion": "1.0",
        "item": id,
        "ready": ready(checks),
        "needsPerson": checks.iter().any(|c| c.verdict == Verdict::Handoff),
        "missing": checks
            .iter()
            .filter(|c| c.verdict == Verdict::Fail)
            .flat_map(|c| if c.missing.is_empty() { vec![format!("{}: {}", c.name, c.detail)] } else { c.missing.iter().map(|m| format!("{}: {m}", c.name)).collect() })
            .collect::<Vec<_>>(),
        "checks": checks.iter().map(|c| json!({"check": c.name, "result": c.verdict.name(), "detail": c.detail})).collect::<Vec<_>>(),
    })
}

fn resolver_item_recurs(elements: &[RawElement], r: &str) -> bool {
    Resolver::new(elements).resolve_ref(elements, r).is_some_and(is_recurring)
}

pub fn cmd_done(model_root: &Path, elements: &[RawElement], config: &ValidateConfig, args: &[String]) -> i32 {
    let json_out = args.iter().any(|a| a == "--json");
    let refs: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    if refs.len() != 1 || args.iter().any(|a| a.starts_with("--") && a != "--json") {
        eprintln!("{DONE_USAGE}");
        return 1;
    }
    let (id, checks) = match done_checks(model_root, elements, config, refs[0], &crate::policy_gate::done_refusal) {
        Ok(r) => r,
        Err(m) => {
            eprintln!("done: {m}");
            return 1;
        }
    };
    let ok = ready(&checks);
    if json_out {
        println!("{}", serde_json::to_string_pretty(&done_json(&id, &checks)).unwrap());
        return if ok { 0 } else { 2 };
    }
    println!("# {id} — {}\n", if ok { "ready to be done" } else { "not ready" });
    for c in &checks {
        let mark = match c.verdict {
            Verdict::Pass => "ok  ",
            Verdict::Fail => "MISS",
            Verdict::Skip => "n/a ",
            Verdict::Handoff => "TURN",
        };
        println!("{mark} {:<11} {}", c.name, c.detail);
    }
    let recurring = resolver_item_recurs(elements, refs[0]);
    if ok && recurring {
        println!(
            "\nThis item recurs: log this occurrence instead of setting it done (that would end the recurrence):\n  syscribe -m {} set {id} completion.add [date=YYYY-MM-DD] [note=…] [evidence.path=…] --by <you>",
            model_root.display()
        );
    } else if ok {
        if checks.iter().any(|c| c.verdict == Verdict::Handoff) {
            println!("\nEverything holds; a person sets `status: done` (`syscribe -m {} set {id} status=done --as-human`).", model_root.display());
        } else {
            println!("\nEverything holds: `syscribe -m {} set {id} status=done --by <you>`.", model_root.display());
        }
    } else {
        println!("\nNot done: fix the MISS lines, then run this again.");
    }
    if ok {
        0
    } else {
        2
    }
}
