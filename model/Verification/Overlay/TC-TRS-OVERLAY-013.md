---
type: TestCase
id: TC-TRS-OVERLAY-013
name: "A package written by another importer under the contract behaves exactly like one written by import-reqif"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-012
---

```gherkin
Feature: The importer contract

  Scenario: A hand-written imported package is accepted
    Given a package Supplier written by hand with importedFrom: dng
    And base files with only type, id, name, body and extRef, and no origin block
    When the model is validated
    Then it exits 0

  Scenario: It supports overlays and change detection
    When I run "applies-when REQ-DNG-001 --set FEAT-FA" and "set REQ-DNG-001 status=approved"
    Then an overlay with a baseHash is created
    When the base body is edited on disk
    Then validate raises W570

  Scenario: Behaviour does not depend on the writer
    Given the same requirements written once by import-reqif and once by hand
    When the same overlay and the same base edit are applied to each
    Then the findings and MCP get_element output are identical apart from the label and origin

  Scenario: The contract is in the spec
    When I read the overlay section of the spec through syscribe spec
    Then it lists the five contract rules
```
