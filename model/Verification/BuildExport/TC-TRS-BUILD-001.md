---
type: TestCase
id: TC-TRS-BUILD-001
name: "build-config judges the named Configuration and what it consolidates, not the others"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_lens_scope.rs
testFunctions:
  - build_config_builds_a_valid_configuration_when_another_one_is_invalid
  - build_config_refuses_on_an_error_of_the_named_configuration_only
  - build_config_refuses_on_an_error_of_a_consolidated_configuration
  - build_config_refuses_on_a_feature_model_error
  - build_config_all_configs_reports_each_configurations_errors_in_its_own_entry
verifies:
  - REQ-TRS-BUILD-017
  - REQ-TRS-BUILD-018
tags:
  - cli
  - validation
  - build-integration
---

Run with `cargo test -p syscribe --test config_lens_scope`. Fixtures:
`crates/syscribe/tests/fixtures/config_lens_scope/model` and `.../model_level` (GH #631).

```gherkin
Feature: The validation gate of build-config (TC-TRS-BUILD-001)

  Scenario: another Configuration is invalid
    Given CONF-LS-NAV violates a parameter constraint and CONF-LS-GPSOFF deselects a mandatory feature
    When build-config --config CONF-LS-DRAFT runs
    Then it exits 0 and emits the build variables of CONF-LS-DRAFT

  Scenario: the named Configuration is invalid
    When build-config --config CONF-LS-NAV runs
    Then it exits 1 with no output, naming E221 on CONF-LS-NAV and nothing of CONF-LS-GPSOFF

  Scenario: a consolidated Configuration is invalid
    When build-config --config CONF-LS-TOP runs, which consolidates CONF-LS-GPSOFF
    Then it exits 1 naming E216 on CONF-LS-GPSOFF

  Scenario: the feature model is invalid
    Given a parameter constraint naming an unknown parameter (E213)
    When build-config runs, with --config or with --all-configs
    Then it exits 1 with no output

  Scenario: all configurations
    When build-config --all-configs runs
    Then every Configuration has an entry, each invalid one carries its own errors in "error"
    And the command exits 1
```
