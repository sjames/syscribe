---
type: TestCase
id: TC-TRS-OVERLAY-003
name: "An Overlay resolves its target, is not an element, and raises E570, E571, E573 and W571"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-003
---

```gherkin
Feature: Overlay target matching

  Scenario: An overlay attaches to an imported requirement by id
    Given base REQ-IMP-001 and Overlays/Imported/REQ-IMP-001.md with overlays: REQ-IMP-001
    When the model is validated
    Then no overlay finding is raised

  Scenario: A package overlay attaches by qualified name
    Given Overlays/Imported/_index.md with type: Overlay and overlays: Imported
    When the model is validated
    Then no overlay finding is raised

  Scenario: Missing, dangling and inexact targets are E570
    Given an overlay with overlays: REQ-IMP-999, one with no overlays: field, and one with overlays: Sub::REQ-IMP-002 (a trailing-segment form)
    When the model is validated
    Then E570 is raised on each of the three

  Scenario Outline: An unsupported target is E571
    Given an overlay with overlays: <target>
    When the model is validated
    Then E571 is raised with the message naming the phase-1 targets

    Examples:
      | target           | note                                  |
      | REQ-NAT-001      | native requirement                    |
      | Imported::Widget | PartDef inside the imported package   |
      | REQ-PEER-001     | requirement of a [repos] peer         |

  Scenario: Two overlays of one target are E573 and neither merges
    Given two overlay files both with overlays: REQ-IMP-001, one setting appliesWhen: FEAT-FA
    When the model is validated
    Then E573 is raised on each, naming the other file
    And applies-when REQ-IMP-001 shows no own gate

  Scenario: An overlay inside the imported subtree is W571
    Given Imported/REQ-IMP-001-local.md with type: Overlay and overlays: REQ-IMP-001
    When the model is validated
    Then W571 is raised on it

  Scenario: An overlay is not an element
    Given a valid overlay of REQ-IMP-001
    When I run list Requirement, find REQ-IMP-001 and ls Overlays
    Then the overlay file is not listed as an element
    And no E101 or E108 is raised although its stem equals the target id

  Scenario: Moving an overlay file changes nothing
    Given the findings of a model with a valid overlay of REQ-IMP-001
    When the overlay file is moved to Elsewhere/Notes/REQ-IMP-001.md
    Then the findings are unchanged apart from the overlay path
```
