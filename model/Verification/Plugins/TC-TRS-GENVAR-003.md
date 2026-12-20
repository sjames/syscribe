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

  Scenario: window closing at the stage
    Given a feature no Configuration names whose window closes exactly at load
    When the load-stage contract is resolved
    Then the feature is deselected and closed
    And residual lists it as closed, not as still bindable
    And binding one of its parameters at load is E203

  Scenario: mandatory feature named by no Configuration
    Given the mandatory Propulsion left out of every Configuration
    Then it is selected with source mandatory and closed
    And binding its parameters raises no E203
    And configure lists the selection as mandatory

  Scenario: parent implied by a selected child
    Given a child of Telemetry selected at load and Telemetry named by no Configuration
    Then Telemetry is selected with source implied, decided by that Configuration at load, and closed
    And binding its parameters raises no E203

  Scenario: parent implied by a child selected at runtime
    Given the child selected only by a runtime-stage Configuration
    Then the parent is selected and stays open

  Scenario: bindTo source bound before runtime
    Given a parameter whose bindTo source is bound at load
    Then the parameter takes the value with source bindTo, the binding's Configuration and stage, and is closed
    And residual does not list it
    And configure gives the same source and stage

  Scenario: bindTo source unbound or bound at runtime
    Given the source unbound
    Then the parameter is open and residual lists it
    When the source is bound by a runtime-stage Configuration
    Then the parameter takes that value and stays open
```
