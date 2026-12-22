---
type: Requirement
id: REQ-TRS-MCP-052
name: "tools/list sends compacted input schemas: no $schema member, no null type unions, no width-only number formats, no boolean schemas"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: ADR-SYS-MCP-003
tags:
  - mcp
  - token-budget
---

`syscribe mcp` shall pass every tool `inputSchema` through one compaction step before it sends
`tools/list`, so that no advertised schema contains a `$schema` member, a `"null"` member in a
`type` array, a `format` value that only names an integer or float width, or a boolean schema at
any depth, `$defs` included.

## Behaviour

- `"type": ["T", "null"]` is sent as `"type": "T"`, and an `anyOf`/`oneOf` branch
  `{"type": "null"}` is dropped (a single remaining branch replaces the `anyOf`). The tool still
  accepts an explicit `null` for that argument, with the same effect as omitting it.
- `"default": null` is removed: it restates that the argument is optional.
- `format` values `uint`, `uint8`, `uint16`, `uint32`, `uint64`, `int32`, `int64`, `float` and
  `double` are removed; `minimum`, `maximum`, a non-null `default` and `enum` are kept.
- A boolean schema `true` is sent as `{}`; `false` as `{"not": {}}`.
- Every tool built with the `#[tool]` macro gets the step without per-tool code.
- The arguments a tool accepts are unchanged.

## Rationale

The `$schema` member alone is 4,731 of the 78,299 characters of today's list and carries no
information: MCP defaults `inputSchema` to JSON Schema 2020-12. The three rules together save
about 7,300 characters (ADR-SYS-MCP-003, measure 1). The boolean-schema rule extends
REQ-TRS-MCP-043 into `$defs`, where `change_impact` still sends `true`.
