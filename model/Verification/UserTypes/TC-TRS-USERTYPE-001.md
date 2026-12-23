---
type: TestCase
id: TC-TRS-USERTYPE-001
name: "A [types] declaration is read, and a malformed one is W770 and ignored as a whole"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-001
---

Verifies that `[types.<Name>]` tables are read before elements are classified, and that a
malformed declaration (bad name, reuse of a built-in type, link-type or prefix name, unknown key,
bad field type) raises `W770` naming the reason and is ignored whole.

```gherkin
Feature: Declaring element types

  Scenario: A malformed declaration is W770 and ignored
    Given a .syscribe.toml declaring Person, Habit and Possession, plus types named Requirement and habit-log
    When the model is validated
    Then each bad declaration raises W770 with its reason
    And elements of Person, Habit and Possession raise no E005
```
