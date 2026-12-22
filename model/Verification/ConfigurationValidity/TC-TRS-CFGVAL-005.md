---
type: TestCase
id: TC-TRS-CFGVAL-005
name: "Configuration-validity findings are reported per product, in the lens, and never block a guarded write"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_validity.rs
testFunctions:
  - an_inherited_violation_is_reported_on_the_heir_naming_the_ancestor
  - the_config_lens_reports_the_selected_configuration_only
  - all_configs_counts_the_findings_in_the_configurations_row
  - feature_check_reports_the_same_findings
  - e518_names_the_code_found_on_a_sub_configuration
  - a_guarded_write_that_introduces_a_violation_is_committed_with_the_finding_in_its_delta
verifies:
  - REQ-TRS-CFGVAL-005
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_validity`. Fixtures:
`crates/syscribe/tests/fixtures/config_validity/model` and `.../staged`.

```gherkin
Feature: Per product, lens and guard (TC-TRS-CFGVAL-005)

  Scenario: inherited violation
    Given a Configuration derived from one that selects two alternatives
    When validate runs
    Then E217 is reported on the heir naming the ancestor

  Scenario: lens
    When validate --config and validate --all-configs run
    Then the selected Configuration's findings are reported and counted in its row

  Scenario: feature-check and E518
    Then feature-check reports the same findings
    And E518 on a consolidating Configuration names E219 found on its sub-Configuration

  Scenario: guarded write
    When an MCP update makes a Configuration select two alternatives
    Then the write is committed and E217 is listed, not gating, in its delta
```
