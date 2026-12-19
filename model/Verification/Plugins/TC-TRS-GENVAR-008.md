---
type: TestCase
id: TC-TRS-GENVAR-008
name: "The request is printed without running the plugin and follows the chosen stage"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-008
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: The request is printed without running the plugin and follows the chosen stage

  Scenario: print only
    Given a generator whose command does not exist
    When generate --print-request runs
    Then stdout is one JSON object, no file is written and the exit status is 0

  Scenario: same input
    Given a working generator
    Then feeding it the printed request gives the files generate writes

  Scenario: stage
    Given --stage runtime
    Then the contract is taken at runtime, the manifest records it and --check reuses it

  Scenario: no stage
    Given a Configuration without bindingStage
    Then stage is null and no item is open

  Scenario: usage errors
    Given an unknown stage, --stage without --config, or --print-request with --check
    Then the exit status is 1
```
