---
type: TestCase
id: TC-HUB-001
name: Hub reads the temperature
status: active
testLevel: L4
verifies: [REQ-SEN-001]
---
Exercises REQ-SEN-001#report-temp through the hub.

```gherkin
Feature: Temperature
  Scenario: read
    Given the hub
    Then it reads the temperature
```
