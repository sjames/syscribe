---
type: TestCase
id: TC-HMI-001
name: "The speed telltale is shown within the start-up time"
status: active
testLevel: L2
verifies:
  - REQ-OEM-001
---

```gherkin
Feature: Display start-up

  Scenario: Speed telltale after ignition on
    Given the cluster is unpowered
    When ignition is switched on
    Then the speed telltale is shown within the specified start-up time
```
