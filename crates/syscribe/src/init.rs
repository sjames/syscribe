//! `syscribe init` (GH #576, REQ-TRS-INIT-001): start a new model in one command.
//!
//! Writes `<dir>/model/_index.md` (the root package) and `<dir>/model/.syscribe.toml` (the root marker that
//! model-root discovery looks for), optionally an `[agents]` policy and the agent-guide region of a file, then
//! prints the next steps. It needs no model, never overwrites, and writes only through `fsio`, so the global
//! `--dry-run` lists the files and writes nothing.

use std::path::{Path, PathBuf};
use syscribe_model::fsio;

const USAGE: &str = "Usage: syscribe init [<dir>] [--name <name>] [--agent-policy] [--sysml] [--sysml-package <Package>] [--agent-guide <file>] [--harness claude-code|agents-md|cursor]... [--dry-run]";

/// The `.syscribe.toml` every new model gets: valid TOML with no tables, only pointers to the useful ones.
const CONFIG: &str = "\
# Syscribe settings for this model. This file marks the model root: a `syscribe`
# command run in this directory or below it finds the model without -m.
#
# Every table is optional. The ones most projects add first:
#   [agents]            what an automated editor may do alone     syscribe help policy
#   [ids.prefixes]      extra id prefixes per element type        syscribe help template
#   [profiles.<name>]   named severity profiles for validate      syscribe help validate
#   [traceCode]         code that no design element names         syscribe help trace-code
#   [linkTypes.<name>]  project-specific link types               syscribe help link-types
";

/// The `[agents]` table `--agent-policy` appends (key names and shapes as `agent_policy::load` reads them).
const AGENT_POLICY: &str = "
[agents]
# Rules for automated editors; `syscribe policy` shows how they are read. A person
# edits the files directly, or runs a command with --as-human.
require_by = true                               # every model-writing command names its actor (--by)
require_before_done = [\"evidence\", \"validate\"]  # before an agent sets a PlanningItem done
human_only_status = { Requirement = [\"approved\"], ADR = [\"accepted\"] }
human_only_answers = true                       # questions recorded on a PlanningItem are a person's to answer
# actors = [\"agent-*\"]                          # git authors the history audit counts as agents
";

struct Opts {
    dir: Option<String>,
    name: Option<String>,
    policy: bool,
    guide: Option<String>,
    /// `--harness` (repeatable, GH #485): the harness configuration `agent-guide --harness … --write` generates.
    harnesses: Vec<String>,
    /// `--sysml` / `--sysml-package <Package>` (GH #646): a package whose design is SysML v2 text, `Design` unless named.
    sysml: Option<String>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts { dir: None, name: None, policy: false, guide: None, harnesses: Vec::new(), sysml: None };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dry-run" => {}
            "--agent-policy" => o.policy = true,
            "--sysml" => {
                o.sysml.get_or_insert_with(|| "Design".to_string());
            }
            "--sysml-package" => {
                let v = it.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("init: option '{a}' expects a package name"))?;
                if !is_basic_name(v) {
                    return Err(format!("init: --sysml-package {v}: a package name is letters, digits and '_', not starting with a digit"));
                }
                o.sysml = Some(v.clone());
            }
            "--harness" => {
                let v = it.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("init: option '{a}' expects one of {}", crate::harness::HARNESSES.join(", ")))?;
                if !crate::harness::HARNESSES.contains(&v.as_str()) {
                    return Err(format!(
                        "init: unknown harness '{v}';{} supported: {}",
                        crate::suggest::did_you_mean(v, crate::harness::HARNESSES.iter().copied()),
                        crate::harness::HARNESSES.join(", ")
                    ));
                }
                if !o.harnesses.contains(v) {
                    o.harnesses.push(v.clone());
                }
            }
            "--name" | "--agent-guide" => {
                let v = it.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("init: option '{a}' expects a value"))?;
                if a == "--name" {
                    let v = v.trim();
                    if v.is_empty() || v.contains(['\n', '\r']) {
                        return Err("init: --name must be a non-empty, single-line name".to_string());
                    }
                    o.name = Some(v.to_string());
                } else {
                    o.guide = Some(v.clone());
                }
            }
            s if s.starts_with('-') => return Err(format!("init: unknown option '{s}'")),
            s => {
                if o.dir.is_some() {
                    return Err(format!("init: more than one directory given ('{}' and '{s}')", o.dir.as_deref().unwrap_or("")));
                }
                o.dir = Some(s.to_string());
            }
        }
    }
    Ok(o)
}

/// A SysMLv2 basic name: `^[A-Za-z_][A-Za-z0-9_]*$`.
fn is_basic_name(s: &str) -> bool {
    let mut c = s.chars();
    matches!(c.next(), Some(f) if f.is_ascii_alphabetic() || f == '_') && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// The root package name for a directory name: kept when it is already a basic name; otherwise each run of
/// ASCII letters and digits becomes a word with its first letter upper-cased and the words are joined
/// (`my-project` → `MyProject`), `_` is prefixed when that starts with a digit, and `Model` stands in for a name
/// with no letters or digits.
pub(crate) fn derive_name(dir_name: &str) -> String {
    if is_basic_name(dir_name) {
        return dir_name.to_string();
    }
    let mut out = String::new();
    for word in dir_name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        let mut cs = word.chars();
        if let Some(f) = cs.next() {
            out.push(f.to_ascii_uppercase());
            out.extend(cs);
        }
    }
    if out.is_empty() {
        return "Model".to_string();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// A YAML scalar for `name:`: bare when it is a basic name, else double-quoted (JSON escaping is valid YAML).
fn yaml_scalar(s: &str) -> String {
    if is_basic_name(s) {
        s.to_string()
    } else {
        serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\""))
    }
}

/// `p` quoted for a POSIX shell when it needs it.
fn sh(p: &Path) -> String {
    let s = p.to_string_lossy();
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+:@%,=".contains(c)) {
        s.into_owned()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// The nearest directory at or above `start` that holds a `.syscribe.toml`.
fn enclosing_model(start: &Path) -> Option<PathBuf> {
    let mut d = Some(start);
    while let Some(dir) = d {
        if dir.join(".syscribe.toml").is_file() {
            return Some(dir.to_path_buf());
        }
        d = dir.parent();
    }
    None
}

/// Why `model_dir` cannot be created, if it cannot: an existing, non-empty directory (a model or not), a file
/// in its place, or a model enclosing it.
fn refusal(model_dir: &Path) -> Option<String> {
    if model_dir.exists() && !model_dir.is_dir() {
        return Some(format!("{} already exists and is not a directory", model_dir.display()));
    }
    if model_dir.is_dir() {
        let mut entries = match std::fs::read_dir(model_dir) {
            Ok(e) => e,
            Err(e) => return Some(format!("cannot read {}: {e}", model_dir.display())),
        };
        if entries.next().is_some() {
            return Some(if model_dir.join("_index.md").exists() || model_dir.join(".syscribe.toml").exists() {
                format!("{}/ already holds a model (_index.md or .syscribe.toml)", model_dir.display())
            } else {
                format!("{}/ already exists and is not empty", model_dir.display())
            });
        }
    }
    let parent = fsio::lenient_abs(model_dir).parent().map(Path::to_path_buf)?;
    enclosing_model(&parent).map(|m| format!("{} is already inside the model at {} (it holds a .syscribe.toml)", model_dir.display(), m.display()))
}

/// The first `.sysml` file of `init --sysml`: one documented part definition, so the package is not empty.
fn sysml_starter(name: &str) -> String {
    format!(
        "// The design of {name} in SysML v2 text. Replace this part definition with your own.\n//\n//   satisfy 'REQ-X-001';                               links the element to a requirement\n//   @SyscribeFeature {{ featureId = 'Features::X'; }}    makes it part of the products with that feature\n//   @SyscribeDomain {{ value = 'software'; }}            system | hardware | software\n//\n// `syscribe help sysml` lists what is read and how it maps.\n\npart def System {{\n    doc /* The system as a whole: what it is and where its boundary lies. */\n}}\n"
    )
}

/// `syscribe init [<dir>] [--name <name>] [--agent-policy] [--agent-guide <file>]`. `model_flag` is an explicit
/// `-m`/`--model`, which names the model directory itself. Returns the exit code.
pub fn cmd_init(args: &[String], model_flag: Option<&str>) -> i32 {
    let opts = match parse(args) {
        Ok(o) => o,
        Err(m) => {
            eprintln!("{m}\n{USAGE}");
            return 1;
        }
    };
    if crate::provenance::get().commit {
        eprintln!("init: --commit is not supported; commit the new files with git yourself");
        return 1;
    }
    // `project` is where the guide file and the next steps are relative to; an empty path is the current dir.
    let (project, model_dir) = match (model_flag, opts.dir.as_deref()) {
        (Some(m), Some(d)) => {
            eprintln!("init: give either -m <model dir> or <dir>, not both (-m {m}, {d})\n{USAGE}");
            return 1;
        }
        (Some(m), None) => (PathBuf::new(), PathBuf::from(m)),
        (None, Some(d)) => (PathBuf::from(d), PathBuf::from(d).join("model")),
        (None, None) => (PathBuf::new(), PathBuf::from("model")),
    };
    if let Some(why) = refusal(&model_dir) {
        eprintln!("Refusing: {why}. init never overwrites; nothing was written.");
        return 1;
    }
    // Check the guide file before anything is written, so a damaged one leaves no half-made model behind.
    let guide = opts.guide.as_deref().map(|g| if Path::new(g).is_absolute() { PathBuf::from(g) } else { project.join(g) });
    if let Some(g) = &guide {
        match std::fs::read_to_string(g) {
            Ok(text) => {
                if let Err(m) = crate::agentguide::region(&text) {
                    eprintln!("Refusing: {}: {m}. Nothing was written.", g.display());
                    return 1;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                eprintln!("Refusing: cannot read {}: {e}. Nothing was written.", g.display());
                return 1;
            }
        }
    }

    // With -m the name comes from the model directory itself, otherwise from the project directory.
    let named_after = if model_flag.is_some() { fsio::lenient_abs(&model_dir) } else { fsio::lenient_abs(if project.as_os_str().is_empty() { Path::new(".") } else { &project }) };
    let name = opts.name.clone().unwrap_or_else(|| derive_name(&named_after.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    let index = format!(
        "---\ntype: Package\nname: {}\n---\n\nThe root package of the {name} model. Describe the project's purpose and scope here; add a\npackage (a directory with its own `_index.md`) when there is something to put in it.\n",
        yaml_scalar(&name)
    );
    let config = if opts.policy { format!("{CONFIG}{AGENT_POLICY}") } else { CONFIG.to_string() };
    let index_path = model_dir.join("_index.md");
    let config_path = model_dir.join(".syscribe.toml");

    // GH #646 (`REQ-TRS-SYSMLV2-119`): a package whose design is SysML v2 text, with one file that validates.
    let sysml = opts.sysml.as_ref().map(|pkg| {
        let dir = model_dir.join(pkg);
        let index = format!(
            "---\ntype: Package\nname: {pkg}\nsysmlSubmodel: true\n---\n\nThe design of {name}, written as SysML v2 text: every `.sysml` file of this directory is read as part of\nthis package. Edit the text; `syscribe validate` reads it again.\n"
        );
        (dir.join("_index.md"), index, dir.join(format!("{}.sysml", pkg.to_lowercase())), sysml_starter(&name), dir)
    });
    let written = fsio::create_dir_all(&model_dir)
        .and_then(|_| fsio::write(&index_path, &index))
        .and_then(|_| fsio::write(&config_path, &config))
        .and_then(|_| match &sysml {
            Some((pi, pt, sf, st, dir)) => fsio::create_dir_all(dir).and_then(|_| fsio::write(pi, pt)).and_then(|_| fsio::write(sf, st)),
            None => Ok(()),
        });
    if let Err(e) = written {
        eprintln!("init: cannot write the model in {}: {e}", model_dir.display());
        return 1;
    }
    let dry = fsio::is_dry_run();
    println!("{} a model in {}:", fsio::verb("Created", "Would create"), fsio::lenient_abs(&model_dir).display());
    println!("  {:<28} the root package, named {name}", index_path.display().to_string());
    println!(
        "  {:<28} marks the model root{}",
        config_path.display().to_string(),
        if opts.policy { ", with an [agents] policy" } else { "" }
    );

    if let Some((pi, _, sf, _, _)) = &sysml {
        println!("  {:<28} the package {}, its design read from SysML v2 text", pi.display().to_string(), opts.sysml.as_deref().unwrap_or(""));
        println!("  {:<28} a first part definition to replace", sf.display().to_string());
    }

    if let Some(g) = &guide {
        let elems = if dry {
            Vec::new()
        } else {
            match syscribe_model::walker::walk_model(&model_dir) {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("init: cannot read the new model: {e}");
                    return 1;
                }
            }
        };
        // The guide names the model root in its commands: relative to the current directory unless <dir> moved it.
        let guide_root = if opts.dir.is_some() { fsio::lenient_abs(&model_dir) } else { model_dir.clone() };
        let _ = syscribe_model::config::ValidateConfig::with_model_root(&guide_root);
        let code = crate::agentguide::cmd_agent_guide(&guide_root, &elems, &["--write".to_string(), g.to_string_lossy().into_owned()]);
        if code != 0 {
            return code;
        }
    }

    if !opts.harnesses.is_empty() {
        let elems = if dry { Vec::new() } else { syscribe_model::walker::walk_model(&model_dir).unwrap_or_default() };
        let guide_root = fsio::lenient_abs(&model_dir);
        let _ = syscribe_model::config::ValidateConfig::with_model_root(&guide_root);
        let project_abs = fsio::lenient_abs(if project.as_os_str().is_empty() { Path::new(".") } else { &project });
        let code = crate::agentguide::run_harnesses(&guide_root, &elems, &[], &project_abs, &opts.harnesses, crate::harness::Mode::Write);
        if code != 0 {
            return code;
        }
    }

    let m = sh(&model_dir);
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).unwrap_or_else(|_| PathBuf::from("syscribe"));
    let mut steps: Vec<String> = vec![
        format!(
            "Check the model ({}); inside {m}/ plain `syscribe validate` finds it:\n       syscribe -m {m} validate",
            if sysml.is_some() { "0 errors; the starter part has two warnings, W104 and W007, until a test covers it and a part is typed by it" } else { "0 errors, 0 warnings" }
        ),
        format!(
            "Connect Claude Code to it. Run this yourself; init does not change your client's configuration\n     (add --read-only after `mcp` for an agent that only reads; other clients: syscribe help mcp):\n       claude mcp add syscribe -- {} -m {} mcp",
            sh(&exe),
            sh(&fsio::lenient_abs(&model_dir))
        ),
    ];
    match &opts.guide {
        Some(g) => steps.push(format!("Refresh {g} when the model or its settings change (agent-guide --check {g} fails in CI when it is stale):\n       syscribe -m {m} agent-guide --write {g}")),
        None => steps.push(format!("Give an agent without MCP its instructions:\n       syscribe -m {m} agent-guide --write AGENTS.md")),
    }
    if opts.policy {
        steps.push(format!(
            "The agent policy is in {}: an agent names itself with --by, and a person approves with --as-human.\n     See how it is read:\n       syscribe -m {m} policy",
            config_path.display()
        ));
    } else {
        steps.push(format!(
            "Decide what an agent may do alone: add an [agents] table to {} (`init --agent-policy` writes\n     one with sensible defaults when it creates a model; syscribe help policy explains each rule).",
            config_path.display()
        ));
    }
    match &sysml {
        Some((_, _, sf, _, _)) => steps.push(format!(
            "Write the design as SysML v2 text in {} (more `.sysml` files beside it are read too); link it to requirements\n     with `satisfy 'REQ-…';` and see what maps to what:\n       syscribe help sysml",
            sf.display()
        )),
        None => steps.push("Prefer the design as SysML v2 text? A package with `sysmlSubmodel: true` reads its `.sysml` files\n     (`init --sysml` creates one with a new model):\n       syscribe help sysml".to_string()),
    }
    steps.push(format!("In a git repository, check what each commit touches:\n       syscribe -m {m} check-staged --install-hook"));
    steps.push("Add packages and elements as you need them: syscribe help tasks, syscribe template <Type>".to_string());
    println!("\nNext steps:");
    for (i, s) in steps.iter().enumerate() {
        println!("  {}. {s}", i + 1);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_derived_as_basic_names() {
        for (dir, want) in [
            ("my-project", "MyProject"),
            ("my_project", "my_project"),
            ("MyProject", "MyProject"),
            ("2024 plan", "_2024Plan"),
            ("rate.limiter-v2", "RateLimiterV2"),
            ("---", "Model"),
            ("", "Model"),
            ("proj\u{e9}t", "ProjT"),
        ] {
            let got = derive_name(dir);
            assert_eq!(got, want, "{dir}");
            assert!(is_basic_name(&got), "{got}");
        }
    }

    #[test]
    fn the_config_parses_and_the_policy_has_no_problems() {
        assert!(toml::from_str::<toml::Value>(CONFIG).is_ok());
        let full: toml::Value = toml::from_str(&format!("{CONFIG}{AGENT_POLICY}")).unwrap();
        assert!(full.get("agents").is_some());
    }

    #[test]
    fn names_with_punctuation_are_quoted() {
        assert_eq!(yaml_scalar("RateLimiter"), "RateLimiter");
        assert_eq!(yaml_scalar("Rate: \"limiter\""), "\"Rate: \\\"limiter\\\"\"");
    }
}
