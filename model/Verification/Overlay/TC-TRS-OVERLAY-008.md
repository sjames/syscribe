---
type: TestCase
id: TC-TRS-OVERLAY-008
name: "CLI writes refuse base files and redirect local fields to the overlay"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-008
---

```gherkin
Feature: Writers on the CLI use the overlay and never the base

  Scenario: applies-when creates the overlay
    Given base REQ-IMP-001 with no overlay
    When I run "applies-when REQ-IMP-001 --set FEAT-FA"
    Then it exits 0 and names the overlay file it wrote
    And Overlays/Imported/REQ-IMP-001.md exists with overlays: REQ-IMP-001, a baseHash and appliesWhen: FEAT-FA
    And the base file is byte-identical

  Scenario Outline: Other local writes go to the overlay
    Given the overlay of REQ-IMP-001 exists
    When I run "<command>"
    Then only the overlay file changes

    Examples:
      | command                                                           |
      | set REQ-IMP-001 status=review                                     |
      | set REQ-IMP-001 tags.add x                                        |
      | set REQ-IMP-001 derivedFrom.add REQ-STK-001                       |
      | set REQ-IMP-001 amendment.add kind=clarification reason=r --by alice |
      | applies-when REQ-IMP-001 --clear                                  |

  Scenario: suspect accept writes traceBaselines to the overlay
    Given the overlay of REQ-IMP-001 has derivedFrom: [REQ-STK-001] and REQ-STK-001 changed
    When I run "suspect accept REQ-IMP-001 REQ-STK-001"
    Then traceBaselines is written to the overlay and the base is byte-identical

  Scenario Outline: Writes to source-owned content or base files are refused
    When I run "<command>"
    Then it exits 1 with a message naming the importedFrom label
    And no file changes

    Examples:
      | command                             |
      | set REQ-IMP-001 name=New            |
      | move REQ-IMP-001 Other::REQ-IMP-001 |

  Scenario: The file-layer guard is the backstop
    When any writer other than the importer tries to write, rename or delete a base file, or create a file under Imported/
    Then the fsio guard refuses it

  Scenario: move rewrites references in overlays, not in bases
    Given native REQ-STK-001 is named in the overlay's derivedFrom and mentioned in the base body of REQ-IMP-001
    When I run "move REQ-STK-001 Stakeholder::REQ-STK-001"
    Then the overlay's reference is rewritten
    And the base file is byte-identical

  Scenario: dry-run, commit and expect-hash apply to the overlay
    Given the fixture is a git repository
    When I run "set REQ-IMP-001 status=review --dry-run"
    Then nothing is written
    When I run "set REQ-IMP-001 status=review --by alice --reason r --commit"
    Then exactly the overlay file is committed
    When I run "set REQ-IMP-001 status=approved --expect-hash <stale contentHash>"
    Then it is refused
```
