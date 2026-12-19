---
type: TestCase
id: TC-TRS-GENVAR-001
name: "A platform configuration file is generated end to end from a staged Configuration"
status: active
testLevel: L4
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-001
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: A platform configuration file is generated end to end from a staged Configuration

  Scenario: end to end
    Given a staged Configuration, a generator that reads only variability and options, and its options table
    When generate runs with the Configuration and then with --check
    Then the platform files and the manifest are written and --check exits 0

  Scenario: a model change reaches the file
    Given the generated files
    When the state of a late-bound feature changes in the model
    Then --check exits 2 and regenerating updates the file
```
