---
type: TestCase
id: TC-TRS-GENVAR-009
name: "The aconfig generator maps features and Boolean parameters to flags"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-009
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: The aconfig generator maps features and Boolean parameters to flags

  Scenario: mapping
    Given open, closed and undecided features
    Then the flags are READ_WRITE, READ_ONLY, and READ_WRITE with DISABLED

  Scenario: names
    Given the generated files
    Then every package and flag name matches the aconfig.proto grammar

  Scenario: not expressible
    Given a Real parameter and an excludes constraint
    Then each is named in diagnostics

  Scenario: committed example
    Given the committed example output
    Then generate aconfig --check exits 0
```
