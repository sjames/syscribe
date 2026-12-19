---
type: TestCase
id: TC-TRS-EVXFER-007
name: "Evidence transfer end to end over the worked product-line example"
status: active
testLevel: L4
sourceFile: repo:crates/syscribe/tests/evidence_transfer_example.rs
verifies:
  - REQ-TRS-EVXFER-001
tags:
  - results
  - variability
---

```gherkin
Feature: Evidence transfer end to end over the worked product-line example

  Scenario: transfer and readers
    Given the camera product's run ingested
    Then trace, results transfer, matrix, show and requirement-coverage on the base product mark the brake result as transferred and refuse the camera test

  Scenario: report mode
    Given transfer = report
    Then the pass is shown without credit

  Scenario: slice differs
    Given the brake controller gated on the camera
    Then the transfer is refused naming it and nothing stale is left

  Scenario: divergence
    Given a direct fail on the base product
    Then validate raises W618, gateable with --deny, and it clears once the slices differ
```
