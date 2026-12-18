---
type: TestCase
id: TC-TRS-LSP-049
name: "A duplicate id, a missing breakdownAdr and a parent in satisfies carry relatedInformation to the other element"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_explain.rs
verifies:
  - REQ-TRS-LSP-049
tags:
  - lsp
  - diagnostics
---

```gherkin
Feature: Related information

  Scenario: a duplicate id points at the other element
    Given a second requirement file that declares the id REQ-FX-003
    When both documents are open
    Then the E101 diagnostic has relatedInformation with the location of the other file
    And the location starts at the other file's id value, not at line 0
    And its message names the id

  Scenario: a derived requirement without breakdownAdr points at its parent
    Given REQ-FXCHILD-001 with its breakdownAdr removed in the unsaved buffer
    Then its E310 diagnostic has relatedInformation pointing at REQ-FXPARENT-001's id line
    When two lines are inserted above REQ-FXPARENT-001's id in its unsaved buffer
    Then the location moves to the id line of that buffer

  Scenario: a parent in a satisfies list points at the satisfier
    Given Parts::Base satisfies REQ-FXPARENT-001, which has a derived child
    Then the E312 diagnostic on REQ-FXPARENT-001 has relatedInformation pointing at Parts/Base.md
    And, Base being name-identified, the location is its name line
