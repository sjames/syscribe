---
type: TestCase
id: TC-PARK-001
name: Detect parked car
status: draft
testLevel: L2
verifies:
  - REQ-PARK-001
---

```gherkin
Feature: Detect parked car
  Scenario: Detect parked car
    Given a car parked 2 m below the sensor
    Then the sensor reports the bay as occupied
```
