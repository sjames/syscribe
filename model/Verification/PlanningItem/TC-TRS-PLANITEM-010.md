---
type: TestCase
id: TC-TRS-PLANITEM-010
name: "Under the agent policy an agent's write that removes or rewords a criterion is refused; additions, reordering and move are not"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_acceptance.rs
verifies:
  - REQ-TRS-PLANITEM-020
testFunctions:
  - an_agent_write_that_removes_or_rewords_a_criterion_is_refused
  - an_agent_may_add_criteria_and_move_the_item
  - without_the_policy_an_agent_may_edit_the_list
tags:
  - planning
  - agents
---

```gherkin
Feature: criteria are a person's to remove or reword (TC-TRS-PLANITEM-010)

  Scenario: removal and rewording
    Given an [agents] policy
    When an MCP client drops A3 or rewords A2 with update_element, with and without dry_run
    Then the write is refused saying a person removes or rewords a criterion and naming question.add, and nothing is written
    And a write that reorders the list and adds A4 goes through

  Scenario: additions and moves
    Then an agent's set acceptance.add and move of the item succeed under the policy

  Scenario: no policy
    Then without an [agents] table an MCP client may reword a criterion
```
