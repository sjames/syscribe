---
type: TestCase
id: TC-TRS-LSP-032
name: "W002 and W305 get a new draft verifying TestCase with the next free id"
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
Feature: W002 and W305 get a new draft verifying TestCase with the next free id

  Scenario: w002 creates a draft test case with the next free id
    Given a copy of the LSP fixture model
    When the "Create draft TestCase" action of an unverified approved requirement is applied
    Then the new test case is a draft with the next free id, the requirement's W002 remains and no other finding is new
    And once the test case is activated the W002 is gone
    And no file of the model is written by the server
```
