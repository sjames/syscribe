---
type: TestCase
id: TC-TRS-BT-046
name: "realisedAt: is read on a design element, checked against the vocabulary, refused on process types and inherited through typedBy:"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/realisation_stage.rs
verifies:
  - REQ-TRS-BT-045
tags:
  - variability
  - binding-time
---

```gherkin
Feature: realisedAt: states the latest stage a realisation accepts a decision

  Scenario: vocabulary
    Given a PartDef with realisedAt: load
    Then validate reports no E230 and no W047 for it
    When the value is flash
    Then validate reports E230 naming realisedAt and the stages
    When [bindingTimes.flash] is declared after compile
    Then flash is accepted

  Scenario: process types and entries
    Given realisedAt: on a Requirement and inside a features: entry
    Then each is W047 naming the design element as the place for it

  Scenario: effective stage
    Given a Part typed by a PartDef with realisedAt: compile and no realisedAt: of its own
    Then show --json gives the Part the stage compile

  Scenario: no window
    When realisedAt: is added to an element
    Then params export of the load Configuration is byte-identical
```
