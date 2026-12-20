---
type: TestCase
id: TC-TRS-USAGE-003
name: "A reference value resolves (E685) and conforms to the feature's type (W684)"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance.rs
verifies:
  - REQ-TRS-USAGE-004
tags:
  - references
---

```gherkin
Feature: Reference values

  Scenario: unresolved
    Given a usage of PduDef whose referential features are bound to names of nothing
    When validate runs
    Then each is E685, inline or as a usage element
    And a unique display name alone does not resolve, a qualified name or an id does

  Scenario: feature chains
    Then Ecu::Board::slotA and Ecu::Board.bank.deep resolve and Ecu::Board.nope is E685

  Scenario: type conformance
    Then a reference to a PduDef usage or to PduDef itself on a CanController feature is W684
    And a reference to a FastController usage is quiet
    And a usage (entry or element) typed PduDef that subsets a CanController feature is W684

  Scenario: inline reference attributes
    Then an inline Attribute with isReference true typed by a PartDef raises no E123, one without it still does
```
