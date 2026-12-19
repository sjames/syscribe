---
type: TestCase
id: TC-TRS-KNOCKOUT-003
name: "Executable scenarios whose subject reads a parameter judge its probes"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-004
tags:
  - verification
  - value-references
---

```gherkin
Feature: Executable scenarios whose subject reads a parameter judge its probes

  Scenario: reads
    Given a machine whose guard reads a feature parameter and a passing scenario
    Then a near probe fails the scenario and the parameter is killed under the Configuration

  Scenario: not read
    Given a machine that hard-codes the value
    Then its scenarios are not re-run and the parameter is not killed by them

  Scenario: red baseline
    Given a scenario that fails before any probe
    Then it is listed as baseline failing and the screen goes on
```
