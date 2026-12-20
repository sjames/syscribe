---
type: TestCase
id: TC-TRS-KNOCKOUT-011
name: "The scenario detector kills design values that machines and steps read"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-011
tags:
  - verification
  - value-references
---

```gherkin
Feature: The scenario detector kills design values that machines and steps read

  Scenario: machine reader
    Given a machine whose timer reads `{{Tracker.scanPeriodS}}` and scenarios at 599 s and 600 s
    Then the value is killed by the scenario detector on the base model

  Scenario: step reader
    Given a machine that hard-codes 600 s and a step that waits `{{Tracker.scanPeriodS}}`
    Then the value is killed by the scenario detector

  Scenario: hard-coded copy
    Given only a machine that hard-codes the number
    Then the value is not killed by a scenario
