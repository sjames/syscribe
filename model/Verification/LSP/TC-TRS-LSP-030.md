---
type: TestCase
id: TC-TRS-LSP-030
name: "Every requirement quick fix is checked in memory before it is offered"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-030
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: Every requirement quick fix is checked in memory before it is offered

  Scenario: every offered action removes its finding and adds none
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-030 is exercised
    Then the result is as the requirement states and no file of the model is written
```
