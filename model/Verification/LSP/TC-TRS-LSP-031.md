---
type: TestCase
id: TC-TRS-LSP-031
name: "W001 gets a rephrasing with shall when the normative text is a single sentence"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-031
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: W001 gets a rephrasing with shall when the normative text is a single sentence

  Scenario: w001 rephrases a single sentence and only explains otherwise
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-031 is exercised
    Then the result is as the requirement states and no file of the model is written
```
