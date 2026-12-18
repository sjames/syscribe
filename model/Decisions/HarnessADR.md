---
type: ADR
id: ADR-SYS-HARNESS-001
name: "Syscribe is the rulebook other agent harnesses plug into: guard hooks, claim leases, generated harness config and code-to-model lookup"
status: accepted
tags:
  - agents
  - cli
  - mcp
---

## Context

Agents reach a Syscribe model through several harnesses: Claude Code, Codex, Cursor and editor agents.
Syscribe already holds the state and the rules they need:

- the `PlanningItem` work queue, with `claim`/`release`;
- `next`, which picks the work, and `done <PI>`, the gate before an item may be called done (GH #485, 0.61);
- `context`, a bounded briefing;
- the `[agents]` policy (`ADR-SYS-AGENTPOLICY-001`), enforced by the CLI and MCP writers;
- `check-staged`, which checks what a commit touches;
- `agent-guide`, which generates the instruction block.

GH #485 asks how any harness can use these the same way, instead of each project wiring them by hand.

Three gaps remain:

1. **Unchecked file edits.** A harness's own file tools (Write, Edit) do not go through the guarded-write engine, so
   `protected_paths` is not enforced on them.
2. **Abandoned claims.** A claim lasts until someone runs `release`, so an agent that stops mid-task blocks the item
   for everyone.
3. **Hand-written harness config.** The hooks and instructions each harness needs are written by hand and drift from
   the model.

An agent editing code also cannot ask which requirements a file serves. `trace-code` answers only the reverse
question: which code nothing names.

## Decision

1. **One harness-neutral check, with an adapter per harness.**
   - `syscribe guard <path>…` answers "may an agent write these files?" from `[agents] protected_paths`. This is the
     same rule the guarded-write engine applies. It exits 0 to allow; otherwise it exits 1 with the reason.
   - `syscribe guard --hook <harness>` reads that harness's pre-tool hook input from stdin, extracts the file paths of
     a write, and answers in the harness's own format.
   - Claude Code's `PreToolUse` hook (Write, Edit, NotebookEdit) is first. Cursor, and any harness with a comparable
     before-tool hook, follow. Each hook contract is checked against the harness's current documentation when its
     adapter is built.
2. **File paths only; the commit is the backstop.**
   - `guard` does not parse shell commands. A shell line cannot be parsed completely: variables, scripts and pipes
     escape any parse, so checking them would give false assurance.
   - A protected file changed through a shell, or by a harness with no hooks, is caught when an agent commits it, by
     `check-staged --commit-msg <file>`, which `check-staged --install-hook` installs as a git `commit-msg` hook
     beside the pre-commit hook. It refuses the commit when both hold:
     - the commit is an agent's: a `Syscribe-Actor` trailer, or an author name matching `[agents] actors`, unless the
       message says `Syscribe-As: human`. This is the rule of the `W760` history audit, and the same code;
     - a staged path is protected, matched as `guard` and the guarded-write engine match it.
   - The check runs at `commit-msg`, not `pre-commit`, because only then does git know the message. A person's commit
     is never refused. The pre-commit check only names the staged protected paths.
   - A commit made with `--no-verify` skips the hooks; the `W760` audit still reports it from the history.
   - Model edits made through syscribe's MCP tools are already checked by the guarded-write engine.
   - *Correction (2026-12-18, owner decision on GH #485):* this decision first named `check-staged` as a
     pre-commit hook. That check validated the staged model and never applied `protected_paths`, so the backstop did
     not exist until the commit-msg check was added in step 2.
3. **Claims expire.**
   - `[agents] claim_ttl` (default `24h`) is measured from the existing `claimedAt`.
   - An expired claim no longer holds the item in `next`, counts as active work for `W311`, or blocks another agent's
     `claim`. That `claim` takes it over and says so.
   - `release` and same-claimant re-claims are unchanged. There is no new field.
4. **Harness configuration is generated from the model.**
   - `agent-guide` keeps writing the instruction block, and also generates for each supported harness:
     - **Claude Code:** the `CLAUDE.md` block, plus `.claude/settings.json` with a `PreToolUse` hook running
       `guard --hook claude-code` and a `SessionStart` hook running the drift check. The file is merged: only
       syscribe's own hooks, recognised by their command, are added or replaced. The hooks call `syscribe` on `PATH`
       through `$CLAUDE_PROJECT_DIR`, so the checked-in file works on every machine. `check-staged` is a git hook,
       not a Claude Code one: it is installed by `check-staged --install-hook`;
     - **Codex and other `AGENTS.md` readers:** `AGENTS.md`;
     - **Cursor:** a `.cursor/rules/syscribe.mdc` rule file. Its hook wiring waits until Cursor's hook contract is
       confirmed (decision 1); until then the commit-msg hook is its backstop.
   - `agent-guide --check` is the drift gate, and the generated hook and CI configuration include it:
     `--check <file>` works on each generated file by its kind, so CI gates each with one line.
   - Syscribe prints or writes these files. It never changes a client's own configuration outside the project, in
     the same way `init` prints the `claude mcp add` line rather than running it.
5. **Code-to-model lookup.**
   - A read-only command, with a matching MCP tool, takes a source path or `path#symbol`. It returns:
     - the design elements whose `implementedBy:` names it, or names a directory above it;
     - the requirements those elements satisfy;
     - the TestCases that verify them, together with the TestCases whose `sourceFile:` names it.
   - It resolves paths exactly as `W023` and `trace-code` do.
6. **A richer `context`.**
   - The briefing for a `PlanningItem` gains:
     - the full text of each `achieves:` requirement, with its ancestors and `breakdownAdr`;
     - the elements that satisfy those requirements, with their `implementedBy:` paths;
     - the hazards: suspect links, and protected paths among those files.
   - Each section has its own byte budget, and truncation still names what was dropped.
   - The claim lease is a hazard too.
7. **Unchanged rules.**
   - Claiming stays a CLI action; MCP never sets `claimedBy`.
   - An agent identity never counts as a person for `answerBy: human` or `human_only_status`.
   - `done <PI>` reports a handoff and never bypasses the policy.
8. **Deferred: a passive log** of the finding codes and refusals agents hit.

## Consequences

- **The same rules in every harness.** A project gets them from one source, the model. Harnesses without hooks lose
  only the early warning: the commit hook still stops a protected-file change.
- **Hook formats are external contracts.** Each adapter needs a test against a recorded hook payload, and an update
  when the harness changes its format.
- **Leases end the deadlock.** An abandoned claim frees itself, at the cost that a slow agent can lose its claim after
  `claim_ttl`. It should re-claim, which refreshes `claimedAt`, if it works longer.
- **Agents can check before editing code.** With the code-to-model lookup, an agent can see which requirements and
  tests a file serves before changing it, and name the right tests to run afterwards.
