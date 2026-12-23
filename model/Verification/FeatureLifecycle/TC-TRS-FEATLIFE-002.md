---
type: TestCase
id: TC-TRS-FEATLIFE-002
name: "A deprecated or retired feature names its replacement with replacedBy"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/feature_lifecycle.rs
verifies:
  - REQ-TRS-FEATLIFE-002
tags:
  - variability
  - feature-model
---

```gherkin
Feature: replacedBy

  Scenario: Valid replacement
    Given a deprecated feature with replacedBy: [FEAT-LOGGER], an active feature
    Then validate raises no E258

  Scenario: Invalid replacements
    Then replacedBy naming an unknown feature, the feature itself or a retired feature is E258
    And replacedBy on an active feature is E258

  Scenario: Chain
    Given a deprecated feature replaced by a deprecated feature replaced by an active one
    Then feature shows the active end of the chain

  Scenario: Tree path
    Given a featureTree: entry with replacedBy: naming a dotted tree path
    Then it resolves to the sheet's feature
```
