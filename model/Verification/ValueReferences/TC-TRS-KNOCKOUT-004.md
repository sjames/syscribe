---
type: TestCase
id: TC-TRS-KNOCKOUT-004
name: "Validation findings judge probes on request, without the edit-sensitive codes"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-005
tags:
  - verification
  - value-references
---

```gherkin
Feature: Validation findings judge probes on request, without the edit-sensitive codes

  Scenario: findings
    Given a value that only a validation finding reacts to
    Then it is killed with --findings and unnoticed without

  Scenario: excluded
    Given the excluded codes
    Then they are printed with --findings and never count
```
