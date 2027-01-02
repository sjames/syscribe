---
type: Requirement
id: REQ-TRS-BIND-001
name: "bind writes one checked binding or selection into a Configuration, previewed first"
status: approved
reqDomain: software
reqClass: system
tags:
  - cli
  - ple
amendments:
  - date: 2027-01-02
    by: claude
    reason: 'GH #641: bind writes a selection that adds only configuration-validity errors, as ADR-SYS-CFGVAL-001 decision 7 and REQ-TRS-CFGVAL-005 #guard already require; the text said every new error refuses. Owner decision 2027-01-02: keep writing, and make the report and the help say so'
    ref: ADR-SYS-CFGVAL-001
    kind: clarification
---

`syscribe bind <Configuration> <feature | feature.parameter> <value>` and the MCP tool `bind` shall write one `parameterBindings:` value or `features:` selection into a Configuration, checked against the parameter's range, enumeration, unit, stage window and narrowing before anything is written (GH #418).

- The change is previewed on a candidate copy by the guarded-write engine; the checks are the validator's own, so the result is what `validate` would say. The report carries the value replaced and its source, the diff, and the errors and warnings added or resolved, each finding once.
- A change that adds an error is refused and nothing is written (CLI exit 1; the MCP tool reports `written: false`). A clean change is written by editing only the affected lines, reusing an existing entry's spelling; `--dry-run` (the MCP default) previews only.
- The configuration-validity errors of REQ-TRS-CFGVAL-005 (`E216`, `E217`, `E218`, `E219`, `E220`, `E244`) are the exception (GH #641): a change whose only new errors are of these codes shall be written (CLI exit 0). The CLI report shall list those codes in `validityErrors` and, in text form, shall state that the write was not refused and that the Configuration is invalid until a further change. `syscribe help bind` and the description of the MCP tool shall name the codes that do not refuse a write.
- An unknown target is refused with a suggestion. The CLI report has the published `bind` schema; the MCP tool returns the standard guarded-write result with the same `target`, `previous` and `stage`.
