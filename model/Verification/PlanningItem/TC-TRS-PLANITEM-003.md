---
type: TestCase
id: TC-TRS-PLANITEM-003
name: "next and next_item offer the most pressing candidate first and report own and effective priority"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_priority.rs
verifies:
  - REQ-TRS-PLANITEM-013
  - REQ-TRS-NEXT-001
testFunctions:
  - next_offers_the_most_pressing_item_first
  - without_any_priority_the_order_is_unchanged
  - next_item_carries_the_priority_and_gains_no_parameter
tags:
  - planning
---

```gherkin
Feature: next ordered by effective priority (TC-TRS-PLANITEM-003)

  Scenario: urgent first
    Given the priority fixture
    When next --json is run
    Then the candidates run urgent, high, medium, low, each level resumable first then by id
    And blocked and composite items stay out of the candidates whatever their priority
    And the text output shows urgent and raised by PI-REL-012 beside the raised step

  Scenario: no priority anywhere
    Given the same model with every priority removed
    Then the order is resumable first, then id, and every candidate is medium with raisedBy null

  Scenario: the MCP tool
    When a client calls next_item
    Then it returns the same order and fields, and its schema has only the limit parameter
```
