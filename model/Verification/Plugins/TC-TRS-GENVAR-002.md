---
type: TestCase
id: TC-TRS-GENVAR-002
name: "The request lists every feature, parameter and constraint with its resolved value"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-002
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: The request lists every feature, parameter and constraint with its resolved value

  Scenario: complete
    Given examples/staged-configuration
    When the request is built for each of its three Configurations
    Then variability lists both features, all four parameters and the constraint, with the values show prints

  Scenario: unfiltered
    Given a deselected feature with parameters and a compile-only parameter
    Then both are present in the request

  Scenario: additive
    Given the AIDL reference generator, or generate without a Configuration
    Then its output is unchanged, and variability is absent without a Configuration

  Scenario: deterministic
    Given the same model
    Then two requests are byte-identical
```
