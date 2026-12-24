---
type: TestCase
id: TC-TRS-SAMPLE-004
name: "sample binds required parameters and repairs them against parameterConstraints"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/sampling.rs
verifies:
  - REQ-TRS-SAMPLE-004
tags:
  - variability
---

```gherkin
Feature: t-wise sampling

  Scenario: lower bound
    Then a required parameter with range 10..20 and no default is bound to 10, and one with a default is not bound

  Scenario: upper bound
    Given the constraint p >= 15
    Then p is bound to 20 and the written proposals validate

  Scenario: constraint constant
    Given the constraint p == 13
    Then p is bound to 13

  Scenario: unsatisfiable
    Given the constraint p >= 25
    Then the proposals are dropped naming PC-P-MIN, their tuples are listed as remaining, and the exit status is 0
```
