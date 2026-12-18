---
type: TestCase
id: TC-TRS-LSP-045
name: "The outline lists a TestCase's scenarios in order and a StateDef's states nested"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_trace_navigation.rs
verifies:
  - REQ-TRS-LSP-045
tags:
  - lsp
  - editor
---

The frontmatter tree is also unit-tested in `crates/syscribe/src/lsp/outline.rs`.

```gherkin
Feature: Document symbols

  Scenario: the outline of a TestCase lists its scenarios in order
    Given TC-TR-001 with a Feature, a Background, a scenario, a Rule holding a scenario and a Scenario Outline, under a "Scenarios" heading
    When documentSymbol is asked
    Then there is one root symbol TC-TR-001 of kind Method
    And the scenarios are "first scenario", "second scenario", "outline scenario" in order
    And the Feature is a Module, the Rule a Namespace, verifies a Field and the "Notes" heading a String
    And the scenarios sit under the "Scenarios" heading

  Scenario: the outline of a StateDef lists its states nested
    Given the StateDef Machine with states Idle and Active, Active holding Running
    When documentSymbol is asked
    Then the root is Machine of kind Enum
    And the states are Idle, Active and Running, as EnumMember symbols
    And Active's children are Running and the transition → Idle

  Scenario: the outline follows the unsaved buffer
    Given TC-TR-001 is open with a scenario renamed but not saved
    Then the outline shows the new title
```
