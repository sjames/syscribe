---
type: TestCase
id: TC-TRS-PLANITEM-001
name: "A PlanningItem priority is checked by validate, set and the MCP guarded write, and is discoverable"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_priority.rs
verifies:
  - REQ-TRS-PLANITEM-011
testFunctions:
  - priority_is_checked_on_a_planning_item_and_keeps_its_meaning_elsewhere
  - set_writes_a_priority_and_refuses_a_bad_one
  - mcp_lists_the_field_and_refuses_a_bad_priority
  - priority_is_discoverable
tags:
  - planning
---

```gherkin
Feature: PlanningItem priority field (TC-TRS-PLANITEM-001)

  Scenario: the value is checked on a PlanningItem only
    Given a model with PlanningItems at priority urgent, high, medium, low and none
    When it is validated
    Then it raises no W047 and no E729
    And priority normal, 1 and P0 are E729 naming the four values and the nearest one
    And priority on a Requirement is W047 and an integer priority on a software PartDef raises nothing

  Scenario: set and the MCP guarded write
    When set PI-X priority=urgent is run
    Then the file carries priority: urgent
    And set PI-X priority=normal is refused with E729 and nothing is written
    And the MCP field spec lists priority with its four values and update_element refuses normal

  Scenario: discoverability
    Then template PlanningItem shows a commented priority line, explain E729 names E691, and help PlanningItem, help next, help --search priority and help tasks mention it
```
