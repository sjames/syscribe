---
type: TestCase
id: TC-THERM-002
name: Relay load test
status: draft
testLevel: L2
verifies:
  - REQ-THERM-002
---

```gherkin
Feature: Relay load test
  Scenario: Relay load test
    Given a 3 A resistive load
    When the relay is switched 1000 times
    Then every switching succeeds
```
