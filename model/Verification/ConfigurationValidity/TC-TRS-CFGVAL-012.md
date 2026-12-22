---
type: TestCase
id: TC-TRS-CFGVAL-012
name: "defaultValue is not part of the format"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/effective_selection.rs
testFunctions:
  - default_value_is_w047_naming_its_replacements
  - the_specification_defines_no_default_value_field
verifies:
  - REQ-TRS-CFGVAL-011
tags:
  - variability
  - feature-model
  - validation
---

Run with `cargo test -p syscribe --test effective_selection`. Fixtures:
`crates/syscribe/tests/fixtures/effective_selection/model`, `.../staged` and `.../default_value`.

```gherkin
Feature: defaultValue retired (TC-TRS-CFGVAL-012)

  Scenario: defaultValue on a feature
    Given a FeatureDef file and a featureTree: entry each with defaultValue: true
    When validate runs
    Then each gets W047 naming mandatory: true, a features: entry and a derivedFrom: base

  Scenario: the specification
    Then the FeatureDef schema has no defaultValue row and §9.10 reads the effective selection
```
