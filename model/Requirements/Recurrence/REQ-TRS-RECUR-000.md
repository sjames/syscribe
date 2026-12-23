---
type: Requirement
id: REQ-TRS-RECUR-000
name: "Recurring checks and expiry dates fall due again and are reported on an as-of agenda, without plain validate reading the clock"
status: draft
reqDomain: software
reqClass: stakeholder
tags:
  - recurrence
---

Syscribe shall let a model state that a check, task or review recurs at a period and that a date
expires, shall record when each occurrence was done, and shall report what is overdue, due within
a given window, or expired as of a given calendar date through a dedicated command, the MCP server
and `validate --as-of`, while the output of `validate` without `--as-of` shall depend on the
repository content alone.

## Rationale

Periodic proof tests (IEC 61508), calibration (ISO/IEC 17025), periodic reviews, servicing and
renewals are modelled once today and never fall due again. The owner decided on GH #638 that plain
`validate` stays clock-free and that overdue items are reported by `syscribe due` and
`validate --as-of`.
