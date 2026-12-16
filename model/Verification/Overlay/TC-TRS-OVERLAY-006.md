---
type: TestCase
id: TC-TRS-OVERLAY-006
name: "baseHash is recorded by Syscribe, W570 fires when the base changes, and overlay list, accept and show report and refresh it"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-006
---

```gherkin
Feature: Detecting a changed base

  Background:
    Given an overlay of REQ-IMP-001 with status: approved and a current baseHash

  Scenario: An unchanged base is silent
    When the model is validated
    Then no W570 is raised
    And "overlay list --json" reports REQ-IMP-001 as current

  Scenario Outline: A change to the hashed content raises W570
    When <change> of the base REQ-IMP-001 is changed on disk
    And the model is validated
    Then W570 is raised on the overlay
    And "overlay list" reports REQ-IMP-001 as stale
    And "validate --deny W570" exits 2

    Examples:
      | change   |
      | the body |
      | name     |
      | extRef   |

  Scenario: origin and sourceStatus are not hashed
    When only origin.importedAt and sourceStatus of the base change
    Then validate raises no W570

  Scenario: overlay accept clears it
    Given the base body was changed
    When I run "overlay accept REQ-IMP-001 --dry-run"
    Then nothing is written
    When I run "overlay accept REQ-IMP-001"
    Then validate raises no W570

  Scenario: overlay accept --all and package overlays
    Given a stale overlay of REQ-IMP-002 and a stale package overlay of Imported
    When I run "overlay accept --all"
    Then neither raises W570
    And "overlay accept Imported" is accepted as a package target

  Scenario: Writing a local field does not refresh baseHash
    Given the base body was changed
    When I run "set REQ-IMP-001 tags.add x"
    Then the overlay's baseHash is byte-identical
    And W570 is still raised

  Scenario: W570 is draft-suppressed
    Given the overlay status is draft and the base body was changed
    When the model is validated
    Then no W570 is raised

  Scenario: An overlay with no baseHash is unbaselined
    Given an overlay of REQ-IMP-002 written by hand without baseHash
    When the model is validated
    Then no W570 is raised for it
    And "overlay list" reports it as unbaselined

  Scenario: overlay show prints a diff with git
    Given the fixture is a git repository with the overlay committed and the base body changed in a later commit
    When I run "overlay show REQ-IMP-001"
    Then the output shows the overlay fields and a diff of the old and new base text

  Scenario: overlay show without git
    Given the fixture is not a git repository and the base body was changed
    When I run "overlay show REQ-IMP-001"
    Then the output shows the overlay fields and says no diff is available
```
