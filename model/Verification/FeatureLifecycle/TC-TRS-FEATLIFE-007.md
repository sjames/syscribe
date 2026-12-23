---
type: TestCase
id: TC-TRS-FEATLIFE-007
name: "A lifecycle change of a feature makes no trace link to it suspect"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/feature_lifecycle.rs
verifies:
  - REQ-TRS-FEATLIFE-001
tags:
  - variability
  - feature-model
  - suspect-links
---

```gherkin
Feature: The suspect projection of a feature leaves out its lifecycle

  Background:
    Given a design element linked to FEAT-CAMERA by a custom link type
    And the link is baselined with suspect accept --all-unbaselined

  Scenario: Deprecate
    When FEAT-CAMERA gets status: deprecated and then replacedBy: [FEAT-LOGGER]
    Then validate raises no W090

  Scenario: Retire
    When FEAT-CAMERA goes from proposed to retired with replacedBy: FEAT-LOGGER
    Then validate raises no W090

  Scenario: Normative change
    When FEAT-CAMERA gains a requires: entry, or its body changes
    Then validate raises one W090 on the linking element

  Scenario: Other types unchanged
    Given a Requirement linked and baselined the same way
    When the Requirement is set to deprecated
    Then validate raises one W090 on the linking element
```
