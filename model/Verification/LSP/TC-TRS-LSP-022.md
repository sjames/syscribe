---
type: TestCase
id: TC-TRS-LSP-022
name: "Unsaved edits are validated through the overlay, with the dependent pass"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_validate_on_type.rs
verifies:
  - REQ-TRS-LSP-022
tags:
  - lsp
  - diagnostics
---

The overlay itself is also checked in `crates/syscribe/src/lsp/overlay.rs`: an edit validated as an
overlay gives the findings the same edit gives once saved and reloaded (an id change, a
Configuration selection, a FeatureDef id, a dangling `derivedFrom:`, an `about:` on a package
`_index.md`, which takes the re-walk path, and a new file).

```gherkin
Feature: Validating unsaved buffers

  Scenario: a broken id typed into a buffer is flagged without saving
    Given an open requirement with a 30 ms debounce
    When didChange replaces its id with "REQ-FX-1" and nothing is saved
    Then a publishDiagnostics for the document includes E006
    When didChange restores the id
    Then a publishDiagnostics for the document no longer includes E006
    And no file of the model has changed

  Scenario: a new unsaved file is validated on open
    Given a requirement file that exists only in the editor, with a bad id and a dangling derivedFrom
    When it is opened
    Then its diagnostics include E006 and E103
    And no file is created

  Scenario: a change in a parent requirement updates its child's findings
    Given the parent and child requirements are open
    When the parent's id is changed in its buffer
    Then the child's diagnostics include E103
    When the parent's buffer is reverted
    Then the child's E103 is gone
```
