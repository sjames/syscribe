---
type: TestCase
id: TC-TRS-OVERLAY-009
name: "Web writes refuse base files and redirect local fields to the overlay"
status: active
testLevel: L3
sourceFile: repo:crates/syscribe-server/tests/overlay_writes.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-008
---

```gherkin
Feature: Read-only base files on the web API

  Scenario: Web PUT of a local field writes the overlay
    When PUT /api/elements/Imported::REQ-IMP-001 sets status: review
    Then the response is success and only the overlay changed

  Scenario: Web PUT of a source-owned field and DELETE of a base are refused
    When PUT sets name and DELETE targets Imported::REQ-IMP-001
    Then both are refused and no file changes
```
