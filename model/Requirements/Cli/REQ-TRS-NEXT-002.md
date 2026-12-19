---
type: Requirement
id: REQ-TRS-NEXT-002
name: "next offers a composite whose steps are all done as work to close, and names every outcome by a stable kind"
status: draft
reqDomain: software
reqClass: system
tags:
  - cli
  - planning
  - agents
---

This refines the composite rule of `REQ-TRS-NEXT-001` (GH #604).

- When every child PlanningItem of a `todo` or `in_progress` composite is `done`, `syscribe next` shall offer the composite as a candidate, subject to the same claim, blocker and question checks as a leaf. The candidate shall carry `kind: "close"`, `stepsDone` (the number of its steps) and the `note` "composite: all N step(s) done — close it or add steps"; the text output shall print the note under the candidate.
- A composite with at least one step that is not `done` shall stay skipped with the reason "composite: work its N open step(s)".
- A leaf candidate shall carry `kind: "work"`, with `stepsDone` and `note` null.
- Every skipped item shall carry a `kind` beside its prose `reason`: `status`, `claimed`, `openSteps`, `blocked` or `waitingOnPerson`. A tool shall be able to tell the outcomes apart without reading the prose.
- `done <PI>` on such a composite shall pass its `steps` check and judge the composite's own proof (`W310` for the requirements it achieves) as for any item. The MCP tool `next_item` shall return the same fields.
