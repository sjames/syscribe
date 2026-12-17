---
type: TestCase
id: TC-TRS-BUD-007
name: "A margin requirement is verified by the budget roll-up"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/budget_checks.rs
verifies:
  - REQ-TRS-BUD-007
tags:
  - budgets
---

The validator half is in `budget_checks.rs`; `requirement-coverage`, `trace`, `show`, `budgets --json`, `health`, `matrix` and `who-verifies` are in `crates/syscribe/tests/budget_checks_cli.rs`.

```gherkin
Feature: A margin requirement is verified by the budget roll-up

  Scenario: a passing check verifies an analysis requirement
    Then W002 is not raised for an approved leaf with no TestCase

  Scenario: a failing check
    Then W694 names the element, the resource, the utilisation and the limit, and W002 stays

  Scenario: maxUtilisation
    Then the check uses it instead of the part's margin

  Scenario: part margin fallback
    Then without maxUtilisation the limit is the part's margin, else [budgets] margin

  Scenario: cpu
    Then the CPU utilisation is checked against cpuMargin or maxUtilisation

  Scenario: malformed, unresolved and no capacity
    Then each is E694, and budgetChecks on another type is W047

  Scenario: another verificationMethod
    Then the checks are reported but W002 stays

  Scenario: requirement-coverage, trace and show
    Then requirement-coverage shows budget-pass or budget-fail, with and without --config

  Scenario: health, matrix and who-verifies
    Then health does not count it as unverified, the matrix cell is budget, and who-verifies shows the budget analysis
```
