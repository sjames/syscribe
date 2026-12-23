---
type: TestCase
id: TC-TRS-RECUR-003
name: "The done date comes from the latest pass of a TestCase, a completions: entry, the closed records of a repeats: chain, or a doneField"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-003
---

Verifies the done date per type: a TestCase's latest pass in the timestamp's own offset kept as `lastPass` when a later failure supersedes it (state `failing`), an undated pass counting from `ingestedOn`, `completions:` entries with `outcome: done` only, `E781`, `set <PI> completion.add` and `set <id> recurs=`, the `ReviewRecord` `repeats:` chain and `E782`, and a user type's `doneField` with `W782` when it is unset.

```gherkin
Feature: Done dates

  Scenario: A later failure keeps the last pass
    Given a recurring TestCase with a pass finished 2026-03-01T23:30:00-05:00 then a fail on 2026-06-01
    When due is run as of 2026-07-01
    Then its last done date is 2026-03-01 and its state is failing

  Scenario: A skipped completion does not reset the clock
    Given a monthly item done 2026-10-01 and skipped 2026-11-01
    When due is run as of 2026-11-10
    Then its next due date is 2026-11-01
```
