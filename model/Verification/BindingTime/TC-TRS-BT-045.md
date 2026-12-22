---
type: TestCase
id: TC-TRS-BT-045
name: "The generator request names the entries that consume a parameter and the entries a feature gates"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/entry_binding_time.rs
verifies:
  - REQ-TRS-BT-044
tags:
  - variability
  - binding-time
---

```gherkin
Feature: The generator request names the entries that consume a parameter and the entries a feature gates

  Scenario: consumedByEntries and gates
    When generate --print-request reads the load Configuration
    Then maxCurrentA keeps consumedBy Design::Drone and adds consumedByEntries Design::Drone.currentLimit
    And Telemetry lists the entries it gates, Propulsion has no gates property, and params export names neither

  Scenario: no hash change
    Given the model without the Drone
    Then the request has neither property and its contractHash is the one 0.66.0 computed
```
