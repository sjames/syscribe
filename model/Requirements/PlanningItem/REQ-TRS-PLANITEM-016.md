---
type: Requirement
id: REQ-TRS-PLANITEM-016
name: "An evidence entry may name the acceptance criteria it proves with criterion:, and a criterion is met by a resolving or waived entry naming it"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-003
tags:
  - planning
---

A `PlanningItem` `evidence:` entry of any form (`ref:`, `path:`, `commit:`) shall accept an optional
`criterion:` naming one `acceptance:` id of the same item, or a list of them
(`ADR-SYS-PLANITEM-003` decisions 2 and 3).

1. {#unknown} A `criterion:` that is not an `A<n>` string or a list of `A<n>` strings, or that names an
   id the item's `acceptance:` does not define (including on an item with no `acceptance:`), shall be
   error `E736`; the message shall list the ids the item defines.
2. {#met} A criterion shall be met when at least one evidence entry names it and that entry either
   - carries no non-empty `rationale:` and resolves by the test `E719` applies, except that a `ref:`
     naming a `PlanningItem` shall count only when that item has `status: done`; or
   - carries a non-empty `rationale:` (a waived entry).
3. {#variant} In a projected variant, an evidence entry whose target is inactive shall not count toward
   a criterion, as it does not count for `E719`; the variant lens shall report it as the `W019` escape and
   not as `E737`, as it does for `E719`.
4. {#general} An evidence entry without `criterion:` on an item that declares `acceptance:` shall
   raise no finding.

## Rationale

The entry says which part of the work it proves, so the gap is found by a check (GH #624). A waived
entry meets its criterion because the waiver is the recorded reason the part was not delivered; it is
shown as waived wherever the criterion is shown (`REQ-TRS-PLANITEM-019`). A step that is still open
proves nothing, so a `ref:` to a PlanningItem counts once that item is `done`.
