---
type: TestCase
id: TC-TRS-CFGVAL-006
name: "E225 does not repeat a violation that validate reports, and every code is documented"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_validity.rs
testFunctions:
  - e225_does_not_repeat_a_violation_that_validate_reports
  - every_new_code_is_documented_and_explained
verifies:
  - REQ-TRS-CFGVAL-006
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test config_validity`. Fixtures:
`crates/syscribe/tests/fixtures/config_validity/model` and `.../staged`.

```gherkin
Feature: E225 and documentation (TC-TRS-CFGVAL-006)

  Scenario: E225 narrowed
    When feature-check --deep runs on the fixtures
    Then no Configuration that validate reports, or that is partial, gets E225

  Scenario: documented
    Then E216, E217, E218, E244, E219 and E220 have rows in the catalogue, the rules page and the spec, and explain knows them
```
