---
type: Requirement
id: REQ-TRS-HARNESS-002
name: "guard --hook claude-code blocks a Claude Code file write to a protected path and fails closed"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - agents
---

`syscribe guard --hook claude-code` shall read Claude Code's `PreToolUse` hook input from stdin, ignoring unknown
fields, and judge the file path of a write: `tool_input.file_path` for `Write`, `Edit` and `MultiEdit`, and
`tool_input.notebook_path` (else `file_path`) for `NotebookEdit`. Backslashes shall be read as `/` and a relative
path against the input's `cwd`; a path outside the repository is allowed. Any other `tool_name` shall exit `0` at
once.

1. {#deny} A protected path shall be denied by printing
   `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":…}}`
   on stdout and exiting `0`; the reason shall name the rule and the glob.
2. {#allow} An allowed path shall exit `0` with no output; the hook shall never answer `allow`.
3. {#fail-closed} Input it cannot judge (not a JSON object, no `tool_name`, a write tool with no path), an
   unreadable or unparseable `.syscribe.toml`, a missing model directory, or an unknown harness shall exit `2` with
   the reason on stderr, which blocks the call.
4. {#fast} The hook shall read only `.syscribe.toml`, never load the model.

Shell commands are not parsed (`ADR-SYS-HARNESS-001` decision 2). (GH #485, decision 1.)
