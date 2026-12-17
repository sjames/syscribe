---
type: TestCase
id: TC-TRS-FMT-006
name: "loopKind: loop is an unconditional LoopAction"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/loop_kind_loop.rs
testFunctions:
  - an_unconditional_loop_validates_clean
  - a_loop_with_a_condition_is_e117
  - an_unknown_loop_kind_is_still_e117_and_names_loop
  - an_unconditional_loop_in_an_executable_action_is_e887
  - an_unconditional_loop_round_trips_through_sysml
tags:
  - format
  - action-flow
verifies:
  - REQ-TRS-FMT-006
---

```gherkin
Feature: loopKind: loop

  Scenario: An unconditional loop validates clean
    Given an ActionDef with a LoopAction "poll" with "loopKind: loop" and no condition
    When the model is validated
    Then there is no E117, E887, W047 or W938

  Scenario: A loop with a condition is E117
    Given the same LoopAction with "condition: x > 0"
    When the model is validated
    Then E117 names the sub-action "poll" and its condition

  Scenario: An unknown loop kind lists loop among the kinds
    Given a LoopAction with "loopKind: forever"
    When the model is validated
    Then E117 says the kind is expected to be "while, until, for or loop"

  Scenario: An executable action cannot run an unconditional loop
    Given the ActionDef also declares variables
    When the model is validated
    Then E887 says the loop "poll" never ends

  Scenario: The loop round-trips through SysML v2
    Given the ActionDef with the unconditional loop
    When it is exported with export-sysml and the text is ingested again
    Then the text holds "loop {"
    And the ingested LoopAction has "loopKind: loop" and no condition
    And there is no E117
```
