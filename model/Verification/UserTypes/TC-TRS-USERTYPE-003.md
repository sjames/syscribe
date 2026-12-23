---
type: TestCase
id: TC-TRS-USERTYPE-003
name: "Declared fields are typed values: E004 when required and absent, E770 when ill-typed, W771 when undeclared"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-003
---

Verifies every value type (string with pattern, integer and number with range and unit, boolean,
date, datetime, enum, user, lists), defaults, `E004` for an absent required field without a
default, `E770` for an ill-typed value and `W771` for an undeclared key.

```gherkin
Feature: Typed fields

  Scenario: A number field in another unit is converted
    Given a Habit with target declared as number in min
    When target is written as "0.5 h"
    Then validation raises nothing and show prints 30 min

  Scenario: An enum value outside the declaration
    Given a Habit with cadence declared as enum daily, weekly, monthly
    When cadence is hourly
    Then E770 names the declared values
```
