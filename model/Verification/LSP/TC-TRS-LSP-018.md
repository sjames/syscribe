---
type: TestCase
id: TC-TRS-LSP-018
name: "Skeleton completion inserts a whole element with an unused id that validates with no error"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_field_completion.rs
verifies:
  - REQ-TRS-LSP-018
tags:
  - lsp
  - completion
---

```gherkin
Feature: Element skeletons

  Scenario: an empty file offers a Requirement skeleton with the next free id
    Given an empty new file in the Requirements directory of the fixture model
    When textDocument/completion is requested at line 0
    Then an item "Requirement (skeleton)" is offered
    And its edit inserts a Requirement whose id is used by no element of the model
    And the file written with that text validates with no error

  Scenario: a type-only file offers only its type's skeleton
    Given a new file whose frontmatter holds only "type: TestCase"
    When textDocument/completion is requested on the line after the frontmatter
    Then the only skeleton offered is "TestCase (skeleton)"
    And its verifies: target is the first tab stop
    And applying its edits with that tab stop set to a requirement gives a TestCase that validates with no error

  Scenario: the ADR and PartDef skeletons validate too
    Given empty new files for an ADR and a PartDef
    When their skeletons are applied and the files written
    Then validation reports no error for either file
```
