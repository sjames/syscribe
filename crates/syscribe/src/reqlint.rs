//! `syscribe req-lint` and `syscribe glossary` (GH #586, `ADR-SYS-REQLINT-001`): the requirement
//! quality lint as a report, and the project glossary of `Term`s. Both read-only; the MCP
//! `req_lint` and `glossary` tools return the same JSON.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{json, Value};
use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::glossary::Glossary;
use syscribe_model::req_lint::{self, Lint, ReqLintConfig, RULES};

/// The request of one lint run (the CLI's arguments, and the MCP tool's).
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// Ids, qualified names or packages; empty: every requirement.
    pub targets: Vec<String>,
    /// Only these statuses; `None`: every status.
    pub statuses: Option<Vec<String>>,
    /// Rules added to the configured set (the opt-in ones).
    pub enable: Vec<String>,
    /// Only these rules.
    pub only: Option<Vec<String>>,
    pub show_waived: bool,
}

/// One requirement's lint, located.
pub struct Linted<'a> {
    pub elem: &'a RawElement,
    pub file: String,
    pub body_offset: usize,
    pub file_text: Option<String>,
    pub report: req_lint::Report,
}

/// One run: the requirements linted, the codes enabled, the config problems.
pub struct Run<'a> {
    pub linted: Vec<Linted<'a>>,
    pub enabled: BTreeSet<String>,
    pub config_problems: Vec<String>,
    pub total: usize,
}

fn codes_arg(s: &str) -> Result<Vec<String>, String> {
    let v: Vec<String> = s.split(',').map(|c| c.trim().to_ascii_uppercase()).filter(|c| !c.is_empty()).collect();
    for c in &v {
        if !RULES.contains(&c.as_str()) {
            return Err(format!("'{c}' is not a lint rule (expected {})", RULES.join(", ")));
        }
    }
    Ok(v)
}

/// The rules a request runs.
pub fn enabled_for(cfg: &ReqLintConfig, req: &Request) -> BTreeSet<String> {
    let mut on = cfg.enabled();
    on.extend(req.enable.iter().cloned());
    if let Some(only) = &req.only {
        on = only.iter().cloned().collect();
    }
    on
}

fn selected(e: &RawElement, req: &Request) -> bool {
    if !req_lint::is_target(e) {
        return false;
    }
    if let Some(st) = &req.statuses {
        if !st.iter().any(|s| e.frontmatter.status.as_deref() == Some(s.as_str())) {
            return false;
        }
    }
    req.targets.is_empty()
        || req.targets.iter().any(|t| {
            e.frontmatter.id.as_deref() == Some(t.as_str()) || e.qualified_name == *t || e.qualified_name.starts_with(&format!("{t}::"))
        })
}

/// Lint the requirements `req` selects.
pub fn run<'a>(elements: &'a [RawElement], vcfg: &ValidateConfig, model_root: &Path, req: &Request) -> Run<'a> {
    let cfg = ReqLintConfig::load(model_root);
    let glossary = Glossary::build(elements, Some(vcfg));
    let enabled = enabled_for(&cfg, req);
    let lint = Lint::new(&glossary, &cfg, enabled.clone(), vcfg.units.clone());
    let mut linted = Vec::new();
    let mut total = 0;
    for e in elements.iter().filter(|e| selected(e, req)) {
        total += 1;
        let report = lint.element(e);
        if report.hits.is_empty() && report.waiver_problems.is_empty() {
            linted.push(Linted { elem: e, file: req_lint::rel_file(Some(model_root), &e.file_path), body_offset: 0, file_text: None, report });
            continue;
        }
        let text = std::fs::read_to_string(&e.file_path).ok();
        let body_offset = text.as_deref().map(|t| req_lint::body_line_offset(t, &e.doc)).unwrap_or(0);
        linted.push(Linted { elem: e, file: req_lint::rel_file(Some(model_root), &e.file_path), body_offset, file_text: text, report });
    }
    Run { linted, enabled, config_problems: cfg.problems, total }
}

fn id_of(e: &RawElement) -> String {
    e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone())
}

/// The 1-based line of the top-level `key:` in a file's text, else 1.
fn key_line(text: Option<&str>, key: &str) -> usize {
    text.and_then(|t| t.lines().position(|l| l.strip_prefix(key).is_some_and(|r| r.starts_with(':')))).map(|i| i + 1).unwrap_or(1)
}

/// The finding rows of a run (waived ones only with `show_waived`), W119 waiver problems included.
pub fn rows(run: &Run<'_>, show_waived: bool) -> Vec<Value> {
    let mut out = Vec::new();
    for l in &run.linted {
        let id = id_of(l.elem);
        for p in &l.report.waiver_problems {
            out.push(json!({
                "id": id, "file": l.file, "line": key_line(l.file_text.as_deref(), "lintWaivers"), "col": 1, "item": null,
                "code": "W119", "matched": "", "sentence": "", "message": p, "waived": false, "ears": null,
                "status": l.elem.frontmatter.status,
            }));
        }
        for h in l.report.hits.iter().filter(|h| show_waived || !h.waived) {
            let (line, col) = req_lint::position(&l.elem.doc, h.start, l.body_offset);
            let mut row = json!({
                "id": id, "file": l.file, "line": line, "col": col, "item": h.item,
                "code": h.code, "matched": h.matched, "sentence": h.sentence, "message": h.message,
                "waived": h.waived, "ears": h.ears, "status": l.elem.frontmatter.status,
            });
            if let Some(r) = &h.waiver_reason {
                row["waiverReason"] = json!(r);
            }
            out.push(row);
        }
    }
    out
}

/// The EARS classification rows of a run (`--ears`).
pub fn ears_rows(run: &Run<'_>) -> Vec<Value> {
    let mut out = Vec::new();
    for l in &run.linted {
        let offset = if l.body_offset == 0 && l.file_text.is_none() {
            std::fs::read_to_string(&l.elem.file_path).map(|t| req_lint::body_line_offset(&t, &l.elem.doc)).unwrap_or(0)
        } else {
            l.body_offset
        };
        for s in &l.report.sentences {
            let (line, _) = req_lint::position(&l.elem.doc, s.start, offset);
            out.push(json!({"id": id_of(l.elem), "file": l.file, "line": line, "sentence": s.text, "ears": s.ears, "declared": l.elem.frontmatter.ears_pattern.as_ref().and_then(|v| v.as_str())}));
        }
    }
    out
}

/// Counts per EARS class.
pub fn ears_counts(rows: &[Value]) -> BTreeMap<String, usize> {
    let mut c = BTreeMap::new();
    for r in rows {
        *c.entry(r["ears"].as_str().unwrap_or("unclassified").to_string()).or_insert(0) += 1;
    }
    c
}

fn value_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str).or_else(|| {
        args.iter().find_map(|a| a.strip_prefix(&format!("{flag}=")))
    })
}

const VALUE_FLAGS: &[&str] = &["--status", "--enable", "--only", "--deny"];

/// `req-lint`. Exit 0; 2 when a `--deny` code is found; 1 on a usage or configuration error.
pub fn cmd_req_lint(elements: &[RawElement], vcfg: &ValidateConfig, model_root: &Path, args: &[String]) -> i32 {
    let mut req = Request::default();
    let mut deny: Vec<String> = Vec::new();
    let parse = |flag: &str| -> Result<Option<Vec<String>>, String> { value_after(args, flag).map(codes_arg).transpose() };
    match (parse("--enable"), parse("--only")) {
        (Ok(e), Ok(o)) => {
            req.enable = e.unwrap_or_default();
            req.only = o;
        }
        (Err(m), _) | (_, Err(m)) => {
            eprintln!("req-lint: {m}");
            return 1;
        }
    }
    for (i, a) in args.iter().enumerate() {
        if a == "--deny" {
            if let Some(v) = args.get(i + 1) {
                deny.extend(v.split(',').map(|c| c.trim().to_ascii_uppercase()));
            }
        } else if let Some(v) = a.strip_prefix("--deny=") {
            deny.extend(v.split(',').map(|c| c.trim().to_ascii_uppercase()));
        }
    }
    if let Some(bad) = deny.iter().find(|c| !RULES.contains(&c.as_str()) && c.as_str() != "W119") {
        eprintln!("req-lint: --deny '{bad}' is not a lint code (expected W110–W119)");
        return 1;
    }
    req.statuses = value_after(args, "--status").map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect());
    req.show_waived = args.iter().any(|a| a == "--show-waived");
    let json_out = args.iter().any(|a| a == "--json");
    let ears = args.iter().any(|a| a == "--ears");
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if VALUE_FLAGS.contains(&a.as_str()) {
            skip = true;
            continue;
        }
        if !a.starts_with("--") {
            req.targets.push(a.clone());
        }
    }
    let run = run(elements, vcfg, model_root, &req);
    for p in &run.config_problems {
        eprintln!("W119 .syscribe.toml: {p}");
    }
    if !req.targets.is_empty() && run.total == 0 {
        eprintln!("req-lint: no native Requirement matches {}", req.targets.join(", "));
        return 1;
    }
    let rows = rows(&run, req.show_waived);
    let waived = run.linted.iter().flat_map(|l| &l.report.hits).filter(|h| h.waived).count();
    if json_out {
        if ears {
            let e = ears_rows(&run);
            let counts = ears_counts(&e);
            println!("{}", serde_json::to_string_pretty(&json!({"findings": rows, "sentences": e, "earsCounts": counts})).unwrap_or_default());
        } else {
            println!("{}", serde_json::to_string_pretty(&Value::Array(rows.clone())).unwrap_or_default());
        }
    } else {
        print_text(&run, &rows, waived, ears);
    }
    if !run.config_problems.is_empty() {
        return 1;
    }
    let tripped = rows.iter().any(|r| !r["waived"].as_bool().unwrap_or(false) && r["code"].as_str().is_some_and(|c| deny.iter().any(|d| d == c)));
    if tripped {
        2
    } else {
        0
    }
}

fn print_text(run: &Run<'_>, rows: &[Value], waived: usize, ears: bool) {
    for r in rows {
        let w = if r["waived"].as_bool() == Some(true) { " [waived]" } else { "" };
        println!(
            "{}:{}:{}: {} {}{} {}",
            r["file"].as_str().unwrap_or(""),
            r["line"],
            r["col"],
            r["code"].as_str().unwrap_or(""),
            r["id"].as_str().unwrap_or(""),
            w,
            r["message"].as_str().unwrap_or("")
        );
        if let Some(s) = r["sentence"].as_str().filter(|s| !s.is_empty()) {
            println!("    {}", req_lint::excerpt(s, 160));
        }
        if let Some(why) = r["waiverReason"].as_str() {
            println!("    waived: {why}");
        }
    }
    let mut by_code: BTreeMap<&str, usize> = BTreeMap::new();
    let mut reqs: BTreeSet<&str> = BTreeSet::new();
    for r in rows.iter().filter(|r| r["waived"].as_bool() != Some(true)) {
        *by_code.entry(r["code"].as_str().unwrap_or("")).or_insert(0) += 1;
        reqs.insert(r["id"].as_str().unwrap_or(""));
    }
    let n: usize = by_code.values().sum();
    let codes = by_code.iter().map(|(c, n)| format!("{c} ×{n}")).collect::<Vec<_>>().join(", ");
    let rules = run.enabled.iter().cloned().collect::<Vec<_>>().join(",");
    println!(
        "req-lint: {n} finding{} in {} of {} requirement{}{}{} (rules {rules})",
        if n == 1 { "" } else { "s" },
        reqs.len(),
        run.total,
        if run.total == 1 { "" } else { "s" },
        if codes.is_empty() { String::new() } else { format!(": {codes}") },
        if waived > 0 { format!("; {waived} waived") } else { String::new() }
    );
    if ears {
        let e = ears_rows(run);
        println!("\nEARS classes of {} obligation sentence{}:", e.len(), if e.len() == 1 { "" } else { "s" });
        for (k, v) in ears_counts(&e) {
            println!("  {k:<13} {v}");
        }
        for r in &e {
            println!("  {}:{} {:<12} {}", r["file"].as_str().unwrap_or(""), r["line"], r["ears"].as_str().unwrap_or("unclassified"), req_lint::excerpt(r["sentence"].as_str().unwrap_or(""), 110));
        }
    }
}

// ── glossary ────────────────────────────────────────────────────────────────────────────────

/// Requirements that use `term` (its name, a synonym or its acronym) in their normative text.
pub fn uses(elements: &[RawElement], glossary: &Glossary, term_index: usize, model_root: &Path) -> Vec<Value> {
    let only = Glossary::new(vec![glossary.terms[term_index].clone()]);
    let mut out = Vec::new();
    for e in elements.iter().filter(|e| req_lint::is_target(e)) {
        let norm = req_lint::normative_text(&e.doc);
        let masked = req_lint::mask(norm);
        let spans = only.mark(&masked);
        if spans.is_empty() {
            continue;
        }
        let offset = std::fs::read_to_string(&e.file_path).map(|t| req_lint::body_line_offset(&t, &e.doc)).unwrap_or(0);
        for s in spans {
            let (line, col) = req_lint::position(&e.doc, s.start, offset);
            out.push(json!({"id": id_of(e), "file": req_lint::rel_file(Some(model_root), &e.file_path), "line": line, "col": col, "matched": norm[s.start..s.end].split_whitespace().collect::<Vec<_>>().join(" ")}));
        }
    }
    out
}

/// `glossary candidates`: undefined acronyms and the most-flagged vague words, with the
/// requirements that use them.
pub fn candidates(elements: &[RawElement], vcfg: &ValidateConfig, model_root: &Path) -> Value {
    let cfg = ReqLintConfig::load(model_root);
    let glossary = Glossary::build(elements, Some(vcfg));
    let enabled: BTreeSet<String> = ["W110", "W116"].iter().map(|s| s.to_string()).collect();
    let lint = Lint::new(&glossary, &cfg, enabled, vcfg.units.clone());
    let mut acr: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut vague: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in elements.iter().filter(|e| req_lint::is_target(e)) {
        for h in lint.element(e).hits.iter().filter(|h| !h.waived) {
            let key = if h.code == "W116" { h.matched.clone() } else { h.matched.to_lowercase() };
            let map = if h.code == "W116" { &mut acr } else { &mut vague };
            map.entry(key).or_default().insert(id_of(e));
        }
    }
    let list = |m: BTreeMap<String, BTreeSet<String>>| {
        let mut v: Vec<(String, BTreeSet<String>)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        v.into_iter().map(|(w, ids)| json!({"word": w, "count": ids.len(), "requirements": ids})).collect::<Vec<_>>()
    };
    json!({"acronyms": list(acr), "vagueWords": list(vague)})
}

/// `glossary [list | show <term> | uses <term> | candidates] [--json]`.
pub fn cmd_glossary(elements: &[RawElement], vcfg: &ValidateConfig, model_root: &Path, args: &[String]) -> i32 {
    let json_out = args.iter().any(|a| a == "--json");
    let pos: Vec<&str> = args.iter().filter(|a| !a.starts_with("--")).map(String::as_str).collect();
    let glossary = Glossary::build(elements, Some(vcfg));
    let find = |w: &str| -> Option<usize> {
        let t = glossary.find(w)?;
        glossary.terms.iter().position(|x| std::ptr::eq(x, t))
    };
    match pos.first().copied().unwrap_or("list") {
        "list" => {
            if json_out {
                println!("{}", serde_json::to_string_pretty(&Value::Array(glossary.terms.iter().map(|t| t.to_json()).collect())).unwrap_or_default());
                return 0;
            }
            if glossary.is_empty() {
                println!("No Term defined. Start one with `syscribe template Term` (or a sheet: `syscribe template Glossary`); `syscribe -m <root> glossary candidates` lists what to define.");
                return 0;
            }
            let w = glossary.terms.iter().map(|t| t.id.len()).max().unwrap_or(0);
            for t in &glossary.terms {
                let mut extra = Vec::new();
                if let Some(a) = &t.acronym {
                    extra.push(format!("({a})"));
                }
                if !t.synonyms.is_empty() {
                    extra.push(format!("also: {}", t.synonyms.join(", ")));
                }
                if !t.avoid.is_empty() {
                    extra.push(format!("avoid: {}", t.avoid.join(", ")));
                }
                if t.status != "approved" {
                    extra.push(format!("[{}]", t.status));
                }
                if let Some(r) = &t.repo {
                    extra.push(format!("[repo {r}]"));
                }
                println!("{}", format!("{:<w$}  {} {}", t.id, t.name, extra.join("  ")).trim_end());
                println!("    {}", req_lint::excerpt(&t.short_definition(), 150));
            }
            println!("{} term{}", glossary.terms.len(), if glossary.terms.len() == 1 { "" } else { "s" });
            0
        }
        "show" => {
            let Some(w) = pos.get(1) else {
                eprintln!("Usage: syscribe -m <root> glossary show <term> [--json]");
                return 1;
            };
            let hits = glossary.lookup(w);
            if hits.is_empty() {
                eprintln!("'{w}' is not a term, synonym, acronym or avoided word of the glossary. `glossary list` shows the terms; `syscribe template Term` starts one.");
                return 1;
            }
            if json_out {
                let v: Vec<Value> = hits.iter().map(|(t, r)| json!({"role": r.as_str(), "term": t.to_json()})).collect();
                println!("{}", serde_json::to_string_pretty(&Value::Array(v)).unwrap_or_default());
                return 0;
            }
            for (t, role) in hits {
                if role == syscribe_model::glossary::Role::Avoid {
                    println!("'{w}' is to be avoided: use '{}' ({})", t.name, t.id);
                }
                println!("{} — {}{}", t.id, t.name, t.acronym.as_ref().map(|a| format!(" ({a})")).unwrap_or_default());
                if !t.synonyms.is_empty() {
                    println!("  synonyms: {}", t.synonyms.join(", "));
                }
                if !t.avoid.is_empty() {
                    println!("  avoid:    {}", t.avoid.join(", "));
                }
                println!("  status:   {}{}", t.status, t.replaced_by.as_ref().map(|r| format!(" (replaced by {r})")).unwrap_or_default());
                println!("  file:     {}", req_lint::rel_file(Some(model_root), &t.file));
                println!("\n{}\n", t.definition);
            }
            0
        }
        "uses" => {
            let Some(w) = pos.get(1) else {
                eprintln!("Usage: syscribe -m <root> glossary uses <term> [--json]");
                return 1;
            };
            let Some(i) = find(w) else {
                eprintln!("'{w}' is not a term of the glossary (`glossary list`).");
                return 1;
            };
            let u = uses(elements, &glossary, i, model_root);
            if json_out {
                println!("{}", serde_json::to_string_pretty(&json!({"term": glossary.terms[i].to_json(), "uses": u})).unwrap_or_default());
                return 0;
            }
            let t = &glossary.terms[i];
            for r in &u {
                println!("{}:{}:{}: {} '{}'", r["file"].as_str().unwrap_or(""), r["line"], r["col"], r["id"].as_str().unwrap_or(""), r["matched"].as_str().unwrap_or(""));
            }
            let reqs: BTreeSet<&str> = u.iter().filter_map(|r| r["id"].as_str()).collect();
            println!("{} ({}) is used {} time{} in {} requirement{}", t.name, t.id, u.len(), if u.len() == 1 { "" } else { "s" }, reqs.len(), if reqs.len() == 1 { "" } else { "s" });
            0
        }
        "candidates" => {
            let c = candidates(elements, vcfg, model_root);
            if json_out {
                println!("{}", serde_json::to_string_pretty(&c).unwrap_or_default());
                return 0;
            }
            for (title, key) in [("Undefined acronyms", "acronyms"), ("Vague words", "vagueWords")] {
                let list = c[key].as_array().cloned().unwrap_or_default();
                println!("{title} ({}):", list.len());
                for r in list.iter() {
                    let ids: Vec<&str> = r["requirements"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                    let shown = if ids.len() > 6 { format!("{} …", ids[..6].join(", ")) } else { ids.join(", ") };
                    println!("  {:<24} {:>4}  {}", r["word"].as_str().unwrap_or(""), r["count"], shown);
                }
            }
            println!("Define each as a Term (`syscribe template Term`, or one `type: Glossary` sheet), or reword the requirement.");
            0
        }
        other => {
            eprintln!("Unknown glossary subcommand '{other}' (expected list, show <term>, uses <term> or candidates)");
            1
        }
    }
}
