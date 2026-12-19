---
type: TestCase
id: TC-TRS-GENVAR-006
name: "The options table reaches the generator unchanged"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-006
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: The options table reaches the generator unchanged

  Scenario: passed through
    Given options with strings, numbers, a list and a nested table
    Then the request carries the same values as JSON

  Scenario: absent
    Given no options table
    Then the request has no options key

  Scenario: drift
    Given an option whose change alters the output
    Then generate --check exits 2
```
