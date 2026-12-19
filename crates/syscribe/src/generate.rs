//! `syscribe generate <alias> [--config C [--stage S]] [--out DIR] [--check] [--dry-run] [--print-request]`
//! (GH #373, REQ-TRS-PLUGIN-002/003, `ADR-SYS-GEN-001`; GH #592, REQ-TRS-GENVAR-002..008, `ADR-SYS-GEN-002`).
//!
//! With `--config` the request carries the Configuration's resolved `variability` (taken at `--stage`
//! when given), and `[plugins.<alias>.options]` is passed through as `options`. `--print-request`
//! prints the request and runs nothing.
//!
//! Runs the generator plugin `[plugins.<alias>]` (`kind = "generator"`) over the structured model (the
//! element list of `export --resolved`, projected with `--config`), checks its response, writes the files
//! itself through `fsio` (so `--dry-run` and `[agents] protected_paths` apply) and records them in
//! `<out>/.syscribe-generated.json`. `--check` writes nothing and exits 2 when a generated file was edited
//! by hand, a source element changed or vanished since generation, or the generator's fresh output differs
//! from what is on disk; 1 on an error.

use std::path::{Component, Path, PathBuf};

use syscribe_model::config::ValidateConfig;
use syscribe_model::element::RawElement;
use syscribe_model::fsio;
use syscribe_model::plugins::generate::{self as gen, GeneratedFile, Manifest, MANIFEST};
use syscribe_model::plugins::runtime;

const USAGE: &str = "Usage: syscribe -m <model> generate <alias> [--config <C> [--stage <S>]] [--out <dir>] [--check] [--dry-run] [--print-request]";

struct Args<'a> {
    alias: &'a str,
    config: Option<&'a str>,
    stage: Option<&'a str>,
    out: Option<&'a str>,
    check: bool,
    print_request: bool,
}

fn parse(args: &[String]) -> Result<Args<'_>, String> {
    let (mut alias, mut config, mut stage, mut out, mut check, mut print_request, mut dry_run) = (None, None, None, None, false, false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--config" | "--out" | "--stage" => {
                let Some(v) = args.get(i + 1).filter(|v| !v.starts_with("--")) else {
                    return Err(format!("{} expects a value", args[i]));
                };
                match args[i].as_str() {
                    "--config" => config = Some(v.as_str()),
                    "--stage" => stage = Some(v.as_str()),
                    _ => out = Some(v.as_str()),
                }
                i += 2;
            }
            "--print-request" => {
                print_request = true;
                i += 1;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "--dry-run" => {
                dry_run = true; // the global flag: fsio is already in dry-run mode
                i += 1;
            }
            a if a.starts_with('-') => return Err(format!("unknown option '{a}'")),
            a => {
                if alias.is_some() {
                    return Err(format!("unexpected argument '{a}'"));
                }
                alias = Some(a);
                i += 1;
            }
        }
    }
    let alias = alias.ok_or_else(|| "name the generator: the alias of a [plugins.<alias>] entry with kind = \"generator\"".to_string())?;
    if print_request && (check || dry_run || syscribe_model::fsio::is_dry_run()) {
        return Err(format!("--print-request writes nothing and runs nothing; it does not combine with {}", if check { "--check" } else { "--dry-run" }));
    }
    if stage.is_some() && config.is_none() && !check {
        return Err("--stage needs --config: it names the stage the Configuration's contract is taken at".to_string());
    }
    Ok(Args { alias, config, stage, out, check, print_request })
}

/// `p` made absolute against the working directory, `.` and `..` resolved lexically.
fn normalize(p: &Path) -> PathBuf {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Refuse a write through a symbolic link below the output directory: every existing component of
/// `rel` under `out_dir` must be a plain directory (the last a plain file), so a generated path can never
/// lead out of the directory.
fn no_links(out_dir: &Path, rel: &str) -> Result<(), String> {
    let mut p = out_dir.to_path_buf();
    for seg in rel.split('/') {
        p.push(seg);
        match p.symlink_metadata() {
            Ok(m) if m.file_type().is_symlink() => return Err(format!("{} is a symbolic link; a generated file is never written through one", p.display())),
            Ok(_) => {}
            Err(_) => break, // nothing exists from here on
        }
    }
    Ok(())
}

/// Print an `E554` (or other code) error and return exit code 1.
fn fail(code: &str, msg: impl std::fmt::Display) -> i32 {
    eprintln!("{code}: {msg}\nNothing was written.");
    1
}

pub fn cmd_generate(model_root: &Path, elems: &[RawElement], vcfg: &ValidateConfig, args: &[String]) -> i32 {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error: {e}\n{USAGE}");
            return 1;
        }
    };
    let alias = a.alias;
    let Some(entry) = vcfg.plugins.get(alias) else {
        return fail("E554", format!("generate {alias}: there is no [plugins.{alias}] entry in .syscribe.toml"));
    };
    if !entry.is_generator() {
        return fail("E552", format!("[plugins.{alias}] is not a generator (it has {}); add kind = \"generator\" to use it with generate", entry.kind_label()));
    }
    let out_dir = gen::out_dir(model_root, alias, entry, a.out);
    let (abs_out, abs_root) = (normalize(&out_dir), normalize(model_root));
    if abs_root.starts_with(&abs_out) {
        return fail("E554", format!("the output directory {} contains the model; give the generator a directory of its own", out_dir.display()));
    }
    let old = match gen::read_manifest(&out_dir) {
        Ok(m) => m,
        Err(e) => return fail("E554", e),
    };
    // --check verifies the recorded generation: its config (and stage) unless another is asked for
    let config: Option<String> = match (a.config, a.check, &old) {
        (Some(c), _, _) => Some(c.to_string()),
        (None, true, Some(m)) => m.config.clone(),
        _ => None,
    };
    let stage_name: Option<String> = match (a.stage, a.check, &old) {
        (Some(s), _, _) => Some(s.to_string()),
        (None, true, Some(m)) if a.config.is_none() || a.config == m.config.as_deref() => m.stage.clone(),
        _ => None,
    };
    if stage_name.is_some() && config.is_none() {
        eprintln!("Error: --stage needs --config: it names the stage the Configuration's contract is taken at\n{USAGE}");
        return 1;
    }
    let stage = match stage_name.as_deref().map(|s| (s, syscribe_model::binding_time::BindingTime::parse(s))) {
        None => None,
        Some((_, Some(st))) => Some(st),
        Some((s, None)) => {
            eprintln!("Error: unknown stage '{s}'; the vocabulary is: {}\n{USAGE}", syscribe_model::binding_time::active().names_hint());
            return 1;
        }
    };
    let view_owned = match gen::view_for(elems, config.as_deref()) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Error: {e}");
            return 1;
        }
    };
    let view = view_owned.as_deref().unwrap_or(elems);

    // The request: the element objects of `export --resolved`, projected.
    let resolved = crate::export::Resolved { model_root, full: elems, config: config.as_deref() };
    let mut doc = crate::export::resolved_document(view, vcfg, &resolved);
    let elements = match doc.get_mut("elements").map(serde_json::Value::take) {
        Some(serde_json::Value::Array(v)) => v,
        _ => Vec::new(),
    };
    let effective_parameters = doc.get_mut("effectiveParameters").map(serde_json::Value::take);
    // The resolved variability of the Configuration (REQ-TRS-GENVAR-002), from the full model.
    let variability = match config.as_deref() {
        None => None,
        Some(c) => match crate::residual::find_configuration(elems, c) {
            Some(i) => Some(syscribe_model::plugins::generator_api::variability(elems, i, stage)),
            None => {
                eprintln!("Error: Configuration not found: {c}");
                return 1;
            }
        },
    };
    let root_abs = std::fs::canonicalize(model_root).unwrap_or(abs_root.clone());
    let req = gen::GenerateRequest {
        protocol_version: gen::PROTOCOL_VERSION,
        alias: alias.to_string(),
        model_root: root_abs.to_string_lossy().into_owned(),
        out_dir: abs_out.to_string_lossy().into_owned(),
        config: config.clone(),
        export_schema_version: crate::export::SCHEMA_VERSION.to_string(),
        elements,
        effective_parameters,
        variability,
        options: entry.options_json(),
    };
    if a.print_request {
        // Exactly what the plugin would read on stdin (REQ-TRS-GENVAR-008), and nothing else.
        println!("{}", serde_json::to_string(&req).unwrap_or_default());
        return 0;
    }
    // --check: what the manifest alone shows, reported even when the generator then fails
    let recorded = if a.check { recorded_problems(&out_dir, alias, elems, old.as_ref()) } else { Recorded::default() };
    let bail = |code: &str, msg: String| -> i32 {
        for p in &recorded.problems {
            println!("{p}");
        }
        fail(code, msg)
    };
    let raw = match runtime::invoke_raw(entry, &req, model_root) {
        Ok(r) => r,
        Err(e) => return bail("E554", format!("generator '{alias}' failed: {e}")),
    };
    let output = match gen::parse_envelope(alias, &raw) {
        Ok(o) => o,
        Err(e) => return bail("E554", e),
    };
    for d in &output.diagnostics {
        eprintln!("generator '{alias}': {d}");
    }
    let manifest = match gen::build_manifest(alias, config.as_deref(), stage_name.as_deref(), &output.files, view) {
        Ok(m) => m,
        Err(e) => return bail("E554", e),
    };
    let regenerate = {
        let mut c = format!("syscribe -m {} generate {alias}", model_root.display());
        if let Some(cfg) = &config {
            c.push_str(&format!(" --config {cfg}"));
        }
        if let Some(st) = &stage_name {
            c.push_str(&format!(" --stage {st}"));
        }
        if let Some(o) = a.out {
            c.push_str(&format!(" --out {o}"));
        }
        c
    };
    if a.check {
        return check(&out_dir, recorded, old.as_ref(), &output.files, &manifest, &regenerate);
    }
    write(&out_dir, old.as_ref(), &output.files, &manifest)
}

/// What `--check` finds from the manifest alone, before the generator runs.
#[derive(Default)]
struct Recorded {
    problems: Vec<String>,
    /// Files already reported as edited or missing: not reported again as differing.
    reported: Vec<String>,
}

fn recorded_problems(out_dir: &Path, alias: &str, elems: &[RawElement], old: Option<&Manifest>) -> Recorded {
    let mut r = Recorded::default();
    let shown = |rel: &str| out_dir.join(rel).display().to_string();
    let Some(m) = old else {
        r.problems.push(format!("missing: {} — {alias} was never generated here", out_dir.join(MANIFEST).display()));
        return r;
    };
    // the recorded drift is read against the model as the recorded generation saw it
    match gen::view_for(elems, m.config.as_deref()) {
        Ok(v) => {
            for d in gen::recorded_drift(out_dir, m, v.as_deref().unwrap_or(elems)) {
                if matches!(d, gen::Drift::Edited { .. } | gen::Drift::Missing { .. }) {
                    r.reported.push(d.path().to_string());
                }
                r.problems.push(d.describe(&shown(d.path())));
            }
        }
        Err(e) => r.problems.push(format!("config: the recorded config {}: {e}", m.config.as_deref().unwrap_or(""))),
    }
    r
}

/// `--check`: every problem on its own line, exit 2 when there is one.
fn check(out_dir: &Path, recorded: Recorded, old: Option<&Manifest>, fresh: &[GeneratedFile], manifest: &Manifest, regenerate: &str) -> i32 {
    let Recorded { mut problems, reported } = recorded;
    let shown = |rel: &str| out_dir.join(rel).display().to_string();
    if let Some(m) = old {
        if m.stage != manifest.stage && m.config == manifest.config {
            problems.push(format!(
                "config: the files were generated at stage {} and are checked at stage {}",
                m.stage.as_deref().unwrap_or("of the Configuration"),
                manifest.stage.as_deref().unwrap_or("of the Configuration")
            ));
        }
        if m.config != manifest.config {
            problems.push(format!(
                "config: the files were generated for {} and are checked for {}",
                m.config.as_deref().unwrap_or("the whole model"),
                manifest.config.as_deref().unwrap_or("the whole model")
            ));
        }
        for f in m.files.iter().filter(|f| !fresh.iter().any(|n| n.path == f.path)) {
            if gen::check_rel_path(&f.path).is_ok() && out_dir.join(&f.path).exists() {
                problems.push(format!("left over: {} — the generator no longer produces it", shown(&f.path)));
            }
        }
    }
    for f in fresh {
        let path = out_dir.join(&f.path);
        if reported.contains(&f.path) {
            continue;
        }
        match std::fs::read(&path) {
            Ok(bytes) if bytes == f.content.as_bytes() => {}
            Err(_) => problems.push(format!("missing: {} — the generator now produces it", path.display())),
            Ok(_) => problems.push(format!("differs: {} — the generator's output for the current model is different", path.display())),
        }
    }
    if problems.is_empty() {
        eprintln!("{} generated file(s) up to date under {}", fresh.len(), out_dir.display());
        return 0;
    }
    for p in &problems {
        println!("{p}");
    }
    println!("{} problem(s) under {}; regenerate with `{regenerate}`", problems.len(), out_dir.display());
    2
}

/// Write the files, remove what the previous run recorded and this one no longer produces, write the
/// manifest. Every path is checked before anything is written.
fn write(out_dir: &Path, old: Option<&Manifest>, fresh: &[GeneratedFile], manifest: &Manifest) -> i32 {
    for f in fresh {
        let path = out_dir.join(&f.path);
        if let Err(e) = no_links(out_dir, &f.path).and_then(|_| fsio::check(&path).map_err(|e| e.to_string())) {
            return fail("E554", format!("refusing to write {}: {e}", path.display()));
        }
    }
    if let Err(e) = fsio::check(out_dir.join(MANIFEST)) {
        return fail("E554", format!("refusing to write {}: {e}", out_dir.join(MANIFEST).display()));
    }
    let mut written = 0;
    for f in fresh {
        let path = out_dir.join(&f.path);
        let current = std::fs::read(&path).ok();
        if current.as_deref() == Some(f.content.as_bytes()) {
            continue; // unchanged: keep its timestamp
        }
        // a file edited since it was generated loses the edit: say so
        if let (Some(bytes), Some(rec)) = (&current, old.and_then(|m| m.files.iter().find(|r| r.path == f.path))) {
            if gen::content_hash(bytes) != rec.content_hash {
                eprintln!("note: {} had been edited by hand; the edit is replaced", path.display());
            }
        }
        if let Some(parent) = path.parent() {
            if let Err(e) = fsio::create_dir_all(parent) {
                eprintln!("error: cannot create {}: {e}", parent.display());
                return 1;
            }
        }
        if let Err(e) = fsio::write(&path, &f.content) {
            eprintln!("error: cannot write {}: {e}", path.display());
            return 1;
        }
        written += 1;
    }
    // only a plain file the previous run recorded is ever removed
    if let Some(m) = old {
        for r in m.files.iter().filter(|r| !fresh.iter().any(|f| f.path == r.path)) {
            if gen::check_rel_path(&r.path).is_err() || no_links(out_dir, &r.path).is_err() {
                continue;
            }
            let p = out_dir.join(&r.path);
            if p.symlink_metadata().is_ok_and(|m| m.file_type().is_file()) {
                if let Err(e) = fsio::remove_file(&p) {
                    eprintln!("error: cannot remove {}: {e}", p.display());
                    return 1;
                }
                eprintln!("{} {}", fsio::verb("removed", "would remove"), p.display());
            }
        }
    }
    let text = gen::manifest_text(manifest);
    let mpath = out_dir.join(MANIFEST);
    if std::fs::read_to_string(&mpath).ok().as_deref() != Some(text.as_str()) {
        if let Err(e) = fsio::create_dir_all(out_dir).and_then(|_| fsio::write(&mpath, &text)) {
            eprintln!("error: cannot write {}: {e}", mpath.display());
            return 1;
        }
    }
    eprintln!(
        "{} {written} of {} generated file(s) under {} ({} unchanged)",
        fsio::verb("wrote", "would write"),
        fresh.len(),
        out_dir.display(),
        fresh.len() - written
    );
    0
}
