---
id: TC-TRS-SYSMLV2-115
type: TestCase
testLevel: L2
status: active
name: "Verify an executable machine's or action's variables and a machine's initial effect export and read back."
verifies:
  - REQ-TRS-SYSMLV2-115
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_export_variables.rs
testFunctions:
  - variables_and_the_initial_effect_export_with_nothing_dropped
  - variables_and_the_initial_effect_read_back_to_the_same_fields
  - a_plain_state_def_attribute_stays_a_child_attribute
  - a_variable_or_initial_effect_that_cannot_be_written_is_reported_dropped
  - model_gti_machine_variables_read_back_to_the_same_fields
  - action_def_variables_export_with_nothing_dropped
  - action_def_variables_read_back_to_the_same_fields
  - action_usage_variables_read_back_to_the_same_fields
  - a_plain_action_def_attribute_stays_a_child_attribute
  - an_action_variable_that_cannot_be_written_is_reported_dropped
  - repository_action_variables_export_and_read_back
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_export_variables.rs`; run with `cargo test -p syscribe-model --test sysmlv2_export_variables`.

```gherkin
Feature: Export of an executable machine's or action's variables and a machine's initial effect (TC-TRS-SYSMLV2-115)

  Scenario: Variables and the initial effect export with nothing dropped
    Given the StateDef Counter with variables 600, 1.0, 0 SI::V, 0 with unit A, 0 typed ScalarValues::Integer and 2 * 3, and an initialEffect with an assignment and a send
    When it is exported to SysML v2
    Then each variable is an attribute usage marked variable = 'true', the units bracketed and the separate unit in the annotation
    And the initialEffect is the annotation initialEffect after then Idle;
    And nothing is dropped or degraded

  Scenario: Variables and the initial effect read back to the same fields
    Given the export of Counter
    When it is ingested as a sysmlSubmodel
    Then its variables, initialEffect and transitions equal the authored ones and it has no child elements

  Scenario: A plain state def attribute stays a child attribute
    Given SysML text with a state def holding attribute a : Real = 0 and no annotation
    When it is ingested
    Then the state def has no variables and a is its child Attribute

  Scenario: A variable or initial effect that cannot be written is reported dropped
    Given a StateDef with a variable carrying an unknown key and an initialEffect that is a list
    When it is exported
    Then the other variable is an attribute and the output says dropped: variables[odd] and dropped: initialEffect, counted twice

  Scenario: model_gti machine variables read back to the same fields
    Given the whole of model_gti exported to SysML v2
    When it is ingested as a sysmlSubmodel
    Then every StateDef with variables reads back with the same variables and initialEffect and no child elements, and no machine's variables are dropped

  Scenario: ActionDef variables export with nothing dropped
    Given the ActionDef Act with variables 0, 1.5, 0 typed ScalarValues::Integer, 0 with unit A, 0 SI::V and 2 * 3, and an assignment step
    When it is exported to SysML v2
    Then each variable is an attribute usage of the action def marked variable = 'true', the units bracketed and the separate unit in the annotation
    And nothing is dropped or degraded

  Scenario: ActionDef variables read back to the same fields
    Given the export of Act
    When it is ingested as a sysmlSubmodel
    Then its variables and subActions equal the authored ones, it has no parameters and no child elements

  Scenario: Action usage variables read back to the same fields
    Given an Action Go with a typed variable and a variable with unit s
    When it is exported and ingested again
    Then nothing is dropped and its variables equal the authored ones, with no child elements

  Scenario: A plain action def attribute stays a child attribute
    Given SysML text with an action def holding attribute a : Real = 0 with no annotation and in attribute p : Real
    When it is ingested
    Then the action def has no variables, a is its child Attribute and p its one parameter

  Scenario: An action variable that cannot be written is reported dropped
    Given an ActionDef with a variable carrying an unknown key
    When it is exported
    Then the other variable is an attribute and the output says dropped: variables[odd], counted once

  Scenario: The repository's action variables export and read back
    Given model_gti and model exported to SysML v2
    When each is ingested as a sysmlSubmodel
    Then neither output has a dropped: variables line, and Behavior::ReportFault, Behavior::WaypointNavAction and Behavior::MissionExecution read back with the same variables and no child element for any of them
```
