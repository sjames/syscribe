---
type: TestCase
id: TC-TRS-LSP-024
name: "Disk wins on save and close, and validateOnType false keeps diagnostics on save"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_validate_on_type.rs
verifies:
  - REQ-TRS-LSP-024
tags:
  - lsp
  - diagnostics
---

```gherkin
Feature: The saved file wins

  Scenario: closing an unsaved buffer restores the disk diagnostics
    Given the parent and child requirements are open and the parent's unsaved id makes the child's derivedFrom dangle
    When the parent is closed without saving
    Then the parent's diagnostics are cleared
    And the child's E103 is gone
    And the parent's file is unchanged

  Scenario: on save the disk wins
    Given an open requirement whose buffer has a bad id
    When the file on disk is written with the good id and didSave is sent
    Then the document's diagnostics no longer include E006

  Scenario: validateOnType false validates saved content only
    Given initializationOptions {"syscribe": {"validateOnType": false}}
    When a bad id is typed into an open requirement
    Then no publishDiagnostics follows the didChange
```
