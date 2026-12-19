---
type: TestCase
id: TC-TRS-KNOCKOUT-006
name: "Knockout honours the Configuration lens and grades the worst over every Configuration"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-007
tags:
  - verification
  - value-references
---

```gherkin
Feature: Knockout honours the Configuration lens and grades the worst over every Configuration

  Scenario: config
    Given --config with a holder gated out
    Then the holder is not-screened as inactive

  Scenario: all configs
    Given --all-configs
    Then a subject by Configuration matrix is printed and the overall grade is the worst
```
