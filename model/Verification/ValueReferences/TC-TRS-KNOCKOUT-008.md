---
type: TestCase
id: TC-TRS-KNOCKOUT-008
name: "W333 flags cited or bound values no check notices"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-009
tags:
  - verification
  - value-references
---

```gherkin
Feature: W333 flags cited or bound values no check notices

  Scenario: dormant
    Given no knockout key
    Then no W333 is raised

  Scenario: cited
    Given an unnoticed value cited by an approved Requirement and a mentioned-only parameter bound by a Configuration
    Then W333 names the subject, the lens, the mentions and the unwired copy

  Scenario: cleared
    Given a killed, loose or exported value, or a fresh killed record
    Then no W333 is raised, and knockout_ring near raises it for loose

  Scenario: gate
    Given validate --deny W333
    Then the gate trips
```
