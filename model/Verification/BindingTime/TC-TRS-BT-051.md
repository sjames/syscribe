---
type: TestCase
id: TC-TRS-BT-051
name: "The generator contract lists each rule the open items can break as a guard"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/runtime_guards.rs
verifies:
  - REQ-TRS-BT-050
tags:
  - variability
  - binding-time
  - generators
---

```gherkin
Feature: guards[] in the generator contract

  Scenario: The aconfig example at build and at deployment
    Given examples/generators/aconfig
    When generate aconfig --config CONF-UAV-BUILD-001 --print-request runs
    Then variability.guards lists rule:requires:FEAT-UAV-GEOFENCE:FEAT-UAV-TELEM, rule:excludes:FEAT-UAV-LEGACY:FEAT-UAV-TELEM and PC-UAV-GEOFENCE-RATE, each with id, kind, severity, status, items, checkAt, expr and example
    And the requires guard is checked at load and runtime
    When the Configuration is CONF-UAV-DEPLOY-001
    Then only PC-UAV-GEOFENCE-RATE is listed, its items naming Features::Geofence and Features::Telemetry.rateHz, checked at runtime

  Scenario: One computation with residual
    Then for each Configuration the guards have the ids, status, expr and checkAt of residual --json breakable[], in the same order

  Scenario: Deterministic and additive
    Then two runs give identical guards
    And an unstaged Configuration has no guards key

  Scenario: --stage
    When the contract of CONF-UAV-BUILD-001 is taken at runtime
    Then the same three guards are checked at runtime only
```
