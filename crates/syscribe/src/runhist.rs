//! `results runs` / `results diff` — retained run history (GH #258, REQ-TRS-RUNHIST-001).

use serde_json::json;
use std::path::Path;
use syscribe_model::results::{RunDiff, RunHistory, TestChange, Verdict};

static AS_OF: std::sync::OnceLock<syscribe_model::results::ResultsData> = std::sync::OnceLock::new();

/// Activate `--results-as-of <run>`: every later [`load_results`] returns that retained run.
pub fn set_as_of(model_root: &Path, run: &str) -> Result<(), String> {
    let history = RunHistory::load(model_root)?;
    let Some(rec) = history.get(run) else {
        let have: Vec<&str> = history.runs.iter().map(|r| r.run.as_str()).collect();
        return Err(format!(
            "--results-as-of: run '{run}' is not retained ({}). Retain a run with `ingest-results --run <id>`.",
            if have.is_empty() { "no runs retained".to_string() } else { format!("retained: {}", have.join(", ")) }
        ));
    };
    let _ = AS_OF.set(rec.to_results());
    Ok(())
}

static LENS_CONFIG: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Judge every later [`load_results`] as Configuration `config` (its id) sees the evidence: the
/// global results overlaid with that configuration's own (GH #258, REQ-TRS-CFGRES-001).
pub fn set_lens_config(config: &str) {
    let _ = LENS_CONFIG.set(config.to_string());
}

/// The id a Configuration is stored under (`ingest-results --config`): its stable id, else its
/// qualified name. `None` when `config` names no Configuration of the model.
pub fn config_key(elems: &[syscribe_model::element::RawElement], config: &str) -> Option<String> {
    elems
        .iter()
        .find(|e| {
            matches!(e.frontmatter.element_type, Some(syscribe_model::element::ElementType::Configuration))
                && (e.frontmatter.id.as_deref() == Some(config) || e.qualified_name == config)
        })
        .map(|e| e.frontmatter.id.clone().unwrap_or_else(|| e.qualified_name.clone()))
}

/// Overlay the active `--config` lens, if any, on `data`.
pub fn lensed(data: syscribe_model::results::ResultsData) -> syscribe_model::results::ResultsData {
    match LENS_CONFIG.get() {
        Some(c) => data.for_config(c),
        None => data,
    }
}

/// The run `--results-as-of` selected, if any.
pub fn as_of() -> Option<&'static syscribe_model::results::ResultsData> {
    AS_OF.get()
}

/// The lensed view with evidence transfer applied (ADR-SYS-EVXFER-001), computed once by [`install_lens`].
static LENS_VIEW: std::sync::OnceLock<Option<syscribe_model::results::ResultsData>> = std::sync::OnceLock::new();

/// Judge every later [`load_results`] as Configuration `config` sees the evidence, with evidence transfer applied when
/// `[results] transfer` is on: the global results overlaid with `config`'s own and, for keys it has no record of, the
/// slice-identical records of other Configurations (ADR-SYS-EVXFER-001). Returns the view.
pub fn install_lens(
    config: &str,
    data: Option<syscribe_model::results::ResultsData>,
    elems: &[syscribe_model::element::RawElement],
    settings: &syscribe_model::evidence_transfer::TransferSettings,
) -> Option<syscribe_model::results::ResultsData> {
    set_lens_config(config);
    let view = data.map(|d| syscribe_model::evidence_transfer::Transfer::new(elems, settings).effective_for_config(&d, config));
    let _ = LENS_VIEW.set(view.clone());
    view
}

/// The Configuration the `--config` lens judges, if one is set.
pub fn lens_config() -> Option<&'static str> {
    LENS_CONFIG.get().map(String::as_str)
}

/// The results the evidence-reading commands use: the selected retained run, else the sidecar.
pub fn load_results(model_root: &Path) -> Option<syscribe_model::results::ResultsData> {
    if let Some(v) = LENS_VIEW.get() {
        return v.clone();
    }
    as_of().cloned().or_else(|| syscribe_model::results::ResultsData::load_sidecar(model_root)).map(lensed)
}

const USAGE: &str = "Usage: syscribe --model <root> results runs [--json] | results failures [--json] | results transfer --config <C> [--test <TC>] [--json] | results attach --config <C> [--test <TC>]... [--dry-run] [--skip-refused] [--json] | results diff <runA> <runB> [--json] [--fail-on-regression] | results campaigns [--json] | results campaigns diff <subject[@config]> [<runA> <runB>] [--json]";

fn v(x: Option<Verdict>) -> &'static str {
    match x {
        Some(Verdict::Pass) => "pass",
        Some(Verdict::Fail) => "fail",
        Some(Verdict::Ignored) => "ignored",
        Some(Verdict::Flaky) => "flaky",
        Some(Verdict::Blocked) => "blocked",
        Some(Verdict::NotRun) => "not-run",
        Some(Verdict::Inconclusive) => "inconclusive",
        Some(Verdict::Waived) => "waived",
        None => "absent",
    }
}

fn section(title: &str, items: &[TestChange], out: &mut String) {
    out.push_str(&format!("{title} ({})\n", items.len()));
    for c in items {
        out.push_str(&format!("  {}  {} -> {}\n", c.test, v(c.from), v(c.to)));
    }
}

fn render(d: &RunDiff) -> String {
    let mut s = String::new();
    section("Regressions", &d.regressions, &mut s);
    section("Fixed", &d.fixed, &mut s);
    section("Still failing", &d.still_failing, &mut s);
    section("Other changes", &d.other_changes, &mut s);
    s
}

fn change_json(c: &TestChange) -> serde_json::Value {
    json!({"test": c.test, "from": v(c.from), "to": v(c.to)})
}

/// `results failures`: the non-passing functions of the latest ingest with retained message/time.
fn failures(model_root: &Path, elems: &[syscribe_model::element::RawElement], json_out: bool) -> i32 {
    let Some(data) = load_results(model_root) else {
        eprintln!("results failures: no results sidecar (run `ingest-results` first).");
        return 1;
    };
    // The global sections, then every configuration's own (named `<function> @ <config>`); under a
    // `--config` lens the loaded data is already that configuration's effective view.
    let mut layers: Vec<(Option<&str>, &syscribe_model::results::ResultsData)> = vec![(None, &data)];
    layers.extend(data.by_config.iter().map(|(c, d)| (Some(c.as_str()), d)));
    let mut rows: Vec<(String, Verdict, Option<&syscribe_model::results::TestDetail>)> = Vec::new();
    for (cfg, layer) in layers {
        for (k, vd) in layer.by_leaf.iter().filter(|(k, v)| !k.contains("::") && **v != Verdict::Pass) {
            let name = match cfg {
                Some(c) => format!("{k} @ {c}"),
                None => k.clone(),
            };
            rows.push((name, *vd, layer.details.get(k)));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    // Recorded results that are not a pass, one per (test, scenario, environment) (REQ-TRS-RESENV-001).
    let mut recs: Vec<(String, Verdict, Option<String>)> = Vec::new();
    let name_of = |r: &syscribe_model::result_records::ResultRecord| {
        let env = r.provenance.as_ref().and_then(|p| p.environment.as_deref());
        format!("{}{}{}", r.test_case, r.scenario.as_deref().map(|s| format!(" / {s}")).unwrap_or_default(), env.map(|e| format!(" @ {e}")).unwrap_or_default())
    };
    let env_of = |r: &syscribe_model::result_records::ResultRecord| r.provenance.as_ref().and_then(|p| p.environment.clone());
    for layer in std::iter::once(&data).chain(data.by_config.values()) {
        for r in layer.records.iter().filter(|r| r.verdict != Verdict::Pass) {
            // A failure another Configuration transferred to the lensed one says so (ADR-SYS-EVXFER-001).
            let name = match (lens_config(), r.transferred_from.is_empty()) {
                (Some(c), false) => format!("{} @ {c} (transferred from {})", name_of(r), r.transferred_from.join(", ")),
                _ => name_of(r),
            };
            recs.push((name, r.verdict, env_of(r)));
        }
    }
    // Without a lens, the failures each Configuration receives from others when transfer is on: a transferred failure
    // counts for the target in every mode.
    let settings = syscribe_model::evidence_transfer::active();
    if lens_config().is_none() && settings.on() && !data.by_config.is_empty() {
        let xfer = syscribe_model::evidence_transfer::Transfer::new(elems, &settings);
        let configs: Vec<String> = elems
            .iter()
            .filter(|e| e.frontmatter.element_type == Some(syscribe_model::element::ElementType::Configuration))
            .map(syscribe_model::result_join::canonical)
            .collect();
        for c in configs {
            let a = xfer.analyse(&data, &c);
            let mut by_key: std::collections::BTreeMap<String, (Verdict, std::collections::BTreeSet<String>, Option<String>)> = Default::default();
            for cand in a.candidates.iter().filter(|x| x.counts() && x.record.verdict != Verdict::Pass) {
                let e = by_key.entry(name_of(&cand.record)).or_insert((cand.record.verdict, Default::default(), env_of(&cand.record)));
                e.0 = syscribe_model::result_records::worst(e.0, cand.record.verdict);
                e.1.insert(cand.source.clone());
            }
            for (n, (v, from, env)) in by_key {
                recs.push((format!("{n} @ {c} (transferred from {})", from.into_iter().collect::<Vec<_>>().join(", ")), v, env));
            }
        }
    }
    recs.sort_by(|a, b| a.0.cmp(&b.0));
    recs.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    // Global passes withheld from a Configuration because the TestCase's slice varies (ADR-SYS-EVXFER-002): under a lens
    // the lensed view says so, without one every Configuration is asked.
    let mut held: std::collections::BTreeSet<(String, String, String)> = Default::default();
    match lens_config() {
        Some(c) => {
            for (tc, w) in &data.withheld {
                held.insert((tc.clone(), c.to_string(), w.reason.clone()));
            }
        }
        None if settings.on() && data.has_global() => {
            let xfer = syscribe_model::evidence_transfer::Transfer::new(elems, &settings);
            for (tc, (cfgs, why)) in xfer.withheld_everywhere(&data) {
                for c in cfgs {
                    held.insert((tc.clone(), c, why.clone()));
                }
            }
        }
        None => {}
    }
    if json_out {
        let list: Vec<_> = rows
            .iter()
            .map(|(k, vd, d)| json!({"function": k, "verdict": v(Some(*vd)), "message": d.and_then(|d| d.message.clone()), "time": d.and_then(|d| d.time)}))
            .collect();
        let unmatched: Vec<_> = data
            .unmatched
            .iter()
            .map(|r| json!({"testCase": r.test_case, "scenario": r.scenario, "verdict": v(Some(r.verdict))}))
            .collect();
        let records: Vec<_> = recs.iter().map(|(n, vd, env)| json!({"record": n, "verdict": v(Some(*vd)), "environment": env})).collect();
        let withheld: Vec<_> = held.iter().map(|(tc, c, why)| json!({"testCase": tc, "configuration": c, "reason": why})).collect();
        let mut doc = json!({ "failures": list, "records": records, "unmatched": unmatched });
        if !withheld.is_empty() {
            doc["withheld"] = json!(withheld);
        }
        println!("{}", serde_json::to_string_pretty(&doc).unwrap_or_default());
    } else if rows.is_empty() && recs.is_empty() {
        println!("No failing, skipped or flaky functions.");
    } else {
        for (k, vd, d) in &rows {
            let time = d.and_then(|d| d.time).map(|t| format!("  {t}s")).unwrap_or_default();
            // One line per function: fold any line breaks of a multi-line assertion message.
            let msg = d
                .and_then(|d| d.message.as_deref())
                .map(|m| format!("  — {}", syscribe_model::results::one_line(m)))
                .unwrap_or_default();
            println!("{k}  {}{time}{msg}", v(Some(*vd)));
        }
    }
    if !json_out && !recs.is_empty() {
        println!("Recorded results that are not a pass ({}):", recs.len());
        for (n, vd, _) in &recs {
            println!("  {n}  {}", v(Some(*vd)));
        }
    }
    if !json_out && !held.is_empty() {
        println!("Global passes withheld ({}), the TestCase's verification slice varies between products:", held.len());
        for (tc, c, why) in &held {
            println!("  {tc} @ {c}  global pass withheld: {why}");
        }
    }
    // Records that named no TestCase of the model (REQ-TRS-RESJOIN-001): evidence for nothing, so they are listed.
    if !json_out && !data.unmatched.is_empty() {
        println!("Unmatched records ({}), they name no TestCase of this model:", data.unmatched.len());
        for r in &data.unmatched {
            println!("  {}{}  {}", r.test_case, r.scenario.as_deref().map(|s| format!(" / {s}")).unwrap_or_default(), v(Some(r.verdict)));
        }
    }
    0
}

/// Entry point for `results …`. Returns the process exit code.
pub fn cmd_results(model_root: &Path, elems: &[syscribe_model::element::RawElement], args: &[String]) -> i32 {
    if args.first().map(String::as_str) == Some("transfer") {
        return transfer(model_root, elems, &args[1..]);
    }
    if args.first().map(String::as_str) == Some("attach") {
        return attach(model_root, elems, &args[1..]);
    }
    let json_out = args.iter().any(|a| a == "--json");
    let gate = args.iter().any(|a| a == "--fail-on-regression");
    if let Some(bad) = args.iter().skip(1).find(|a| a.starts_with("--") && !["--json", "--fail-on-regression", "--config"].contains(&a.as_str())) {
        eprintln!("results: unknown option '{bad}'\n{USAGE}");
        return 1;
    }
    // `--config <id>` (only `results failures` honours it, as the evidence lens set in main) takes a value.
    let mut skip_next = false;
    let pos: Vec<&str> = args
        .iter()
        .map(|s| s.as_str())
        .filter(|a| {
            if skip_next {
                skip_next = false;
                return false;
            }
            if *a == "--config" {
                skip_next = true;
                return false;
            }
            !a.starts_with("--")
        })
        .collect();
    if pos.as_slice() == ["failures"] {
        return failures(model_root, elems, json_out);
    }
    if pos.first() == Some(&"campaigns") {
        return campaigns(model_root, &pos[1..], json_out);
    }
    let history = match RunHistory::load(model_root) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    match pos.as_slice() {
        ["runs"] => {
            if json_out {
                let runs: Vec<_> = history
                    .runs
                    .iter()
                    .map(|r| {
                        json!({
                            "run": r.run,
                            "ingestedAtUnix": r.ingested_at_unix,
                            "functions": r.by_leaf.len(),
                            "scenarios": r.by_scenario.len(),
                            "configurations": r.by_config.iter().map(|(c, sec)| (c.clone(), json!({"functions": sec.by_leaf.len(), "scenarios": sec.by_scenario.len()}))).collect::<serde_json::Map<_, _>>(),
                            "records": r.record_count,
                            "recordsDropped": r.records_dropped,
                            "sources": r.sources,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&json!({ "runs": runs })).unwrap_or_default());
            } else if history.runs.is_empty() {
                println!("No runs retained (ingest with --run <id>).");
            } else {
                for r in &history.runs {
                    let cfgs = if r.by_config.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "; {}",
                            r.by_config.iter().map(|(c, s)| format!("{c}: {} function(s), {} scenario(s)", s.by_leaf.len(), s.by_scenario.len())).collect::<Vec<_>>().join("; ")
                        )
                    };
                    // What the run's records file holds: a count, or that the cap dropped it (`[results] keep_run_records`).
                    let records = if r.record_count > 0 { format!("; {} record(s)", r.record_count) } else if r.records_dropped { "; records dropped".to_string() } else { String::new() };
                    println!("{}  at {}  {} function(s), {} scenario(s){cfgs}{records}", r.run, r.ingested_at_unix, r.by_leaf.len(), r.by_scenario.len());
                }
            }
            0
        }
        ["diff", a, b] => {
            let (Some(ra), Some(rb)) = (history.get(a), history.get(b)) else {
                let missing = if history.get(a).is_none() { a } else { b };
                eprintln!("results diff: run '{missing}' is not retained (see `results runs`).");
                return 1;
            };
            let d = ra.diff(rb);
            if json_out {
                let list = |x: &[TestChange]| x.iter().map(change_json).collect::<Vec<_>>();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "from": a, "to": b,
                        "regressions": list(&d.regressions),
                        "fixed": list(&d.fixed),
                        "stillFailing": list(&d.still_failing),
                        "otherChanges": list(&d.other_changes),
                    }))
                    .unwrap_or_default()
                );
            } else {
                print!("{}", render(&d));
            }
            if gate && (!d.regressions.is_empty() || !d.vanished_failures().is_empty()) {
                1
            } else {
                0
            }
        }
        _ => {
            eprintln!("{USAGE}");
            1
        }
    }
}

/// `results campaigns` / `results campaigns diff`: the fault-injection campaigns `inject --record` kept (GH #341).
fn campaigns(model_root: &Path, pos: &[&str], json_out: bool) -> i32 {
    use syscribe_model::residual_risk::{self, CampaignRecord};
    let all = match residual_risk::load(model_root) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: the recorded campaigns cannot be read: {e}");
            return 1;
        }
    };
    let label = |r: &CampaignRecord| r.run.clone().unwrap_or_else(|| "(unnamed)".into());
    match pos {
        [] => {
            if json_out {
                let v: serde_json::Map<String, serde_json::Value> = all
                    .iter()
                    .map(|(k, l)| {
                        (k.clone(), l.iter().map(|r| json!({"run": r.run, "compositeHash": r.composite_hash, "sets": r.sets.len(), "survived": r.count("survived"), "degraded": r.sets.iter().filter(|s| s.verdict() == "survived (degraded)").count(), "defeated": r.count("defeated"), "errors": r.count("error"), "engine": r.engine, "recordedAtUnix": r.recorded_at_unix})).collect())
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&json!({ "campaigns": v })).unwrap_or_default());
            } else if all.is_empty() {
                println!("No campaigns recorded (run `syscribe inject <subject> --record`).");
            } else {
                for (k, l) in &all {
                    println!("{k}");
                    for r in l {
                        let degraded = r.sets.iter().filter(|s| s.verdict() == "survived (degraded)").count();
                        let degraded = if degraded > 0 { format!(" ({degraded} only degraded)") } else { String::new() };
                        println!("  {:<14} at {}  hash {}  {} set(s): {} survived{degraded}, {} defeated, {} could not be run", label(r), r.recorded_at_unix, &r.composite_hash[..12.min(r.composite_hash.len())], r.sets.len(), r.count("survived"), r.count("defeated"), r.count("error"));
                    }
                }
            }
            0
        }
        ["diff", key, rest @ ..] => {
            let Some(list) = all.get(*key) else {
                eprintln!("results campaigns diff: no campaign '{key}' is recorded (see `results campaigns`).");
                return 1;
            };
            let find = |run: &str| list.iter().find(|r| r.run.as_deref() == Some(run) || (run == "(unnamed)" && r.run.is_none()));
            let (a, b) = match rest {
                [] if list.len() >= 2 => (&list[1], &list[0]),
                [] => {
                    eprintln!("results campaigns diff: '{key}' has only one record; name two runs or record another");
                    return 1;
                }
                [x, y] => match (find(x), find(y)) {
                    (Some(a), Some(b)) => (a, b),
                    (a, _) => {
                        eprintln!("results campaigns diff: run '{}' of '{key}' is not retained", if a.is_none() { x } else { y });
                        return 1;
                    }
                },
                _ => {
                    eprintln!("{USAGE}");
                    return 1;
                }
            };
            let d = residual_risk::diff(a, b);
            if json_out {
                println!("{}", serde_json::to_string_pretty(&json!({"from": label(a), "to": label(b), "diff": d})).unwrap_or_default());
            } else {
                println!("{key}: {} → {}", label(a), label(b));
                if d.composite_changed {
                    println!("  the composite changed ({} → {})", &a.composite_hash[..12.min(a.composite_hash.len())], &b.composite_hash[..12.min(b.composite_hash.len())]);
                }
                if d.invariants_changed {
                    println!("  the invariants changed");
                }
                for (s, x, y) in &d.changed {
                    println!("  {s}: {x} → {y}");
                }
                for (s, y) in &d.added {
                    println!("  {s}: new, {y}");
                }
                for (s, x) in &d.removed {
                    println!("  {s}: no longer run (was {x})");
                }
                if d.changed.is_empty() && d.added.is_empty() && d.removed.is_empty() {
                    println!("  no verdict changed");
                }
            }
            0
        }
        _ => {
            eprintln!("{USAGE}");
            1
        }
    }
}

const TRANSFER_USAGE: &str = "Usage: syscribe -m <root> results transfer --config <C> [--test <TC>] [--json]";

/// `results transfer --config <C>` (ADR-SYS-EVXFER-001): every record of another Configuration, judged for `C`:
/// `transferred` (with whether it earns credit) or `refused: <reason>`. Read-only; computed from the sidecar and the
/// model as they are now.
fn transfer(model_root: &Path, elems: &[syscribe_model::element::RawElement], args: &[String]) -> i32 {
    let (mut config, mut test, mut json_out) = (None, None, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json_out = true,
            "--config" | "--test" if i + 1 < args.len() => {
                let v = args[i + 1].clone();
                if args[i] == "--config" {
                    config = Some(v);
                } else {
                    test = Some(v);
                }
                i += 1;
            }
            other => {
                eprintln!("results transfer: unexpected argument '{other}'\n{TRANSFER_USAGE}");
                return 1;
            }
        }
        i += 1;
    }
    let Some(c) = config else {
        eprintln!("results transfer: --config <C> names the Configuration to explain\n{TRANSFER_USAGE}");
        return 1;
    };
    let Some(key) = config_key(elems, &c) else {
        eprintln!("results transfer: --config '{c}' is not a Configuration of this model");
        return 1;
    };
    let tc = match test {
        None => None,
        Some(t) => match syscribe_model::result_join::testcase_lookup(elems)(&t) {
            Some(e) => Some(syscribe_model::result_join::canonical(e)),
            None => {
                eprintln!("results transfer: --test '{t}' is not a TestCase of this model");
                return 1;
            }
        },
    };
    let Some(data) = as_of().cloned().or_else(|| syscribe_model::results::ResultsData::load_sidecar(model_root)) else {
        eprintln!("results transfer: no results sidecar (run `ingest-results --config <C>` first).");
        return 1;
    };
    let settings = syscribe_model::evidence_transfer::active();
    let a = syscribe_model::evidence_transfer::Transfer::new(elems, &settings).analyse(&data, &key);
    if json_out {
        println!("{}", serde_json::to_string_pretty(&syscribe_model::evidence_transfer::to_json(&a, &settings, tc.as_deref())).unwrap_or_default());
    } else {
        print!("{}", syscribe_model::evidence_transfer::to_text(&a, &settings, tc.as_deref()));
    }
    0
}

const ATTACH_USAGE: &str = "Usage: syscribe -m <root> results attach --config <C> [--test <TC>]... [--dry-run] [--skip-refused] [--json]";

/// `results attach` (ADR-SYS-EVXFER-002 rule 8, REQ-TRS-EVXFER-011): move global evidence into one Configuration's
/// section, stamping its slice, through the guarded write layer. Refusals block the write unless `--skip-refused`.
fn attach(model_root: &Path, elems: &[syscribe_model::element::RawElement], args: &[String]) -> i32 {
    let (mut config, mut tests, mut json_out, mut dry, mut skip) = (None, Vec::new(), false, false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json_out = true,
            "--dry-run" => dry = true,
            "--skip-refused" => skip = true,
            "--config" | "--test" if i + 1 < args.len() => {
                if args[i] == "--config" {
                    config = Some(args[i + 1].clone());
                } else {
                    tests.push(args[i + 1].clone());
                }
                i += 1;
            }
            other => {
                eprintln!("results attach: unexpected argument '{other}'\n{ATTACH_USAGE}");
                return 1;
            }
        }
        i += 1;
    }
    let Some(c) = config else {
        eprintln!("results attach: --config <C> names the Configuration the global evidence moves to\n{ATTACH_USAGE}");
        return 1;
    };
    let Some(key) = config_key(elems, &c) else {
        eprintln!("results attach: --config '{c}' is not a Configuration of this model; nothing was written.");
        return 1;
    };
    let mut wanted = std::collections::BTreeSet::new();
    for t in &tests {
        match syscribe_model::result_join::testcase_lookup(elems)(t) {
            Some(e) => {
                wanted.insert(syscribe_model::result_join::canonical(e));
            }
            None => {
                eprintln!("results attach: --test '{t}' is not a TestCase of this model; nothing was written.");
                return 1;
            }
        }
    }
    let Some(data) = syscribe_model::results::ResultsData::load_sidecar(model_root) else {
        eprintln!("results attach: no results sidecar; nothing to move.");
        return 1;
    };
    let plan = syscribe_model::evidence_transfer::attach(&data, elems, &key, (!tests.is_empty()).then_some(&wanted), skip);
    let blocked = !plan.refused.is_empty() && !skip;
    if json_out {
        println!("{}", serde_json::to_string_pretty(&plan.to_json(dry || blocked)).unwrap_or_default());
    } else {
        let verb = if dry || blocked { "Would move" } else { "Moved" };
        println!("{verb} {} item(s) of global evidence into {key}:", plan.moved.len());
        for m in &plan.moved {
            println!("  {} {}  ({})", m.kind, m.key, m.test_case);
        }
        if !plan.refused.is_empty() {
            println!("Refused ({}):", plan.refused.len());
            for (m, why) in &plan.refused {
                println!("  {} {}  ({}): {why}", m.kind, m.key, m.test_case);
            }
        }
        if plan.moved.is_empty() && plan.refused.is_empty() {
            println!("No global evidence of {} to move.", if tests.is_empty() { "any TestCase".to_string() } else { tests.join(", ") });
        }
    }
    if blocked {
        eprintln!("results attach: {} item(s) refused; nothing was written. Fix them, re-ingest the report with --config {key}, or pass --skip-refused to move the rest.", plan.refused.len());
        return 1;
    }
    if dry || plan.moved.is_empty() {
        return 0;
    }
    match plan.data.write_sidecar(model_root) {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("Cannot write results sidecar: {e}");
            1
        }
    }
}
