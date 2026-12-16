---
type: TestCase
id: TC-INF-002
name: Gravimetric rate check
status: draft
testLevel: L2
verifies:
  - REQ-INF-003
---

```gherkin
Feature: Gravimetric rate check
  Scenario: Gravimetric rate check
    Given a set rate of 100 mL/h
    When the pump runs for 1 h
    Then the delivered mass is between 95 g and 105 g
```
