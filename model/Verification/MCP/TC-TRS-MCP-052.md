---
type: TestCase
id: TC-TRS-MCP-052
name: "The commit gate refuses a dangling PlanningItem or breakdown reference"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/mcp_write_gate.rs
verifies:
  - REQ-TRS-MCP-008
tags:
  - mcp
  - write
---

Integration tests in `crates/syscribe/tests/mcp_write_gate.rs`, and
`planning_and_breakdown_references_are_checked` in `crates/syscribe-model/src/mutate/guard.rs`
(GH #594).

```gherkin
Feature: Referential-integrity gate over the PlanningItem tree and the requirement breakdown

  Scenario: apply_changes refuses a dangling parent, blocker or achieved requirement
    Given a model with a top-level PlanningItem
    When an apply_changes dry run creates a PlanningItem whose parent does not resolve
    Then newErrors holds an EREF with gating true
    When apply_changes with dry_run false creates a PlanningItem whose parent, blockedBy entry or achieves entry does not resolve
    Then written is false, the reason names the unresolved reference and no file is created

  Scenario: the single-element tools share the gate
    When create_element creates a PlanningItem whose parent does not resolve
    Then it is refused and no file is created
    When update_element sets a blockedBy that does not resolve, or a breakdownAdr that does not resolve
    Then it is refused and the file is unchanged

  Scenario: a reference made good in the same batch commits
    When one apply_changes batch creates a PlanningItem and then a child whose parent and blockedBy name it
    Then the batch is written
    And deleting the parent is blocked by its inbound references

  Scenario: an existing dangling reference does not block an unrelated write
    Given a PlanningItem whose blockedBy already names nothing
    When update_element renames it
    Then it is written
```
