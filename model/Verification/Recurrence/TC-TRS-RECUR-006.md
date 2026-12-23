---
type: TestCase
id: TC-TRS-RECUR-006
name: "validate --as-of adds W780-W783, I780 and I781, draft-suppressed and --deny-gateable, and plain validate stays clock-free (W943 included)"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-006
---

Verifies that plain `validate` raises none of the agenda codes and no `W943`, that `validate --as-of D` raises them, that `--deny W780` exits 2, that a draft element raises none, and that a malformed `--as-of` is a usage error.

```gherkin
Feature: validate --as-of

  Scenario: Plain validate is clock-free
    Given a recurring TestCase never run and an expired ResidualRisk
    When the model is validated without --as-of
    Then no W780 and no W943 is raised

  Scenario: The gate
    Given an overdue item
    When the model is validated with --as-of 2027-06-01 --deny W780
    Then it exits 2
```
