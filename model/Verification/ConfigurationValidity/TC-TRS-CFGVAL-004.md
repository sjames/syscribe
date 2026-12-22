---
type: TestCase
id: TC-TRS-CFGVAL-004
name: "A partial Configuration is reported only for a constraint that no completion can satisfy locally"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_validity.rs
testFunctions:
  - a_draft_configuration_is_reported_only_for_definite_violations
  - a_staged_configuration_leaves_its_open_features_unknown
verifies:
  - REQ-TRS-CFGVAL-004
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_validity`. Fixtures:
`crates/syscribe/tests/fixtures/config_validity/model` and `.../staged`.

```gherkin
Feature: Three-valued evaluation (TC-TRS-CFGVAL-004)

  Scenario: draft Configuration
    Given a draft Configuration that names a group but none of its children
    When validate runs
    Then nothing is reported on it
    And a draft Configuration that deselects a mandatory feature and over-fills a group gets E216 and E218

  Scenario: staged Configuration
    Given a staged chain whose features are left open to a later stage
    When validate and feature-check run
    Then no finding is reported for an open feature
    And a staged Configuration that selects two alternatives gets E217
```
