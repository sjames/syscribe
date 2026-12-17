---
type: TestCase
id: TC-TRS-SMEXEC-002
name: "an exit cancels a state's due-but-queued timers and re-entry arms them afresh"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/sm_timer_cancel.rs
verifies:
  - REQ-TRS-SMEXEC-002
tags:
  - state-machine
---

```gherkin
Feature: timers of one state activation (GH #512)

  Scenario: two timers due at once, one a self-transition
    Then only the self-transition fires, the other timer is cancelled, and both are re-armed from the re-entry

  Scenario: a periodic internal timer and an external self-transition meet
    Then the tick due at that instant is cancelled and only one tick fires at the next second

  Scenario: hierarchy
    Then a parent's self-transition cancels its child's due timer, and a child's self-transition keeps the parent's timer

  Scenario: internal transitions
    Then an internal transition neither cancels nor restarts the state's timers

  Scenario: run to completion
    Then after the macrostep exactly one timer per transition is armed and no stale signal remains

  Scenario: workaround
    Then routing a timeout through a choice state with eventless guarded transitions behaves as before

  Scenario: SCXML export
    Then each entry bumps a generation counter that the delayed event carries and the timer transition checks
```
