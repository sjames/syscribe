---
type: TestCase
id: TC-TRS-SMMUT-002
name: "mutate skips swaps of disjoint guards and reports grid-equivalent literal shifts apart"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sm_mut.rs
verifies:
  - REQ-TRS-SMMUT-002
tags:
  - state-machine
---

The integration tests are in `crates/syscribe/tests/sm_mut.rs`. Unit tests of the interval, complement and grid arithmetic are in `crates/syscribe-model/src/sm_mut.rs`.

```gherkin
Feature: equivalent mutants are not survivors

  Scenario: a swap of transitions with complementary guards is skipped and reported
    Given two transitions of one state on one event guarded by x <= 850 / x > 850, s.p >= p0 / s.p < p0 or their mirrored forms
    When mutate runs
    Then no swap-order mutant is generated
    And the report lists the swap as skipped: guards disjoint

  Scenario: a swap of transitions whose guards can both hold is still a mutant
    Given guards x < 850 / x > 800, x <= 850 / x >= 850, or a disjunction
    When mutate runs
    Then a swap-order mutant is generated and nothing is skipped

  Scenario: a literal shift between two grid values is an equivalent suspect
    Given a variable x that starts at 800 and only ever moves by 50, guarded by x <= 850 and x > 850
    When mutate runs
    Then the shifts 850 to 851 are equivalent-suspect with the step named, and are not counted in the score
    And the shift of x <= 850 to 849 is killed and the shift of x > 850 to 849 survives, because 850 is a value x takes

  Scenario: a value off the grid keeps the shift a survivor
    Given the same machine with a further assignment x := 7, or a scenario that sets x from outside
    When mutate runs
    Then the shift 850 to 851 survives and nothing is equivalent-suspect

  Scenario: an assignment from an event parameter disables the grid
    Given the same machine stepping x by an event field
    When mutate runs
    Then the shift 850 to 851 survives and nothing is equivalent-suspect
```
