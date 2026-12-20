---
type: TestCase
id: TC-TRS-VARVAL-003
name: "A features entry or attribute value bound to a feature parameter is substituted and checked"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_bound_values.rs
verifies:
  - REQ-TRS-VARVAL-004
tags:
  - variability
---

```gherkin
Feature: Bound values

  Scenario: projection
    Given entries, an Attribute value and an AttributeDef default bound to feature parameters
    When export runs with and without --config
    Then the base keeps the placeholder and each product has the typed value, with the parameter's unit when the entry has none
    And validate reports no placeholder, range, unit or data-type finding

  Scenario: diagnostics
    Given a mistyped parameter, an ungated and a gated entry bound to an optional feature, a runtime parameter, a unit that differs from the parameter's and a unit on an entry whose parameter declares none
    Then E241, one E242 for the ungated entry, W246 and E254 are reported, and text around a placeholder is a plain string
    And a unit on an entry bound to a parameter that declares no unit is accepted

  Scenario: range
    Given a Configuration that binds the parameter outside its range
    Then E247 names the entry, the Configuration and the range

  Scenario: unbound
    Given a gated entry bound to a required parameter no Configuration binds
    Then W245 names the Configuration in which it is active

  Scenario: consumers
    Then feature lists the owner as a consumer of each parameter
```
