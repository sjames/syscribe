---
type: Requirement
id: REQ-TRS-MCP-055
name: "A test holds tools/list within a byte budget, per profile and per tool"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: ADR-SYS-MCP-003
verificationMethod: test
tags:
  - mcp
  - token-budget
---

The test suite shall fail when the compact JSON of the `tools/list` result exceeds 48,000 bytes
for `all`, or 17,000 bytes for `core`, when `core` advertises more than 30 tools or `standard` more than 40 tools,
or when any one tool definition exceeds 2,600 bytes.

## Behaviour

- The test builds the list through the same path `tools/list` uses, compaction
  (REQ-TRS-MCP-052) included, without spawning a process.
- It also fails for a description over the limits of REQ-TRS-MCP-053 and for a schema that
  breaks REQ-TRS-MCP-052, naming the tool.
- Raising a limit is a change to this requirement and to the test, made in one reviewed commit.

## Rationale

The surface grew from 13 tools to 85 without a measure of its cost. A fixed budget makes a new
tool fit by trimming itself or another tool, and keeps the reduction of ADR-SYS-MCP-003 from
eroding. The `all` limit is the owner's tighter choice (ADR-SYS-MCP-003, owner decision 4); the
list measured 47,030 bytes when the limit was set.
