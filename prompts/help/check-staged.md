# check-staged — validate only what is staged, for a pre-commit hook

## SYNOPSIS
    syscribe -m <root> check-staged [--fix-hints] [--json] [--skip-configs]
        [--deny <CODES>] [--max-warnings <N>] [--warnings-as-errors]
    syscribe -m <root> check-staged --install-hook
    syscribe -m <root> check-staged --commit-msg <file> [--json]

## DESCRIPTION
A full `validate` can be slow enough that people skip it before committing, and a project gate can
pass while a staged change still introduces errors. `check-staged` runs the same checks as
`validate`, but reports only what the commit touches:

- **Touched elements** are the elements in the staged model files plus the elements that directly
  reference them (their dependants). Staging `.syscribe.toml` or another model-wide config file
  touches every element.
- **Checks** run on the unprojected model and, when the model has a feature model, under each
  `Configuration` a touched element is active in (`--skip-configs` omits the latter for speed).
  Only findings on touched elements are reported.
- **Deletions and renames** can leave a dependant dangling, so for those the check also reports
  every finding the commit introduces compared with `HEAD`, wherever it falls.
- **What is judged** is the staged content: the working tree when it matches the index, otherwise an
  export of the index, so unstaged edits can neither hide nor cause a finding. (An export is made
  in a temporary directory, so `[repos]` peers that are resolved relative to the repository are not
  seen in that case.)
- **No staged model files** — the check decides from `git` alone and exits `0` without loading the
  model, so a commit that stages only code costs almost nothing.

Findings that name a fix say so — `E106` names `syscribe scaffold-gherkin <TC> --fix`. `--fix-hints`
adds a *How to fix* section with each code's catalogue explanation and the commands it points to.

**Protected paths** (`[agents] protected_paths`, GH #485). A staged path a protected glob covers is
named in the output (`protectedPaths` in `--json`) but does not fail this check: whether the commit is
an agent's depends on its message, which git has not written yet. That is judged by the commit-msg
backstop below.

**`--commit-msg <file>`** is the commit-time backstop for every agent harness, including one with no
hooks of its own and a change made through a shell. Git runs it as a `commit-msg` hook with the message
file. It refuses the commit (exit 1) when both hold:

- the commit is an **agent's**, by the rule the `W760` audit applies: the message has a
  `Syscribe-Actor` trailer, or the author name (`GIT_AUTHOR_NAME`, else `git var GIT_AUTHOR_IDENT`)
  matches `[agents] actors`, and the message does not say `Syscribe-As: human`;
- a staged path anywhere in the repository (added, changed or deleted) is **protected**: it matches
  `protected_paths` spelled relative to the repository or to the model, as `guard` and syscribe's
  writers match it. The results sidecar under `.syscribe/` is exempt as the audit exempts it (`sidecar_writers`,
  `sidecar_audit`).

The refusal names each path, its rule and glob, and how a person commits it. A person's commit is never
refused, and nothing is refused without an `[agents]` table. Comment lines and the diff below git's
scissors line are not part of the message. `git commit --no-verify` skips every hook; such a commit is
still reported by `validate` as `W760`.

**`--install-hook`** writes the `pre-commit` hook (this check) and the `commit-msg` hook
(`--commit-msg`), wherever `core.hooksPath` puts them, each running from the repository root. It never
overwrites a hook it did not write: it tells you the line to add to yours instead, still installs the
other one, and exits 1. If `syscribe` is not on `PATH` when a commit is made, each hook says so and
lets the commit through.

## OPTIONS
    --fix-hints           After the findings, explain each code and name the commands that fix it.
    --json                Machine-readable result (schemaVersion 1.0).
    --skip-configs        Check the unprojected model only.
    --deny <CODES>        Comma-separated warning/info codes that fail the check (exit 2).
    --max-warnings <N>    Fail (exit 2) when the warning count exceeds N.
    --warnings-as-errors  Treat every warning as a failure (exit 2).
    --install-hook        Install the pre-commit and commit-msg hooks and exit.
    --commit-msg <file>   The commit-msg backstop: refuse an agent's commit of a protected path.

## EXIT CODES
    0  nothing staged to check, or no findings that fail the check
    1  an error finding on a touched element; under --commit-msg, an agent's commit of a protected
       path; or a usage problem (not a git repository, hook conflict, unreadable message file)
    2  a warning gated by --deny / --max-warnings / --warnings-as-errors

## EXAMPLES
    # run from the repository root, after `git add`
    syscribe -m model/ check-staged
    syscribe -m model/ check-staged --fix-hints --deny W002
    # once per clone, to check every commit (pre-commit) and stop agents committing protected paths (commit-msg)
    syscribe -m model/ check-staged --install-hook
    # what the commit-msg hook runs
    syscribe -m model/ check-staged --commit-msg .git/COMMIT_EDITMSG

## SEE ALSO
    validate, scaffold-gherkin, explain, changes, guard, policy
