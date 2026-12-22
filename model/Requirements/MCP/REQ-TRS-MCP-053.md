---
type: Requirement
id: REQ-TRS-MCP-053
name: "Tool descriptions stay within a character budget and a tool_help tool returns each tool's full help and schema on demand"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: ADR-SYS-MCP-003
tags:
  - mcp
  - token-budget
---

Every tool `description` sent in `tools/list` shall be at most 300 characters and every
property description at most 100 characters, and `syscribe mcp` shall advertise a read-only
tool `tool_help` that returns the full help entry and input schema of any tool of the server.

## Behaviour

- A description starts with what the tool returns and when to use it.
- The parameters `by`, `commit`, `reason`, `expect_hash`, `dry_run`, `config` and `repos` carry
  the same description in every tool that has them, defined once.
- `tool_help {}` lists every tool of the server, including tools outside the active profile
  (REQ-TRS-MCP-054), each with its group, whether it is advertised, and a one-line summary.
- `tool_help {tool: <name>}` returns that tool's entry of `prompts/help/mcp.md` and its input
  schema. An unknown name is a tool error listing the closest names.
- `tool_help` carries `readOnlyHint: true` and is advertised in every profile, also under
  `--read-only`.

## Rationale

Descriptions are 30,478 characters of today's list; 48 of the 85 run past 300 characters. The
detail beyond that is needed for an unusual call, not on every session, and
`prompts/help/mcp.md` already documents every tool. Claude Code's tool search matches the start
of a description, so a short, front-loaded one also helps deferring clients (ADR-SYS-MCP-003,
measure 2).
