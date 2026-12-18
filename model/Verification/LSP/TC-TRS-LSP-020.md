---
type: TestCase
id: TC-TRS-LSP-020
name: "Value completion for enumerated fields carries one-line meanings"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_field_completion.rs
verifies:
  - REQ-TRS-LSP-020
tags:
  - lsp
  - completion
---

```gherkin
Feature: Value hints

  Scenario Outline: each listed field offers its values with a meaning
    Given a Requirement or TestCase buffer with "<field>: " in its frontmatter
    When textDocument/completion is requested after the colon
    Then the items include <value> and every item has a non-empty one-line detail

    Examples:
      | field              | value    |
      | status             | approved |
      | testLevel          | L5       |
      | reqDomain          | hardware |
      | verificationMethod | analysis |
      | silLevel           | 3        |
      | asilLevel          | D        |
```
