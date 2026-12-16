---
type: TestCase
id: TC-INF-001
name: Occlusion alarm
status: draft
testLevel: L2
verifies:
  - REQ-INF-002
---

```gherkin
Feature: Occlusion alarm
  Scenario: Occlusion alarm
    Given the pump is infusing at 100 mL/h
    When the downstream line is clamped
    Then the pump alarms within 30 s
```
