---
type: TestCase
id: TC-TRS-LSP-028
name: "Hover and the activation lens name the selected configuration and why"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_configuration.rs
verifies:
  - REQ-TRS-LSP-028
tags:
  - lsp
  - variability
---

```gherkin
Feature: Hover and lens in the selected configuration

  Scenario: an inactive element
    Given CONF-FX-001 is selected
    When the satellite requirement's id is hovered
    Then the hover says it is not active in CONF-FX-001 because of appliesWhen: Features::Link::Sat
    And it lists Features::Link::Sat as not selected
    When its appliesWhen: key is hovered
    Then the hover lists the configurations it is active in, then the same section
    And its code lens reads "active in 0 of 1 configuration · not active in CONF-FX-001"

  Scenario: an active element
    When an ungated requirement's id is hovered
    Then the hover says it is active in CONF-FX-001 with no appliesWhen
```
