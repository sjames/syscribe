//! `syscribe overlay` — review the overlays of imported read-only requirements (ADR-SYS-OVERLAY-001 point 5,
//! REQ-TRS-OVERLAY-006).
//!
//! `overlay list [--json]`                       — every overlay file with its target, path and state.
//! `overlay accept <id|qname> | --all [--dry-run]` — record the base's current hash as the overlay's `baseHash`.
//! `overlay show <id|qname>`                     — the overlay's fields and, with git, what changed in the base
//!                                                 since `baseHash` was recorded.
//!
//! The states and the hashing live in `syscribe_model::overlay`; this module owns the CLI surface and the
//! one-line write-back. A refusal or a usage error exits 1.

use std::path::Path;

use syscribe_model::element::RawElement;
use syscribe_model::overlay::{self, BaseDiff, OverlayState};
use syscribe_model::resolver::Resolver;

const USAGE: &str = "Usage: syscribe -m <root> overlay list [--json]\n       syscribe -m <root> overlay accept <id|qname> | --all [--dry-run]\n       syscribe -m <root> overlay show <id|qname>";

/// Dispatch `overlay <sub> ...`. Returns a process exit code (0 = success).
pub fn cmd_overlay(elems: &[RawElement], resolver: &Resolver, model_root: &Path, sub: &str, rest: &[String]) -> i32 {
    match sub {
        "list" => cmd_list(elems, rest.iter().any(|a| a == "--json")),
        "accept" => cmd_accept(elems, resolver, rest),
        "show" => cmd_show(elems, resolver, model_root, rest),
        "" => {
            eprintln!("{USAGE}");
            1
        }
        other => {
            eprintln!("Unknown `overlay` subcommand: {other}");
            eprintln!("{USAGE}");
            1
        }
    }
}

/// The JSON document of `overlay list --json` (also the MCP `overlay_list` result).
pub fn list_json(elems: &[RawElement]) -> serde_json::Value {
    serde_json::json!({ "overlays": overlay::list(elems) })
}

fn cmd_list(elems: &[RawElement], json: bool) -> i32 {
    if json {
        println!("{}", serde_json::to_string_pretty(&list_json(elems)).unwrap_or_default());
        return 0;
    }
    let entries = overlay::list(elems);
    println!("# Overlays ({})", entries.len());
    if entries.is_empty() {
        println!("  (none)");
    }
    for e in &entries {
        let target = e.target.as_deref().unwrap_or("(no target)");
        println!("  {:<12} {:<24} {}", e.state.as_str(), target, e.path);
    }
    0
}

/// The positional arguments of `rest` (flags dropped).
fn positionals(rest: &[String]) -> Vec<&str> {
    rest.iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect()
}

/// Resolve `key` (a stable id or a qualified name) to an imported element with an overlay, or explain why not.
fn overlaid<'a>(elems: &'a [RawElement], resolver: &Resolver, key: &str) -> Result<&'a RawElement, String> {
    let e = syscribe_model::suspect::resolve_target(elems, resolver, key).ok_or_else(|| format!("Element not found: {key}"))?;
    let Some(info) = e.imported.as_deref() else {
        return Err(format!("{key} is not imported (no `importedFrom:` package contains it), so it has no overlay — edit it directly"));
    };
    if info.overlay.is_none() {
        return Err(format!(
            "{key} (imported from {}) has no overlay yet — writing a local field (`syscribe set {key} …`) creates one with the current baseHash",
            info.label
        ));
    }
    Ok(e)
}

fn cmd_accept(elems: &[RawElement], resolver: &Resolver, rest: &[String]) -> i32 {
    let all = rest.iter().any(|a| a == "--all");
    let keys = positionals(rest);
    let targets: Vec<&RawElement> = match (all, keys.as_slice()) {
        (true, []) => {
            let wanted: Vec<String> =
                overlay::list(elems).into_iter().filter(|o| o.state.needs_accept()).filter_map(|o| o.qname).collect();
            elems.iter().filter(|e| wanted.contains(&e.qualified_name)).collect()
        }
        (false, [key]) => match overlaid(elems, resolver, key) {
            Ok(e) => vec![e],
            Err(m) => {
                eprintln!("{m}");
                return 1;
            }
        },
        _ => {
            eprintln!("overlay accept takes one <id|qname> or --all");
            eprintln!("{USAGE}");
            return 1;
        }
    };
    if all && targets.is_empty() {
        crate::say!("No stale or unbaselined overlay to accept.");
        return 0;
    }
    for e in targets {
        let Some(info) = e.imported.as_deref() else { continue };
        let Some(ov) = info.overlay.as_ref() else { continue };
        let who = overlay::overlay_target_ref(e);
        if info.overlay_state() == Some(OverlayState::Current) {
            crate::say!("{who}: overlay {} is already current", ov.path);
            continue;
        }
        let text = match std::fs::read_to_string(&ov.path) {
            Ok(t) => t,
            Err(err) => {
                eprintln!("Cannot read {}: {err}", ov.path);
                return 1;
            }
        };
        let Some(new) = overlay::set_base_hash(&text, &info.base_hash) else {
            eprintln!("Cannot accept {who}: {} has no frontmatter block", ov.path);
            return 1;
        };
        if let Err(err) = syscribe_model::fsio::write(&ov.path, new) {
            eprintln!("Cannot write {}: {err}", ov.path);
            return 1;
        }
        crate::say!("{} {who}: {} baseHash {}", syscribe_model::fsio::verb("accepted", "would accept"), ov.path, info.base_hash);
    }
    0
}

/// A YAML value as one table cell.
fn cell(v: &serde_yaml::Value) -> String {
    let s = match v {
        serde_yaml::Value::String(s) => s.clone(),
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Null => "null".to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    };
    s.replace('|', "\\|").replace('\n', " ")
}

fn cmd_show(elems: &[RawElement], resolver: &Resolver, model_root: &Path, rest: &[String]) -> i32 {
    let keys = positionals(rest);
    let [key] = keys.as_slice() else {
        eprintln!("overlay show takes one <id|qname>");
        eprintln!("{USAGE}");
        return 1;
    };
    let e = match overlaid(elems, resolver, key) {
        Ok(e) => e,
        Err(m) => {
            eprintln!("{m}");
            return 1;
        }
    };
    let (Some(info), Some(state)) = (e.imported.as_deref(), overlay::overlay_state(e)) else { return 1 };
    let Some(ov) = info.overlay.as_ref() else { return 1 };
    let who = overlay::overlay_target_ref(e);

    println!("# Overlay of {who}");
    println!();
    println!("| Field | Value |");
    println!("|---|---|");
    println!("| **target** | {who} ({}) |", e.qualified_name);
    println!("| **importedFrom** | {} |", info.label);
    let origin = info.origin_pairs();
    if !origin.is_empty() {
        let o: Vec<String> = origin.iter().map(|(k, v)| format!("{k}: {v}")).collect();
        println!("| **origin** | {} |", o.join(", ").replace('|', "\\|"));
    }
    println!("| **base** | {} |", e.file_path);
    println!("| **overlay** | {} |", ov.path);
    println!("| **state** | {state} |");
    println!("| **baseHash** | {} |", ov.base_hash.as_deref().unwrap_or("(none)"));
    println!("| **currentHash** | {} |", info.base_hash);

    println!();
    println!("## Fields");
    println!();
    let (fields, notes) = overlay::overlay_fields(&ov.path).unwrap_or_default();
    if fields.is_empty() {
        println!("_(no local fields)_");
    } else {
        println!("| Field | Value |");
        println!("|---|---|");
        for (k, v) in &fields {
            println!("| {} | {} |", cell(k), cell(v));
        }
    }
    let notes = notes.trim();
    if !notes.is_empty() {
        println!();
        println!("## Local notes");
        println!();
        println!("{notes}");
    }

    println!();
    println!("## Base changes since baseHash");
    println!();
    match overlay::base_diff(model_root, e, overlay::history_limit(model_root)) {
        BaseDiff::Unchanged => println!("The base matches baseHash: nothing changed since the overlay was reviewed."),
        BaseDiff::Diff { commit, date, diff } => {
            println!("Base at commit {} ({date}) — the last whose base matched baseHash — against the current text:", &commit[..commit.len().min(10)]);
            println!();
            println!("```diff");
            print!("{diff}");
            if !diff.ends_with('\n') {
                println!();
            }
            println!("```");
        }
        BaseDiff::Unavailable(why) => println!("No diff is available: {why}."),
    }
    0
}
