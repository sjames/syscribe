---
type: TestCase
id: TC-TRS-USAGE-009
name: "A usage marked complete gives a value for every mandatory attribute it inherits"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance_b.rs
verifies:
  - REQ-TRS-USAGE-009
tags:
  - format
---

```gherkin
Feature: Completeness

  Scenario: a usage marked complete
    Given a definition with mandatory, optional, valued, defaulted, type-defaulted and derived attributes, a part, and a mandatory attribute element
    When usages typed by it are marked isComplete: true
    Then a usage that gives every mandatory attribute is quiet, one through a specialization that gives a value is quiet
    And each other usage is one W685 listing every missing mandatory attribute and none of the others
    And a usage not marked complete is quiet

  Scenario: a package marked complete
    Given a package _index.md with isComplete: true
    Then a usage anywhere beneath it is checked, a usage with isComplete: false is not, and a definition is not

  Scenario: placement
    Then isComplete on a usage or a package raises no W047, and on a definition it is W047
```
