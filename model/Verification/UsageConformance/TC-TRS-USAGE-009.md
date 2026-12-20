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

  Scenario: inline entries of a usage marked complete
    Given a usage marked isComplete: true with inline part, item and port entries typed by the definition, one nested in another, one given every value, one through a specialization, and one typed only through the part it redefines
    Then the usage's one W685 lists each mandatory attribute an entry leaves without a value by its path (rx.id, gw.inner.length, pdu.id)
    And an attribute given by a nested entry, by a nested entry redefining it under another name, or by the type, is not listed
    And the same entries in a usage not marked complete raise nothing, and a package marked complete covers them

  Scenario: placement
    Then isComplete on a usage or a package raises no W047, and on a definition it is W047
```
