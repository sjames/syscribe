---
type: TestCase
id: TC-TRS-PHOLD-004
name: "Executable scenario steps read feature parameters under --config"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/placeholders_steps.rs
verifies:
  - REQ-TRS-PHOLD-004
tags:
  - variability
  - execution
---

```gherkin
Feature: Executable scenario steps read feature parameters

  Scenario: projected value
    Given a machine and the steps of its TestCase that read a feature parameter, in step lines and an Examples row
    When simulate --config runs for two products that bind different values
    Then every scenario passes in both and the title keeps the placeholder text

  Scenario: step against a hard-coded machine
    Given a machine that hard-codes the delay and a step that waits the product's value
    Then the product that binds another value fails

  Scenario: validate at defaults
    Given steps that read a parameter with a default and one with no default
    Then validate reports no E886 at the braces and W248 names the TestCase, and a wrong unit is still E886

  Scenario: diagnostics
    Given an unknown parameter, an ungated TestCase and a documentation block with no subject
    Then E241 and E242 name the TestCases and the documentation block is not read

  Scenario: no configuration
    When simulate runs without --config
    Then the scenario errors and quotes the placeholder

  Scenario: discovery
    Then feature lists the TestCase as a consumer of the parameter

  Scenario: knockout reader
    Given a hard-coded machine and a step that reads the parameter
    Then knockout --config kills the parameter through the step

  Scenario: same parameter
    Given a machine and a step that both read the parameter and no independent expected value
    Then the parameter is not killed; with the independent value back it is
```
