//! `syscribe next-id` (REQ-TRS-MCP-015) and its reservations (GH #432, REQ-TRS-IDRESERVE-001):
//!
//! ```text
//! next-id <prefix>                                  the next free id (reserved ids skipped)
//! next-id <prefix> --reserve [--count N] [--by who] reserve the next N ids, one per line
//! next-id --release <id>                            end a reservation
//! next-id --list-reserved [--json]                  the model's live reservations
//! ```
//!
//! The store and its locking are `syscribe_model::reserved_ids`.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{json, Value};
use syscribe_model::element::RawElement;
use syscribe_model::reserved_ids::{self as rids, Location, Reservation};

/// What a reserve call returns: the ids, and whether any id with the prefix existed before.
pub struct Reserved {
    pub ids: Vec<String>,
}

fn taken(elements: &[RawElement]) -> Vec<String> {
    rids::taken_ids(elements)
}

/// Drop the reservations whose element exists or that expired; the rest.
fn pruned(list: &mut Vec<Reservation>, taken: &[String], ttl: i64, now: i64) {
    let set: HashSet<&str> = taken.iter().map(String::as_str).collect();
    rids::prune(list, &set, ttl, now);
}

/// The next free id for `prefix`, skipping live reservations (pruning the store on the way).
pub fn next_free(model_root: &Path, elements: &[RawElement], prefix: &str) -> Result<String, String> {
    let loc = rids::locate(model_root);
    let (ttl, _) = rids::ttl_config(model_root);
    let taken = taken(elements);
    let now = rids::now_epoch();
    rids::update(&loc, false, |list| {
        pruned(list, &taken, ttl, now);
        let n = rids::next_number(taken.iter().map(String::as_str).chain(list.iter().map(|r| r.id.as_str())), prefix);
        rids::format_id(prefix, n)
    })
    .map_err(|e| e.to_string())
}

/// Reserve the next `count` ids for `prefix`, recorded with `by` and now.
pub fn reserve(model_root: &Path, elements: &[RawElement], prefix: &str, count: u32, by: Option<&str>) -> Result<Reserved, String> {
    let loc = rids::locate(model_root);
    let (ttl, _) = rids::ttl_config(model_root);
    let taken = taken(elements);
    let now = rids::now_epoch();
    let ids = rids::update(&loc, true, |list| {
        pruned(list, &taken, ttl, now);
        rids::allocate(list, &taken, prefix, count, by, now)
    })
    .map_err(|e| e.to_string())?;
    Ok(Reserved { ids })
}

/// The model's live reservations, after pruning, as JSON objects `{id, by, at, expiresAt}`.
pub fn list_json(model_root: &Path, elements: &[RawElement]) -> Result<(Location, Vec<Value>), String> {
    let loc = rids::locate(model_root);
    let (ttl, _) = rids::ttl_config(model_root);
    let taken = taken(elements);
    let now = rids::now_epoch();
    let list = rids::update(&loc, false, |list| {
        pruned(list, &taken, ttl, now);
        list.clone()
    })
    .map_err(|e| e.to_string())?;
    let rows = list
        .iter()
        .map(|r| json!({ "id": r.id, "by": r.by, "at": r.at, "expiresAt": r.expires(ttl).map(rids::format_rfc3339) }))
        .collect();
    Ok((loc, rows))
}

/// End the reservation of `id`; `Err` when it is not reserved.
pub fn release(model_root: &Path, id: &str) -> Result<Reservation, String> {
    let loc = rids::locate(model_root);
    let found = rids::update(&loc, false, |list| {
        let pos = list.iter().position(|r| r.id == id)?;
        Some(list.remove(pos))
    })
    .map_err(|e| e.to_string())?;
    found.ok_or_else(|| format!("{id} is not reserved for this model ({})", loc.path.display()))
}

fn usage(msg: &str) -> ! {
    eprintln!("{msg}");
    eprintln!("Usage: syscribe -m <root> next-id <id-prefix> [--reserve [--count N] [--by <who>]]");
    eprintln!("       syscribe -m <root> next-id --release <id>");
    eprintln!("       syscribe -m <root> next-id --list-reserved [--json]");
    std::process::exit(1);
}

/// The CLI entry point. `args` is everything after `next-id`; `by` is the global `--by`.
pub fn cmd(model_root: &Path, elements: &[RawElement], args: &[String], by: Option<&str>) {
    let mut prefix: Option<&str> = None;
    let (mut reserve_flag, mut list, mut json_out) = (false, false, false);
    let mut count: Option<&str> = None;
    let mut release_id: Option<Option<&str>> = None;
    let mut it = args.iter().map(String::as_str).peekable();
    while let Some(a) = it.next() {
        match a {
            "--reserve" => reserve_flag = true,
            "--list-reserved" => list = true,
            "--json" => json_out = true,
            "--count" => count = Some(it.next().unwrap_or_else(|| usage("--count expects a number"))),
            "--release" => release_id = Some(it.next_if(|v| !v.starts_with("--"))),
            "--dry-run" => {}
            s if s.starts_with("--") => usage(&format!("Unknown option {s}")),
            s if prefix.is_none() => prefix = Some(s),
            s => usage(&format!("Unexpected argument {s}")),
        }
    }

    if let Some(id) = release_id {
        let Some(id) = id else { usage("--release expects an id") };
        match release(model_root, id) {
            Ok(r) => crate::say!("Released {}{}", r.id, r.by.map(|b| format!(" (reserved by {b})")).unwrap_or_default()),
            Err(m) => {
                eprintln!("{m}");
                std::process::exit(1);
            }
        }
        return;
    }
    if list {
        match list_json(model_root, elements) {
            Ok((loc, rows)) => {
                if json_out {
                    println!("{}", serde_json::to_string_pretty(&Value::Array(rows)).unwrap_or_default());
                } else if rows.is_empty() {
                    println!("No reserved ids ({}).", loc.path.display());
                } else {
                    println!("Reserved ids ({}):", loc.path.display());
                    for r in rows {
                        println!(
                            "  {}  by {}  at {}  expires {}",
                            r["id"].as_str().unwrap_or(""),
                            r["by"].as_str().unwrap_or("(unknown)"),
                            r["at"].as_str().unwrap_or(""),
                            r["expiresAt"].as_str().unwrap_or("(now)")
                        );
                    }
                }
            }
            Err(m) => {
                eprintln!("{m}");
                std::process::exit(1);
            }
        }
        return;
    }

    let Some(prefix) = prefix.filter(|p| !p.is_empty()) else { usage("next-id needs an id prefix") };
    if count.is_some() && !reserve_flag {
        usage("--count applies to --reserve");
    }
    let found_any = {
        let p = rids::dashed(prefix);
        taken(elements).iter().any(|id| id.strip_prefix(&p).is_some_and(|s| s.parse::<u32>().is_ok()))
    };
    if reserve_flag {
        let n = match count.map(str::parse::<u32>) {
            None => 1,
            Some(Ok(n)) if (1..=1000).contains(&n) => n,
            _ => usage("--count expects a whole number from 1 to 1000"),
        };
        match reserve(model_root, elements, prefix, n, by) {
            Ok(r) => {
                for id in r.ids {
                    println!("{id}");
                }
            }
            Err(m) => {
                eprintln!("Cannot reserve: {m}");
                std::process::exit(1);
            }
        }
    } else {
        match next_free(model_root, elements, prefix) {
            Ok(id) => println!("{id}"),
            Err(m) => {
                // An unreadable store must not stop a plain lookup: say so and fall back to the model alone.
                eprintln!("warning: reservations not read: {m}");
                println!("{}", rids::format_id(prefix, rids::next_number(taken(elements).iter().map(String::as_str), prefix)));
            }
        }
    }
    if !found_any {
        eprintln!("(no existing IDs with prefix '{}' — starting from 001)", rids::dashed(prefix));
    }
}
