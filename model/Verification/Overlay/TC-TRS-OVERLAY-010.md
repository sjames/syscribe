---
type: TestCase
id: TC-TRS-OVERLAY-010
name: "show, export-html and MCP mark imported elements and field origin; JSON changes are additive"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-009
---

```gherkin
Feature: Showing an imported element

  Scenario: show marks import, field origin and local notes
    Given base REQ-IMP-001 with origin {document: spec.reqif} and an overlay with status and a body
    When I run "show REQ-IMP-001"
    Then the output names the importedFrom label and the origin document
    And marks name as from the base and status as from the overlay
    And gives the overlay path
    And prints the overlay body under a Local notes heading after the base text

  Scenario: Stale state is shown
    Given the overlay of REQ-IMP-001 has status: approved and is stale
    When I run "show REQ-IMP-001"
    Then the output marks the overlay as stale

  Scenario: MCP gains imported, overlay and field-origin data
    When MCP get_element is called for REQ-IMP-001
    Then the result contains imported {label, origin}, overlay {path, baseHash, state} and a per-field origin map

  Scenario: Native elements are unchanged
    Given golden show and MCP get_element output for native REQ-NAT-001 recorded before the feature
    When both are produced now
    Then they equal the golden output

  Scenario: export-html shows the same information
    When I run "export-html"
    Then the page of REQ-IMP-001 shows the import label, the overlay path and the Local notes section
```

The web detail panel's half of this behaviour is TC-TRS-OVERLAY-017.
