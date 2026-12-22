---
type: TestCase
id: TC-TRS-CFGVAL-003
name: "validate reports requires and excludes constraints that a Configuration violates"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_validity.rs
testFunctions:
  - requires_and_excludes_are_reported_by_validate_and_by_feature_check
verifies:
  - REQ-TRS-CFGVAL-003
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_validity`. Fixtures:
`crates/syscribe/tests/fixtures/config_validity/model` and `.../staged`.

```gherkin
Feature: Cross-tree constraints (TC-TRS-CFGVAL-003)

  Scenario: requires and excludes in validate and feature-check
    Given a Configuration that selects Tracing without the Logging it requires
    And a Configuration that selects Riscv with the Lidar it excludes
    When validate and feature-check run
    Then both report E219 and E220 with the same messages
```
