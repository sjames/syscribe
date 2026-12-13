---
type: TestCase
id: TC-TRS-OVERLAY-002
name: "A base file accepts only source-owned fields and raises E574 for a local field"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-002
---

```gherkin
Feature: Source-owned fields of a base file

  Scenario: A base with only source-owned fields is clean
    Given base REQ-IMP-001 with type, id, name, body, extRef, sourceStatus and origin {document, importedAt}
    When the model is validated
    Then no finding is raised on REQ-IMP-001

  Scenario Outline: A local field in a base file is an error
    Given base REQ-IMP-001 that also carries <field>
    When the model is validated
    Then E574 is raised on the base file naming <field>
    And the message says to move it into the overlay or run import-reqif --adopt

    Examples:
      | field               |
      | status: approved    |
      | appliesWhen: FEAT-FA |
      | reqDomain: software |
      | traceBaselines: {}  |

  Scenario Outline: A malformed origin block is a warning and ignored
    Given base REQ-IMP-001 with origin: <origin>
    When the model is validated
    Then W572 is raised naming origin

    Examples:
      | origin                   |
      | "a string"               |
      | {document: d, hash: abc} |
      | {document: 42}           |

  Scenario: origin values are not checked
    Given base REQ-IMP-001 with origin: {importedAt: yesterday}
    When the model is validated
    Then no finding is raised on REQ-IMP-001

  Scenario: Re-stamping origin and changing sourceStatus never raises W090
    Given an active TestCase that verifies REQ-IMP-001 with an accepted traceBaselines entry
    When only origin.importedAt and sourceStatus of the base change
    Then validate raises no W090

  Scenario: A package base may carry importedFrom, name and a body
    Given the imported package _index.md with importedFrom, name and a body
    When the model is validated
    Then no E574 is raised on it
```
