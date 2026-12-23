---
type: Requirement
id: REQ-TRS-RECUR-002
name: "The next due date shall float from the last completion, or follow a fixed calendar grid when on: is given, with grace, lead and until applied"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
---

For a recurring element, Syscribe **shall** compute the next due date from its done date
(`REQ-TRS-RECUR-003`) as `ADR-SYS-RECUR-001` D3 states:

- without `on:`, the next due date **shall** be the done date plus `every`; with no done date it
  **shall** be `since` when given and the as-of date otherwise (state `never`);
- with `on:`, the due dates **shall** be the grid of `every` steps on the `on:` point starting at
  `since`, and the next due date **shall** be the first grid point after the one the latest
  completion covers, a completion covering the latest grid point on or before its date plus
  `lead` (`lead` defaulting to `[due] within` and capped at one day less than `every`), so that an
  early completion counts for the upcoming grid point and a late one does not skip the next; with
  no completion the next due date **shall** be `since` when given, and the state `never` otherwise;
- an element **shall** be `overdue` when the as-of date is after the due date plus `grace`, `due`
  from the due date to the due date plus `grace`, `soon` when the due date is within the longer of
  `lead` and the run's window (`--within`, else `[due] within`, default `P30D`), and `ended` when
  the next due date is after `until`.

**Acceptance criteria:** a floating `P1Y` item done 2026-04-11 is due 2027-04-11, `soon` as of
2027-03-15, `due` as of 2027-04-20 with `grace: P30D`, `overdue` as of 2027-05-12; a fixed
`{every: P1M, on: "01", lead: P3D}` item completed 2026-11-29 is next due 2027-01-01.
