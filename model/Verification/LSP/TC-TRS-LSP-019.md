---
type: TestCase
id: TC-TRS-LSP-019
name: "Hover on a frontmatter key documents the field and its governing codes"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_field_completion.rs
verifies:
  - REQ-TRS-LSP-019
tags:
  - lsp
  - hover
---

```gherkin
Feature: Key hover

  Scenario: hover on breakdownAdr
    Given the fixture requirement REQ-FXCHILD-001
    When textDocument/hover is requested on its breakdownAdr key
    Then the markdown gives the field's description and mentions E310

  Scenario: hover on a nested entry key
    Given a Requirement with a quantities entry "kind: ftti"
    When textDocument/hover is requested on kind
    Then the markdown lists ftti, latency, wcet and reaction

  Scenario: hover on status says it is required
    Given the fixture requirement REQ-FX-001
    When textDocument/hover is requested on its status key
    Then the markdown says the field is required and lists the Requirement statuses
```
