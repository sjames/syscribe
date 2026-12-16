---
type: PlanningItem
id: PI-STYPE-ACT-272
name: "Static typing of executable action flows"
status: done
itemType: feature
achieves: [REQ-TRS-STYPE-002]
tags:
  - expressions
evidence:
  - ref: TC-TRS-STYPE-002
---

Requirement and tests first; then the action-program pass in `typecheck`, the `lower_action` and `validate` integration.
