---
type: TestCase
id: TC-TRS-LSP-038
name: "A status outside the vocabulary gets the nearest valid status"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-038
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: A status outside the vocabulary gets the nearest valid status

  Scenario: a status outside the vocabulary is set to the nearest
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-038 is exercised
    Then the result is as the requirement states and no file of the model is written
```
