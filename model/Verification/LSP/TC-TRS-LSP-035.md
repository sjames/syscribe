---
type: TestCase
id: TC-TRS-LSP-035
name: "E310 also gets a new proposed ADR"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-035
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: E310 also gets a new proposed ADR

  Scenario: e310 also offers a new proposed adr
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-035 is exercised
    Then the result is as the requirement states and no file of the model is written
```
