---
type: Requirement
id: REQ-TRS-PLANITEM-013
name: "next and next_item offer the candidate with the highest effective priority first and report each item's own and effective priority"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-002
tags:
  - planning
  - cli
  - mcp
  - agents
---

`syscribe next` and the MCP tool `next_item` shall sort their candidates by effective priority
(`REQ-TRS-PLANITEM-012`), `urgent` first, and within one priority by the order of
`REQ-TRS-NEXT-001` (unclaimed `in_progress` first, then id) (`ADR-SYS-PLANITEM-002` decision 3).

1. {#same-set} Priority shall change only the order. An item that `REQ-TRS-NEXT-001` or
   `REQ-TRS-NEXT-002` does not offer (unmet blocker, live claim, open steps, a question reserved to a
   person, a status other than `todo`/`in_progress`) shall not be offered, whatever its priority.
2. {#json} Each candidate and each skipped item in `next --json` and `next_item` shall carry
   `priority` (the own value, or null when absent), `effectivePriority` (one of the four values),
   `raisedBy` and `raisedVia` (null when nothing raises it).
3. {#text} The text output shall show the effective priority beside the status of each candidate,
   with "raised by <id>" when it differs from the own priority.
4. {#unchanged} A model in which no PlanningItem sets `priority:` shall get the order of
   `REQ-TRS-NEXT-001` unchanged. `next_item` shall gain no parameter.

## Rationale

When the order is the tool's, two agent harnesses on one model choose the same item (GH #622).
