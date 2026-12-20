---
type: TestCase
id: TC-TRS-EVXFER-011
name: "results attach moves global evidence into one Configuration's section, stamping its slice and refusing stale records"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-011
tags:
  - results
  - variability
  - cli
---

```gherkin
Feature: results attach moves global evidence into one Configuration's section, stamping its slice and refusing stale records

  Scenario: records
    Given a global record
    When results attach --config names a Configuration
    Then the record moves to that Configuration with its slice hash and leaves the global sections

  Scenario: dry run
    Given --dry-run
    Then what would move is listed and the sidecar is unchanged

  Scenario: refusals
    Given a stale record, a TestCase not in the projection or a function another TestCase also names
    Then it is refused and listed and nothing is written, unless --skip-refused

  Scenario: function-level and session-log evidence
    Given global function-level and session-log evidence of the named TestCase
    Then it moves with it
```
