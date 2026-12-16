---
type: TestCase
id: TC-THERM-001
name: Hold setpoint
status: draft
testLevel: L4
verifies:
  - REQ-THERM-001
---

```gherkin
Feature: Hold setpoint
  Scenario: Hold setpoint
    Given a setpoint of 21 degC in a test room
    When the thermostat runs for 2 h
    Then the room stays between 20.5 degC and 21.5 degC
```
