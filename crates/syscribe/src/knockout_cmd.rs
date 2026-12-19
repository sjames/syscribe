//! `knockout` (GH #585, `ADR-SYS-KNOCKOUT-001`): perturb each design value or feature parameter in memory
//! and grade it by which in-process checks notice. Read-only; `--record` writes `.syscribe/knockout.json`.

use std::path::Path;

use syscribe_model::element::RawElement;
use syscribe_model::knockout::{self as ko, Detectors, Grade, Report, Request, Ring, SubjectReport};

const USAGE: &str = "Usage: syscribe -m <root> knockout [<Elem>.<attr> | <Feature>.<param>]... [--under <package>] [--config <C> | --all-configs]\n           [--detectors constraints,budgets,params,scenarios] [--findings] [--rings near|far|all] [--slack]\n           [--min-score <pct>] [--record] [--json]";

struct Args {
    subjects: Vec<String>,
    under: Option<String>,
    config: Option<String>,
    all_configs: bool,
    detectors: Detectors,
    findings: bool,
    rings: Ring,
    slack: bool,
    min_score: Option<f64>,
    record: bool,
    json: bool,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args { subjects: Vec::new(), under: None, config: None, all_configs: false, detectors: Detectors::default(), findings: false, rings: Ring::Knockout, slack: false, min_score: None, record: false, json: false };
    let mut i = 0;
    let value = |i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i).cloned().ok_or_else(|| format!("{flag} expects a value"))
    };
    while i < args.len() {
        match args[i].as_str() {
            "--under" => a.under = Some(value(&mut i, "--under")?),
            "--config" => a.config = Some(value(&mut i, "--config")?),
            "--all-configs" => a.all_configs = true,
            "--detectors" => a.detectors = Detectors::parse(&value(&mut i, "--detectors")?)?,
            "--findings" => a.findings = true,
            "--rings" => a.rings = Ring::parse_outermost(&value(&mut i, "--rings")?)?,
            "--slack" => a.slack = true,
            "--min-score" => {
                let v = value(&mut i, "--min-score")?;
                let p: f64 = v.trim_end_matches('%').parse().map_err(|_| format!("--min-score expects a percentage, got '{v}'"))?;
                if !(0.0..=100.0).contains(&p) {
                    return Err(format!("--min-score must be between 0 and 100, got {p}"));
                }
                a.min_score = Some(p);
            }
            "--record" => a.record = true,
            "--json" => a.json = true,
            s if s.starts_with('-') => return Err(format!("unknown option '{s}'")),
            s => a.subjects.push(s.to_string()),
        }
        i += 1;
    }
    if a.all_configs && a.config.is_some() {
        return Err("--config and --all-configs are mutually exclusive".into());
    }
    a.detectors.findings = a.findings;
    Ok(a)
}

fn dash(s: &str) -> String {
    if s.is_empty() {
        "—".into()
    } else {
        s.to_string()
    }
}

fn detectors_cell(s: &SubjectReport) -> String {
    let mut parts: Vec<String> = s
        .detectors
        .iter()
        .take(3)
        .map(|d| {
            let mut dirs = Vec::new();
            if let Some(u) = &d.up {
                dirs.push(format!("↑{u}"));
            }
            if let Some(x) = &d.down {
                dirs.push(format!("↓{x}"));
            }
            if let Some(o) = &d.other {
                dirs.push(o.clone());
            }
            format!("{} {}{}", d.kind.label(), d.id, if dirs.is_empty() { String::new() } else { format!(" ({})", dirs.join(" ")) })
        })
        .collect();
    if s.detectors.len() > 3 {
        parts.push(format!("+{} more", s.detectors.len() - 3));
    }
    dash(&parts.join("; "))
}

fn side(name: &str, s: &ko::Side) -> Option<String> {
    if s.survived.is_none() && s.killed.is_none() {
        return None;
    }
    let mut t = format!("{name} [{}, {}]", s.survived.as_deref().unwrap_or("—"), s.killed.as_deref().unwrap_or("—"));
    if let Some(f) = &s.flip {
        t.push_str(&format!(" flips at {f}"));
    }
    Some(t)
}

fn bracket_cell(s: &SubjectReport) -> String {
    dash(&[side("down", &s.bracket.down), side("up", &s.bracket.up)].into_iter().flatten().collect::<Vec<_>>().join("; "))
}

fn indicators_cell(s: &SubjectReport) -> String {
    let i = &s.indicators;
    let mut parts = Vec::new();
    if !i.mentions.is_empty() {
        parts.push(format!("mentioned by {}", i.mentions.iter().map(|m| m.element.as_str()).collect::<Vec<_>>().join(", ")));
    }
    if i.exported {
        parts.push(format!("exported as {}", i.exported_vars.join(", ")));
    }
    if !i.copies.is_empty() {
        let shown: Vec<String> = i.copies.iter().take(4).map(|c| format!("{} ({} `{}`)", c.element, c.place, c.literal)).collect();
        let more = if i.copies.len() > 4 { format!(" +{}", i.copies.len() - 4) } else { String::new() };
        parts.push(format!("unwired copies: {}{more}", shown.join(", ")));
    }
    if let Some(r) = &s.reason {
        parts.insert(0, r.clone());
    }
    dash(&parts.join("; "))
}

fn print_report(r: &Report, near_only: bool) {
    let lens = if r.lens == ko::BASE_LENS { "the base model".to_string() } else { format!("Configuration {}", r.lens) };
    println!("# Knockout screen of {lens}");
    println!();
    println!(
        "Score: {:.1}% ({} of {} counted subjects {}){}",
        r.score,
        r.verified,
        r.counted,
        if near_only { "killed" } else { "killed or loose" },
        if near_only { " — [references] knockout_ring = \"near\": loose does not count" } else { "" }
    );
    println!("Counted: values cited as {{{{X.y}}}} and feature parameters; other values are reported, not counted.");
    println!();
    if r.subjects.is_empty() {
        println!("No subject to screen.");
    } else {
        println!("| Subject | Value | Grade | Counted | Noticed by | Bracket [last survived, first killed] | Indicators |");
        println!("|---|---|---|---|---|---|---|");
        for s in &r.subjects {
            let value = match (&s.value, &s.unit) {
                (Some(v), Some(u)) if !v.contains(' ') => format!("{v} {}", u.strip_prefix("SI::").unwrap_or(u)),
                (Some(v), _) => v.clone(),
                _ => "—".into(),
            };
            println!(
                "| {} | {} | {} | {} | {} | {} | {} |",
                s.subject,
                value,
                s.grade.label(),
                if s.counted { "yes" } else { "no" },
                detectors_cell(s),
                bracket_cell(s),
                indicators_cell(s)
            );
        }
    }
    if !r.baseline_failing.is_empty() {
        println!();
        println!("## Scenarios failing before any probe (excluded from the screen)");
        println!();
        for n in &r.baseline_failing {
            println!("- {} / {} [{}]{}", n.test_case, n.scenario, n.status, n.message.as_ref().map(|m| format!(": {m}")).unwrap_or_default());
        }
    }
    if !r.not_run.is_empty() {
        println!();
        println!("## Scenarios not run");
        println!();
        for n in &r.not_run {
            println!("- {} / {}{}", n.test_case, n.scenario, n.message.as_ref().map(|m| format!(": {m}")).unwrap_or_default());
        }
    }
    if !r.unresolved_checks.is_empty() {
        println!();
        println!("Constraint checks unresolved before any probe (they cannot notice anything): {}", r.unresolved_checks.join(", "));
    }
    if let Some(codes) = &r.excluded_codes {
        println!();
        println!("--findings: codes that react to any edit are never counted: {}", codes.join(", "));
    }
    if r.no_value > 0 {
        println!();
        println!("{} attribute(s) with no value were not screened (name one to see it).", r.no_value);
    }
    if r.truncated {
        println!();
        println!("The screen was cut short; the remaining subjects are not-screened.");
    }
}

/// Entry point. `full` is the whole model; returns the exit code.
pub fn cmd_knockout(full: &[RawElement], args: &[String], model_root: &Path) -> i32 {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("knockout: {e}\n{USAGE}");
            return 1;
        }
    };
    let refs_cfg = syscribe_model::req_items::ReferencesConfig::load(model_root);
    let near_only = refs_cfg.knockout_ring_near;
    if a.record {
        // never overwrite a record that cannot be read
        if let Err(e) = ko::load(model_root) {
            eprintln!("knockout: the recorded knockout grades cannot be read, so nothing would be recorded (fix or remove the file): {e}");
            return 1;
        }
    }
    let hook = |view: &[RawElement], tc: &RawElement, m: &syscribe_model::ir::Machine| -> Result<Option<ko::PlantFactoryBox>, String> {
        crate::exec_cmd::plant_factory(view, tc, m, model_root).map_err(|(_, e)| e)
    };
    let mut req = Request::new(model_root);
    req.config = a.config.clone();
    req.subjects = a.subjects.clone();
    req.under = a.under.clone();
    req.detectors = a.detectors;
    req.rings = a.rings;
    req.slack = a.slack;
    req.near_only = near_only;
    req.plants = Some(&hook);
    let (reports, score, all) = if a.all_configs {
        match ko::screen_all_configs(full, &req) {
            Ok(all) => {
                let score = all.score(near_only).0;
                (all.reports.clone(), score, Some(all))
            }
            Err(e) => {
                eprintln!("knockout: {e}");
                return 1;
            }
        }
    } else {
        match ko::screen(full, &req) {
            Ok(r) => {
                let s = r.score;
                (vec![r], s, None)
            }
            Err(e) => {
                eprintln!("knockout: {e}");
                return 1;
            }
        }
    };
    syscribe_model::projection::set_current_config(None);
    if a.json {
        let doc = match &all {
            Some(all) => {
                let overall: serde_json::Map<String, serde_json::Value> =
                    all.overall().into_iter().map(|(k, (g, c))| (k, serde_json::json!({"grade": g, "counted": c}))).collect();
                serde_json::json!({"configurations": reports, "overall": overall, "skipped": all.skipped, "score": score})
            }
            None => serde_json::to_value(&reports[0]).unwrap_or_default(),
        };
        println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
    } else if let Some(all) = &all {
        let overall = all.overall();
        println!("# Knockout screen of every Configuration");
        println!();
        let (s, counted, verified) = all.score(near_only);
        println!("Score over the worst grade of each subject: {s:.1}% ({verified} of {counted} counted subjects {})", if near_only { "killed" } else { "killed or loose" });
        if !all.skipped.is_empty() {
            println!("Skipped (staged Configurations with open features): {}", all.skipped.join(", "));
        }
        println!();
        print!("| Subject |");
        for r in &reports {
            print!(" {} |", r.lens);
        }
        println!(" Overall |");
        print!("|---|");
        for _ in &reports {
            print!("---|");
        }
        println!("---|");
        let mut rows: Vec<(&String, &(Grade, bool))> = overall.iter().collect();
        rows.sort_by(|x, y| ((x.1).0.survivor() as u8 ^ 1, (x.1).0, x.0).cmp(&((y.1).0.survivor() as u8 ^ 1, (y.1).0, y.0)));
        for (subject, (g, counted)) in rows {
            print!("| {subject}{} |", if *counted { "" } else { " (not counted)" });
            for r in &reports {
                let cell = r.subjects.iter().find(|s| &s.subject == subject).map(|s| s.grade.label()).unwrap_or("—");
                print!(" {cell} |");
            }
            println!(" {} |", g.label());
        }
        println!();
        println!("Run `knockout --config <C>` for one Configuration's detectors, brackets and copies.");
    } else {
        print_report(&reports[0], near_only);
    }
    if a.record {
        match ko::record(model_root, full, &reports) {
            Ok((p, n)) => eprintln!("Recorded {n} grade(s) in {}", p.display()),
            Err(e) => {
                eprintln!("knockout: {e}");
                return 1;
            }
        }
    }
    if let Some(min) = a.min_score {
        if score + 1e-9 < min {
            eprintln!("knockout gate: the knockout score {score:.1}% is below the required {min}%");
            return 2;
        }
    }
    0
}
