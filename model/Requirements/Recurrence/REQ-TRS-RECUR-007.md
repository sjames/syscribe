---
type: Requirement
id: REQ-TRS-RECUR-007
name: "Recurrence shall keep suspect links, baselines and claim leases clock-free and order due recurring PlanningItems first within a priority in next"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-RECUR-000]
breakdownAdr: ADR-SYS-RECUR-001
tags:
  - recurrence
---

- `recurs:` **shall** be part of the suspect projection and the baseline seal; `completions:`
  **shall** be excluded from both, so appending an occurrence raises no `W090` and no baseline
  drift.
- `baseline show <BL> --due` **shall** evaluate the agenda as of the baseline's creation date.
- `next` **shall** offer a recurring PlanningItem only when it is `overdue`, `due`, `soon` or
  `never` at its as-of date (`--as-of`, default the local date), and **shall** order such items
  before non-recurring items of the same effective priority, without changing any priority.
- For a recurring PlanningItem, `done <PI>` **shall** check the current occurrence and print the
  `completion.add` command instead of `status=done`.
- The `[agents] claim_ttl` lease **shall** keep its current behaviour.

**Acceptance criteria:** adding a `completions:` entry to a TestCase-linked PlanningItem leaves
`suspect list` unchanged; of two `high` items, the overdue recurring one is offered first; a
recurring item next due in 90 days is not offered by `next`.
