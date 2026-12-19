---
type: TestCase
id: TC-TRS-EVXFER-001
name: "A config ingest stamps the verification slice; old and global records carry none"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-002
tags:
  - results
  - variability
---

```gherkin
Feature: A config ingest stamps the verification slice; old and global records carry none

  Scenario: stamped at ingest
    Given a records ingest with --config
    Then each record carries a blake3 sliceHash and the slice's members (TestCase, requirement, satisfier, rig, build variables) are stored

  Scenario: supplied hashes and global records
    Given a report carrying its own sliceHash, or an ingest without --config
    Then the supplied hash is discarded and a global record has no slice

  Scenario: superseded records
    Given a record re-ingested after a model edit
    Then only the slice of the kept record remains

  Scenario: old sidecars
    Given a sidecar written before this feature
    Then it loads and its records are refused with no slice recorded
```
