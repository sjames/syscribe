---
type: TestCase
id: TC-SAT-003
name: Orbit power balance
status: draft
testLevel: L4
verifies:
  - REQ-SAT-001
---

```gherkin
Feature: Orbit power balance
  Scenario: Orbit power balance
    Given the flat-sat in nominal mode
    When ten simulated orbits are run
    Then the battery state of charge never trends down
```
