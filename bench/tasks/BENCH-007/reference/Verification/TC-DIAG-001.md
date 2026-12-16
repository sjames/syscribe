---
type: TestCase
id: TC-DIAG-001
name: Alarm on high vibration
status: draft
testLevel: L2
verifies:
  - REQ-DIAG-001
---

```gherkin
Feature: Alarm on high vibration
  Scenario: Alarm on high vibration
    Given a vibration of 8 mm/s RMS
    Then the diagnostic unit raises an alarm
```
