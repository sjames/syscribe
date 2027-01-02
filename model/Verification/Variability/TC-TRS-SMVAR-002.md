---
type: TestCase
id: TC-TRS-SMVAR-002
name: "The condition of a sub-state or transition is checked and conditioned entries are alternatives in the base model"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/state_entry_conditions.rs
testFunctions:
  - a_condition_that_names_no_feature_is_e209_on_the_entry
  - alternatives_are_judged_per_product
verifies:
  - REQ-TRS-SMVAR-002
tags:
  - variability
  - state-machine
  - validation
---

Run with `cargo test -p syscribe --test state_entry_conditions`.

```gherkin
Feature: Checks on conditioned sub-states and transitions (TC-TRS-SMVAR-002)

  Scenario: A condition that names no feature is E209 on the entry
    Given a transition with appliesWhen F::Nope and a sub-state with appliesWhen F::Missing
    When the model is validated
    Then E209 names "transition `open → closing` (open.transitions[1])" and "sub-state `closing`"
    And no W047 is raised

  Scenario: Exclusive alternatives raise nothing
    Given two initial sub-states and two equal transitions, one of each for F::AutoClose and one for "not F::AutoClose"
    When the model is validated as written and for each configuration
    Then no finding is raised

  Scenario: Alternatives that are not exclusive are found in the product
    Given the same machine with both alternatives conditioned on F::AutoClose
    When the model is validated as written
    Then no finding is raised
    And the configuration with the feature raises W074 and W072
    And the configuration without it raises W073

  Scenario: An initial state with no condition still counts
    Given two initial sub-states of which one carries no condition
    When the model is validated as written
    Then W074 is raised
```
