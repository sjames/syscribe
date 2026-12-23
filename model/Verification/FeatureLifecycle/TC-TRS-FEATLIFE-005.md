---
type: TestCase
id: TC-TRS-FEATLIFE-005
name: "A feature or design element that the retirement of a feature makes dead is reported with W241"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/feature_lifecycle.rs
verifies:
  - REQ-TRS-FEATLIFE-005
tags:
  - variability
  - feature-model
---

```gherkin
Feature: What a retirement makes dead

  Scenario: Features
    Given Camera is retired
    Then its child Zoom is W241 naming Camera
    And a feature whose requires: names Camera is W241
    When Zoom is retired too
    Then Zoom raises no W241

  Scenario: Design elements
    Then a PartDef with appliesWhen: Camera is W241
    And a PartDef with appliesWhen: Camera or Logger raises nothing
    And a draft PartDef with appliesWhen: Camera raises nothing

  Scenario: Deep analysis
    Then feature-check --deep reports W241 in place of E224 and W021
```
