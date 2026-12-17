//! `syscribe link-review` — evidence codes on trace links (`ADR-SYS-LINKPROV-001`, `REQ-TRS-EVCODE-004..006`).
//!
//! `list` and `export` read; `record`, `accept` and `ingest` write `linkProvenance:` into the file of the
//! element that holds the link (an imported element's overlay) — or, for an element without a file of its own
//! (a plugin's, an annotated-source package's, a SysML v2 submodel's, a `featureTree:` entry), into its anchor's
//! `elementLinkProvenance:` under its qualified name (GH #575). The vocabulary, states and the rule that a
//! review is a person's live in `syscribe_model::link_provenance`.

use std::path::Path;

use serde::Deserialize;
use serde_json::{json, Value};
use syscribe_model::element::RawElement;
use syscribe_model::fsio;
use syscribe_model::link_provenance::{self as lp, Check, Entry, Link, State};
use syscribe_model::resolver::Resolver;
use syscribe_model::suspect::projection_hash;

const USAGE: &str = "Usage: syscribe -m <root> link-review list [--all] [--state <s>] [--method <m>] [--json]
       syscribe -m <root> link-review record <source> <target> [--method <m>] [--note <text>] [--by <who>]
       syscribe -m <root> link-review accept <source> <target> --by <name> --as-human
       syscribe -m <root> link-review export [--all] [--kind <k>] [--out <file>]
       syscribe -m <root> link-review ingest <verdicts.json>";

fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// The positional arguments: everything that is neither a flag nor a flag's value.
fn positionals(args: &[String]) -> Vec<&str> {
    const VALUED: &[&str] = &["--state", "--method", "--note", "--kind", "--out"];
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if VALUED.contains(&a.as_str()) {
            it.next();
        } else if !a.starts_with("--") {
            out.push(a.as_str());
        }
    }
    out
}

/// Dispatch `link-review <sub> …`; returns the exit code.
pub fn cmd(elems: &[RawElement], resolver: &Resolver, model_root: &Path, sub: &str, args: &[String]) -> i32 {
    let r = match sub {
        "list" => list(elems, resolver, model_root, args),
        "record" => record(elems, resolver, model_root, args),
        "accept" => accept(elems, resolver, model_root, args),
        "export" => export(elems, resolver, model_root, args),
        "ingest" => ingest(elems, resolver, model_root, args),
        other => Err(if other.is_empty() { USAGE.to_string() } else { format!("Unknown `link-review` subcommand: {other}\n{USAGE}") }),
    };
    match r {
        Ok(()) => 0,
        Err(m) => {
            eprintln!("{m}");
            1
        }
    }
}

fn scan<'a>(elems: &'a [RawElement], resolver: &Resolver, model_root: &Path) -> Vec<Link<'a>> {
    lp::scan(elems, resolver, &syscribe_model::link_types::active(), &lp::actors(Some(model_root)))
}

/// One link as the JSON `list`, and MCP `link_review_list`, report.
pub fn link_json(l: &Link) -> Value {
    json!({
        "source": lp::label(l.source),
        "sourceQname": l.source.qualified_name,
        "target": l.target_ref,
        "kind": l.kind,
        "state": l.state.name(),
        "provenance": l.entry,
    })
}

/// The links `list` selects: those needing attention (rejected, unreviewed), or every one.
pub fn select<'a>(links: Vec<Link<'a>>, all: bool, state: Option<&str>, method: Option<&str>) -> Vec<Link<'a>> {
    links
        .into_iter()
        .filter(|l| match state {
            Some(s) => l.state.name() == s,
            None => all || method.is_some() || matches!(l.state, State::Rejected | State::Unreviewed),
        })
        .filter(|l| method.is_none_or(|m| l.entry.as_ref().map_or("unknown", |e| e.method.as_str()) == m))
        .collect()
}

/// Check a `--state`/`--method` value before it silently selects nothing.
pub fn check_filters(state: Option<&str>, method: Option<&str>) -> Result<(), String> {
    const STATES: &[&str] = &["rejected", "unreviewed", "unattributed", "asserted", "reviewed"];
    if let Some(s) = state.filter(|s| !STATES.contains(s)) {
        return Err(format!("unknown state `{s}` (expected {})", STATES.join(", ")));
    }
    if let Some(m) = method.filter(|m| !lp::METHODS.contains(m)) {
        return Err(format!("unknown method `{m}` (expected {})", lp::METHODS.join(", ")));
    }
    Ok(())
}

fn list(elems: &[RawElement], resolver: &Resolver, model_root: &Path, args: &[String]) -> Result<(), String> {
    let (state, method) = (opt(args, "--state"), opt(args, "--method"));
    check_filters(state, method)?;
    let all = args.iter().any(|a| a == "--all");
    let links = scan(elems, resolver, model_root);
    let mut counts = std::collections::BTreeMap::new();
    for l in &links {
        *counts.entry(l.state).or_insert(0usize) += 1;
    }
    let picked = select(links, all, state, method);
    if args.iter().any(|a| a == "--json") {
        let counts: serde_json::Map<String, Value> = counts.iter().map(|(s, n)| (s.name().to_string(), json!(n))).collect();
        println!("{}", serde_json::to_string_pretty(&json!({ "schemaVersion": "1.0", "counts": counts, "links": picked.iter().map(link_json).collect::<Vec<_>>() })).unwrap());
        return Ok(());
    }
    println!("# Link provenance ({} shown)\n", picked.len());
    println!("{}\n", if counts.is_empty() { "no trace links".to_string() } else { counts.iter().map(|(s, n)| format!("{}: {n}", s.name())).collect::<Vec<_>>().join(" · ") });
    if !picked.is_empty() {
        println!("| State | Source | Link | Target | Provenance |\n|---|---|---|---|---|");
        for l in &picked {
            println!("| {} | {} | {} | {} | {} |", l.state.name(), lp::label(l.source), l.kind, l.target_ref, l.entry.as_ref().map(describe).unwrap_or_default());
        }
    }
    Ok(())
}

/// An entry in one table cell: `agent by agent-7 (2026-12-16); check confirmed by x (0.93); reviewed by alice`.
pub fn describe(e: &Entry) -> String {
    let at = |d: &Option<String>| d.as_deref().map(|d| format!(" ({d})")).unwrap_or_default();
    let mut s = e.method.clone();
    if let Some(b) = &e.by {
        s.push_str(&format!(" by {b}"));
    }
    s.push_str(&at(&e.date));
    if let Some(n) = &e.note {
        s.push_str(&format!(" — {n}"));
    }
    if let Some(c) = &e.check {
        s.push_str(&format!("; check {} by {}", c.verdict, c.by));
        if let Some(v) = c.confidence {
            s.push_str(&format!(" [{v}]"));
        }
        if let Some(r) = &c.rationale {
            s.push_str(&format!(" — {r}"));
        }
    }
    if let Some(r) = &e.reviewed_by {
        s.push_str(&format!("; reviewed by {r}{}", at(&e.reviewed_at)));
    }
    s.replace('|', "\\|").replace('\n', " ")
}

/// The source element and the link's target as authored. `target` may be the authored text, or an id or
/// qualified name of the same element.
fn find_link<'a>(elems: &'a [RawElement], resolver: &Resolver, source: &str, target: &str) -> Result<(&'a RawElement, String), String> {
    let resolve = |r: &str| syscribe_model::suspect::resolve_target(elems, resolver, r);
    let src = resolve(source).ok_or_else(|| format!("source `{source}` does not resolve to any element"))?;
    let links = lp::links(&src.frontmatter, &syscribe_model::link_types::active());
    let tgt = resolve(target).map(|t| &t.qualified_name);
    let authored = links
        .iter()
        .find(|(_, r)| r == target)
        .or_else(|| links.iter().find(|(_, r)| tgt.is_some() && resolve(r).map(|t| &t.qualified_name) == tgt))
        .map(|(_, r)| r.clone())
        .ok_or_else(|| format!("`{source}` has no trace link to `{target}`"))?;
    // An element without a file of its own keeps its entries on its anchor (GH #575); only a sheet row has nowhere.
    if lp::Sources::new(elems).anchor_of(src).is_none() && crate::suspect::is_sheet_row(src) {
        return Err(format!("`{source}` is a row exploded from a sheet, which cannot carry `{}:`", lp::FIELD));
    }
    Ok((src, authored))
}

/// The current entry of a link, wherever it lives; `Err` when it is there but malformed, so a write never discards it.
fn current_entry(elems: &[RawElement], src: &RawElement, target: &str) -> Result<Option<Entry>, String> {
    let sources = lp::Sources::new(elems);
    let (entries, problems) = sources.entries(src);
    if let Some(p) = problems.iter().find(|p| p.starts_with(&format!("`{target}`"))) {
        let field = if sources.anchor_of(src).is_some() { lp::ELEMENT_FIELD } else { lp::FIELD };
        return Err(format!("the `{field}:` entry of {} is malformed (E332): {p}", lp::label(src)));
    }
    Ok(entries.into_iter().find(|(t, _)| t == target).map(|(_, e)| e))
}

/// Write entries of one source element; returns the file written: the element's own (or its overlay), or for an
/// element without a file of its own its anchor's, under `elementLinkProvenance:` (GH #575).
fn write(elems: &[RawElement], model_root: &Path, src: &RawElement, entries: &[(String, Entry)]) -> Result<String, String> {
    let anchor = lp::Sources::new(elems).anchor_of(src);
    let (file, initial) = match anchor {
        Some(a) => {
            crate::policy_gate::check_path(a);
            (a.file_path.clone(), None)
        }
        None => {
            crate::policy_gate::check_path(src);
            crate::suspect::baseline_file(elems, model_root, &src.qualified_name, &src.file_path)?
        }
    };
    let path = Path::new(&file);
    let old = match (std::fs::read_to_string(path), initial) {
        (Ok(c), _) => c,
        (Err(_), Some(i)) => i,
        (Err(e), None) => return Err(format!("cannot read {file}: {e}")),
    };
    let mut new = old.clone();
    for (t, e) in entries {
        new = match anchor {
            Some(_) => lp::with_element_entry(&new, &src.qualified_name, t, Some(e)),
            None => lp::with_entry(&new, t, Some(e)),
        }
        .map_err(|m| format!("{file}: {m}"))?;
    }
    if crate::policy_gate::agent_active() {
        // Also under `--dry-run`, which never reaches the write-layer guard.
        lp::check_content(Some(&old), &new).map_err(|r| format!("Refusing: {r}"))?;
    }
    crate::localwrite::ensure_parent(path);
    fsio::write(path, new).map_err(|e| format!("cannot write {file}: {e}"))?;
    Ok(file)
}

fn two<'a>(args: &'a [String]) -> Result<(&'a str, &'a str), String> {
    match positionals(args)[..] {
        [s, t] => Ok((s, t)),
        _ => Err(USAGE.to_string()),
    }
}

fn today() -> String {
    syscribe_model::residual_risk::today()
}

/// The entry an agent's newly added link gets (`set <x> satisfies.add` under `require_reviewed_links`).
pub fn agent_entry() -> Entry {
    let mut e = Entry::new("agent");
    e.by = crate::provenance::get().by.clone();
    e.date = Some(today());
    e
}

fn record(elems: &[RawElement], resolver: &Resolver, model_root: &Path, args: &[String]) -> Result<(), String> {
    let (source, target) = two(args)?;
    check_filters(None, opt(args, "--method"))?;
    let (src, key) = find_link(elems, resolver, source, target)?;
    let mut e = match current_entry(elems, src, &key)? {
        // Saying again how the link was asserted is a new assertion: an earlier review or check was of the old one.
        Some(old) if opt(args, "--method").is_none_or(|m| m == old.method) => old,
        _ => Entry::new("unknown"),
    };
    if let Some(m) = opt(args, "--method") {
        e.method = m.to_string();
    } else if e.method == "unknown" {
        e.method = if crate::policy_gate::agent_active() { "agent" } else { "manual" }.to_string();
    }
    if let Some(by) = &crate::provenance::get().by {
        e.by = Some(by.clone());
    }
    e.date = Some(today());
    if let Some(n) = opt(args, "--note") {
        e.note = Some(n.to_string());
    }
    let text = describe(&e);
    let file = write(elems, model_root, src, &[(key.clone(), e)])?;
    println!("{} {} -> {key}: {text} ({file})", fsio::verb("recorded", "would record"), lp::label(src));
    Ok(())
}

fn accept(elems: &[RawElement], resolver: &Resolver, model_root: &Path, args: &[String]) -> Result<(), String> {
    let (source, target) = two(args)?;
    let g = crate::provenance::get();
    let Some(by) = &g.by else {
        return Err("`link-review accept` records who reviewed the link: pass --by <name> --as-human".to_string());
    };
    if !g.as_human {
        return Err("Refusing: a trace link is reviewed by a person, not by an agent — a person passes --as-human with --by <name>.".to_string());
    }
    let (src, key) = find_link(elems, resolver, source, target)?;
    let mut e = current_entry(elems, src, &key)?.unwrap_or_else(|| Entry::new("unknown"));
    e.reviewed_by = Some(by.clone());
    e.reviewed_at = Some(today());
    if let Some(why) = e.review_problem(&lp::actors(Some(model_root))) {
        return Err(format!("Refusing: the review would not count: {why}."));
    }
    let file = write(elems, model_root, src, &[(key.clone(), e)])?;
    // What was reviewed is the target as it is now: baseline it, so a later change raises W090. A link whose
    // target is not a model element (an `implementedBy:` path) has nothing to baseline, unless it names a
    // code symbol (`path#symbol`, GH #564), whose source text is baselined.
    let baselined = match crate::suspect::plan_accept(elems, resolver, model_root, source, &key) {
        Ok(plan) => {
            crate::suspect::write_plan(elems, model_root, &plan).map_err(|e| format!("the review was written, but its baseline was not: {e}"))?;
            ", baselined"
        }
        Err(_) => "",
    };
    println!("{} {} -> {key}: reviewed by {by}{baselined} ({file})", fsio::verb("recorded", "would record"), lp::label(src));
    Ok(())
}

fn export(elems: &[RawElement], resolver: &Resolver, model_root: &Path, args: &[String]) -> Result<(), String> {
    let all = args.iter().any(|a| a == "--all");
    let kind = opt(args, "--kind");
    let end = |e: &RawElement| {
        json!({
            "ref": lp::label(e),
            "type": e.frontmatter.element_type.as_ref().map(|t| t.name()),
            "name": e.frontmatter.name,
            "text": syscribe_model::value_refs::render(elems, resolver, &syscribe_model::req_items::strip_anchors(&e.doc)).trim(),
            "hash": projection_hash(e),
        })
    };
    let mut seen = std::collections::HashSet::new();
    let links: Vec<Value> = scan(elems, resolver, model_root)
        .iter()
        // A link is worth checking unless a person already vouches for it.
        .filter(|l| all || !matches!(l.state, State::Reviewed | State::Asserted))
        .filter(|l| kind.is_none_or(|k| k == l.kind))
        .filter(|l| seen.insert((l.source.qualified_name.clone(), l.target_ref.clone(), l.kind)))
        .filter_map(|l| {
            let t = l.target?;
            Some(json!({ "source": end(l.source), "target": end(t), "targetRef": l.target_ref, "kind": l.kind, "state": l.state.name(), "provenance": l.entry }))
        })
        .collect();
    let n = links.len();
    let text = serde_json::to_string_pretty(&json!({ "schemaVersion": "1.0", "links": links })).unwrap();
    match opt(args, "--out") {
        None => println!("{text}"),
        Some(f) => {
            fsio::write(Path::new(f), format!("{text}\n")).map_err(|e| format!("cannot write {f}: {e}"))?;
            println!("{} {n} link(s) to {f}", fsio::verb("exported", "would export"));
        }
    }
    Ok(())
}

/// One verdict of an external validator. `targetHash`/`sourceHash` are the `hash` values `export` wrote, so a
/// verdict on text that has since changed is refused.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Verdict {
    source: String,
    target: String,
    verdict: String,
    by: String,
    source_hash: String,
    target_hash: String,
    date: Option<String>,
    confidence: Option<f64>,
    rationale: Option<String>,
}

fn ingest(elems: &[RawElement], resolver: &Resolver, model_root: &Path, args: &[String]) -> Result<(), String> {
    let [file] = positionals(args)[..] else { return Err(USAGE.to_string()) };
    let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
    let verdicts: Vec<Verdict> = serde_json::from_str(&text).map_err(|e| format!("{file}: {e} (expected a JSON array of {{source, target, verdict, by, sourceHash, targetHash, date?, confidence?, rationale?}})"))?;
    let mut problems = Vec::new();
    let mut by_source: Vec<(&RawElement, Vec<(String, Entry)>)> = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    for (i, v) in verdicts.into_iter().enumerate() {
        let place = format!("verdict {} ({} -> {})", i + 1, v.source, v.target);
        let planned = (|| {
            let (src, key) = find_link(elems, resolver, &v.source, &v.target)?;
            let tgt = syscribe_model::suspect::resolve_target(elems, resolver, &key).ok_or_else(|| format!("`{key}` does not resolve"))?;
            for (end, given, e) in [("source", &v.source_hash, src), ("target", &v.target_hash, tgt)] {
                if *given != projection_hash(e) {
                    return Err(format!("the {end} {} has changed since it was exported — export again", lp::label(e)));
                }
            }
            let mut entry = current_entry(elems, src, &key)?.unwrap_or_else(|| Entry::new("unknown"));
            entry.check = Some(Check { by: v.by, verdict: v.verdict.clone(), date: Some(v.date.unwrap_or_else(today)), confidence: v.confidence, rationale: v.rationale });
            // The field's own parser is the one set of rules for what a check may say.
            let entry = serde_yaml::to_value(&entry).map_err(|e| vec![e.to_string()]).and_then(|y| lp::parse_entry(&y)).map_err(|p| p.join("; "))?;
            Ok((src, key, entry))
        })();
        match planned {
            Err(m) => problems.push(format!("{place}: {m}")),
            Ok((src, key, entry)) => {
                let i = match by_source.iter().position(|(s, _)| s.qualified_name == src.qualified_name) {
                    Some(i) => i,
                    None => {
                        by_source.push((src, Vec::new()));
                        by_source.len() - 1
                    }
                };
                if by_source[i].1.iter().any(|(k, _)| *k == key) {
                    problems.push(format!("{place}: a second verdict on the same link"));
                } else {
                    *counts.entry(v.verdict).or_insert(0usize) += 1;
                    by_source[i].1.push((key, entry));
                }
            }
        }
    }
    if !problems.is_empty() {
        return Err(format!("{file}: rejected, nothing was written:\n  {}", problems.join("\n  ")));
    }
    for (src, entries) in &by_source {
        write(elems, model_root, src, entries)?;
    }
    let total: usize = counts.values().sum();
    println!("{} {total} verdict(s){}", fsio::verb("ingested", "would ingest"), counts.iter().map(|(k, n)| format!("{}{n} {k}", if *k == *counts.keys().next().unwrap() { ": " } else { ", " })).collect::<String>());
    Ok(())
}
