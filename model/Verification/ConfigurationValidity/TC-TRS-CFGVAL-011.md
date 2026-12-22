---
type: TestCase
id: TC-TRS-CFGVAL-011
name: "configure reads a Configuration as validate does; --open reads unnamed features as open"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/effective_selection.rs
testFunctions:
  - configure_reads_a_complete_configuration_as_validate_does
  - configure_open_reads_every_unnamed_feature_as_open
verifies:
  - REQ-TRS-CFGVAL-010
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test effective_selection`. Fixtures:
`crates/syscribe/tests/fixtures/effective_selection/model`, `.../staged` and `.../default_value`.

```gherkin
Feature: configure agrees with validate (TC-TRS-CFGVAL-011)

  Scenario: a complete Configuration
    Given an approved Configuration that names only Nav
    When configure --json runs
    Then it is satisfiable with nothing forced or free, reading closed
    And a Configuration that writes a mandatory feature false is not satisfiable (exit 1)
    And a draft Configuration lists the features it does not name as free

  Scenario: --open
    When configure --open --json runs on the same Configuration
    Then Nav::Map and Radio are free and Brakes and Nav::Gps forced true, reading open
    And the text output lists each selection with its source
```
