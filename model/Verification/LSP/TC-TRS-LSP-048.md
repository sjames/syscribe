---
type: TestCase
id: TC-TRS-LSP-048
name: "Diagnostics carry codeDescription.href to the code's rule reference anchor, and docsBaseUrl replaces the site"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_explain.rs
verifies:
  - REQ-TRS-LSP-048
tags:
  - lsp
  - diagnostics
---

That every code of the rule reference has exactly one stable anchor is tested by
`rules_md_has_one_stable_anchor_per_code` in `crates/syscribe/tests/validation_docs_catalogue.rs`, and
the anchors the server reads by the unit tests in `crates/syscribe/src/lsp/explain.rs`.

```gherkin
Feature: Rule reference links

  Scenario: a diagnostic links its code to the rule reference
    Given REQ-FX-001, which raises W005
    When the document is opened with no initialization options
    Then its W005 diagnostic has codeDescription.href "https://sjames.github.io/syscribe/validation/rules/#w005"
    And every diagnostic with a code has a codeDescription

  Scenario: docsBaseUrl replaces the documentation site
    When the server is initialized with docsBaseUrl "file:///opt/syscribe-docs/"
    Then the href is "file:///opt/syscribe-docs/validation/rules/index.html#w005"
    And with docsBaseUrl "" the diagnostics carry no codeDescription
