---
type: PlanningItem
id: PI-HARNESS-004
name: "Step 1: code-to-model lookup (owners, CLI and MCP)"
status: done
itemType: task
parent: PI-HARNESS-001
achieves: [REQ-TRS-HARNESS-004]
evidence:
  - ref: TC-TRS-HARNESS-004
  - path: "repo:crates/syscribe-model/src/code_owners.rs"
tags:
  - agents
  - cli
  - mcp
---

`code_owners` (syscribe-model) resolves the query and every `implementedBy:`/`sourceFile:` entry through
`trace_code::entry_rel` and `trace_code::names`, the same rules as `W023` and `trace-code`. CLI `owners`, MCP tool
`owners` (read-only).

Named `owners` rather than `code-trace`, which differs from `trace-code` (the opposite question) only in word order.
