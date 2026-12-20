---
type: TestCase
id: TC-TRS-VARVAL-006
name: "The web detail panel lists every alternative with its condition"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-server/tests/variant_values_panel.rs
verifies:
  - REQ-TRS-VARVAL-005
tags:
  - variability
---

```gherkin
Feature: Variant values in the web detail panel

  Scenario: an element with alternatives and a bound value
    When the detail panel of the element is requested
    Then a Variant values section lists each alternative with its value and condition and the bound value with its parameter
    And a value that does not vary is not listed, and the body keeps the reference as written

  Scenario: an element whose values do not vary
    Then its panel has no Variant values section
```
