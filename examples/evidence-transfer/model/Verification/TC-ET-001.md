---
id: TC-ET-001
type: TestCase
name: "Brake request timing"
status: active
testLevel: L4
verifies: [REQ-ET-001]
---

```gherkin
Feature: brake request timing

  Scenario: Request reaches the actuator in time
    Given the vehicle is stationary
    When a brake request is sent
    Then the actuator receives it within 5 ms
```
