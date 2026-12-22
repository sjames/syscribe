---
type: TestCase
id: TC-TRS-PLANITEM-002
name: "The effective priority is inherited from open waiters over blockedBy, parent and achieves, never written, and harmless in a cycle"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_priority.rs
verifies:
  - REQ-TRS-PLANITEM-012
testFunctions:
  - effective_priority_is_inherited_from_open_waiters_and_never_written
  - a_cycle_is_harmless_and_the_nearest_origin_wins_ties_by_id
tags:
  - planning
---

```gherkin
Feature: Effective priority (TC-TRS-PLANITEM-002)

  Scenario: the worked example of ADR-SYS-PLANITEM-002
    Given an urgent item blocked by a low composite whose one open step has no priority
    When next --json is run
    Then the step is effectively urgent, raised by the urgent item via the urgent item and the composite
    And no file changes

  Scenario: what raises nothing
    Then a cited question, a met blocker and a done waiter raise nothing
    And an unmet ADR blocker raises the open item that achieves the ADR

  Scenario: the waiter is done
    When the urgent item is done
    Then its former blocker returns to medium with raisedBy null

  Scenario: cycles and ties
    Given a blockedBy cycle holding an urgent item, and items raised by several waiters
    Then the cycle members are urgent, and raisedBy names the nearest origin, ties broken by id
```
