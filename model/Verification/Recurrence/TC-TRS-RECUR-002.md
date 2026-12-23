---
type: TestCase
id: TC-TRS-RECUR-002
name: "A floating schedule counts from the last completion and a fixed one follows its calendar grid, with grace, lead and until"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-002
---

Verifies the next due date and state of floating and fixed recurrences: `soon`, `due` within the grace, `overdue` after it, an early completion of a fixed occurrence counting for it, a late one not skipping the next, `never`, `since` and `until`.

```gherkin
Feature: Schedules

  Scenario: Floating from the last completion
    Given a P1Y item with grace P30D last done 2026-04-11
    When due is run as of 2027-03-15, 2027-04-20 and 2027-05-12
    Then it is soon, due and overdue, next due 2027-04-11

  Scenario: A fixed monthly grid
    Given an item recurring every P1M on 01 with lead P3D completed 2026-11-29
    When due is run as of 2026-12-05
    Then the next due date is 2027-01-01
```
