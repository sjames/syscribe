---
type: PlanningItem
id: PI-EVXFER-001
name: "Evidence transfer across variants (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-EVXFER-001]
tags:
  - research
  - variability
---

After pangenomes and homology-based annotation transfer: the 150% model has core, shared and unique elements, and evidence on an identical slice need not be produced twice. The most novel candidate of the survey, and the one with the largest soundness risk.

Steps: an ADR first, on when transfer is sound (what the slice must include: allocated hardware, bound parameters, the TestEnvironment); then the hash comparison on `projection_hash`, display in `matrix`/`trace`, and an opt-in switch for verdict roll-ups.
