---
type: TestCase
id: TC-TRS-CFGVAL-007
name: "Plain validate checks every Configuration against its feature model"
status: active
testLevel: L3
sourceFile: repo:crates/syscribe/tests/config_validity.rs
testFunctions:
  - every_kind_of_violation_is_reported_by_plain_validate_without_deep
verifies:
  - REQ-TRS-CFGVAL-000
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_validity`. Fixtures:
`crates/syscribe/tests/fixtures/config_validity/model` and `.../staged`.

```gherkin
Feature: Bill-of-features check in validate (TC-TRS-CFGVAL-007)

  Scenario: every kind of violation without --deep
    Given a model with one Configuration per kind of violation
    When validate runs
    Then E216, E217, E218, E219, E220 and E244 are reported and E225 is not
```
