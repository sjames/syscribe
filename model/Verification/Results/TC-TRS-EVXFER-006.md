---
type: TestCase
id: TC-TRS-EVXFER-006
name: "A baseline manifest discloses transferred evidence and --no-transferred excludes it"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-007
tags:
  - results
  - variability
---

```gherkin
Feature: A baseline manifest discloses transferred evidence and --no-transferred excludes it

  Scenario: disclosure
    Given a config baseline with transfer on
    Then readiness.evidenceTransfer gives the mode, the count and the sources

  Scenario: exclusion
    Given --no-transferred, or transfer off
    Then excluded is true, or the manifest is unchanged
```
