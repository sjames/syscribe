---
type: TestCase
id: TC-TRS-GENVAR-004
name: "params export includes an undecided feature and tells it from a deselected one"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-004
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: params export includes an undecided feature and tells it from a deselected one

  Scenario: parameters kept
    Given Telemetry undecided at load
    When the runtime values file is exported
    Then it contains mode and rateHz and marks the feature undecided

  Scenario: deselected
    Given Telemetry false at load
    Then neither parameter is exported and the projection-hash differs from the undecided case

  Scenario: missing required value
    Given an undecided feature with a required parameter that has no value, default or fallback
    Then the export fails naming it, and --allow-open writes a placeholder

  Scenario: round trip
    Given the exported file
    Then params check and the exported schema accept it
```
