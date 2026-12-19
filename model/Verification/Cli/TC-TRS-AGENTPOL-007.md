---
type: TestCase
id: TC-TRS-AGENTPOL-007
name: "require_before_done refuses a write that takes the proof away from a done item"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/mcp_policy.rs
verifies:
  - REQ-TRS-AGENTPOL-006
tags:
  - cli
  - agents
  - mcp
---

`a_done_item_cannot_lose_its_evidence_over_mcp` in `crates/syscribe/tests/mcp_policy.rs` (GH #603).

```gherkin
Feature: A done item keeps its proof

  Scenario: removing or waiving the evidence of a done item is refused
    Given a project with [agents] require_before_done = ["evidence"] and a done leaf PlanningItem with one resolving evidence entry
    When update_element removes its evidence, or replaces it with a waived entry
    Then it is refused by require_before_done naming the item
    When an apply_changes update empties its evidence list
    Then it is refused and the file is unchanged

  Scenario: other proof, or an item that already had none
    When update_element replaces the evidence with another resolving entry
    Then it is written
    Given a done PlanningItem that already has no evidence
    When update_element renames it
    Then it is written
```
