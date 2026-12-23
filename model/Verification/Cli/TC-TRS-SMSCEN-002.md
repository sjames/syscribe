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

  Scenario: composite, part-qualified steps
    Then in a composite of a controller and two doors of one machine, `<part> ran action`, `did not run action`, `ran action <A> <n> times` and `ran the actions … in this order` judge that part's actions in the window opened by the latest When group, or since the start

  Scenario: composite failures
    Then a part-qualified step that does not hold fails, names the part and lists what that part ran

  Scenario: composite names and parts
    Then an action the part's machine does not run, an unknown part, an unqualified action run by two parts, an unqualified unknown action and an unqualified order across parts are errors naming the candidates

  Scenario: composite vocabulary
    Then a Given or When form, a negative count, a missing name, a count after did not run, a one-action order, an order without in this order and two actions in a single-action form are E886, and the unqualified forms are accepted

  Scenario: composite mutants
    Then a remove-action mutant of the controller's machine survives scenarios without action steps and every remove-action mutant of every part is killed with them

  Scenario: composite capability
    Then a part-qualified action step is detected as actionRanSteps by W329
```
