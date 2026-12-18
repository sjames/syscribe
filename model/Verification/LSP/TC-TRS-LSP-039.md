---
type: TestCase
id: TC-TRS-LSP-039
name: "Create child requirement is a refactor on any Requirement"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-039
tags:
  - codeaction
  - refactor
---

```gherkin
Feature: Create child requirement is a refactor on any Requirement

  Scenario: create child requirement is a refactor that adds nothing
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-039 is exercised
    Then the result is as the requirement states and no file of the model is written
```
