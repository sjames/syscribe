---
type: TestCase
id: TC-TRS-LSP-041
name: "A configuration switch reports standard work-done progress"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_configuration.rs
verifies:
  - REQ-TRS-LSP-041
tags:
  - lsp
  - variability
---

```gherkin
Feature: A configuration switch reports standard work-done progress

  Scenario: a configuration switch reports standard work done progress to a client that supports it
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-041 is exercised
    Then the result is as the requirement states and no file of the model is written
```
