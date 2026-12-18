---
type: TestCase
id: TC-TRS-LSP-050
name: "Hovering a diagnostic shows the catalogue explanation, the rule link and the quick fixes offered for it"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_explain.rs
verifies:
  - REQ-TRS-LSP-050
tags:
  - lsp
  - diagnostics
---

That every emitted code has an explanation and a rule reference section is tested by `catalogue_tests`
in `crates/syscribe/src/mcp/mod.rs` and by the anchor unit test in `crates/syscribe/src/lsp/explain.rs`.

```gherkin
Feature: Self-explaining diagnostics

  Scenario: the hover on a diagnostic's range explains its code
    Given REQ-FX-003, which raises W002, W005, W300 and W015
    When the user hovers the requirement's id line
    Then the hover holds the element summary, then for W300 the text `syscribe explain W300` prints
    And a link to the rule reference section of W300
    And under W300 the title of the "Add satisfies" quick fix codeAction offers for it

  Scenario: a closed document hovers as before
    Given REQ-FX-003 is not open, so no diagnostics are published for it
    Then the hover holds no explanation
