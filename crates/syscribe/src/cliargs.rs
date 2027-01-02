//! CLI argument hygiene (REQ-TRS-CLI-009, GH #133).
//!
//! Most commands parse their own flags by hand (`rest.windows(2).find(..)`), which
//! silently ignores an unknown option and silently falls back to a default on an
//! invalid enumerated or numeric value. This module adds, without touching each
//! command's own parser:
//!
//! - a per-command **known-option table** checked before the model is loaded
//!   ([`check_known_options`]) — an unknown `-`/`--` token, or a value-taking
//!   option with no value, is a usage error;
//! - strict value helpers ([`enum_value`], [`usize_value`]) that turn an invalid
//!   value into a usage error naming the valid values.
//!
//! Commands absent from the table are not checked (they either have their own
//! strict parser — `lint-docs`, `follow`, `connectivity` — or are not yet
//! covered).

/// How an option consumes the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arity {
    /// A boolean switch (`--json`).
    Switch,
    /// Takes the next token as its value (`--format json`).
    Value,
    /// Takes a value either as the next token or inline (`--deny W1` / `--deny=W1`).
    ValueOrEq,
    /// Takes the next token as its value unless it is another option or absent (`agent-guide --write [<file>]`).
    OptValue,
}

use Arity::{OptValue, Switch, Value, ValueOrEq};

type Spec = &'static [(&'static str, Arity)];

/// The `--config` lens accepted (per REQ-TRS-PROJ-001) by the read commands.
const LENS: (&str, Arity) = ("--config", Value);

/// The documented options of each checked command. Keep in sync with the
/// command's own parser in `main.rs` and its help page in `prompts/help/`.
fn spec_for(cmd: &str) -> Option<Spec> {
    Some(match cmd {
        "validate" => &[
            ("--file", Value),
            ("--json", Switch),
            ("--deny", ValueOrEq),
            ("--deny-meta", Value),
            ("--max-warnings", ValueOrEq),
            ("--hints", Switch),
            ("--new-since", ValueOrEq),
            ("--baseline-file", ValueOrEq),
            ("--write-baseline", ValueOrEq),
            ("--warnings-as-errors", Switch),
            ("--summary", Switch),
            ("--profile", Value),
            ("--results", Value),
            ("--format", Value),
            ("--fetch-remote", Switch),
            LENS,
            ("--all-configs", Switch),
            ("--as-of", Value),
        ],
        "due" => &[("--as-of", Value), ("--within", Value), ("--type", Value), LENS, ("--overdue", Switch), ("--json", Switch), ("--format", Value)],
        "audit" => &[("--json", Switch), ("--profile", Value), LENS, ("--plan", Value), ("--all-configs", Switch)],
        "types" => &[("--json", Switch), ("--drop", Value)],
        "untyped" | "check-ref" | "path-for" => &[],
        "next-id" => &[("--reserve", Switch), ("--count", Value), ("--release", Value), ("--list-reserved", Switch), ("--json", Switch)],
        "residual" => &[("--config", Value), ("--json", Switch)],
        "sample" => &[
            ("--t", Value),
            ("--seed", Value),
            ("--base", Value),
            ("--max-configs", Value),
            ("--write", Value),
            ("--id-prefix", Value),
            ("--no-slices", Switch),
            ("--json", Switch),
        ],
        "params" => &[("--json", Switch), ("--config", Value), ("--stage", Value), ("--out", Value), ("--schema", Value), ("--allow-open", Switch), ("--deny", ValueOrEq)],
        "sysml" | "link-types" | "binding-times" | "testplan" | "conduits" | "review" | "features" | "feature" => &[("--json", Switch)],
        "configure" => &[("--json", Switch), ("--stage", Value), ("--open", Switch)],
        "export-html" => &[("--out", Value), ("--css", Value), ("--repos", Switch), ("--as-of", Value)],
        "matrix" => &[
            ("--json", Switch),
            ("--by", Value),
            ("--allocations", Switch),
            ("--gaps-only", Switch),
            ("--linked-only", Switch),
            ("--tag", Value),
            ("--status", Value),
            ("--select", Value),
            ("--stage", Value),
            ("--plan", Value),
            LENS,
            ("--rollup", Switch),
            ("--features", Switch),
            ("--repos", Switch),
        ],
        "metrics" => &[("--json", Switch), LENS, ("--sensitivity", Switch)],
        "cyber-risk" => &[("--json", Switch), LENS, ("--format", Value)],
        "co-analysis" | "why-active" => &[("--json", Switch), LENS],
        "trade-study" => &[("--json", Switch), LENS, ("--results", Value), ("--run", Value)],
        "diff" => &[("--json", Switch), ("--all", Switch), LENS],
        "safety-case" => &[("--json", Switch), ("--no-implicit", Switch), LENS, ("--format", Value)],
        "zones" => &[("--json", Switch), ("--coverage", Switch), ("--format", Value)],
        "reviews" => &[("--json", Switch), ("--open-only", Switch), ("--coverage", Switch)],
        "magicgrid" => &[("--json", Switch), ("--audit", Switch), ("--svg", Switch), ("-o", Value), ("--output", Value)],
        "feature-check" => &[
            ("--json", Switch),
            ("--deep", Switch),
            ("--count", Switch),
            ("--enumerate", Switch),
            ("--prove", Value),
            ("--deny", ValueOrEq),
            ("--max-warnings", ValueOrEq),
            ("--warnings-as-errors", Switch),
            ("--summary", Switch),
        ],
        "applies-when" => &[("--set", Value), ("--clear", Switch), ("--dry-run", Switch), ("--json", Switch)],
        "check-staged" => &[
            ("--fix-hints", Switch),
            ("--json", Switch),
            ("--deny", ValueOrEq),
            ("--max-warnings", ValueOrEq),
            ("--warnings-as-errors", Switch),
            ("--skip-configs", Switch),
            ("--install-hook", Switch),
            ("--commit-msg", Value),
        ],
        "policy" => &[("--json", Switch)],
        "log" => &[("--by", Value), ("--since", Value), ("--unattributed", Switch), ("--limit", Value), ("--item", Value), ("--json", Switch)],
        "questions" => &[("--open", Switch), ("--status", Value), ("--item", Value), ("--json", Switch)],
        "new" => &[("--under", Value), ("--group", Value), ("--id", Value), ("--mandatory", Switch), ("--from", Value), ("--stage", Value), ("--feature-model", Value), ("--name", Value), ("--select", Value), ("--type", Value), ("--unit", Value), ("--range", Value), ("--enum", Value), ("--default", Value), ("--required", Switch), ("--latest", Value), ("--json", Switch)],
        "timing" => &[("--json", Switch)],
        "timeline" => &[("--json", Switch)],
        "bind" => &[("--override", Switch), ("--json", Switch)],
        "change-impact" => &[("--set", Value), ("--param", Value), ("--param-set", Value), ("--json", Switch)],
        "health" => &[("--json", Switch)],
        "children" => &[("--view", Value), ("--offset", Value), ("--limit", Value), ("--json", Switch)],
        "explain-feature" => &[("--from", Value), ("--select", Value), ("--json", Switch)],
        "propagate" => &[("--from", Value), ("--select", Value), ("--stage", Value), ("--json", Switch)],
        "context" => &[("--depth", Value), ("--max-bytes", Value), ("--format", Value), ("--json", Switch)],
        "next" => &[("--limit", Value), ("--json", Switch), ("--as-of", Value)],
        "done" => &[("--json", Switch)],
        "steps" => &[("--open", Switch), ("--depth", Value), ("--json", Switch)],
        "init" => &[("--name", Value), ("--agent-policy", Switch), ("--agent-guide", Value), ("--harness", Value), ("--sysml", Switch), ("--sysml-package", Value)],
        "agent-guide" => &[("--format", Value), ("--sections", Value), ("--write", OptValue), ("--check", OptValue), ("--harness", Value)],
        "generate" => &[("--config", Value), ("--stage", Value), ("--out", Value), ("--check", Switch), ("--dry-run", Switch), ("--print-request", Switch)],
        "trace-code" => &[("--root", Value), ("--json", Switch), ("--all", Switch), ("--write-baseline", Switch)],
        "guard" => &[("--hook", Value), ("--json", Switch)],
        "owners" => &[("--json", Switch)],
        "changes" => &[("--json", Switch), ("--types", ValueOrEq), ("--package", ValueOrEq)],
        "claim" => &[("--by", Value), ("--dry-run", Switch), ("--json", Switch)],
        "meta" => &[("--def", Value), ("--group-by", Value), ("--json", Switch)],
        "budgets" => &[("--json", Switch)],
        "design-report" => &[("--json", Switch)],
        "release" | "move" | "set" => &[("--dry-run", Switch), ("--json", Switch)],
        "scaffold-gherkin" => &[("--fix", Switch)],
        "plantuml" => &[("--dry-run", Switch), ("--output", ValueOrEq), ("-o", Value), ("--jar", ValueOrEq)],
        "repos" => &[("--json", Switch), ("--all", Switch)],
        "export-reqif" => &[LENS, ("--scope", Value), ("--output", Value), ("--include-tests", Switch), ("--zip", Switch)],
        "fmea" => &[("--fmea-sheet", Value), ("--json", Switch), ("--format", Value)],
        "hara" => &[("--format", Value)],
        "fault-tree" => &[("--format", Value), ("--json", Switch), ("--max-order", Value), ("--no-ccf", Switch)],
        "suspect" => &[("--all", Switch), ("--all-unbaselined", Switch)],
        "link-review" => &[("--all", Switch), ("--state", Value), ("--method", Value), ("--note", Value), ("--kind", Value), ("--out", Value), ("--json", Switch)],
        "overlay" => &[("--json", Switch), ("--all", Switch), ("--dry-run", Switch)],
        "baseline" => &[
            ("--tag", Value),
            ("--name", Value),
            ("--approver", Value),
            ("--frozen-scope", Value),
            ("--id", Value),
            ("--date", Value),
            ("--allow-dirty", Switch),
            ("--require-reviewed", Switch),
            ("--no-transferred", Switch),
            ("--all", Switch),
            ("--current", Switch),
            ("--detail", Switch),
            ("--due", Switch),
        ],
        "template" => &[("--prefix", Value), ("--stereotype", Value)],
        "list" => &[
            ("--tag", Value),
            LENS,
            ("--feature", Value),
            ("--metadata", Value),
            ("--status", Value),
            ("--sil", Value),
            ("--where", ValueOrEq),
            ("--rate-status", Value),
            ("--has-wcet", Switch),
            ("--open-questions", Switch),
            ("--priority", Value),
            ("--repos", Switch),
            ("--json", Switch),
        ],
        "show" => &[("--no-related", Switch), ("--json", Switch), LENS],
        "diagram" => &[("--format", Value), ("--out", Value), ("--all", Switch), ("--check", Switch), ("--out-dir", Value), LENS],
        "trace" => &[("--linked-only", Switch), LENS],
        "why" | "who-verifies" | "links" => &[LENS],
        "refs" => &[LENS, ("--json", Switch)],
        "tree" => &[],
        "extref" => &[("--json", Switch)],
        "impact" => &[
            ("--direction", Value),
            ("--depth", Value),
            ("--format", Value),
            ("--kinds", Value),
            ("--files", Value),
            ("--since", Value),
            ("--fail-on-unreviewed", Switch),
        ],
        // `--json` is a documented no-op spelling (export always emits JSON).
        "export" => &[("--ndjson", Switch), ("--json", Switch), ("--resolved", Switch), LENS],
        "trace-export" => &[LENS, ("--sort", Value), ("--out", Value)],
        "find" | "ls" => &[("--where", ValueOrEq)],
        "n2" => &[
            ("--depth", Value),
            ("--format", Value),
            ("--interfaces-only", Switch),
            ("--allocations", Switch),
        ],
        "behavioral-coverage" => &[
            ("--depth", Value),
            ("--format", Value),
            ("--uncovered-only", Switch),
            ("--include-planned", Switch),
        ],
        "sbom" => &[
            ("--format", Value),
            LENS,
            ("--scope", Value),
            ("--output", Value),
            ("--include-tests", Switch),
        ],
        "build-config" => &[
            LENS,
            ("--all-configs", Switch),
            ("--format", Value),
            ("--prefix", Value),
            ("--no-validate", Switch),
            ("--allow-open", Switch),
        ],
        "stats" => &[
            ("--json", Switch),
            ("--group-by", Value),
            ("--status", Value),
            ("--tag", Value),
            LENS,
            ("--package-top-n", Value),
            ("--where", ValueOrEq),
            ("--repos", Switch),
        ],
        "coverage" => &[("--json", Switch), LENS, ("--plan", Value), ("--repos", Switch)],
        "ingest-results" => &[("--format", Value), ("--run", Value), ("--replace", Switch), ("--strict", Switch), ("--environment", Value), ("--build-commit", Value), ("--operator", Value), ("--artefact", Value), ("--utc-offset", Value), ("--unit", Value), ("--unit-of", Value), ("--lot", Value), ("--condition", Value), LENS],
        "import-reqif" => &[("--into", Value), ("--id-prefix", Value), ("--class", Value), ("--domain", Value), ("--update", Switch), ("--prune", Switch), ("--adopt", Value), ("--label", Value), ("--dry-run", Switch)],
        "simulate" => &[("--json", Switch), ("--strict", Switch), ("--do", Value), ("--crosscheck", Value), ("--scenario", Value), ("--trace", Switch), ("--record", Switch), ("--run", Value), ("--config", Value), ("--all", Switch), ("--coverage", Switch), ("--min-states", Value), ("--min-transitions", Value), ("--min-guards", Value), ("--min-nodes", Value), ("--min-edges", Value)],
        "inject" => &[("--json", Switch), ("--report-only", Switch), ("--ft", Value), ("--max-order", Value), ("--fmea", Value), ("--config", Value), ("--record", Switch), ("--run", Value), ("--report", Value), ("--consistency", Switch), ("--consistency-order", Value), ("--max-runs", Value)],
        "req-lint" => &[("--status", Value), ("--enable", ValueOrEq), ("--only", ValueOrEq), ("--show-waived", Switch), ("--ears", Switch), ("--json", Switch), ("--deny", ValueOrEq)],
        "glossary" => &[("--json", Switch)],
        "knockout" => &[LENS, ("--all-configs", Switch), ("--under", Value), ("--detectors", Value), ("--findings", Switch), ("--rings", Value), ("--slack", Switch), ("--min-score", Value), ("--record", Switch), ("--json", Switch)],
        "mutate" => &[("--json", Switch), ("--min-score", Value), ("--part", Value), ("--config", Value), ("--record", Switch), ("--strict", Switch)],
        "requirement-coverage" => &[("--json", Switch), ("--config", Value), ("--min-executable", Value), ("--require", Value), ("--min-states", Value), ("--min-transitions", Value), ("--min-guards", Value), ("--min-score", Value), ("--mutate", Switch), ("--repos", Switch)],
        "exec-coverage" => &[("--json", Switch), ("--config", Value), ("--min-modelled", Value), ("--require", Value), ("--min-states", Value), ("--min-transitions", Value), ("--min-guards", Value), ("--min-score", Value), ("--mutate", Switch)],
        "export-scxml" => &[("--output", Value)],
        "compile" => &[("--json", Switch), ("--config", Value)],
        "constraints" => &[("--json", Switch), ("--strict", Switch), ("--all-configs", Switch), LENS, ("--set", Value), ("--param", Value), ("--show", Value)],
        "mechanisms" => &[("--json", Switch), ("--uncovered", Switch)],
        "compliance" => &[("--standard", Value), LENS, ("--json", Switch), ("--fail-on-missing", Switch)],
        "results" => &[("--json", Switch), ("--fail-on-regression", Switch), ("--test", Value), ("--dry-run", Switch), ("--skip-refused", Switch), LENS],
        "digest" => &[
            ("--json", Switch),
            ("--status", Value),
            ("--tag", Value),
            LENS,
            ("--limit", Value),
            ("--offset", Value),
            ("--where", ValueOrEq),
        ],
        "search-text" => &[
            ("--json", Switch),
            ("--type", Value),
            ("--status", Value),
            LENS,
            ("--limit", Value),
        ],
        "summarize" => &[
            ("--json", Switch),
            ("--no-cache", Switch),
            ("--scope", Value),
            LENS,
            ("--depth", Value),
        ],
        "topics" => &[("--json", Switch), ("--type", Value), LENS, ("--top", Value)],
        "clusters" => &[("--json", Switch), ("--type", Value), LENS, ("--k", Value)],
        "verification-depth" => &[
            ("--sil", Value),
            ("--status", Value),
            ("--json", Switch),
            ("--min-levels", Value),
            LENS,
            ("--plan", Value),
        ],
        _ => return None,
    })
}

/// The documented options of `cmd`, or `None` when its options are not in the table.
pub fn options_of(cmd: &str) -> Option<Vec<&'static str>> {
    spec_for(cmd).map(|s| s.iter().map(|(n, _)| *n).collect())
}

/// Whether `cmd`'s options are checked by [`check_known_options`].
#[cfg(test)]
pub fn is_checked(cmd: &str) -> bool {
    spec_for(cmd).is_some()
}

/// Check `args` (the tokens after the command name) against `cmd`'s documented
/// options. `Ok(())` for an unchecked command. A token is an option when it starts
/// with `-` and is longer than one character; the token after a value-taking
/// option is its value (whatever it looks like). Positional arguments are not
/// checked.
pub fn check_known_options(cmd: &str, args: &[String]) -> Result<(), String> {
    let Some(spec) = spec_for(cmd) else { return Ok(()) };
    let known = || {
        let mut names: Vec<&str> = spec.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        if names.is_empty() { "(none)".to_string() } else { names.join(", ") }
    };
    // `--dney` → "Did you mean '--deny'?" (GH #439); the `=value` part is not compared.
    let unknown = |a: &str| {
        let flag = a.split_once('=').map_or(a, |(f, _)| f);
        let hint = crate::suggest::did_you_mean(flag, spec.iter().map(|(n, _)| *n));
        format!("{cmd}: unknown option '{a}';{hint} valid options: {}", known())
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a.len() < 2 || !a.starts_with('-') {
            i += 1;
            continue;
        }
        // Global flags (GH #444) are accepted by every command; `main` has already read them.
        if a == "--dry-run" {
            i += 1;
            continue;
        }
        if let Some(&(name, arity)) = spec.iter().find(|(n, _)| *n == a) {
            if arity == OptValue {
                if args.get(i + 1).is_some_and(|n| !n.starts_with('-')) {
                    i += 1;
                }
            } else if arity != Switch {
                if args.get(i + 1).is_none() {
                    return Err(format!("{cmd}: option '{name}' expects a value"));
                }
                i += 1;
            }
        } else if let Some((name, _)) = a.split_once('=') {
            match spec.iter().find(|(n, _)| *n == name) {
                Some((_, ValueOrEq)) => {}
                Some(_) => {
                    return Err(format!(
                        "{cmd}: option '{a}' — pass the value as a separate argument: {name} <value>"
                    ))
                }
                None => return Err(unknown(a)),
            }
        } else {
            return Err(unknown(a));
        }
        i += 1;
    }
    Ok(())
}

/// The (first) value of `flag` in `args`, if given as `flag <value>` — the same
/// occurrence the commands' own `windows(2).find(..)` parsers read.
fn raw_value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].as_str())
}

/// The value of an enumerated option: `default` when absent, the value when it is
/// one of `allowed`, else `Err` naming the valid values.
pub fn enum_value<'a>(
    cmd: &str,
    args: &'a [String],
    flag: &str,
    allowed: &[&'static str],
    default: &'static str,
) -> Result<&'a str, String> {
    match raw_value(args, flag) {
        None => Ok(default),
        Some(v) if allowed.contains(&v) => Ok(v),
        Some(v) => Err(format!(
            "{cmd}: invalid value '{v}' for {flag}; valid values: {}",
            allowed.join(", ")
        )),
    }
}

/// The value of a non-negative integer option: `None` when absent, else the parsed
/// value or `Err` naming the option.
pub fn usize_value(cmd: &str, args: &[String], flag: &str) -> Result<Option<usize>, String> {
    match raw_value(args, flag) {
        None => Ok(None),
        Some(v) => v.parse::<usize>().map(Some).map_err(|_| {
            format!("{cmd}: {flag} expects a non-negative integer, got '{v}'")
        }),
    }
}

/// Print a usage error and exit `1` (REQ-TRS-CLI-009).
pub fn usage_exit(msg: &str) -> ! {
    eprintln!("Error: {msg}");
    eprintln!("Run `syscribe help <command>` for the command's options.");
    std::process::exit(1);
}

/// `r` or a usage-error exit.
pub fn or_exit<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|m| usage_exit(&m))
}

#[cfg(test)]
mod tests {
    /// Global write options (GH #443/#444): accepted by every command and read by `main` before dispatch
    /// (`provenance::extract`), so no command's own option spec lists them.
    const GLOBAL_FLAGS: &[&str] = &["--dry-run", "--by", "--reason", "--commit", "--expect-hash", "--as-human"];

    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn unknown_options_are_rejected_and_known_ones_accepted() {
        assert!(check_known_options("impact", &s(&["X", "--direction", "both", "--depth", "-1"])).is_ok());
        assert!(check_known_options("impact", &s(&["X", "--bogus"])).unwrap_err().contains("--bogus"));
        assert!(check_known_options("impact", &s(&["X", "--depth"])).unwrap_err().contains("expects a value"));
        assert!(check_known_options("validate", &s(&["--deny=W001", "--max-warnings=3"])).is_ok());
        assert!(check_known_options("n2", &s(&["--format=json"])).unwrap_err().contains("separate argument"));
        assert!(check_known_options("tree", &s(&["A::B"])).is_ok());
        assert!(check_known_options("tree", &s(&["--x"])).is_err());
        // Unchecked commands pass through.
        assert!(!is_checked("follow"));
        assert!(check_known_options("follow", &s(&["--anything"])).is_ok());
    }

    /// Drift guard: every `--option` a checked command's help page documents in its
    /// SYNOPSIS or OPTIONS section is accepted by the known-option table, so the
    /// check can never reject a documented invocation.
    #[test]
    fn every_documented_option_of_a_checked_command_is_known() {
        for (cmd, _) in crate::help::commands() {
            let Some(spec) = spec_for(cmd) else { continue };
            let page = crate::help::page(cmd).unwrap_or("");
            // Prose lines that mention another command's `--deny` gate are not options of `cmd`.
            let page = page
                .lines()
                .filter(|l| !l.contains("validate --deny") && !l.contains("gate with `--deny") && !(l.contains("mutate") && l.contains("--record")))
                .collect::<Vec<_>>()
                .join("\n");
            let page = page.as_str();
            let mut documented = page.split("## DESCRIPTION").next().unwrap_or("").to_string();
            if let Some(opts) = page.split("## OPTIONS").nth(1) {
                documented.push_str(opts.split("\n## ").next().unwrap_or(""));
            }
            for tok in documented.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                let Some(rest) = tok.strip_prefix("--") else { continue };
                if rest.is_empty() || !rest.starts_with(|c: char| c.is_ascii_lowercase()) {
                    continue;
                }
                assert!(
                    GLOBAL_FLAGS.contains(&tok) || spec.iter().any(|(n, _)| *n == tok),
                    "`{cmd}` documents {tok} but cliargs::spec_for does not accept it"
                );
            }
        }
    }

    /// The converse drift guard: every option a checked command accepts is
    /// documented somewhere on its help page, so no flag is accepted-but-undocumented.
    #[test]
    fn every_known_option_is_documented() {
        for (cmd, _) in crate::help::commands() {
            let Some(spec) = spec_for(cmd) else { continue };
            let page = crate::help::page(cmd).unwrap_or("");
            for (opt, _) in spec {
                let documented = page
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .any(|tok| tok == *opt);
                assert!(documented, "`{cmd}` accepts {opt} but prompts/help/{cmd}.md never mentions it");
            }
        }
    }

    #[test]
    fn enum_and_integer_values_are_strict() {
        let a = s(&["--format", "xml", "--depth", "abc"]);
        assert!(enum_value("n2", &a, "--format", &["text", "json"], "text").unwrap_err().contains("text, json"));
        assert_eq!(enum_value("n2", &s(&[]), "--format", &["text"], "text").unwrap(), "text");
        assert!(usize_value("n2", &a, "--depth").unwrap_err().contains("--depth"));
        assert_eq!(usize_value("n2", &s(&["--depth", "3"]), "--depth").unwrap(), Some(3));
        assert_eq!(usize_value("n2", &s(&[]), "--depth").unwrap(), None);
    }
}
