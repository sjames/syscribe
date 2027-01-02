---
type: TestCase
id: TC-TRS-SMVAR-003
name: "Conditioned sub-states and transitions are listed by feature, compared between products and announced by simulate"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/state_entry_conditions.rs
testFunctions:
  - the_entries_are_listed_compared_and_announced
verifies:
  - REQ-TRS-SMVAR-003
tags:
  - variability
  - state-machine
  - cli
---

Run with `cargo test -p syscribe --test state_entry_conditions`.

```gherkin
Feature: Listings of conditioned sub-states and transitions (TC-TRS-SMVAR-003)

  Scenario: The feature lists the entries
    Given the door machine of TC-TRS-SMVAR-001
    When "feature F::AutoClose" and "list StateDef --feature F::AutoClose" run
    Then Gates lists "D::Door.closing", "D::Door.open.transitions[1]" and "D::Door.closing.transitions[0]"
    And the list names "D::Door"

  Scenario: The diff names the entries
    When the two configurations are compared
    Then the diff lists "subStates:closing" and "transition open → closing (open.transitions[1])" for the machine

  Scenario: simulate says the machine is a superset
    When simulate runs without --config
    Then stderr carries one note that names the machine and "no single product", stdout carries none, and the exit code is 0
    And with --config no note is written

  Scenario: The model declares the capability
    When capabilities --json runs
    Then "stateEntryConditions" is listed
```
