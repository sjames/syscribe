---
type: TestCase
id: TC-TRS-BT-042
name: "A features entry's binding is derived per Configuration from its parameter and its gates"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/entry_binding_time.rs
verifies:
  - REQ-TRS-BT-042
tags:
  - variability
  - binding-time
---

```gherkin
Feature: A features entry's binding is derived per Configuration from its parameter and its gates

  Background:
    Given the staged UAV product line with a Drone PartDef whose currentLimit is bound to the load..runtime
      parameter maxCurrentA (default 40), whose radio port is gated by Telemetry (load..runtime) and whose two
      txPower alternatives are gated Telemetry and not Telemetry

  Scenario: value
    When show --json reads Drone at the compile Configuration
    Then currentLimit is present and open, its value comes from the default, and it depends on maxCurrentA [load..runtime]
    And at the load Configuration that binds maxCurrentA it is closed with source own at stage load
    And at the runtime Configuration it is inherited from load, while telemRate, set there, is an open initial value

  Scenario: presence
    Then radio and both txPower alternatives are undecided at the compile Configuration
    And at the load Configuration that selects Telemetry radio is present and closed, and the not-Telemetry txPower is absent
    And an entry that is neither gated nor bound has no binding

  Scenario: or gate
    Given an entry gated Telemetry or Propulsion
    Then it is present and closed at the compile Configuration, where Propulsion is selected and Telemetry undecided

  Scenario: no binding-time field
    Given bindingTime written on a features entry
    Then validate reports W047 with a hint that names show --config and refs, not the move-to-the-top-level hint
```
