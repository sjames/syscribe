# agent-guide — a project-specific instruction block for agents, generated from the model

## SYNOPSIS
    syscribe -m <root> agent-guide [--format markdown|json] [--sections ids,types,gates,rules]
        [--write <file> | --check <file>]
    syscribe -m <root> agent-guide --harness claude-code|agents-md|cursor... [--write | --check]

## DESCRIPTION
Prints the guidance a script or LLM agent needs to edit *this* model safely, built from the
loaded model and `.syscribe.toml` so it cannot go stale the way a hand-written instruction file does:

- **ids** — the id prefix of each type in use (plus any extra `[ids.prefixes]`) and the `next-id` command for it;
- **types** — per lifecycle type: the status vocabulary, the required fields, and the commands that act on it;
- **gates** — the exact `validate` commands to run (one per `[profiles.<name>]`), and the `[gates]` they enforce, each of which must exit 0 before work is called done, and the `[planning]` evidence gates that are switched on (`require_testcase_evidence` → `W319`, `require_commit_evidence` → `W321`, `check_commit_paths` → `W320`) and `[traceability] require_amendments` (→ `W324`) and `require_reviewed_links` (a link you add needs a person's review), `syscribe trace-code` when a `[traceCode]` table is present and its `validate = true` gate (→ `W326`/`W327`), with the command that satisfies each;
- **rules** — safe mutation: `next-id`/`template` for new elements, `set`/`move`/`claim`/`release` instead of hand edits, `--dry-run` previews, citing a requirement item by its anchor (`REQ-X#slug`) rather than its number, writing a design value as a value reference `{{Elem.attr}}` rather than copying the number (and, with `[references] knockout` on, making sure a check reads a value it cites — `W333`), amending (`set <id> amendment.add`) rather than silently editing an accepted ADR or approved Requirement, checking requirement wording with `req-lint` and defining a precise project word as a `Term` rather than waiving it (and, with `[reqLint] human_waivers` on, that a lint waiver is a person's), design before code (the element whose `implementedBy:`/`sourceFile:` names new code comes first; `trace-code` lists what nothing names), that a question with `answerBy: human` is a person's to answer, and — only in a model with `importedFrom:` packages — never to edit a file under one: `set`/`applies-when` write the imported requirement's overlay, its text changes in the source and is re-imported, and a stale overlay (`W570`) is re-reviewed with `overlay show` and then `overlay accept`ed, and — only with `[results] transfer` on — that a verdict marked `transferred from CONF-A` was recorded on another product, how to ask why (`results transfer --config <C>`), `transferable: false`, and that `W618` is a model gap or a flaky test, and — only when the model declares `[syscribe] requires` — to check `syscribe capabilities --json` `modelFormat` before writing a field, type, config key or value form a release added, and to list its name in `requires` (`W329` otherwise), and — only in a model with a `sysmlSubmodel: true` package — that the elements of those packages are read from `.sysml` files and changed by editing that text (never a `.md` file, `set`, `move` or an MCP write tool), how `satisfy 'REQ-X';` and the `@Syscribe…` annotations are written, and to run `validate` after each edit (`W541` a parse error, `W543` what was read and not kept);
- **policy** — the project's `[agents]` rules in plain words (e.g. `human_only_answers`: only a person answers questions), when it has any.

The output is deterministic (no timestamps, no tool version), so it only changes when the
model or `.syscribe.toml` does. The Markdown block is wrapped in
`<!-- syscribe:agent-guide -->` … `<!-- /syscribe:agent-guide -->`.

**`--write <file>`** replaces only that region of `<file>` (creating the file, or appending the
region when it has none); everything outside the markers is never touched. Damaged or repeated
markers are refused. **`--check <file>`** exits 1 when the region is missing or out of date, for CI.
The MCP server's `initialize` instructions are generated from the same data
(`syscribe mcp --print-instructions`).

**Harness configuration** (GH #485, `ADR-SYS-HARNESS-001`). `--harness <h>` (repeatable) generates the
files a harness reads, under the project directory (the repository root, else the working directory
when it holds the model; nothing is written outside it):

| Harness | Files |
|---|---|
| `claude-code` | `CLAUDE.md` (the region) and `.claude/settings.json`: a `PreToolUse` hook, matcher `Edit\|Write\|NotebookEdit`, running `syscribe -m "$CLAUDE_PROJECT_DIR/<model>/" guard --hook claude-code` (timeout 10 s), and a `SessionStart` hook running `agent-guide --harness claude-code --check` (the drift gate, timeout 60 s) |
| `agents-md` | `AGENTS.md` (the region), read by Codex and the other AGENTS.md readers |
| `cursor` | `.cursor/rules/syscribe.mdc`: front matter `description` and `alwaysApply: true`, then the region |

Without `--write`/`--check` it prints the files, the git backstop line and the CI lines, and writes
nothing. `--write` writes them all, or none: every file is planned and cleared by the agent
`protected_paths` guard first (with `--by`), and `--dry-run` writes nothing. `--check` exits 1 naming
each file that is missing or stale.

- **`settings.json` is merged, never replaced.** syscribe's own hooks are recognised by their command
  (`syscribe … guard --hook claude-code`, `syscribe … agent-guide … --check`) and added or replaced;
  every other setting and hook, and the key order, stay as they were. A file that is not a JSON object,
  or whose `hooks` is not shaped as Claude Code reads it, is refused and left unchanged.
- **The hooks call `syscribe` on `PATH`** and find the model through `$CLAUDE_PROJECT_DIR`, so the
  checked-in file works on every machine; `--write` warns when `syscribe` is not on `PATH`.
- **A Cursor rule** syscribe did not write (no guide region) is never overwritten. Cursor's own hooks
  are not generated yet; the git `commit-msg` hook (`check-staged --install-hook`) is the backstop for
  any harness.

`--write <file>` and `--check <file>` work on each kind by its name, so CI can gate every generated file:
`agent-guide --check CLAUDE.md`, `--check AGENTS.md`, `--check .claude/settings.json`,
`--check .cursor/rules/syscribe.mdc`. `init --harness <h>` does the same when it creates a model.

## OPTIONS
    --format markdown|json   Markdown block (default) or the structured guide (schemaVersion 1.0).
    --sections <list>        Comma-separated subset of ids, types, gates, rules (default: all).
    --write <file>           Update the marked region of <file> in place (a settings.json is merged, an .mdc
                             rule generated whole).
    --check <file>           Fail (exit 1) if <file> differs from what would be generated.
    --harness <h>            claude-code, agents-md or cursor (repeatable): print that harness's files;
                             with --write write them, with --check check them.

## EXIT CODES
    0  printed / written / up to date
    1  usage error, unknown section or harness, unreadable, damaged or refused file, or a stale file
       under --check

## EXAMPLES
    syscribe -m model/ agent-guide
    syscribe -m model/ agent-guide --write CLAUDE.md
    syscribe -m model/ agent-guide --check CLAUDE.md          # in CI
    syscribe -m model/ agent-guide --format json --sections types
    syscribe -m model/ agent-guide --harness claude-code                 # print CLAUDE.md block + hooks
    syscribe -m model/ agent-guide --harness claude-code --write         # write CLAUDE.md, merge .claude/settings.json
    syscribe -m model/ agent-guide --harness cursor --harness agents-md --write

## SEE ALSO
    mcp, help, template, next-id, validate, guard, check-staged, init
