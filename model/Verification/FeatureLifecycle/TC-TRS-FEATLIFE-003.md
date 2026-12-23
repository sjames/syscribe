---
type: TestCase
id: TC-TRS-FEATLIFE-003
name: "validate reports a Configuration that selects a deprecated, proposed or retired feature"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/feature_lifecycle.rs
verifies:
  - REQ-TRS-FEATLIFE-003
tags:
  - variability
  - feature-model
---

```gherkin
Feature: Configurations against the feature lifecycle

  Scenario: Deprecated
    Given an approved Configuration naming a deprecated feature
    Then validate raises W236 naming the replacement
    And validate --deny W236 exits 2
    When the Configuration is draft
    Then validate raises no W236

  Scenario: Implied selection
    Given a released Configuration selecting a child of a deprecated parent
    Then validate raises W236 on the parent, naming the child

  Scenario: Proposed and retired
    Then an approved Configuration naming a proposed feature is W237
    And a draft Configuration naming a retired feature is E246
    And a retired Configuration naming it raises nothing
```
