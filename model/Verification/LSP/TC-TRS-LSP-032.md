---
type: TestCase
id: TC-TRS-LSP-032
name: "W002 and W305 get a new verifying TestCase with the next free id"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-032
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: W002 and W305 get a new verifying TestCase with the next free id

  Scenario: w002 create test case with the next free id removes the finding
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-032 is exercised
    Then the result is as the requirement states and no file of the model is written
```
