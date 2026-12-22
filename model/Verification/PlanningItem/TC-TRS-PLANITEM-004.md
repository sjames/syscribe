---
type: TestCase
id: TC-TRS-PLANITEM-004
name: "list filters on the own priority; list, steps, show and context display own and effective priority"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_priority.rs
verifies:
  - REQ-TRS-PLANITEM-014
testFunctions:
  - list_filters_on_the_own_priority
  - steps_show_and_context_display_it
tags:
  - planning
---

```gherkin
Feature: Priority in the read commands (TC-TRS-PLANITEM-004)

  Scenario: list --priority
    When list PlanningItem --priority medium --json is run
    Then items with priority medium and with no priority are listed, each with priority and effectivePriority
    And --priority urgent,high lists the items set to either
    And --priority normal is a usage error listing the four values

  Scenario: steps, show, context
    Then steps marks a non-medium node as [high] or [urgent, raised by PI-X] and steps --json carries the fields
    And show prints priority and effectivePriority rows, and context a priority line with raisedBy
```
