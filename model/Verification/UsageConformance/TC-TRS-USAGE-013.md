---
type: TestCase
id: TC-TRS-USAGE-013
name: "More usages or distinct targets than a feature's upper bound is W686, complete or not"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_multiplicity.rs
verifies:
  - REQ-TRS-USAGE-013
  - REQ-TRS-USAGE-012
  - REQ-TRS-USAGE-014
tags:
  - format
  - multiplicity
---

```gherkin
Feature: Excess usages

  Scenario: three filters for filter [1..2]
    Given a pump with three children subsetting filter, two of them with no multiplicity
    When it is not marked complete, is in a package marked complete, or is marked complete itself
    Then it has one W686 naming 'filter' of 'Defs::Pump', 1..2, the three usages and multiplicity: "1"

  Scenario: inherited multiplicities
    Given a cart with wheels [4] and two children subsetting wheels with no multiplicity
    Then they add up to 8 and W686 names both, while four children of multiplicity 1 are quiet

  Scenario: nested subsetting
    Given a usage f1 subsetting filter [1] and g subsetting f1
    Then g is not counted again and no W686 is raised

  Scenario: references
    Given a pump naming s1 as its supply and a usage subsetting supply naming s2
    Then W686 names both targets, and the same target named twice is quiet

  Scenario: no duplicate
    Then an entry redefining filter with multiplicity 3 is W068 only, and two values for supply [1] are E686 only

  Scenario: gated alternatives that disagree
    Given a definition whose filter is two gated alternatives of multiplicity 1 and 3
    Then two usages of multiplicity 1 raise no W686 and a complete usage with none raises no W685 in the base model
```
