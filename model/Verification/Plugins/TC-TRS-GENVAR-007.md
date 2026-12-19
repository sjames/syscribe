---
type: TestCase
id: TC-TRS-GENVAR-007
name: "Real generator traffic validates against the published schemas"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generator_variability.rs
verifies:
  - REQ-TRS-GENVAR-007
tags:
  - plugins
  - generators
  - variability
---

```gherkin
Feature: Real generator traffic validates against the published schemas

  Scenario: published
    When syscribe schema runs
    Then generator-request and generator-response are listed and printed without a model

  Scenario: real traffic
    Given the request for a staged Configuration and the response of each reference generator
    Then each validates against its schema

  Scenario: violations caught
    Given a response without files
    Then it does not validate
```
