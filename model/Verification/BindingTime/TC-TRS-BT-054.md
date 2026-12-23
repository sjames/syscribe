---
type: TestCase
id: TC-TRS-BT-054
name: "The Python reference evaluator agrees with params check and the aconfig generator names each guard"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/runtime_guards.rs
verifies:
  - REQ-TRS-BT-053
tags:
  - variability
  - binding-time
  - generators
---

```gherkin
Feature: Reference evaluator

  Scenario: Agreement with params check
    Given examples/generators/guards/guard_eval.py and python3
    Then its own unit tests pass
    And on the values files of the differential its verdict on each guard agrees with params check

  Scenario: The aconfig generator names guard ids
    When generate aconfig --config CONF-UAV-BUILD-001 runs
    Then its diagnostics name rule:requires:FEAT-UAV-GEOFENCE:FEAT-UAV-TELEM, rule:excludes:FEAT-UAV-LEGACY:FEAT-UAV-TELEM and PC-UAV-GEOFENCE-RATE
```
