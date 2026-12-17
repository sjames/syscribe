---
type: TestCase
id: TC-TRS-SCHEMA-003
name: "W047 fires on an unrecognized key inside a features: entry"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/feature_keys.rs
tags:
  - schema
  - validation
verifies:
  - REQ-TRS-SCHEMA-003
---

```gherkin
Feature: Unrecognized keys inside features: entries warn

  Scenario: An unknown key in a feature entry raises W047
    Given a PartDef whose features: entry "lamp" declares "bogusKey: 1"
    When the model is validated
    Then a W047 warning names the key "bogusKey" and the entry "lamp"

  Scenario: An element field misplaced in a feature entry says where it belongs
    Given a features: entry "userToLamp" that declares a connections: list
    When the model is validated
    Then a W047 warning names "connections" and says it belongs at the top level of the owning element

  Scenario: A key in a nested features: list is checked by its path
    Given a features: entry "engine" with a nested features: entry "mass" that declares "wibble: 3"
    When the model is validated
    Then a W047 warning names the key "wibble" and the entry "engine.mass"

  Scenario: Recognized feature keys raise nothing
    Given features: entries using only recognised inline-feature fields
    When the model is validated
    Then no W047 warning is reported

  Scenario: A Configuration's features: map is not checked
    Given a Configuration whose features: map selects a feature
    When the model is validated
    Then no W047 warning is reported for that map
```
