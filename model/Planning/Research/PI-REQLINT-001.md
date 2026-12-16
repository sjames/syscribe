---
type: PlanningItem
id: PI-REQLINT-001
name: "Requirement quality lint with project context (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-REQLINT-001]
tags:
  - research
  - requirements
---

No requirement-smell check exists today. A 2026 study found such checks give many false positives when they see one requirement without project context, so the glossary of defined terms comes with the lint.

Steps: a glossary element type or table, the deterministic checks as opt-in warnings (draft-suppressed, `--deny`-gateable), and an optional EARS pattern classification that `scaffold-gherkin` can use.
