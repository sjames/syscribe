---
type: PlanningItem
id: PI-CTXEVAL-001
name: "Measure whether agent-guide and context bundles help (GH #552)"
status: todo
itemType: task
achieves: [REQ-TRS-CTXEVAL-001]
tags:
  - research
  - agents
---

The AGENTS.md study (ICLR 2026) found repository context files did not improve agent success and raised cost by over 20%. The generated guide and the briefing bundles should be shown to earn their tokens, and trimmed where they do not.

Steps: collect tasks from this repository's history, score an attempt with `validate` and `done`, run both arms, report.
