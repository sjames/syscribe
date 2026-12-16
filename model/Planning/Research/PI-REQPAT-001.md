---
type: PlanningItem
id: PI-REQPAT-001
name: "Checkable requirement patterns (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-REQPAT-001]
tags:
  - research
  - requirements
---

REQ2LTL, SAT-LLM and LTLGuard share one split: a language model translates, a solver checks. The pattern language follows NASA FRET rather than raw temporal logic, so that a person can review the statement next to the prose.

Steps: an ADR on the pattern vocabulary and its semantics, consistency through the existing clause IR and `batsat`, a bounded check on `sm_exec`, then trace monitoring.
