---
type: TestCase
id: TC-SAT-002
name: Battery capacity test
status: draft
testLevel: L2
verifies:
  - REQ-SAT-003
---

```gherkin
Feature: Battery capacity test
  Scenario: Battery capacity test
    Given a fully charged battery
    When it is discharged at C/5
    Then it delivers at least 40 Wh
```
