//! `sample [--t 1|2|3] [--seed N] [--base <CONF>] [--max-configs N] [--write <dir>] [--id-prefix CONF-<AREA>]
//! [--no-slices] [--json]` — t-wise interaction coverage of the authored Configurations and proposals that close it
//! (GH #620, `ADR-SYS-SAMPLE-001`, `REQ-TRS-SAMPLE-001..006`). Read-only unless `--write` is given; `--write` writes
//! draft Configurations through the guarded-write engine. Exit 0, or 1 on a usage error, a refusal or a proposal
//! that could not be written.

use std::path::{Component, Path, PathBuf};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::sampling::{self, SampleOptions};

fn usage(msg: &str) -> ! {
    crate::cliargs::usage_exit(&format!(
        "{msg}\nUsage: syscribe -m <root> sample [--t 1|2|3] [--seed N] [--base <CONF>] [--max-configs N] [--write <dir>] [--id-prefix CONF-<AREA>] [--no-slices] [--json]"
    ))
}

/// `path` with `.` and `..` resolved without touching the disk.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The model-relative directory `--write <dir>` names (`/`-separated), or `None` when it lies outside the model. A
/// relative `dir` is read from the model root.
fn write_dir(model_root: &Path, dir: &str) -> Option<String> {
    let root = lexical(&std::fs::canonicalize(model_root).unwrap_or_else(|_| syscribe_model::fsio::lenient_abs(model_root)));
    let p = Path::new(dir);
    let abs = if p.is_absolute() { lexical(p) } else { lexical(&root.join(p)) };
    // an existing prefix may be a link: compare canonical forms of the deepest existing ancestor
    let mut existing = abs.clone();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        match (existing.file_name().map(|s| s.to_os_string()), existing.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                existing = parent.to_path_buf();
            }
            _ => break,
        }
    }
    let mut full = std::fs::canonicalize(&existing).unwrap_or(existing);
    for r in rest.into_iter().rev() {
        full.push(r);
    }
    let rel = full.strip_prefix(&root).ok()?;
    Some(rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"))
}

pub fn cmd_sample(model_root: &Path, elements: &[RawElement], vcfg: &ValidateConfig, args: &[String]) -> i32 {
    let mut t = 2usize;
    let mut seed = 0u64;
    let mut base: Option<String> = None;
    let mut max_configs = sampling::DEFAULT_MAX_CONFIGS;
    let mut write: Option<String> = None;
    let mut id_prefix = sampling::DEFAULT_ID_PREFIX.to_string();
    let (mut json, mut slices) = (false, true);
    let mut it = args.iter();
    let value = |it: &mut std::slice::Iter<String>, flag: &str| -> String { it.next().cloned().unwrap_or_else(|| usage(&format!("{flag} expects a value"))) };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--t" => {
                t = match value(&mut it, "--t").parse::<usize>() {
                    Ok(n @ 1..=3) => n,
                    _ => usage("--t expects 1, 2 or 3 (the interaction strength)"),
                }
            }
            "--seed" => seed = value(&mut it, "--seed").parse().unwrap_or_else(|_| usage("--seed expects a whole number from 0 to 18446744073709551615")),
            "--base" => base = Some(value(&mut it, "--base")),
            "--max-configs" => {
                max_configs = match value(&mut it, "--max-configs").parse::<usize>() {
                    Ok(n) if n >= 1 => n,
                    _ => usage("--max-configs expects a whole number of at least 1"),
                }
            }
            "--write" => write = Some(value(&mut it, "--write")),
            "--id-prefix" => id_prefix = value(&mut it, "--id-prefix"),
            "--json" => json = true,
            "--no-slices" => slices = false,
            other => usage(&format!("unexpected argument '{other}'")),
        }
    }
    let dir = match &write {
        Some(d) => match write_dir(model_root, d) {
            Some(rel) => rel,
            None => {
                eprintln!("sample: refused — --write '{d}' is outside the model root {}; nothing was written.", model_root.display());
                return 1;
            }
        },
        None => "Configurations/Sampled".to_string(),
    };
    let command = format!("syscribe sample {}", args.join(" ")).trim_end().to_string();
    let opts = SampleOptions {
        t,
        seed,
        base: base.as_deref(),
        max_configs,
        slices,
        id_prefix: &id_prefix,
        dir: &dir,
        command: &command,
        version: syscribe_model::build_info::VERSION,
    };
    let report = match sampling::sample(elements, model_root, vcfg, &opts) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("sample: refused — {e}");
            return 1;
        }
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&report.to_json()).unwrap_or_default());
    } else {
        print!("{}", report.to_text());
    }
    let mut code = 0;
    if write.is_none() {
        return code;
    }
    if !report.dropped.is_empty() {
        code = 1; // a proposal that would not validate is listed and not written (REQ-TRS-SAMPLE-003 #guarded)
    }
    if report.proposals.is_empty() {
        eprintln!("sample: nothing to write.");
        return code;
    }
    let files: Vec<(String, String)> = report.proposals.iter().map(|p| (p.rel.clone(), p.content.clone())).collect();
    let real = model_root.to_path_buf();
    let apply = |root: &Path| -> Result<(), String> {
        for (rel, content) in &files {
            let path = root.join(rel);
            let on_model = root == real.as_path();
            if let Some(parent) = path.parent() {
                let r = if on_model { syscribe_model::fsio::create_dir_all(parent) } else { std::fs::create_dir_all(parent) };
                r.map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
            }
            let r = if on_model { syscribe_model::fsio::write(&path, content) } else { std::fs::write(&path, content) };
            r.map_err(|e| format!("cannot write {rel}: {e}"))?;
        }
        Ok(())
    };
    // Judge the write on a candidate copy first: any new error refuses it and nothing is written.
    let preview = syscribe_model::mutate::guard::guarded_write(model_root, elements, vcfg, true, true, false, &apply);
    if preview.reason.is_some() || !preview.new_errors.is_empty() {
        eprintln!("sample: refused — {}; nothing was written.", preview.reason.clone().unwrap_or_else(|| "the proposals would introduce new errors".to_string()));
        for e in &preview.new_errors {
            eprintln!("  {} {}: {}", e.0, e.1, e.2);
        }
        return 1;
    }
    if syscribe_model::fsio::is_dry_run() {
        crate::provenance::record_diff(&preview.diff);
        crate::say!("--dry-run: {} Configuration(s) would be written under {}; nothing was written.", files.len(), if dir.is_empty() { "the model root" } else { &dir });
        return code;
    }
    let outcome = syscribe_model::mutate::guard::guarded_write(model_root, elements, vcfg, false, true, false, &apply);
    if !outcome.written {
        eprintln!("sample: refused — {}", outcome.reason.clone().unwrap_or_else(|| "the proposals would introduce new errors".to_string()));
        return 1;
    }
    crate::provenance::record_diff(&outcome.diff);
    for (rel, _) in &files {
        crate::say!("{} {}", syscribe_model::fsio::wrote(), rel);
    }
    if vcfg.transfer.on() {
        eprintln!(
            "notice: [results] transfer is on, and {} complete Configuration(s) were added: global evidence is now judged over more products, so a global pass that was invariant before may no longer transfer (ADR-SYS-EVXFER-002).",
            files.len()
        );
    }
    code
}
