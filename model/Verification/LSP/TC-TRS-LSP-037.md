---
type: TestCase
id: TC-TRS-LSP-037
name: "A malformed id gets the nearest valid id, with its references and file name"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-037
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: A malformed id gets the nearest valid id, with its references and file name

  Scenario: a malformed id is changed with its references and file name
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-037 is exercised
    Then the result is as the requirement states and no file of the model is written
```
