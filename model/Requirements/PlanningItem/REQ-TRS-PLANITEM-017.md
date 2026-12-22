---
type: Requirement
id: REQ-TRS-PLANITEM-017
name: "A done PlanningItem that declares acceptance: must meet every criterion (E737), checked by validate, done and require_before_done"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-003
tags:
  - planning
  - validation
---

A `PlanningItem` at `status: done` that declares `acceptance:` shall meet every criterion
(`REQ-TRS-PLANITEM-016` item 2), whether it is a leaf or has child items (`ADR-SYS-PLANITEM-003`
decision 4).

1. {#error} Each such item with one or more unmet criteria shall raise one error `E737`, whose message
   names every unmet criterion with its `text` and the `set … evidence.add … criterion=<id>` command
   that records evidence for it.
2. {#not-aggregated} A criterion of a child item shall not be checked on its parent; each item shall
   be checked against its own `acceptance:` only.
3. {#e719} `E719` shall keep its 0.66.0 behaviour: a done leaf whose criteria are all met by waived
   entries shall still raise `E719` when it has no non-waived, resolving evidence entry.
4. {#done} `syscribe done <PI>` and the MCP `done_check` tool shall report an `acceptance` check:
   `skip` when the item has no `acceptance:`, `pass` naming each criterion met only by a waived entry
   with its rationale, and `fail` naming each unmet criterion with its `text`. The `validate` check
   shall not count `E737` on the item, and `done --json` shall list each unmet criterion in `missing`.
5. {#policy} `[agents] require_before_done = ["evidence"]` shall refuse a write that leaves the item
   `done` with `E737`, as it refuses one that leaves `E719`, including a write to an item already `done`
   that removes or waives the evidence a criterion was met with.
6. {#write} `E737` shall not refuse a guarded write on its own.

## Rationale

Declaring criteria is the item's own statement of what it delivers, so the check holds a composite to
it too; a composite meets a criterion through a `done` step named in its evidence. Claiming `done`
with a deliverable missing is a correctness defect, as for `E719`, so it is an error.
