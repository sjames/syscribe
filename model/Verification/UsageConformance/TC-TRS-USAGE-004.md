---
type: TestCase
id: TC-TRS-USAGE-004
name: "The number of values lies within the feature's effective multiplicity (E686)"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance.rs
verifies:
  - REQ-TRS-USAGE-005
tags:
  - format
---

```gherkin
Feature: Value count

  Scenario: own multiplicity
    Given an entry of multiplicity 1 bound to [1, 2, 3]
    When validate runs
    Then E686 names the count and the multiplicity, and no member is E682

  Scenario: inherited multiplicity
    Then a redefinition of pair (2..3) with four values or one value is E686, with two values quiet

  Scenario: the SysML v2 default and named bounds
    Then an attribute of a definition with no multiplicity takes exactly one value
    And a feature with a named bound (0..n) is not compared
```
