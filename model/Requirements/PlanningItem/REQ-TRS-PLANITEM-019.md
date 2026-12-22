---
type: Requirement
id: REQ-TRS-PLANITEM-019
name: "Acceptance criteria are cited as PI-X#A1, and show, context, steps, check-ref and list display each criterion with its state"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-PLANITEM-000]
breakdownAdr: ADR-SYS-PLANITEM-003
tags:
  - planning
  - cli
---

The read commands shall show each acceptance criterion with its state, one of `met`, `waived` (met
only by waived entries) or `unmet` (`ADR-SYS-PLANITEM-003` decisions 9 and 10).

1. {#cite} A citation `PI-X#A<n>`, where `PI-X` is a PlanningItem id or qualified name, shall cite a
   criterion: `check-ref` shall print its text and state, and a citation of an id the item does not
   define shall be `W092`. A criterion shall not resolve as a `blockedBy:` entry or a
   `traceBaselines:` key.
2. {#show} `show <PI>` shall list each criterion with its state and the evidence entries naming it,
   then the evidence entries that name no criterion.
3. {#context} `context <PI>` and the MCP `context` tool shall print the criteria with their state
   before the requirements the item achieves.
4. {#steps} `steps <PI>` shall show `acceptance <met>/<total>` on each node that declares criteria, and
   `steps --json` shall carry `acceptance: [{id, text, state, evidence}]` for that node.
5. {#list} `list PlanningItem --json` shall carry `acceptance: {total, met, waived}` for each item that
   declares criteria.
6. {#next} `next` and `next_item` shall offer the same candidates in the same order as an otherwise
   identical model without `acceptance:`.

## Rationale

An agent reads `context` at the start of an item and after a context reset; listing the criteria first
states what the item has to deliver. A reviewer sees from `show` which piece of evidence proves which
part, and which part was waived.
