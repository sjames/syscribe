---
type: TestCase
id: TC-TRS-FMT-005
name: "type: in a features: entry names the usage kind only"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/feature_keys.rs
tags:
  - format
verifies:
  - REQ-TRS-FMT-005
---

```gherkin
Feature: type: is the usage kind

  Scenario: A usage kind in type: is accepted
    Given features: entries with "type: Port", "type: Part" and "type: Attribute"
    When the model is validated
    Then there is no W066

  Scenario: A type in type: is W066 and still read as typedBy:
    Given a features: entry "mass" with "type: ISQ::MassValue"
    When the model is validated
    Then W066 tells the author to write "typedBy: ISQ::MassValue"
    And the entry is exported as "attribute mass : ISQ::MassValue"
```
