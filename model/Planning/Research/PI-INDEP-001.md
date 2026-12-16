---
type: PlanningItem
id: PI-INDEP-001
name: "Builder/verifier independence for agent-written code and tests (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-INDEP-001]
tags:
  - research
  - agents
---

EvilGenie and SpecBench report coding agents hard-coding or editing tests and saturating every visible suite; "Who Verifies the Builder?" asks when test evidence is independent of the builder. Builds on `[agents]` policy, commit attribution and `verification-depth`.

Steps: define "weakens" (removed scenario, relaxed limit, dropped step), define the builder role in `[agents]`, then the three findings, each opt-in and `--deny`-gateable.
