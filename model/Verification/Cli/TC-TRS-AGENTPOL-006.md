---
type: TestCase
id: TC-TRS-AGENTPOL-006
name: "require_before_done judges the item as the write leaves it"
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

`evidence_and_done_in_one_update_are_judged_together` in `crates/syscribe/tests/mcp_policy.rs`.

```gherkin
Feature: require_before_done on the item a write leaves

  Scenario: evidence and done in one update
    Given a project with [agents] require_before_done = ["evidence"] and a leaf PlanningItem with no evidence
    When one apply_changes update operation sets real evidence and status done
    Then it is written
    When update_element does the same on another item
    Then it is written

  Scenario: waived or missing evidence is still refused
    When update_element sets status done with only a waived evidence entry
    Then it is refused by require_before_done and the refusal says the only evidence is waived
    When an apply_changes update sets status done with an empty evidence list
    Then it is refused

  Scenario: an item created done with waived evidence
    When create_element creates a PlanningItem already done whose only evidence is waived
    Then it is refused and no file is written
```
