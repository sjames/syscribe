---
type: TestCase
id: TC-TRS-ACTEXEC-002
name: "simulate, scenarios, coverage and mutate work for ActionDefs from the command line"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/act_cli.rs
verifies:
  - REQ-TRS-ACTEXEC-001
tags:
  - action-flow
---

```gherkin
Feature: action flows on the command line

  Scenario: script and scenarios
    Then simulate runs a script and scenarios with pass, fail and error verdicts and records evidence

  Scenario: coverage
    Then nodes, edges, decision branches and guard conditions are reported and the gates set the exit code

  Scenario: mutation
    Then mutate scores the scenarios and the minimum score gates the exit code

  Scenario: a performed action's schema errors refuse every path (GH #608)
    Given an action that performs a callee with an undeclared assignment target (E884), a for loop (E887), a decision with two else successions (E887), or a callee that declares nothing executable, or a callee two calls deep with an unparseable assignment (E884)
    And the action is the effect of a machine exhibited by a part of a composite
    When it is compiled, simulated as an action, a machine and a composite, and run by requirement-coverage, exec-coverage, mutate, inject and knockout
    Then each refuses with the callee's code and names the callee
    And validate reports the callee's error once

  Scenario: validate checks a draft callee of a non-draft action (GH #610)
    Given a non-draft executable action that performs a draft callee with an undeclared assignment target (E884), directly or through a draft middle action
    When the model is validated
    Then the callee's error is reported once, on the nearest non-draft caller, as "performed action Callee: …", the wording compile uses
    And when every action performing the draft callee is a draft, nothing is reported
    And a non-draft callee reached along several paths is reported once, on itself when executable, else on its nearest non-draft executable caller

  Scenario: a recursive callee is checked once (GH #608)
    Given a callee with an error that performs its caller
    When the caller is compiled
    Then lowering terminates, reports the recursive call, and reports the callee's error once
```
