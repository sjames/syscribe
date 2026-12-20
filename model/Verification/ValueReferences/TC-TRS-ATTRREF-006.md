---
type: TestCase
id: TC-TRS-ATTRREF-006
name: "Executable machines and scenario steps read design values"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/attr_refs_exec.rs
verifies:
  - REQ-TRS-ATTRREF-006
tags:
  - references
  - state-machine
---

```gherkin
Feature: Executable machines and scenario steps read design values

  Scenario: timer with a unit
    Given a machine whose after: reads a value with unit ms
    Then the timer fires at the converted duration and the machine hash follows the value

  Scenario: guard and step
    Given a guard and a scenario step that read design values, one dimensioned and one plain
    Then the scenarios pass, and a step title keeps its reference text

  Scenario: feature parameter precedence
    Given a reference whose element is a FeatureDef
    Then it is left to the feature-parameter substitution

  Scenario: projected value
    Given two features: entries of one name gated by appliesWhen
    Then simulate --config runs with the entry active in that product

  Scenario: errors
    Given an unresolvable reference in a guard, a doubled unit and a placeholder value
    Then validate reports E331 without a parse error at the braces, and simulate reports E331 without running

  Scenario: refs lists machine uses
    When refs Grid.clearingMs --json runs
    Then the uses include the machine, marked as in a machine
```
