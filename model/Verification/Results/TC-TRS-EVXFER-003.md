---
type: TestCase
id: TC-TRS-EVXFER-003
name: "Every reader marks a transferred verdict with its source"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-004
tags:
  - results
  - variability
---

```gherkin
Feature: Every reader marks a transferred verdict with its source

  Scenario: matrix
    Given a transferred pass
    Then the cell is passing* with a footnote, JSON verdicts carry direct and transferredFrom, and coverage counts it; with transfer off the JSON is unchanged

  Scenario: results failures
    Given a transferred fail
    Then it is listed as test @ target (transferred from source), with and without --config

  Scenario: show
    Given a TestCase with transferable set
    Then show lists transferable and the verdict per Configuration

  Scenario: testplan and W615
    Given an approved plan over the target
    Then testplan --json lists the transferred member and W615 carries the suffix

  Scenario: requirement-coverage
    Given a transferred pass
    Then the recorded line and the JSON transferred array name the source
```
