---
type: TestCase
id: TC-TRS-DATA-005
name: "A range may give one bound alone"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/one_sided_range.rs
verifies:
  - REQ-TRS-DATA-005
tags:
  - data-types
---

```gherkin
Feature: A range may give one bound alone

  Scenario: forms
    Then `[0, *)`, `(0, *)`, `(*, 85]`, `(*, 85)`, `0..*` and `*..85` validate on an AttributeDef and on a features entry

  Scenario: brackets and inf
    Then `[0, *]`, `[*, 85]`, `(*, *)`, `*..*`, `[0, inf)` and `(0, +inf)` are E680 and the message names `*`

  Scenario: values
    Then a default, a bound value and a payload literal are checked against the given end only

  Scenario: bound placeholder
    Then a value bound to a feature parameter is E682 in the Configuration whose value lies beyond the given end

  Scenario: narrowing
    Then a subtype or an entry may close an open end and is E683 when it opens a closed one, the message showing `*`

  Scenario: output
    Then show --json gives the range as written

  Scenario: capability
    Then capabilities --json lists oneSidedRange since 0.67.0 and validate raises W329 for a model that uses it without requiring it
```
