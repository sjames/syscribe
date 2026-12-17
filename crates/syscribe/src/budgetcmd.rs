//! `budgets` — memory use against capacity per hardware part (`REQ-TRS-BUD-003`, GH #368). It shares its computation
//! with the `E690`/`E691` checks of `validate`.

use serde_json::json;
use syscribe_model::budgets::{evaluate, human, project_margin};
use syscribe_model::element::RawElement;
use syscribe_model::resolver::Resolver;

/// A whole number as an integer, else as it is (byte counts and percentages are usually whole).
fn num(x: f64) -> serde_json::Value {
    if x.fract() == 0.0 && x >= 0.0 { json!(x as u64) } else { json!(x) }
}

pub fn cmd_budgets(elements: &[RawElement], model_root: &std::path::Path, rest: &[String]) -> i32 {
    let resolver = Resolver::new(elements);
    let ev = evaluate(elements, &resolver, project_margin(Some(model_root)));
    // the malformed-value findings; over-limit ones are what the table shows
    for (_, _, file, msg) in ev.findings.iter().filter(|f| matches!(f.1, "E691" | "E694")) {
        eprintln!("{file}: {msg}");
    }
    let (rows, cpu) = (&ev.rows, &ev.cpu);
    // REQ-TRS-BUD-007: the requirements whose `budgetChecks:` check a row, with their outcome
    let checked_by = |element: &str, resource: &str| -> Vec<serde_json::Value> {
        ev.requirements
            .iter()
            .flat_map(|rb| rb.checks.iter().filter(|c| c.element == element && c.resource == resource).map(move |c| json!({"requirement": rb.requirement, "limitPercent": c.limit * 100.0, "outcome": c.outcome.label()})))
            .collect()
    };
    if rest.iter().any(|a| a == "--json") {
        let out: Vec<_> = rows
            .iter()
            .map(|r| {
                json!({
                    "element": r.element,
                    "resource": r.resource,
                    "usedBytes": num(r.used),
                    "capacityBytes": num(r.capacity),
                    "marginPercent": num(r.margin),
                    "limitBytes": num(r.limit()),
                    "utilisation": r.utilisation(),
                    "contributors": r.contributors.iter().map(|(e, b)| json!({"element": e, "bytes": num(*b)})).collect::<Vec<_>>(),
                    "checkedBy": checked_by(&r.element, r.resource),
                })
            })
            .collect();
        let cpu_out: Vec<_> = cpu
            .iter()
            .map(|r| {
                json!({
                    "element": r.element,
                    "scheduling": r.scheduling,
                    "marginPercent": num(r.margin),
                    "utilisation": r.utilisation(),
                    "boundPercent": r.bound() * 100.0,
                    "limitPercent": r.limit() * 100.0,
                    "tasks": r.tasks.iter().map(|t| json!({"element": t.element, "wcetSeconds": t.wcet, "periodSeconds": t.period, "utilisation": t.utilisation()})).collect::<Vec<_>>(),
                    "checkedBy": checked_by(&r.element, "cpu"),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json!({"budgets": out, "cpu": cpu_out})).unwrap());
    } else if rows.is_empty() && cpu.is_empty() {
        println!("No hardware part declares a memory capacity (`ramCapacity`, `flashCapacity`, `nvmCapacity`) or a CPU budget (`cpuMargin`, `scheduling`).");
    } else {
        if !rows.is_empty() {
        println!("| Part | Resource | Used | Capacity | Margin | Limit | Use | Largest contributors |\n|---|---|---|---|---|---|---|---|");
        for r in rows {
            let top = r.contributors.iter().take(3).map(|(e, b)| format!("{e} {}", human(*b))).collect::<Vec<_>>().join(", ");
            let over = if r.used > r.limit() + 1e-9 { " **over**" } else { "" };
            println!(
                "| {} | {} | {}{} | {} | {}% | {} | {:.0}% | {} |",
                r.element,
                r.resource,
                human(r.used),
                over,
                human(r.capacity),
                syscribe_model::expr::format_number(r.margin),
                human(r.limit()),
                r.utilisation() * 100.0,
                top
            );
        }
        }
        if !cpu.is_empty() {
            println!("\n| Part | Scheduling | Utilisation | Limit | Tasks |\n|---|---|---|---|---|");
            for r in cpu {
                let who = r.tasks.iter().take(3).map(|t| format!("{} {:.1}%", t.element, t.utilisation() * 100.0)).collect::<Vec<_>>().join(", ");
                let over = if r.utilisation() > r.limit() + 1e-9 { " **over**" } else { "" };
                println!("| {} | {} | {:.1}%{} | {:.1}% | {} |", r.element, r.scheduling, r.utilisation() * 100.0, over, r.limit() * 100.0, who);
            }
        }
    }
    0
}

/// The evaluated `budgetChecks:` of a requirement, for `show` and `trace` (REQ-TRS-BUD-007).
pub fn requirement_budget(elements: &[RawElement], resolver: &Resolver, model_root: Option<&std::path::Path>, elem: &RawElement) -> Option<syscribe_model::budgets::RequirementBudget> {
    elem.frontmatter.budget_checks.as_ref()?;
    syscribe_model::budgets::evaluate(elements, resolver, project_margin(model_root)).for_requirement(&elem.qualified_name).cloned()
}
