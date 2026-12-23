---
type: TestCase
id: TC-TRS-BT-053
name: "params check names the guard of every rule it judges, and agrees with the guard expression"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/runtime_guards.rs
verifies:
  - REQ-TRS-BT-052
tags:
  - variability
  - binding-time
  - generators
---

```gherkin
Feature: params check is the reference guard

  Scenario: Findings name their guard
    Given a values file for CONF-UAV-FLIGHT-001 with Geofence true and rateHz 1
    Then params check --json gives E764 with guard PC-UAV-GEOFENCE-RATE
    Given a values file for CONF-UAV-BUILD-001 at load selecting LegacyLink with Telemetry
    Then params check --json gives E763 with guard rule:excludes:FEAT-UAV-LEGACY:FEAT-UAV-TELEM
    And an E205 range finding carries no guard

  Scenario: Undetermined entries name their guard
    Then the undeterminedRules of a staged export name the requires and excludes guards
    And a constraint that reads an unset value is undetermined with its guard

  Scenario: Differential
    Given every breakable guard with a tree of the aconfig example and of a fixture with sums, units, derived parameters and a group
    When each combination of its toggles and the bounds, midpoint and example value of its parameters is written into the export at its last checkAt stage
    Then the expr is false exactly when params check reports a finding with that guard

  Scenario: Examples break their guard
    Then each guard's example makes its expr false and params check report it
```
