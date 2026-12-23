---
type: TestCase
id: TC-TRS-RECUR-001
name: "recurs: accepts ISO periods and words, clamps month arithmetic, and a malformed value is E780"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-001
---

Verifies the period grammar of `recurs:` (short and full form), month and year arithmetic that clamps to the month's last day from the anchor, `E780` for each malformed form, and `W047`/`W771` where `recurs:` is not admitted. Unit tests of the date arithmetic are in `crates/syscribe-model/src/recurrence.rs`.

```gherkin
Feature: The recurs: grammar

  Scenario: Well-formed periods validate cleanly
    Given PlanningItems with recurs: P6M, every 6 months, yearly and a full map
    When the model is validated
    Then no E780, W047 or W771 is raised

  Scenario: Malformed periods are E780
    Given recurs: P1Y6M, P0D, fortnightly, PT8H, an on: that does not fit the unit, a bad since and until before since
    When the model is validated
    Then each raises one E780

  Scenario: Month arithmetic clamps
    Given a monthly item done 2026-01-31
    When due is run as of 2026-01-31
    Then the next due date is 2026-02-28, and 2026-03-31 for a P2M item
```
