---
type: TestCase
id: TC-TRS-LSP-036
name: "An unresolved reference gets did-you-mean and create-element fixes"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-036
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: An unresolved reference gets did-you-mean and create-element fixes

  Scenario: an unresolved reference gets did you mean and create
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-036 is exercised
    Then the result is as the requirement states and no file of the model is written
```
