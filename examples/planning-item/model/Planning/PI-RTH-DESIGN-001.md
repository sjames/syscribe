---
type: PlanningItem
id: PI-RTH-DESIGN-001
name: "Design RTH trigger logic and flight-path replanning"
status: done
itemType: task
parent: PI-RTH-001
acceptance:
  - id: A1
    text: "The design note covers the battery-threshold debounce and the home-position replanning"
  - id: A2
    text: "A design review of the note is recorded"
evidence:
  - path: docs/rth-design.txt
    criterion: A1
  - ref: PI-RTH-REVIEW-999
    criterion: A2
    rationale: "Design review was conducted verbally with the safety board; a formal ReviewRecord is tracked separately and hasn't been authored in this example yet."
tags:
  - rth
---

Design the battery-threshold debounce logic and the home-position
flight-path replanning algorithm. A **leaf** `PlanningItem` (no `children`)
at `status: done`, so `REQ-TRS-PLANITEM-006`'s leaf-evidence rule requires at
least one non-waived, resolving `evidence:` entry:

- `path: docs/rth-design.txt` — resolves (a real local file in this example
  tree; `REQ-TRS-PLANITEM-005`) and satisfies the rule on its own.
- `ref: PI-RTH-REVIEW-999` — deliberately **dangling** (no such element
  exists in this example), but carries its own `rationale:`, which waives the
  resolution check for this entry (`REQ-TRS-PLANITEM-005`). A waived entry
  never counts toward the "at least one resolving entry" total
  (`REQ-TRS-PLANITEM-006`) even though, as here, it happens to be included
  alongside a genuinely resolving one — the `path:` entry above is what
  actually satisfies the rule.

The item also states what it had to deliver as two `acceptance:` criteria
(GH #624, `ADR-SYS-PLANITEM-003`), and each evidence entry names the criterion
it proves with `criterion:`. `A1` is **met** by the resolving `path:` entry;
`A2` is **waived** — its only entry carries a `rationale:` — and `show`,
`done` and `check-ref Planning::PI-RTH-DESIGN-001#A2` print the rationale.
A `done` item with a criterion that nothing meets is `E737`.
