---
type: TestCase
id: TC-TRS-EVXFER-002
name: "A slice-identical record counts for another Configuration under the transfer mode, with every refusal"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-003
tags:
  - results
  - variability
---

```gherkin
Feature: A slice-identical record counts for another Configuration under the transfer mode, with every refusal

  Scenario: modes
    Given a pass recorded for one Configuration
    Then off moves nothing, report shows it without credit, and credit counts it

  Scenario: failures count
    Given a transferred fail under report
    Then the target reads fail

  Scenario: provenance under credit
    Given a pass without build.commit, or without environment under a runsOn plan
    Then it is shown not credited with the reason

  Scenario: verdicts that never transfer
    Given a blocked, not-run or waived record
    Then it is refused

  Scenario: refusals
    Given a direct record, transferable false, ASIL D / SIL 4 / DAL A, a staged Configuration or a differing slice
    Then the transfer is refused naming why, and the threshold is configurable

  Scenario: read time
    Given a model edit that breaks slice equality
    Then the transfer is gone on the next read

  Scenario: several sources and global evidence
    Given records from two Configurations, or a global record
    Then the worst verdict is used with every source, and global evidence is unchanged
```
