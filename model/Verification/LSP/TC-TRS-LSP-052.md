---
type: TestCase
id: TC-TRS-LSP-052
name: "An I-code finding is Information and W075 is tagged Deprecated on the deprecated key"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_explain.rs
verifies:
  - REQ-TRS-LSP-052
tags:
  - lsp
  - diagnostics
---

The catalogue reading is also unit-tested in `crates/syscribe/src/lsp/explain.rs`.

```gherkin
Feature: Severity and tags

  Scenario: an informational finding is Information
    Given a draft TestCase whose sourceFile does not exist yet, which raises I010
    Then its I010 diagnostic has severity Information
    And the W005 of REQ-FX-001 has severity Warning

  Scenario: a deprecated key is tagged Deprecated
    Given a StateDef whose transition uses from:/to:
    Then its W075 diagnostic is tagged Deprecated
    And its range is the first `from` key, not the whole frontmatter
