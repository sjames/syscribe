---
type: TestCase
id: TC-TRS-FEATLIFE-001
name: "A FeatureDef and a featureTree entry take a status of proposed, active, deprecated or retired"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/feature_lifecycle.rs
verifies:
  - REQ-TRS-FEATLIFE-001
tags:
  - variability
  - feature-model
---

```gherkin
Feature: The status of a feature

  Scenario: Vocabulary
    Given a FeatureDef with status: deprecated
    Then validate raises no finding about the field
    When the status is obsolete
    Then validate raises E007 naming proposed, active, deprecated and retired

  Scenario: Both forms alike
    Given a featureTree: entry with status: retired and a FeatureDef file with status: retired
    Then validate and feature-check --deep treat them alike

  Scenario: Own state
    Given a retired feature with a child that has no status
    Then the child stays active
```
