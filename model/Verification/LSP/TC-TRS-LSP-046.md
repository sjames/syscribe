---
type: TestCase
id: TC-TRS-LSP-046
name: "Folding ranges cover the frontmatter and each fenced block"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_trace_navigation.rs
verifies:
  - REQ-TRS-LSP-046
tags:
  - lsp
  - editor
---

An unterminated fence is unit-tested in `crates/syscribe/src/lsp/outline.rs`.

```gherkin
Feature: Folding ranges

  Scenario: folding ranges cover the frontmatter and each fenced block
    Given REQ-TR-003 with a frontmatter, a text fence and a gherkin fence
    When foldingRange is asked
    Then the ranges are the frontmatter from line 0 to its closing line, then each fence from its opening to its closing line
    And every range is of kind region
```
