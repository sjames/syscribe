---
type: TestCase
id: TC-BATT-001
name: Module open-circuit voltage
status: draft
testLevel: L2
verifies:
  - REQ-BATT-002
---

```gherkin
Feature: Module open-circuit voltage
  Scenario: Module open-circuit voltage
    Given a charged module at rest
    Then its open-circuit voltage is 51.2 V
```
