# policy — the project's agent policy, and how this invocation is treated

## SYNOPSIS
    syscribe -m <root> policy [--json]

## DESCRIPTION
Prints the `[agents]` policy of `.syscribe.toml`: the rules an automated editor must respect, in plain
words, any entries that were ignored because they were malformed (`W762`), and whether the current
invocation would be treated as an agent or as a person. With no `[agents]` table it says so; the policy
is opt-in.

    [agents]
    protected_paths     = ["model/Safety/**"]       # tools may not write these (repository-relative globs)
    human_only_status   = { Requirement = ["approved"], ADR = ["accepted"] }
    human_only_answers  = true                      # PlanningItem questions are answered by a person (unless `answerBy: any`)
    require_before_done = ["validate", "evidence"]  # before an agent sets a PlanningItem done
    require_by          = true                      # every model-writing command names its actor
    sidecar_writers     = ["ingest-results"]        # commands that may write `.syscribe/**` although it is protected
    sidecar_audit       = "exempt"                  # or "command": how `validate` audits commits of that sidecar
    actors              = ["agent-*"]               # git authors the audit counts as agents
    audit_limit         = 200                       # recent commits `validate` inspects
    claim_ttl           = "24h"                     # a PlanningItem claim expires this long after claimedAt

**Who is an agent.** A change is an agent's when it names an actor (`--by`, or an MCP tool call — MCP
writes always count) and is not declared a person's with `--as-human`. The policy applies to agents; a
person edits the file or runs the command with `--as-human` (recorded as a `Syscribe-As: human` trailer
when committed). `--as-human` is a declaration, not a proof: this is a guard rail, not a security boundary.

**What is enforced.** A refused change exits 1 with the rule named and how a person can proceed — also
under `--dry-run`, so a dry run reports what a real run would be refused:
- `protected_paths`: no command writes a matching path (a `move` is checked across every file it rewrites);
  protecting `.syscribe/**` (the recorded evidence) also stops `ingest-results`: see **Protecting recorded
  evidence** below for how to let an automated ingest through;
- `human_only_status`: `set <id> status=<value>` and the MCP write tools refuse a listed status;
- `require_before_done`: setting a PlanningItem `done` needs resolving `evidence` (no `E719`; a waived entry, one with
  a `rationale:`, does not count, and the refusal names it) and/or that the change introduce no validation error. The
  item is judged as the write leaves it: an MCP update that sets `evidence` and `status: done` together counts that
  evidence (GH #597). An item already `done` keeps its proof: a write that removes or waives the evidence it was done
  with (so the item raises an `E719` it did not raise before) is refused too; a write to a done item that already
  had no proof is not (GH #603);
- `require_by`: a model-writing command with neither `--by` nor `--as-human` is refused.
- `protected_paths` beyond syscribe's own writers: an agent harness's file tools (Claude Code's Write/Edit) do
  not go through them. `syscribe guard <path>` answers the same question for any path, and
  `guard --hook claude-code` blocks such an edit as a Claude Code `PreToolUse` hook (`syscribe help guard`); a
  change made through a shell is refused when an agent commits it, by the `commit-msg` hook
  `check-staged --install-hook` installs (`check-staged --commit-msg`, the same agent rule as `W760`); a commit
  that skips the hooks is still reported as `W760`.
- `human_only_answers`: an agent may not answer a PlanningItem question — set its `answer`, `answeredBy` or
  `answeredAt`, move it to `answered`, create it answered, or lift the reservation (`set … question.answer`,
  the MCP `question`/`update_element`/`apply_changes` tools, any writer). A question's own `answerBy: human | any`
  wins over this default, and `answerBy: human` reserves a question even with no `[agents]` table. An agent
  still records what it needs decided with `question.add`; `questions --json` shows `answerBy` per question.

**Claim leases.** `claim_ttl` (default `24h`, the same form as `[ids] reservation_ttl`: a positive whole number
and `s`, `m`, `h` or `d`) is how long a `claim` holds a PlanningItem, measured from `claimedAt`. It applies with
or without the rest of the table. An expired claim no longer holds the item: `next` offers it (marked
`expiredClaim`), `W311` does not count it, and another agent's `claim` takes it over and says so. `release` and a
re-claim by the same claimant are unchanged; re-claim to keep a task longer than the lease. A malformed value is
`W762` and the default applies.

**Protecting recorded evidence.** The verdicts `ingest-results` records live in `.syscribe/` (`results.json`,
`results-history.json`, …). Two different wishes are easy to confuse, and each is one setting in the `[agents]`
table of `.syscribe.toml` (a person edits this file; an agent does not change the policy that binds it — if you
are blocked, say which setting you need, or record the question):

| You want | Set |
|---|---|
| Agents may not hand-edit recorded verdicts, and CI may not ingest either (rare) | `protected_paths = [".syscribe/**"]` |
| Agents may not hand-edit recorded verdicts, but an automated ingest must work | the line above **plus** `sidecar_writers = ["ingest-results"]` |
| ... and `validate` should also catch a hand-edited sidecar committed by an agent | the two above **plus** `sidecar_audit = "command"` |
| No protection | nothing: leave `.syscribe/` out of `protected_paths` |

Copy-paste, the common case (CI ingests; nobody hand-edits):

    [agents]
    protected_paths = [".syscribe/**"]
    sidecar_writers = ["ingest-results"]

and the stricter one (the pipeline commits through `ingest-results --commit`):

    [agents]
    protected_paths = [".syscribe/**"]
    sidecar_writers = ["ingest-results"]
    sidecar_audit   = "command"

How `sidecar_writers` works: only the commands it names may write under `.syscribe/` (not `.syscribe/scripts/`,
which is executable tooling and is never exempt); every other agent write there is refused, exit 1, with the rule
named. `--dry-run` writes nothing, the run history (`--run`) included, and a protected history is refused before
the sidecar is written. It applies to a change that names its actor (`--by`), like the rest of the policy.

How `sidecar_audit` works: it only matters when `sidecar_writers` is set, because `validate` reads git history and
git cannot tell an `ingest-results` write from a hand edit.
- `"exempt"` (the default): a commit of a `.syscribe/` file raises no `W760`. Simple, and right when you do not need
  to catch a hand-edited sidecar. The cost: a verdict edited by hand and committed by an agent is not caught.
- `"command"`: such a commit raises `W760` unless its `Syscribe-Command` trailer names a listed writer. `--commit`
  writes that trailer, so `ingest-results ... --by <you> --commit` is clean and a plain `git commit` of the
  sidecar is reported. The cost: a pipeline that ingests and then commits with its own `git commit` is reported
  too, so it must commit through `--commit` (or use `"exempt"`). The trailer is text in a commit message, so a
  person can fake it: this is a guard rail, not proof.
- Any other value is `W762` and `"exempt"` applies.

**Moving the run records (`[results] runs_dir`).** `[results] runs_dir` (relative to the model root, or absolute; default
`.syscribe/runs`) puts the run records somewhere else, for instance a directory a team keeps out of the model
repository or in a submodule. The policy follows it: a moved directory is part of the evidence sidecar, so
`sidecar_writers` lets a listed command write it and `sidecar_audit` governs commits of it. What it does **not** do
is protect it: add it to `protected_paths` yourself, spelled relative to the repository or to the model root:

    [agents]
    protected_paths = [".syscribe/**", "evidence/**"]      # evidence/ is where runs_dir points
    sidecar_writers = ["ingest-results"]

    [results]
    runs_dir = "../evidence/runs"                          # relative to the model root: <repo>/evidence/runs

Two limits: the audit reads git history, so a `runs_dir` outside the repository is guarded when written but not
audited; and `runs_dir` may not be the model root or `.syscribe` itself (a run named `results` would replace the
sidecar), which is a warning with the default applied. The index `results-history.json` always stays in `.syscribe/`;
if you move `runs_dir` later, move the existing run files too, or `trade-study --run` reports them missing.

What you will see, and what to do (as an agent, you do not edit `.syscribe.toml` yourself):

| Message | Meaning | Who does what |
|---|---|---|
| `Cannot write results sidecar: refused by [agents] protected_paths ...` and a hint naming `sidecar_writers` | the sidecar is protected and no writer is named | a person adds `sidecar_writers = ["ingest-results"]`, or you stop and report it |
| the same, ending "only x may write it" | writers are named but not this command | use the named command, or a person adds yours |
| `W760 ... sidecar_audit = "command"` on `.syscribe/results.json` | a commit of the sidecar was not made by a listed writer | commit the ingest with `--commit`, or a person sets `sidecar_audit = "exempt"` |
| `W762 ... sidecar_audit must be "exempt" or "command"` | a typo in the value | a person fixes it |
| `warning: [results] runs_dir ... would replace the sidecar` | `runs_dir` is the model root or `.syscribe` | a person picks a subdirectory; the default applies meanwhile |

**What is audited.** `validate` reads the last `audit_limit` commits that touched the model and reports
violations that reached the files by another route: `W760` an agent-made commit changed a protected path
(the evidence sidecar is treated as `sidecar_audit` says when `sidecar_writers` is set: `exempt` by default, which
also hides a hand-edited sidecar committed by an agent, or `command`); `W761` one set a human-only status. A commit is agent-made when it carries a `Syscribe-Actor` trailer (and no
`Syscribe-As: human`) or its author matches `actors`. `W762` reports a malformed `[agents]` entry. All are
warnings: gate them with `validate --deny W760,W761`. `W323` (a PlanningItem finding) reports a reserved question
whose answer an agent wrote: `answeredBy` matches `actors`, or the commit that last changed the answer is
agent-made by the same rule. An answer git cannot attribute (uncommitted, not versioned) raises nothing.

## OPTIONS
    --json    Machine-readable output (schemaVersion 1.0).

## EXAMPLES
    syscribe -m model/ policy
    syscribe -m model/ --by agent-1 policy --json

## SEE ALSO
    agent-guide, guard, claim, validate, log, set
