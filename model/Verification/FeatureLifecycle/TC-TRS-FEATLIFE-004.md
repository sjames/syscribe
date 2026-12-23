---
type: TestCase
id: TC-TRS-FEATLIFE-004
name: "Feature-model analysis treats a retired feature as deselected in every product"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/feature_lifecycle.rs
verifies:
  - REQ-TRS-FEATLIFE-004
tags:
  - variability
  - feature-model
---

```gherkin
Feature: Analysis without the retired features

  Scenario: Count
    Given a model with 4 valid products, 2 of which contain Camera
    When Camera is proposed or deprecated
    Then feature-check --count reports 4
    When Camera is retired
    Then feature-check --count reports 2
    And feature-check --deep reports no E224 for Camera

  Scenario: configure
    Then configure lists Camera under retired and not among the free choices

  Scenario: Reported once
    Given an approved Configuration that selects the retired Camera
    Then feature-check --deep reports no E225
    And configure reports it unsatisfiable because Camera is retired
```
