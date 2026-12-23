---
type: Requirement
id: REQ-TRS-RECUR-001
name: "recurs: shall accept a single-unit ISO 8601 period or an equivalent word, in a short or full form, and a malformed value shall be E780"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
---

`recurs:` **shall** be accepted on `TestCase`, `PlanningItem`, `ReviewRecord` and on an element
of a user type whose `[types.<Name>]` declaration sets `recurs = true`, as a string (the period)
or a map with keys `every` (required), `on`, `since`, `grace`, `lead` and `until`, with the
meanings of `ADR-SYS-RECUR-001` D2 and D3.

- A period **shall** be `P<n>D`, `P<n>W`, `P<n>M` or `P<n>Y` with `n` ≥ 1, or one of the words
  `daily`, `weekly`, `monthly`, `quarterly`, `yearly`, `annually`,
  `every <n> day(s)|week(s)|month(s)|year(s)`, each equal to the duration D2 lists.
- Adding a month or year period **shall** clamp to the last day of the target month and
  **shall** be computed from the anchor date, not from a previously clamped date.
- A value outside this grammar, an `on:` that does not fit the period's unit, a `since`/`until`
  that is not `YYYY-MM-DD`, or an `until` before `since` **shall** raise `E780` in `validate`
  without `--as-of`.
- `recurs:` on any other built-in type **shall** raise `W047`; on a user type without
  `recurs = true` it **shall** raise `W771`.

**Acceptance criteria:** `P6M`, `every 6 months` and `{every: P1Y, on: "03-01"}` validate with 0
findings; `P1Y6M`, `P0D`, `fortnightly` and `{every: P1W, on: "03-01"}` each raise one `E780`;
`2026-01-31 + P1M` is `2026-02-28` and `2026-01-31 + P2M` is `2026-03-31`.
