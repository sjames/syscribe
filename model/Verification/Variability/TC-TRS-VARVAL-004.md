---
type: TestCase
id: TC-TRS-VARVAL-004
name: "A value reference to a variant-dependent attribute follows the product"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_value_refs.rs
verifies:
  - REQ-TRS-VARVAL-006
tags:
  - variability
  - references
---

```gherkin
Feature: Value references to variant-dependent attributes

  Scenario: prose
    When export --resolved runs without --config
    Then a reference to a gated group and to a bound attribute stays as written and an ordinary one renders
    And with --config each renders the product's value, show leaves it as written and validate reports no E331

  Scenario: refs
    When refs runs on the gated attribute and on the bound one
    Then it lists each alternative with its value and condition, and the parameter a bound one reads

  Scenario: machines and steps
    Given machines and steps that read a bound and a gated attribute
    When simulate --config runs for two products
    Then every scenario passes, and validate with and without --config reports no E331 or E886

  Scenario: no configuration
    When simulate runs without --config
    Then the bound reference asks for a Configuration as the parameter does, and the gated one says it is variant-dependent and lists the Configurations

  Scenario: copies
    Then a literal equal to any alternative's value is W095
```
