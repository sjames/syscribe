---
type: TestCase
id: TC-TRS-LSP-033
name: "W300 gets satisfies added to a compatible architecture element"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-033
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: W300 gets satisfies added to a compatible architecture element

  Scenario: w300 adds satisfies to a compatible architecture element
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-033 is exercised
    Then the result is as the requirement states and no file of the model is written
```
