---
type: TestCase
id: TC-TRS-KNOCKOUT-002
name: "Constraints, budgets and parameter constraints judge probes; indicators never count"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-003
tags:
  - verification
  - value-references
---

```gherkin
Feature: Constraints, budgets and parameter constraints judge probes; indicators never count

  Scenario: constraint
    Given a design value under a tight constraint
    Then a near probe flips the constraint and the value is killed

  Scenario: loose bound
    Given a value under a one-sided loose bound
    Then only far or knockout probes flip it and it is loose

  Scenario: budget
    Given a ram value under a budget check
    Then the budget detector notices it

  Scenario: parameter constraint
    Given a feature parameter in a parameterConstraints entry
    Then D3 notices it under the Configuration

  Scenario: indicators
    Given a value only mentioned by a Requirement, one exported as a build variable and one copied as a literal in a machine
    Then they are mentioned-only, exported and unnoticed with the unwired copy listed
```
