---
type: TestCase
id: TC-TRS-SMVAR-001
name: "A gated sub-state or transition is in the products that select its feature, and a transition left dangling is reported"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/state_entry_conditions.rs
testFunctions:
  - a_gated_sub_state_and_transition_are_in_the_products_that_select_the_feature
  - a_transition_left_dangling_is_reported_in_that_product
verifies:
  - REQ-TRS-SMVAR-001
tags:
  - variability
  - state-machine
---

Run with `cargo test -p syscribe --test state_entry_conditions`.

```gherkin
Feature: Conditions on sub-states and transitions (TC-TRS-SMVAR-001)

  Scenario: The entries are in the product that selects the feature
    Given a door machine whose sub-state "closing" and whose timed transition to it carry appliesWhen F::AutoClose
    When the model is validated as written and for each of the two configurations
    Then no finding is raised on the machine
    And simulate --config with the feature reaches "closing" after 6 min
    And simulate --config without it stays in "open" and the compiled machine has no state "closing"

  Scenario: A transition left dangling is reported in that product
    Given the same machine with the condition on the sub-state only
    When the configuration without the feature is validated
    Then W076 names "closing" and no other finding is raised
    And validate --all-configs --deny W076 exits 2
    And the model as written and the configuration with the feature raise nothing

  Scenario: A sub-state takes its nested entries with it
    Given a gated composite sub-state "moving" with two nested sub-states and their transitions
    When the configuration without the feature is compiled
    Then the machine has neither "moving" nor its nested sub-states, and no finding is raised
```
