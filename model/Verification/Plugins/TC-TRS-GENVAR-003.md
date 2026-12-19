---
type: TestCase
id: TC-TRS-GENVAR-003
name: "State and openness follow the binding window and the stage that decided the item"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-003
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: State and openness follow the binding window and the stage that decided the item

  Scenario: undecided and open
    Given a feature with a runtime window that no Configuration names
    Then it is undecided and open

  Scenario: closed before runtime
    Given the feature set at load
    Then it is selected or deselected, and closed

  Scenario: initial value
    Given the feature set by a runtime-stage Configuration
    Then it keeps that state and is open

  Scenario: never open
    Given a fixed parameter, a derived parameter and an item with no window
    Then none of them is open

  Scenario: default only
    Given a runtime parameter with only a default
    Then it has the default as value and is open

  Scenario: agrees with residual
    Given a Configuration at a stage before runtime
    Then the open items equal those residual lists as still bindable

  Scenario: project stage
    Given a stage declared between load and runtime
    Then a value decided at that stage is closed
```
