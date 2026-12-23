---
type: TestCase
id: TC-TRS-RECUR-007
name: "Recurrence keeps suspect links and baselines clock-free, orders due items first in next, and done prints the completion command"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-007
---

Verifies that `next --as-of` offers an overdue recurring item before a non-recurring one of the same priority and skips one not yet within its window, that `done` on a recurring item prints `completion.add`, and that `baseline show --due` evaluates the agenda as of the baseline's date. The suspect and seal exclusion of `completions:` is unit-tested in `crates/syscribe-model/src/recurrence.rs`.

```gherkin
Feature: Interactions

  Scenario: next tie-break
    Given two high-priority items, one recurring and overdue
    When next is run as of 2026-12-23
    Then the overdue recurring item is offered first

  Scenario: Appending an occurrence is no content change
    Given a recurring PlanningItem
    When a completions entry is added
    Then its suspect projection and baseline content hash are unchanged
```
