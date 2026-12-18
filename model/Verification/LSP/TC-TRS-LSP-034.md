---
type: TestCase
id: TC-TRS-LSP-034
name: "W005 gets a parent requirement with its breakdown ADR"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-034
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: W005 gets a parent requirement with its breakdown ADR

  Scenario: w005 sets a parent with the breakdown adr
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-034 is exercised
    Then the result is as the requirement states and no file of the model is written
```
