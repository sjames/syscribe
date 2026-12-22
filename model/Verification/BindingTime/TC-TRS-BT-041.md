---
type: TestCase
id: TC-TRS-BT-041
name: "residual names the constraints that open choices can break"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/params_validity.rs
verifies:
  - REQ-TRS-BT-041
tags:
  - variability
  - binding-time
---

```gherkin
Feature: residual names the constraints that open choices can break

  Scenario: breakable
    Given two open features that exclude each other
    Then residual lists the rule with an example combination

  Scenario: already guaranteed
    Given one of them closed as deselected
    Then the rule is not listed

  Scenario: parameter constraint
    Given open parameters whose ranges allow a violation
    Then the constraint is listed

  Scenario: undecidable
    Given a constraint that cannot be decided from the ranges
    Then it is listed as unknown

  Scenario: mandatory follows its parent
    Given a mandatory abstract alternative group whose children are open
    Then residual lists the group rule and no mandatory rule

  Scenario: opt-in warning
    Given the opt-in key and a Configuration that is not draft
    Then validate raises the warning, and raises nothing without the key
    And a draft Configuration is not reported, and a malformed key is a warning

```
