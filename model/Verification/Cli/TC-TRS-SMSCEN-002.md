---
type: TestCase
id: TC-TRS-SMSCEN-002
name: "A state-machine scenario states which actions ran, how many times and in which order"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sm_action_steps.rs
verifies:
  - REQ-TRS-SMSCEN-002
tags:
  - state-machine
---

```gherkin
Feature: action steps in state-machine scenarios

  Scenario: the issue example
    Then the Door scenario without an action step leaves the remove-action mutant alive, and with `Then action RingBell ran` mutate scores 100%

  Scenario: every kind of action and the window
    Then effects, entry, exit and do actions, a nested state's entry and a performed ActionDef count, since the last group of When steps or since the start

  Scenario: failures
    Then a step that does not hold fails and lists the actions that ran in the window

  Scenario: names
    Then an action the machine never runs is an error listing the ones it runs, and an ambiguous basic name is an error listing the qualified names

  Scenario: vocabulary
    Then a Given or When form, a negative count and a one-action order list are E886

  Scenario: mutants
    Then every remove-action mutant of the machine is killed by the scenarios

  Scenario: capability
    Then actionRanSteps is listed by capabilities and detected by W329 in a model that uses the steps
```
