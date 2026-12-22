---
type: PlanningItem
id: PI-ACC-002
name: Model the routing services
status: done
parent: PI-ACC-001
acceptance:
  - id: A1
    text: "Each routing service has an L1 TestCase"
  - id: A2
    text: "The package page lists every specification item"
  - id: A3
    text: "The README names the routing configuration"
evidence:
  - ref: TC-ACC-001
    criterion: A1
  - ref: TC-ACC-002
    criterion: A1
  - path: docs/package_page.txt
    criterion: A2
  - path: README.md
    criterion: A3
    rationale: "The README section moves to PI-ACC-003"
  - ref: REQ-ACC-001
---

The leaf item of the ADR example.
