---
type: TestCase
id: TC-TRS-LSP-017
name: "Key completion offers the fields of the element's type and the keys of a nested entry"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_field_completion.rs
verifies:
  - REQ-TRS-LSP-017
tags:
  - lsp
  - completion
---

```gherkin
Feature: Frontmatter key completion

  Scenario: a Requirement gets requirement fields, not PartDef fields
    Given an open Requirement buffer with an empty line in its frontmatter
    When textDocument/completion is requested at column 0 of that line
    Then the labels include reqDomain, verificationMethod, derivedFrom and breakdownAdr
    And they exclude supertype, isDeploymentPackage and ram
    And a field the frontmatter already sets is not offered
    And the required fields come first

  Scenario: a PartDef gets PartDef fields
    Given an open PartDef buffer with an empty line in its frontmatter
    When textDocument/completion is requested at column 0 of that line
    Then the labels include supertype and isDeploymentPackage and exclude reqDomain and breakdownAdr

  Scenario: an entry of quantities offers kind, value and unit
    Given a Requirement buffer with a quantities list entry "  - " in its frontmatter
    When textDocument/completion is requested after the dash
    Then the labels are kind, value and unit

  Scenario: an enumerated field completes to a choice snippet
    Given the key completion of a Requirement
    Then the reqDomain item's insertText is a snippet choice of system, hardware and software

  Scenario: key completion is fast on a large model
    Given a synthetic model of 10,000 elements
    When key completion is requested in one of its requirements
    Then the response arrives in under 50 ms
```
