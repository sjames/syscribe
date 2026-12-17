//! `syscribe owners <path | dir | path#symbol>… [--json]` (GH #485, `ADR-SYS-HARNESS-001` decision 5,
//! `REQ-TRS-HARNESS-004`): which design elements, requirements and tests a piece of code serves — what an agent
//! should know before it edits the code, and which tests to run after. Read-only; the logic is
//! [`syscribe_model::code_owners`], which resolves paths exactly as `W023` and `trace-code` do.
//!
//! Named `owners` rather than `code-trace`: the latter differs from `trace-code` (the opposite question: code
//! nothing names) only in word order, which invites running the wrong one.

use std::path::Path;

use serde_json::{json, Value};
use syscribe_model::code_owners::{self, Report};
use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;

pub const USAGE: &str = "Usage: syscribe -m <root> owners <path | directory | path#symbol>... [--json]";

/// Look `raw` up in the model. `cwd` resolves a relative path (the CLI passes the working directory; MCP none, so
/// a relative path is read against the repository root).
pub fn report(model_root: &Path, elements: &[RawElement], config: &ValidateConfig, raw: &str, cwd: Option<&Path>) -> Result<Report, String> {
    let repo_root = syscribe_model::trace_code::repo_root_for(model_root, config, None);
    let q = code_owners::resolve_query(config, &repo_root, raw, cwd)?;
    Ok(code_owners::lookup(elements, config, &repo_root, &q))
}

/// The JSON document for a set of reports (shared with the MCP tool).
pub fn to_json(reports: &[Report]) -> Value {
    json!({ "schemaVersion": "1.0", "results": reports })
}

fn status(s: &Option<String>) -> String {
    s.as_deref().map(|s| format!(" [{s}]")).unwrap_or_default()
}

fn print_text(r: &Report) {
    let sym = r.symbol.as_deref().map(|s| format!("#{s}")).unwrap_or_default();
    println!("# Owners of {}{sym}\n", if r.path.is_empty() { "." } else { &r.path });
    if r.is_empty() {
        println!("Nothing in the model names this path: no implementedBy: or sourceFile: is it, a path inside it, or a directory above it.");
        println!("(`syscribe trace-code` lists every such code unit.)\n");
        return;
    }
    println!("## Design elements (implementedBy)\n");
    if r.design_elements.is_empty() {
        println!("(none)");
    }
    for o in &r.design_elements {
        let how: Vec<String> = o.names.iter().map(|n| format!("`{}` ({})", n.entry, n.relation)).collect();
        println!("- {} — {}{} — {}", o.element.id, o.element.element_type, status(&o.element.status), how.join(", "));
    }
    println!("\n## Requirements they satisfy\n");
    if r.requirements.is_empty() {
        println!("(none)");
    }
    for q in &r.requirements {
        println!(
            "- {}{} — {} (satisfied by {})",
            q.element.id,
            status(&q.element.status),
            q.element.name.as_deref().unwrap_or(""),
            q.satisfied_by.join(", ")
        );
    }
    println!("\n## Tests\n");
    if r.tests.is_empty() {
        println!("(none)");
    }
    for t in &r.tests {
        let mut why: Vec<String> = Vec::new();
        if !t.verifies.is_empty() {
            why.push(format!("verifies {}", t.verifies.join(", ")));
        }
        if let Some(sf) = &t.source_file {
            why.push(format!("sourceFile `{}` ({})", sf.entry, sf.relation));
        }
        let level = t.test_level.as_deref().map(|l| format!(" {l}")).unwrap_or_default();
        println!("- {}{level}{} — {}", t.element.id, status(&t.element.status), why.join("; "));
    }
    println!();
}

/// `owners` with the tokens after it. Returns the exit code: `0`, or `1` on a usage error or a path outside the
/// repository.
pub fn cmd_owners(model_root: &Path, elements: &[RawElement], config: &ValidateConfig, args: &[String]) -> i32 {
    let json_out = args.iter().any(|a| a == "--json");
    let queries: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    if queries.is_empty() {
        eprintln!("owners: name a path, a directory or path#symbol\n{USAGE}");
        return 1;
    }
    let cwd = std::env::current_dir().ok();
    let mut reports = Vec::new();
    for q in queries {
        match report(model_root, elements, config, q, cwd.as_deref()) {
            Ok(r) => reports.push(r),
            Err(m) => {
                eprintln!("owners: {m}");
                return 1;
            }
        }
    }
    if json_out {
        println!("{}", serde_json::to_string_pretty(&to_json(&reports)).unwrap_or_default());
    } else {
        for r in &reports {
            print_text(r);
        }
    }
    0
}
