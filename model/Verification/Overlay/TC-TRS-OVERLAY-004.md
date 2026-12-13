---
type: TestCase
id: TC-TRS-OVERLAY-004
name: "An overlay merges into its base before validation, adds fields only, and keeps its body as local notes"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-004
---

```gherkin
Feature: Merging an overlay into its base

  Scenario: Overlay derivation is seen by reverse indices
    Given native REQ-STK-001 and an accepted ADR-X-001
    And an overlay of REQ-IMP-001 with derivedFrom: [REQ-STK-001] and breakdownAdr: ADR-X-001
    When I run "trace REQ-STK-001"
    Then REQ-IMP-001 is listed among its derived children

  Scenario: Overlay appliesWhen takes part in projection
    Given features FEAT-FA and FEAT-FB and configuration CONF-B selecting only FEAT-FB
    And an overlay of REQ-IMP-001 with appliesWhen: FEAT-FA
    When I run "validate --config CONF-B"
    Then REQ-IMP-001 is not part of the projected variant

  Scenario: An imported requirement can be verified
    Given an overlay of REQ-IMP-001 with status: approved
    And an active TestCase that verifies: REQ-IMP-001
    When the model is validated and I run "trace REQ-IMP-001"
    Then no W002 is raised on REQ-IMP-001
    And trace lists the TestCase

  Scenario: An overlay cannot change a source-owned field
    Given an overlay of REQ-IMP-001 with name: "Local name" and appliesWhen: FEAT-FA
    When the model is validated
    Then E572 is raised naming name
    And the merged element keeps the base name
    And appliesWhen: FEAT-FA is still applied

  Scenario: Local notes are not part of the suspect projection
    Given an active TestCase verifies REQ-IMP-001 with an accepted traceBaselines entry
    When only the overlay body of REQ-IMP-001 is edited
    Then validate raises no W090
    And show REQ-IMP-001 prints the base body unchanged followed by the overlay body under Local notes

  Scenario: Local notes are part of the baseline seal
    Given an approved baseline whose frozen scope contains REQ-IMP-001
    When only the overlay body of REQ-IMP-001 is edited
    Then validate raises baseline drift (W520) on that baseline
    And the baseline manifest lists both the base and the overlay path

  Scenario: find searches local notes
    Given the word "zebra" occurs only in the overlay body of REQ-IMP-001
    When I run "find zebra"
    Then REQ-IMP-001 is found

  Scenario: The merged element's file is the base file
    When MCP get_element is called for REQ-IMP-001
    Then its path is the base file path and the overlay path is reported separately
```
