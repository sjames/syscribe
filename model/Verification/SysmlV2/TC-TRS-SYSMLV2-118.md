---
id: TC-TRS-SYSMLV2-118
type: TestCase
testLevel: L2
status: active
name: "Verify a feature condition in SysML text gates every element kind and a connection, is exported and is reported where it gates nothing"
verifies:
  - REQ-TRS-SYSMLV2-118
sourceFile: repo:crates/syscribe/tests/sysml_feature_conditions.rs
testFunctions:
  - the_annotation_gates_every_kind_of_definition
  - a_condition_on_a_connect_keeps_the_other_product_valid
  - an_annotation_that_gates_nothing_is_reported
  - export_writes_the_conditions_back
tags:
  - sysmlv2
  - variability
---

Run with `cargo test -p syscribe --test sysml_feature_conditions`.

```gherkin
Feature: Feature conditions in SysML text (TC-TRS-SYSMLV2-118)

  Scenario: The annotation gates every kind of definition
    Given a submodel whose part, state, action, port and item definitions, a package, a part usage and a named connection carry @SyscribeFeature for F::AutoClose
    When the model is validated and the two configurations are compared
    Then each of them has appliesWhen F::AutoClose
    And each is only in the configuration that selects the feature

  Scenario: A condition on a connect keeps the other product valid
    Given a connect statement to a gated part that carries the same annotation
    When the configuration without the feature is validated
    Then no E127 is raised
    And without the annotation on the connect E127 is raised

  Scenario: An annotation that gates nothing is reported
    Given an enum def whose body carries the annotation, and the annotation inside two comments
    When the model is validated
    Then W543 counts "@SyscribeFeature with no effect" once

  Scenario: Export writes the conditions back
    Given a native StateDef with appliesWhen and a native connection entry with appliesWhen
    When the package is exported as SysML and the text is read as a submodel
    Then nothing is reported as dropped
    And the state definition and the connection have the same conditions
```
