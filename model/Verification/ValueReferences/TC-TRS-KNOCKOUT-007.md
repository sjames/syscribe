---
type: TestCase
id: TC-TRS-KNOCKOUT-007
name: "knockout --record keeps hash-checked grades"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-008
tags:
  - verification
  - value-references
---

```gherkin
Feature: knockout --record keeps hash-checked grades

  Scenario: record
    Given knockout --record
    Then the sidecar keeps each subject with its lens, grade and hash, replacing the same subject, lens and hash

  Scenario: stale
    Given an edit to the holder after recording
    Then the entry is stale and not used

  Scenario: unreadable
    Given an unreadable sidecar
    Then --record exits 1 and leaves it unchanged
```
