---
type: Requirement
id: REQ-TRS-HARNESS-006
name: "agent-guide generates each harness's configuration (Claude Code, AGENTS.md, Cursor) and --check gates every generated file"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - agents
---

`syscribe agent-guide --harness claude-code|agents-md|cursor [--write | --check]` shall generate the configuration
each harness reads, from the same guide as the instruction block (`ADR-SYS-HARNESS-001` decision 4):

1. {#claude-code} `claude-code`: the `CLAUDE.md` guide region, and `.claude/settings.json` holding a `PreToolUse`
   hook (matcher `Edit|Write|NotebookEdit`) running `syscribe -m "$CLAUDE_PROJECT_DIR/<model>" guard --hook
   claude-code` with a short timeout, and a `SessionStart` hook running `agent-guide --harness claude-code --check`
   (the drift gate). The command names `syscribe` on `PATH`; `--write` warns when it is not on `PATH`.
2. {#merge} `.claude/settings.json` shall be merged, never replaced: the existing JSON is parsed, only syscribe's own
   hook entries (recognised by their command) are added or replaced, and every other key, hook and the key order are
   kept. A file that does not parse, or whose `hooks` is not shaped as Claude Code reads it, is refused, unchanged.
3. {#agents-md} `agents-md`: the guide region of `AGENTS.md`.
4. {#cursor} `cursor`: `.cursor/rules/syscribe.mdc`, front matter `description` and `alwaysApply: true` followed by the
   guide region; a file there that syscribe did not write is never overwritten.
5. {#check} `--check` shall exit `1` naming each generated file that is missing or out of date, `0` when all are
   current. `--write <file>` and `--check <file>` shall handle a `settings.json` and an `.mdc` file by kind, so CI can
   gate each file with `agent-guide --check <file>`.
6. {#writes} Without `--write` or `--check` the files are printed and nothing is written. Writes go through `fsio`, so
   `--dry-run` and the agent `protected_paths` guard apply, and never leave the project directory: the repository
   root, else the working directory when it holds the model. `init --harness <h>` passes through.

(GH #485.)
