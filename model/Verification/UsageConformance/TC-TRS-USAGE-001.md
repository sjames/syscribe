---
type: TestCase
id: TC-TRS-USAGE-001
name: "A value is checked against the effective type of its feature, inherited through redefinition and subsetting"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance.rs
verifies:
  - REQ-TRS-USAGE-002
tags:
  - data-types
---

```gherkin
Feature: Effective type

  Scenario: a type named relative to the owner's package
    Given entries typed Sub::Small, Small and Ecu::Sub::Small inside Ecu, each bound to 50
    When validate runs
    Then each is E682 against Ecu::Sub::Small's range 0..9

  Scenario: inherited by redefinition, explicit or by name
    Given a usage of PduDef that redefines length (0..255) and label (pattern) without a type
    When validate runs
    Then a value outside the type is E682 naming the type and the redefined feature, and values inside are quiet

  Scenario: transitive, through subsets, and on usage elements
    Then an untyped redefinition in between, an entry that subsets PduDef::length and an Attribute element redefining length explicitly or by name are each E682

  Scenario: nested entries and lists
    Then a nested entry is E682 named by its path (nest.inner)
    And a list is checked member by member, naming the member, with no garbled message

  Scenario: unresolved, bound and gated values
    Then an unresolved type or redefinition is not checked (E111/E113 report it)
    And a value bound to a feature parameter is not checked on the base model
    And each gated alternative's own value is checked, while an inherited type is used only when every alternative agrees
```
