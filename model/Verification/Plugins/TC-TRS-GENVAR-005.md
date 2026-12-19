---
type: TestCase
id: TC-TRS-GENVAR-005
name: "E203 is raised for a deselected feature and not for an undecided one"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-005
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: E203 is raised for a deselected feature and not for an undecided one

  Scenario: undecided
    Given a runtime-only feature and a load-stage Configuration that does not name it
    When the Configuration binds a load-window parameter of it
    Then no E203 is raised and the value reaches later stages

  Scenario: deselected
    Given the same Configuration with the feature set to false
    Then E203 is raised

  Scenario: unstaged
    Given a Configuration without bindingStage
    Then binding a parameter of an unselected feature is still E203

  Scenario: value checks
    Given an undecided feature and a value outside range
    Then E205 is raised

  Scenario: later deselection
    Given a later Configuration that deselects the feature
    Then the inherited binding is dropped without an error

  Scenario: same answer
    Given the bind command and feature-check
    Then they accept and refuse the same bindings as validate
```
