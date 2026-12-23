---
type: TestCase
id: TC-TRS-USERTYPE-004
name: "A declared type takes only its declared statuses, defaulting to draft, active, retired"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-004
---

Verifies that `status:` on an element of a declared type must be one of its statuses (default
`draft`, `active`, `retired`; `statuses = []` declares no lifecycle), with `E007` otherwise, and
that `set <id> status=` checks the declared statuses before writing.

```gherkin
Feature: Statuses of declared types

  Scenario: A status outside the declaration
    Given a Habit type with statuses active, paused, retired
    When a Habit has status done
    Then E007 lists active, paused, retired
```
