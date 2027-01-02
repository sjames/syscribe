# Agent harnesses: Claude Code, AGENTS.md and Cursor

Syscribe does not run agents. It is the memory and the rulebook that agent harnesses (Claude Code, Codex, Cursor
and editor agents) plug into (GH #485, `ADR-SYS-HARNESS-001`). This page sets up a project so that every harness:

- reads instructions generated from the model, so they never drift from it;
- is stopped before an agent edits a file the project protects;
- cannot commit such a change behind the project's back;
- starts each task with one briefing and checks the code it is about to change.

The setup has five parts:

| Part | Command | What it gives |
|---|---|---|
| Instructions | `agent-guide --harness <h> --write` | the guide block, and each harness's own configuration |
| Edit guard | `guard --hook claude-code` | Claude Code refuses a Write/Edit to a protected path |
| Commit backstop | `check-staged --install-hook` | git refuses an agent's commit of a protected path, for every harness |
| Briefing | `context <PI>` | what to read before starting a PlanningItem, hazards included |
| Code lookup | `owners <path>` | what a file serves, and which tests to run after changing it |

## The policy

Everything below enforces the project's `[agents]` table in `model/.syscribe.toml` (`syscribe help policy`):

```toml
[agents]
protected_paths = ["model/Safety/**", ".syscribe/**"]   # agents may not write these
actors = ["agent-*"]                                    # git authors that are agents
claim_ttl = "8h"                                        # a claim expires this long after claimedAt
```

An agent names itself with `--by <agent>` on syscribe's writing commands, and its commits carry a
`Syscribe-Actor: <agent>` trailer (`--commit` writes it). A person uses `--as-human`, or commits under their own
name. An agent never counts as a person.

## Generate each harness's configuration

```bash
syscribe -m model/ agent-guide --harness claude-code             # print the files; writes nothing
syscribe -m model/ agent-guide --harness claude-code --write     # CLAUDE.md + .claude/settings.json
syscribe -m model/ agent-guide --harness agents-md --write       # AGENTS.md
syscribe -m model/ agent-guide --harness cursor --write          # .cursor/rules/syscribe.mdc
syscribe -m model/ agent-guide --harness claude-code --harness cursor --check
```

`--harness` may be repeated. The files go in the project directory, which is the repository root (else the working
directory when it holds the model). Nothing is written outside it. `--write` plans every file first. If one of them
cannot be written, nothing is written. Writes go through syscribe's write layer:

- `--dry-run` lists the files and writes nothing;
- an agent's run (`--by`) is refused on a protected path.

`init --harness <h>` does the same when it creates a model.

### Claude Code

`claude-code` writes two files:

- **`CLAUDE.md`**: the guide region, between `<!-- syscribe:agent-guide -->` markers. Text outside the region is
  never touched.
- **`.claude/settings.json`**: two hooks. The `PreToolUse` hook guards file edits. The `SessionStart` hook checks
  for drift each time a session starts:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Edit|Write|NotebookEdit",
        "hooks": [
          {"type": "command", "command": "syscribe -m \"$CLAUDE_PROJECT_DIR/model/\" guard --hook claude-code", "timeout": 10}
        ]
      }
    ],
    "SessionStart": [
      {
        "hooks": [
          {"type": "command", "command": "syscribe -m \"$CLAUDE_PROJECT_DIR/model/\" agent-guide --harness claude-code --check", "timeout": 60}
        ]
      }
    ]
  }
}
```

**The file is merged, never replaced.** Syscribe parses your `settings.json` and changes only its own two hooks:

- syscribe's hooks are recognised by their command (`syscribe … guard --hook claude-code`,
  `syscribe … agent-guide … --check`);
- a group that holds only syscribe's hook is replaced in place;
- a syscribe hook inside one of your groups is taken out of it, and your hooks stay;
- every other setting, every other hook and your key order stay as they were.

A file that is not a JSON object, or whose `hooks` is not shaped as Claude Code reads it, is refused and left
unchanged. When the hooks are already current, the file is not rewritten.

**Why `syscribe` on `PATH`.** The hooks call `syscribe` by name and find the model through
`$CLAUDE_PROJECT_DIR`, so the checked-in file works on every collaborator's machine. An absolute path to one
machine's binary would break everywhere else, and `--check` would then report the file as stale on every other
machine. `--write` warns when `syscribe` is not on `PATH`.

**What the guard does.** `guard --hook claude-code` reads the hook input and checks the file path of a Write, Edit
or NotebookEdit against `protected_paths`. It decides as follows:

- a protected path is denied with the rule and the glob;
- any other path is allowed, without printing anything;
- input or configuration it cannot read blocks the call (it fails closed).

It reads only `.syscribe.toml`, so it is fast. See `syscribe help guard`.

**What the session-start check does.** When the model changes what the guide says, `CLAUDE.md` or the hooks become
stale. The check then exits 1 and names the stale file at the start of the session. Regenerate with
`agent-guide --harness claude-code --write`.

### AGENTS.md (Codex and other readers)

`agents-md` writes the guide region of `AGENTS.md`, the same region as `agent-guide --write AGENTS.md`. Codex reads
`AGENTS.md`, and so do the other tools that follow that convention. These harnesses have no hook that syscribe
configures, so the commit backstop is what enforces `protected_paths` for them.

### Cursor

`cursor` writes `.cursor/rules/syscribe.mdc`, an always-applied project rule:

```text
---
description: Syscribe model guide for this project (id prefixes, element types, the checks to run before work is done, and how to change the model safely), generated by syscribe agent-guide
alwaysApply: true
---

<!-- syscribe:agent-guide -->
…
<!-- /syscribe:agent-guide -->
```

Syscribe generates the whole file. A file at that path that syscribe did not write (one without the guide region) is
never overwritten.

**Cursor's hooks are not generated yet.** `ADR-SYS-HARNESS-001` asks for each hook adapter to be checked against the
harness's current documentation when it is built, and Cursor's hook contract has not been confirmed. Until it is,
the commit backstop is what stops a Cursor agent from committing a protected file.

## The commit-time backstop

```bash
syscribe -m model/ check-staged --install-hook
```

This installs two git hooks (wherever `core.hooksPath` puts them):

- `pre-commit`: `check-staged` validates what is staged. It also names the staged protected paths, but does not
  refuse them, because git has not written the commit message yet.
- `commit-msg`: `check-staged --commit-msg <file>` refuses an agent's commit of a protected path.

The commit-msg check refuses a commit when both of these hold:

1. **The commit is an agent's**, by the same rule (the same code) as the `W760` history audit:
   - the message has a `Syscribe-Actor` trailer, or
   - the author name (`GIT_AUTHOR_NAME`, else `git var GIT_AUTHOR_IDENT`) matches `[agents] actors`,
   - unless the message says `Syscribe-As: human`.
2. **A staged path is protected.** Any added, changed or deleted path in the repository counts, matched in both
   spellings: relative to the repository (`model/Safety/X.md`) and relative to the model (`Safety/X.md`). The
   evidence sidecar is exempt in the same way as in the audit (`sidecar_writers`, `sidecar_audit`).

```text
$ git commit -m "Tighten the interlock" -m "Syscribe-Actor: agent-claude"
check-staged: refusing this commit: it is an agent's (its message carries `Syscribe-Actor: agent-claude`) and it changes 1 protected path(s):
  model/Safety/Interlock.md — refused by [agents] protected_paths (`model/Safety/**`)
A person commits these changes: with their own author identity (one that does not match [agents] actors) and no `Syscribe-Actor` trailer, or with a `Syscribe-As: human` trailer (what `--as-human` records). An agent leaves them for a person: unstage them (`git restore --staged <path>`) and commit the rest.
```

A person's commit is never refused. This is the backstop for every harness: it covers one with no hooks, and a
change made through a shell, which `guard` does not parse. If you already have your own hooks, `--install-hook`
leaves them alone. It prints the line to add to them instead, still installs the other hook, and exits 1. If
`syscribe` is not on `PATH`, each hook says so and lets the commit through.

A commit made with `git commit --no-verify` skips every hook. `validate` still reports such a commit as `W760`, from
the git history; gate CI on it with `validate --deny W760`.

## The drift gate in CI

Each generated file has a check that exits 1 when the file is missing or stale. Add one line per file to CI:

```bash
syscribe -m model/ agent-guide --check CLAUDE.md
syscribe -m model/ agent-guide --check .claude/settings.json
syscribe -m model/ agent-guide --check AGENTS.md
syscribe -m model/ agent-guide --check .cursor/rules/syscribe.mdc
```

`--write <file>` and `--check <file>` handle each kind of file by its name:

- a `settings.json` is merged;
- an `.mdc` file is generated whole;
- any other file gets the guide region.

`agent-guide --harness <h> --check` checks all of a harness's files at once.

## Starting a task: `next` and `context`

```bash
syscribe -m model/ next                       # the next unclaimed, unblocked PlanningItem
syscribe -m model/ claim PI-X-001 --by agent-claude
syscribe -m model/ context PI-X-001           # the briefing
```

`next --json` marks each candidate with a `kind`: `work` for a leaf, `close` for a composite whose steps are all
`done` (run `done <PI>` to close it, or add steps). Each item it does not offer carries a `kind` too (`status`,
`claimed`, `openSteps`, `blocked`, `waitingOnPerson`); an orchestrator should branch on `kind`, not on the prose
`reason` (GH #604).

### Which item comes first: priority

`next` offers the most pressing item first (GH #622, `ADR-SYS-PLANITEM-002`), so two harnesses on one model
choose the same item. A PlanningItem may set `priority: urgent | high | medium | low` (GitHub's default
Priority field; absent ranks as `medium`, another value is `E729`):

```bash
syscribe -m model/ set PI-REL-012 priority=urgent
syscribe -m model/ list PlanningItem --priority urgent,high
```

The candidates are sorted by **effective** priority, then unclaimed `in_progress` work, then id. The effective
priority is the highest own priority of the item and of every open item that waits on it, directly or
transitively:

- an open PlanningItem named in a waiting item's `blockedBy:`;
- an open step of a composite (the composite waits on its steps, and `next` offers the steps);
- the open PlanningItem whose `achieves:` names an unmet blocker that is not a PlanningItem, such as an
  undecided ADR.

A met blocker and a cited question (`PI-X#Q1`) raise nothing. So when an urgent bug is blocked by a low
refactoring whose one open step has no priority, `next` offers that step first, marked
`[todo, urgent, raised by PI-REL-012]`; `next --json` gives `priority: null`, `effectivePriority: "urgent"`,
`raisedBy: "PI-REL-012"` and `raisedVia: ["PI-REL-012", "PI-REL-007"]`. Nothing is written: once the bug is
done, the step is `medium` again. Priority changes only the order, never which items are offered, and has no
effect on claims, `W311` or `done`. Set it on the item that matters; never copy it onto its blockers.
`steps`, `show` and `context` show the own and effective priority and what raised it.

For a PlanningItem, `context` gives one bounded briefing. On top of the item's own state, it adds:

- **Acceptance**, first: the item's acceptance criteria, each with its state (`met`, `waived`, `unmet`), so the
  agent sees what the item must deliver at the start and after a context reset.
- **Requirements**: each `achieves:` requirement's full text, its `breakdownAdr`, and its `derivedFrom` ancestors,
  nearest first.
- **Why**: what those requirements protect and why they are shaped as they are. Each safety or cybersecurity
  goal behind an achieved requirement (its own `derivedFromSafetyGoal`/`derivedFromCybersecurityGoal`, or that of
  a `derivedFrom` ancestor) with its text, integrity level and `safeState:`; the hazardous events or threats
  behind the goal, one line each; and the *Decision* section of each `breakdownAdr`, when it fits.
- **Ancestors**: the ancestors' text, when it fits.
- **Design**: the elements that satisfy those requirements, with their `implementedBy:` paths.
- **Hazards**, most pressing first:
  - the claim lease (live, expired or undated, with when it expires);
  - the `implementedBy:` paths the agent may not edit;
  - suspect links (`W090`) touching any of these elements.

Each section has its own share of `--max-bytes`, so a long requirement text cannot crowd out the hazards. Whatever
was cut is named in the truncation notice. The MCP `context` tool returns the same data.

The model is the memory that outlives a session. After a context reset, the agent re-reads `context <PI>`.
Decisions go into `question.add` on the item and into amendments, not into the chat.

## Before changing code: `owners`

```bash
syscribe -m model/ owners crates/x/src/lib.rs      # also a directory or path#symbol
syscribe -m model/ guard crates/x/src/lib.rs       # may an agent write it?
```

`owners` lists the design elements whose `implementedBy:` names the path, the requirements they satisfy, and the
tests that verify them, which are the tests to run after the change. The MCP `owners` tool returns the same.

## Claims expire

A claim lasts `[agents] claim_ttl` (default `24h`) from `claimedAt`. An expired claim no longer holds the item:

- `next` offers the item again;
- `W311` stops counting it as active work;
- another agent's `claim` takes it over, and says so.

To keep a long task, an agent re-runs `claim`, which refreshes the lease. `context` shows the lease under hazards.

## Finishing: `done`

```bash
syscribe -m model/ done PI-X-001     # exit 0: ready; exit 2: what is still missing
```

`done` runs the whole gate:

- steps, questions and blockers;
- evidence;
- `validate`, gates and `trace-code`;
- `[agents] require_before_done`.

It never bypasses a status the policy reserves for a person. In that case it reports a handoff.

### Acceptance criteria

An item that asks for several things lists them, before the work starts, as `acceptance:` criteria
(GH #624, `ADR-SYS-PLANITEM-003`). The agent then records each piece of evidence against the criterion it
proves:

```bash
syscribe -m model/ set PI-X-001 acceptance.add text="Each PduR service has an L1 TestCase"   # allocates A1
syscribe -m model/ set PI-X-001 evidence.add ref=TC-X-011 criterion=A1
syscribe -m model/ set PI-X-001 evidence.add path=README.md criterion=A3 rationale="moves to PI-X-009"  # a waiver
```

`done` adds an `acceptance` check that lists each unmet criterion, and `validate` raises `E737` for a done item
with one. With `[agents] require_before_done = ["evidence"]`, an agent cannot set the item `done` while a
criterion is unmet. This is the harness practice of a feature list the worker only marks: under the `[agents]`
policy an agent may add a criterion but may not remove or reword one. If a criterion cannot be met as written,
the agent records a question (`question.add`) or a waived evidence entry, and a person decides. A product
obligation belongs in a `Requirement` the item `achieves:`, not in a criterion.

## See also

- `syscribe help agent-guide`, `help guard`, `help check-staged`, `help context`, `help owners`, `help policy`
- [LLM-Assisted Modeling](llm-workflow.md)
- [CLI reference: the agent policy](../cli/index.md#the-agent-policy-agents-and-policy)
