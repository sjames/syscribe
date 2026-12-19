---
type: TestCase
id: TC-TRS-REQLINT-008
name: "The MCP req_lint and glossary tools are read-only and return the CLI's data"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/req_lint_surfaces.rs
verifies:
  - REQ-TRS-REQLINT-008
tags:
  - verification
  - requirement-lint
---

```gherkin
Feature: The MCP req_lint and glossary tools are read-only and return the CLI's data

  Scenario: MCP
    Then both tools are annotated read-only, req_lint returns the rows req-lint --json prints, glossary looks up a word with its uses and lists candidates, an unknown code is a tool error, and no file changes
```
