---
type: TestCase
id: TC-TRS-CFGVAL-009
name: "Projection, build-config, matrix and parameter checks read the effective selection"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/effective_selection.rs
testFunctions:
  - a_configuration_naming_only_leaves_is_projected_and_built_as_validate_accepts_it
  - a_mandatory_feature_the_configuration_does_not_name_is_built_as_selected
  - matrix_features_marks_the_selections_the_tree_implies
  - a_required_parameter_of_an_unnamed_mandatory_feature_is_checked
  - a_staged_configuration_retains_an_element_gated_on_a_mandatory_member_of_an_open_feature
  - show_lists_implied_and_mandatory_selections_with_their_source
verifies:
  - REQ-TRS-CFGVAL-008
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test effective_selection`. Fixtures:
`crates/syscribe/tests/fixtures/effective_selection/model`, `.../staged` and `.../default_value`.

```gherkin
Feature: Every command reads the effective selection (TC-TRS-CFGVAL-009)

  Scenario: the CONF-SCR-LEAF acceptance case of ADR-SYS-CFGVAL-002
    Given an approved Configuration that names only Brakes, Nav::Gps and Nav::Map
    When validate, list --config, why-active and build-config run
    Then validate reports nothing on it
    And NavBox is projected, why-active says Features::Nav = true and build-config exports ENABLE_NAV=1

  Scenario: matrix and parameters
    When matrix --features runs
    Then an implied selection is shown as (✓)
    And binding a parameter of an unnamed mandatory feature is not E203, leaving it unbound is W017

  Scenario: staged retention
    Given a compile-stage Configuration that leaves Nav open
    Then the part gated on Nav's mandatory member Gps is variant-retained, not dropped
```
