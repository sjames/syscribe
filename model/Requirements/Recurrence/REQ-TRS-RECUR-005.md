---
type: Requirement
id: REQ-TRS-RECUR-005
name: "syscribe due shall list every recurring and expiring element with its last done date, next due date and state as of a calendar date"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
  - cli
---

`syscribe due` **shall** accept `--as-of YYYY-MM-DD` (default: the local calendar date; `today`
accepted), `--within <period>`, `--type <T>` (repeatable), `--config C`, `--overdue`, `--json` and
`--format text|json|ics`, and **shall** list each recurring element and expiry date with its last
done date and the source of that date, its next due date, its state (`overdue`, `due`, `soon`,
`ok`, `never`, `failing`, `expired`, `expiring`, `ended`) and the days left, sorted by due date.

- With `--config C` an element the Configuration deselects **shall not** be listed.
- With `--overdue` the command **shall** exit 2 when any element not in draft status is
  `overdue`, `never` or `expired`, and 0 otherwise.
- `--format ics` **shall** write one iCalendar (RFC 5545) `VTODO` per element with `DUE` set to the
  next due date and an `RRULE` when the recurrence is representable.
- The MCP server **shall** expose a read-only `due` tool returning the `--json` shape.

**Acceptance criteria:** `due --as-of 2026-12-23` on the extended `examples/life/` model lists the
smoke-alarm test as `soon`, the passport as `expiring` and the bike service as `ok`, each with its
date; `due --as-of 2027-06-01 --overdue` exits 2.
