//! `syscribe due` (`ADR-SYS-RECUR-001` D6, GH #638; `REQ-TRS-RECUR-005`): the agenda of recurring checks and
//! expiry dates as of a calendar date — text, JSON or an iCalendar to-do list — and the `--overdue` gate.
//!
//! The model side is `syscribe_model::recurrence`; this module parses the options, projects onto a
//! Configuration and renders. `due_json` is shared with the MCP `due` tool and `baseline show --due`.

use std::path::Path;

use serde_json::Value;
use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::recurrence::{self, AgendaContext, AgendaItem, Date, Period};

pub const USAGE: &str = "Usage: syscribe -m <root> due [--as-of YYYY-MM-DD|today] [--within <period>] [--type <T>]... [--config <C>] [--overdue] [--json] [--format text|json|ics]";

/// The options of one agenda request.
pub struct DueOptions {
    pub as_of: Date,
    pub within: Option<Period>,
    pub types: Vec<String>,
}

/// Parse a `--within` value: a period (`P30D`, `30d`, `every 2 weeks`). `30d`/`6m` shorthands are accepted.
pub fn parse_within(s: &str) -> Result<Period, String> {
    let t = s.trim();
    if let Some(n) = t.strip_suffix(['d', 'D']).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Period::parse(&format!("P{n}D"));
    }
    if let Some(n) = t.strip_suffix(['w', 'W']).filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Period::parse(&format!("P{n}W"));
    }
    Period::parse(t)
}

/// The agenda items of `elements` (already projected) under `opts`.
pub fn items(elements: &[RawElement], vcfg: &ValidateConfig, opts: &DueOptions) -> Vec<AgendaItem> {
    let ctx = AgendaContext {
        user_types: &vcfg.user_types,
        due: &vcfg.due,
        results: vcfg.results.as_ref(),
        users: &vcfg.users,
        as_of: opts.as_of,
        within: opts.within,
    };
    let mut items = recurrence::agenda(elements, &ctx);
    if !opts.types.is_empty() {
        items.retain(|i| opts.types.iter().any(|t| t.eq_ignore_ascii_case(&i.element_type)));
    }
    items
}

/// The `due --json` document (also the MCP `due` result).
pub fn due_json(elements: &[RawElement], vcfg: &ValidateConfig, opts: &DueOptions) -> Value {
    let items = items(elements, vcfg, opts);
    recurrence::agenda_json(&items, opts.as_of, opts.within.unwrap_or(vcfg.due.within))
}

pub fn cmd_due(_model_root: &Path, elements: &[RawElement], vcfg: &ValidateConfig, args: &[String]) -> i32 {
    let mut as_of: Option<Date> = None;
    let mut within: Option<Period> = None;
    let mut types: Vec<String> = Vec::new();
    let mut config: Option<String> = None;
    let mut overdue = false;
    let mut format = "text".to_string();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let val = |i: usize| args.get(i + 1).cloned();
        match a {
            "--json" => format = "json".to_string(),
            "--overdue" => overdue = true,
            "--as-of" | "--within" | "--type" | "--config" | "--format" => {
                let Some(v) = val(i) else {
                    eprintln!("due: {a} needs a value\n{USAGE}");
                    return 1;
                };
                match a {
                    "--as-of" => match recurrence::parse_as_of(&v) {
                        Ok(d) => as_of = Some(d),
                        Err(m) => {
                            eprintln!("due: --as-of {m}");
                            return 1;
                        }
                    },
                    "--within" => match parse_within(&v) {
                        Ok(p) => within = Some(p),
                        Err(m) => {
                            eprintln!("due: --within {m}");
                            return 1;
                        }
                    },
                    "--type" => types.extend(v.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty())),
                    "--config" => config = Some(v),
                    _ => {
                        if !["text", "json", "ics"].contains(&v.as_str()) {
                            eprintln!("due: --format must be text, json or ics (got '{v}')");
                            return 1;
                        }
                        format = v;
                    }
                }
                i += 1;
            }
            other => {
                eprintln!("due: unexpected argument '{other}'\n{USAGE}");
                return 1;
            }
        }
        i += 1;
    }
    // `due` answers a person's question: without --as-of it is today's agenda (the local calendar date).
    let as_of = as_of.unwrap_or_else(recurrence::local_today);
    let view: Vec<RawElement> = match &config {
        Some(c) => crate::projected_elements(elements, Some(c.as_str())),
        None => elements.to_vec(),
    };
    let opts = DueOptions { as_of, within, types };
    let list = items(&view, vcfg, &opts);
    let window = within.unwrap_or(vcfg.due.within);
    match format.as_str() {
        "json" => println!("{}", serde_json::to_string_pretty(&recurrence::agenda_json(&list, as_of, window)).unwrap_or_default()),
        "ics" => print!("{}", recurrence::agenda_ics(&list, as_of)),
        _ => print!("{}", recurrence::agenda_text(&list, as_of, window)),
    }
    // The gate: an item overdue, never done or expired (a draft element is reported, never gated, as in validate).
    let tripped = list.iter().filter(|i| !i.draft && i.state != recurrence::State::Ended && (i.base.trips_gate() || i.state.trips_gate())).count();
    if overdue && tripped > 0 {
        if format == "text" {
            println!("\nOverdue gate tripped: {tripped} item(s) overdue, never done or expired as of {as_of}.");
        }
        return 2;
    }
    0
}
