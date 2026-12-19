---
type: TestCase
id: TC-KO-001
name: "Over-voltage trip"
status: active
testLevel: L2
subject: Behavior::GridMonitor
verifies: [REQ-KO-004]
---

```gherkin
Feature: Over-voltage trip

  Scenario: a voltage inside the limit does not trip
    When Sample is injected with v = 1.05
    Then GridMonitor is in state Normal

  Scenario: a voltage above the limit trips
    When Sample is injected with v = 1.15
    Then GridMonitor is in state Tripped
```
