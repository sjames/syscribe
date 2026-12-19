---
type: TestCase
id: TC-TRS-FMT-008
name: "A redefines: reference resolves among inherited features, so a misspelt redefinition is E113"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/redefines_resolution.rs
testFunctions:
  - the_issue_yaml_a_misspelt_parameter_redefining_itself_is_e113
  - a_correctly_spelt_parameter_validates_clean
  - an_unqualified_misspelt_redefinition_is_e113
  - an_element_level_misspelt_redefinition_is_e113
  - e113_lists_the_inherited_features_closest_first_capped_at_eight
tags:
  - format
verifies:
  - REQ-TRS-FMT-008
---

The unit tests `xref_598_*` in `crates/syscribe-model/src/structural_refs.rs` cover the same rules
on in-memory elements, including owner siblings and specialization chains.

```gherkin
Feature: redefines: resolves among the features the owner inherits

  Scenario: A misspelt parameter that redefines itself is E113
    Given a part definition CanController with the feature "CanControllerId"
    And a part Controller0 typed by CanController with a features entry "CanControllerIdTypo"
    And the entry has "redefines: CanController::CanControllerIdTypo"
    When the model is validated
    Then E113 names "CanController::CanControllerIdTypo"
    And the message lists "CanControllerId" as a feature of CanController

  Scenario: A correctly spelt parameter validates clean
    Given the entry "CanControllerId" with "redefines: CanController::CanControllerId"
    When the model is validated
    Then there is no E113

  Scenario: An unqualified misspelt redefinition is E113
    Given the entry "CanControllerIdTypo" with "redefines: CanControllerIdTypo"
    When the model is validated
    Then there is one E113

  Scenario: An element-level misspelt redefinition is E113
    Given Controller0 as a package directory typed by CanController
    And an Attribute file "CanControllerIdTypo" under it with "redefines: CanController::CanControllerIdTypo"
    And an Attribute file "CanControllerId" under it with "redefines: CanControllerId"
    When the model is validated
    Then there is exactly one E113 and it names "CanControllerIdTypo"

  Scenario: E113 lists the inherited features closest first, at most eight
    Given a part definition Big with ten features, one of them "BaudRate"
    And a part Uart0 typed by Big with an entry "BaudRat" with "redefines: BaudRat"
    When the model is validated
    Then the E113 message lists the features Uart0 inherits starting with "BaudRate"
    And it shows eight of them and ends with "and 2 more"
    And it never offers the misspelt entry itself

  Scenario: A feature of the owner itself is not a redefinition target
    Given an owner with the entries "a", "b" with "redefines: a", and "c" with "redefines: Controller0::c"
    When the model is validated
    Then "b" and "c" each raise E113

  Scenario: A redefinition chain through specialization resolves
    Given C specializing B specializing A, where A declares "x" and B redefines "x"
    And C has entries redefining "B::x", "x" and "A::x", and D specializing C owns usages redefining "x" and "C::y"
    When the model is validated
    Then none of those raise E113
```
