---
type: TestCase
id: TC-TRS-EVCODE-001
name: "An agent's trace link is recorded, checked, reviewed and only then counted"
status: active
testLevel: L3
sourceFile: repo:crates/syscribe/tests/link_provenance.rs
testFunctions:
  - verdicts_round_trip_through_export_and_ingest
tags:
  - traceability
verifies:
  - REQ-TRS-EVCODE-001
---

```gherkin
Feature: An agent's trace link is recorded, checked, reviewed and only then counted

  Scenario: A link goes from asserted by an agent to counted
    Given an approved requirement satisfied through a link an agent asserted, and require_reviewed_links on
    When the link is exported, its rejection is ingested, and a person then accepts it
    Then W332 and W300 are raised before the review and neither after it
```
