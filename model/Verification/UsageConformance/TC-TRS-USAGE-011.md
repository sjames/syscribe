---
type: TestCase
id: TC-TRS-USAGE-011
name: "A usage marked complete names a target for every mandatory reference it inherits"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_multiplicity.rs
verifies:
  - REQ-TRS-USAGE-010
tags:
  - format
  - references
---

```gherkin
Feature: Mandatory references of a complete usage

  Scenario: the issue's example
    Given a Pump definition with a mandatory address, a mandatory reference supply and filter [1..2]
    And a usage pump1 in a package marked isComplete: true that gives only the address
    When validate runs
    Then pump1 has one W685 listing 'supply' of 'Defs::Pump' (reference: 0 of 1 targets) and 'filter' of 'Defs::Pump' (1..2: 0 usages), and not address

  Scenario: targets
    Given complete pumps naming the supply by value, by references, by a subsets entry naming a usage outside the pump, by an entry redefining it under another name, through a definition's value or default, in a child element named supply, and through the usage's own subsets chain
    Then no W685 lists the supply

  Scenario: too few distinct targets
    Given a complete pump whose supply value names nothing, and a complete twin pump whose two supplies name the same element
    Then the first W685 lists (reference: 0 of 1 targets) and E685 reports the value, the second (reference: 1 of 2 targets), and two distinct supplies are quiet

  Scenario: exempt
    Then a derived reference, a cross feature, a usage with isComplete: false and a usage not marked complete raise no W685
```
