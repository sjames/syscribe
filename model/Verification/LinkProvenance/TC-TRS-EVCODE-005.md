---
type: TestCase
id: TC-TRS-EVCODE-005
name: "Links are exported for external validation and verdicts are ingested"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/link_provenance.rs
testFunctions:
  - verdicts_round_trip_through_export_and_ingest
  - one_bad_verdict_rejects_the_file
tags:
  - traceability
verifies:
  - REQ-TRS-EVCODE-005
---

```gherkin
Feature: Links are exported for external validation and verdicts are ingested

  Scenario: Verdicts round-trip
    Given an agent link and a manual link
    When candidates are exported and a rejection is ingested
    Then only the agent link is exported by default, the check is written beside the assertion, and W332 is raised

  Scenario: One bad verdict rejects the file
    Given a verdict file with one good and one bad verdict
    When the bad one is malformed, stale, duplicated or names no link of the model
    Then link-review ingest exits 1 and no file is changed
```
