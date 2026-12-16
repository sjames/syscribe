---
type: PlanningItem
id: PI-KNOCKOUT-001
name: "Knockout screens for design values (GH #552)"
status: todo
itemType: feature
achieves: [REQ-TRS-KNOCKOUT-001]
tags:
  - research
  - verification
---

After gene-essentiality (knockout) screens: a value nothing notices when it changes is a value nothing verifies. Extends `mutate` from state machines to the specification itself.

Steps: choose the perturbations per type and unit (scale, boundary, sign), reuse `constraints sweep` and `value_refs` for evaluation, report per attribute, and add a threshold gate like `--min-score`.
