---
type: TestCase
id: TC-TRS-USAGE-012
name: "A usage marked complete has enough usages for every mandatory part it inherits, counting only usages that say which feature they fill"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_multiplicity.rs
verifies:
  - REQ-TRS-USAGE-011
  - REQ-TRS-USAGE-012
tags:
  - format
  - multiplicity
---

```gherkin
Feature: Mandatory parts of a complete usage

  Scenario: forms that count
    Given complete pumps whose filter is a child subsetting filter, one subsetting Defs::Pump::filter, a child named filter, a child redefining filter, an inline entry subsetting filter, and one inherited through the usage's subsets chain
    Then no W685 and no W686 is raised

  Scenario: a type-only child
    Given a complete pump whose only child f3 is typed Defs::Filter and states no subsets
    Then its W685 lists 'filter' of 'Defs::Pump' (1..2: 0 usages), names Site::p::f3 and the line subsets: [filter]

  Scenario: effective lower bounds
    Given a truck definition with wheels [4..8]
    Then one child subsetting wheels with no multiplicity counts 4 and is quiet, three children of multiplicity 1 are listed as (4..8: 3 usages), and an entry redefining wheels with multiplicity 6 is quiet

  Scenario: a feature the definition fixes
    Given a car with wheels [4] of a type with nothing to set, spares [4] of a type with a mandatory attribute, and an engine with a mandatory attribute
    Then a complete car with no usages lists spares (4: 0 usages) and engine (1: 0 usages) and not wheels

  Scenario: child files of a complete usage
    Given a usage marked isComplete: true on its own file whose child elements subset filter with a type that has a mandatory mesh
    Then the child is W685 for 'mesh' naming the complete owner, a child with isComplete: false is quiet, and the children of a usage not marked complete are quiet
```
