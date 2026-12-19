---
type: TestCase
id: TC-TRS-KNOCKOUT-010
name: "Knockout end to end over the worked example"
status: active
testLevel: L4
sourceFile: repo:crates/syscribe/tests/knockout_example.rs
verifies:
  - REQ-TRS-KNOCKOUT-001
tags:
  - verification
  - value-references
---

The fixture is `examples/knockout/`, which reproduces each kind of value the hand-run screen of
`model_gti` found.

```gherkin
Feature: Knockout end to end over the worked example

  Scenario: every grade
    Given the worked example screened under its Configuration
    Then the tightly checked value is killed, the battery capacity is loose, the island clearing time is unnoticed, the nominal frequency is mentioned-only and the scan period is unnoticed with the machine's hard-coded literal listed as an unwired copy

  Scenario: record then validate
    Given knockout --record and knockout = true
    Then validate raises W333 for the cited unnoticed and mentioned-only values only, and --deny W333 trips the gate

  Scenario: readers
    Given the record
    Then refs, trace and requirement-coverage show the grades and no verdict changes

  Scenario: read-only
    Given a screen
    Then no model file changes
```
