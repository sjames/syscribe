---
type: TestCase
id: TC-TRS-OVERLAY-001
name: "importedFrom: marks a package subtree as base files, is Package-only, and changes nothing when unused"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/overlay.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-001
---

```gherkin
Feature: Declaring an imported package

  Scenario: Every element file in the subtree is a base file
    Given a package Imported with importedFrom: reqif and a nested package Imported::Sub
    And requirement REQ-IMP-001 in Imported and REQ-IMP-002 in Imported::Sub
    When I run "set REQ-IMP-001 name=x", "set REQ-IMP-002 name=x" and "move Imported::Sub Other"
    Then each exits 1 with a message naming the label reqif

  Scenario: The label is provenance only
    Given two otherwise identical fixtures labelled importedFrom: reqif and importedFrom: dng
    When both are validated
    Then the findings differ only in the label text

  Scenario: importedFrom on a non-Package element is an unknown field
    Given a PartDef carrying importedFrom: reqif
    When the model is validated
    Then W047 is raised on that PartDef

  Scenario: An empty label is malformed and ignored
    Given a package with importedFrom: ""
    When the model is validated
    Then W572 is raised
    And "set" on a requirement in that package exits 0 and writes the requirement file itself

  Scenario: A model without the feature is unchanged
    Given the golden validate output of the repository's model/ recorded before the feature
    When model/ is validated
    Then the output equals the golden file
```
