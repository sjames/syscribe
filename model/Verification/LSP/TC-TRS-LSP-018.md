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

  Scenario: example references in a skeleton are empty tab stops
    Given empty new files for a Part, an Allocation, a Configuration, a Zone, a Conduit, an Asset and a ResidualRisk
    When each skeleton is applied with every tab stop emptied and the file written
    Then validation reports no reference in that file that fails to resolve
    When each skeleton is applied with every tab stop accepted as its placeholder text and the file written
    Then validation reports no reference in that file that fails to resolve
    And no -PREFIX- placeholder is left in a reference field

  Scenario: a -PREFIX- id in a reference field is an empty tab stop, except a TestCase's verifies
    Given the Conduit and TestCase skeletons
    Then the Conduit's fromZone: is an empty tab stop with no ZN-PREFIX id
    And the TestCase's verifies: target is a tab stop whose placeholder is REQ-PREFIX-001

  Scenario: the template is unchanged and commented examples stay
    Given the Part, Configuration and Zone skeletons
    Then typedBy:, featureModel: and the features: and members: entries are empty tab stops
    And the commented satisfies: example is kept as it is
    And syscribe template Part still prints typedBy: SomePackage::SomePartDef
```
