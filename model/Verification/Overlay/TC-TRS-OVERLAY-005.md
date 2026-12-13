---
type: TestCase
id: TC-TRS-OVERLAY-005
name: "An imported requirement's status is local and defaults to draft; sourceStatus is never read"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-005
---

```gherkin
Feature: Local status of an imported requirement

  Scenario: No overlay means an injected draft status
    Given base REQ-IMP-001 with no overlay
    When the model is validated
    Then no E004 is raised on REQ-IMP-001
    And show REQ-IMP-001 reports status draft, marked as a default
    And MCP get_element reports status draft with origin default

  Scenario: An overlay status drives the gates
    Given an overlay of REQ-IMP-001 with status: approved
    And no element satisfies REQ-IMP-001
    When the model is validated
    Then W300 is raised on REQ-IMP-001

  Scenario: sourceStatus is inert
    Given base REQ-IMP-001 with sourceStatus: Approved and an overlay with status: approved
    When the model is validated
    Then the findings equal those of the same model without sourceStatus
```
