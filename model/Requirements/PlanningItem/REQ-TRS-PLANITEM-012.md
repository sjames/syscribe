---
type: Requirement
id: REQ-TRS-PLANITEM-012
name: "A PlanningItem's effective priority is the highest own priority of the open work that waits on it, computed and never written"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-002
tags:
  - planning
---

Syscribe shall compute for every open `PlanningItem` an effective priority: the highest own priority
(`REQ-TRS-PLANITEM-011`) of the item and of every open PlanningItem that waits on it, directly or
transitively (`ADR-SYS-PLANITEM-002` decision 2). It shall never be written to a file.

1. {#open} An item is open when its `status` is not `done`. Only open items shall take part, as waiters
   and as items on a path.
2. {#edges} Item W waits on item B when:
   - B is named in W's `blockedBy:` and is an open PlanningItem;
   - B is an open child of W (`parent: W`);
   - W's `blockedBy:` names an element that is not a PlanningItem and is not met (the rule `next`
     uses), and B is an open PlanningItem whose `achieves:` names that element.
3. {#none} A met blocker, an unresolved `blockedBy:` entry and a cited question (`PI-X#Qn`) shall
   raise nothing.
4. {#never-lower} The effective priority shall never be lower than the item's own priority.
5. {#cycles} A `blockedBy:` or `parent:` cycle (`E721`, `E712`) shall not stop the computation and
   shall add no finding; every item in the cycle gets the highest priority that reaches the cycle.
6. {#raised-by} When the effective priority is higher than the own priority, `raisedBy` shall name
   the origin: the open item whose own priority equals the effective one with the fewest edges to the
   item, ties broken by id; `raisedVia` shall list the items on that path from the origin, the item
   itself not included. Otherwise both shall be null.

## Rationale

Without inheritance a `high` item waits behind the `low` work that blocks it (GH #622). Computing it
means it goes away when the waiting item is done or re-prioritised, with no stale value left in a file.
The parent edge is needed because `next` offers the steps of a composite, never the composite while
a step is open.
