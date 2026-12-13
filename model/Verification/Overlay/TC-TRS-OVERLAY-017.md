---
type: TestCase
id: TC-TRS-OVERLAY-017
name: "The web detail panel marks an imported element, its overlay and field origin, and shows local notes"
status: active
testLevel: L3
sourceFile: repo:crates/syscribe-server/tests/overlay_display.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-009
---

The web half of the display behaviour whose CLI, export-html and MCP half is TC-TRS-OVERLAY-010.

```gherkin
Feature: Showing an imported element in the web browser

  Scenario: The detail panel shows the import label, the overlay path and the Local notes section
    Given base REQ-IMP-001 with origin {document: spec.reqif} and an overlay with status and a body
    When I GET /ui/detail/Imported/REQ-IMP-001
    Then the panel names the importedFrom label and the origin document
    And gives the overlay path and marks it current
    And marks name as from the base and status as from the overlay
    And shows the overlay body under a Local notes heading after the source text

  Scenario: A stale overlay is marked stale
    Given the base text of REQ-IMP-001 changed after the overlay's baseHash
    When I GET /ui/detail/Imported/REQ-IMP-001
    Then the panel marks the overlay as stale

  Scenario: A native element's panel is unchanged
    When I GET /ui/detail/Native/REQ-NAT-001
    Then the panel carries no import, overlay, field-origin or Local notes markup
```
