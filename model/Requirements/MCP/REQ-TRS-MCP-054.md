---
type: Requirement
id: REQ-TRS-MCP-054
name: "Tool profiles chosen by --tools or [mcp] tools limit the advertised tools; a call to an unadvertised tool is refused with how to enable it"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: ADR-SYS-MCP-003
tags:
  - mcp
  - token-budget
---

`syscribe mcp` shall advertise in `tools/list` only the tools selected by `--tools <spec>`, or
by `[mcp] tools` in `.syscribe.toml` when the flag is absent, where `<spec>` is a
comma-separated list of the profiles `core`, `standard` and `all`, tool group names and tool
names; with neither set it shall advertise every tool.

## Behaviour

- `core`, `standard` (`core` plus `planning`) and the groups `planning`, `evidence`,
  `variability`, `diagrams`, `overview` and `admin` are fixed in code and listed by `tool_help`
  and `syscribe help mcp`. Every tool belongs to exactly one group.
- `tool_help` and `reload` are advertised under every spec. `--read-only` removes the write
  tools from whatever the spec selects (REQ-TRS-MCP-023).
- A `tools/call` for a tool of the server that the spec does not select returns a tool error
  (`isError: true`) naming the tool's group and the `--tools` value or `[mcp] tools` entry that
  would enable it. The tool is not run.
- The `initialize` instructions and `--print-instructions` name only advertised tools, and,
  when the spec is not `all`, state that `tool_help` lists the others.
- An unknown name in `--tools` ends start-up with exit code 1 and a message listing the valid
  names. An unknown name in `[mcp] tools` is reported on stderr, and the server advertises
  every tool.

## Rationale

Cursor sends at most 40 tools to the agent and VS Code at most 128 across all servers; with 85
tools the client, not the user, decides which survive. Copilot CLI on a model without tool
search loads every definition each session (GH #621). A profile lets the user choose the
26–33 tools they need for about 4–6k tokens, while each tool keeps its own schema, annotations
and per-tool client permissions (ADR-SYS-MCP-003, measure 3).
