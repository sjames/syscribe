---
type: TestCase
id: TC-TRS-CFGVAL-013
name: "The lens of a stored Configuration reports no finding of another Configuration"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_lens_scope.rs
testFunctions:
  - the_lens_of_a_draft_reports_no_finding_of_its_twin
  - the_lens_of_a_configuration_still_reports_its_own_findings
  - all_configs_counts_a_finding_in_its_own_configurations_row_only
  - an_ad_hoc_feature_set_keeps_every_configuration_with_that_selection
  - the_lens_judges_a_consolidated_local_configuration_over_the_whole_model
  - the_lens_resolves_a_consolidated_twin_of_the_configuration
verifies:
  - REQ-TRS-CFGVAL-012
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_lens_scope`. Fixture:
`crates/syscribe/tests/fixtures/config_lens_scope/model` (GH #630, GH #633).

```gherkin
Feature: One Configuration per lens (TC-TRS-CFGVAL-013)

  Scenario: twins
    Given the draft CONF-LS-DRAFT and the approved CONF-LS-NAV select the same features
    And CONF-LS-NAV binds a value over a parameter limit (E221)
    When validate --config CONF-LS-DRAFT runs
    Then it reports no finding on another Configuration and exits 0
    And validate --config CONF-LS-NAV still reports its E221

  Scenario: all configurations
    When validate --all-configs runs
    Then the CONF-LS-DRAFT row passes and the CONF-LS-NAV row counts one error
    And the CONF-LS-TOP row counts one error and the CONF-LS-PAIR row passes

  Scenario: an ad-hoc feature set
    When validate --config lists the features of CONF-LS-NAV instead of naming it
    Then the E221 of CONF-LS-NAV is reported

  Scenario: a consolidated local Configuration
    Given CONF-LS-TOP consolidates CONF-LS-GPSOFF, which deselects a mandatory member (E216)
    When validate --config CONF-LS-TOP runs
    Then it reports one E518 on CONF-LS-TOP naming CONF-LS-GPSOFF and its E216, and no E516
    And no finding on another Configuration

  Scenario: a consolidated twin
    Given CONF-LS-PAIR consolidates CONF-LS-DRAFT, which selects the same features
    When validate --config CONF-LS-PAIR runs
    Then it reports no finding and exits 0
```
