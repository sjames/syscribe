---
type: TestCase
id: TC-TRS-CFGVAL-001
name: "validate reports a mandatory feature or a parent feature that a Configuration does not select"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_validity.rs
testFunctions:
  - a_mandatory_feature_that_is_not_selected_is_e216
  - a_feature_selected_with_its_parent_deselected_is_e244
  - a_parent_the_configuration_does_not_name_is_implied_by_a_selected_child
  - a_configuration_with_no_selection_gets_w016_and_nothing_else
verifies:
  - REQ-TRS-CFGVAL-001
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_validity`. Fixtures:
`crates/syscribe/tests/fixtures/config_validity/model` and `.../staged`.

```gherkin
Feature: Mandatory and parent selection (TC-TRS-CFGVAL-001)

  Scenario: a mandatory top-level feature deselected
    Given a Configuration that sets the mandatory feature Platform to false
    When validate runs
    Then E216 is reported on that Configuration naming Platform
    And a valid Configuration of the same model raises nothing

  Scenario: a feature selected with its parent deselected
    Given a Configuration that selects Extras::Logging and sets Extras to false
    When validate runs
    Then E244 is reported naming both features
    And feature-check --deep lists the Configuration as invalid

  Scenario: an unnamed parent is implied
    Given a Configuration that selects Extras::Logging and does not name Extras
    When validate and feature-check --deep run
    Then nothing is reported on it and it is not listed as invalid

  Scenario: W016 suppresses the checks
    Given a Configuration with no feature selection
    When validate runs
    Then only W016 is reported on it
```
