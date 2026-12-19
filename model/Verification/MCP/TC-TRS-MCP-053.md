---
type: TestCase
id: TC-TRS-MCP-053
name: "The commit gate refuses a wrong-kind reference target and a dangling unwaived evidence ref"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/mcp_write_gate.rs
verifies:
  - REQ-TRS-MCP-008
tags:
  - mcp
  - write
---

`a_reference_to_the_wrong_kind_of_element_is_refused` and
`a_dangling_unwaived_evidence_ref_is_refused_and_drafts_stay_creatable` in
`crates/syscribe/tests/mcp_write_gate.rs`, and `create_with_wrong_kind_reference_is_refused` in
`crates/syscribe-server/tests/mutate.rs` (the web write routes) (GH #603).

```gherkin
Feature: The commit gate refuses a reference to the wrong kind of element

  Scenario: wrong-kind targets on the gated fields are refused
    Given the fixture model with a top-level PlanningItem
    When create_element creates a PlanningItem whose parent is a Requirement
    Then written is false, newErrors holds a gating E711, the reason names E711 and no file is created
    When apply_changes creates a PlanningItem whose achieves entry is a PartDef
    Then it is refused with a gating E715
    When update_element sets a TestCase verifies to a PartDef
    Then it is refused with a gating E104 and the file is unchanged
    When update_element sets a requirement derivedFrom to a PartDef, or its breakdownAdr to a Requirement
    Then it is refused with a gating E105, or E311
    And a dry run marks the E104 gating

  Scenario: a dangling unwaived evidence ref is refused, a waived one commits
    When update_element sets a PlanningItem evidence entry whose ref resolves to nothing
    Then it is refused with a gating E716
    When the same entry carries a rationale
    Then it is written

  Scenario: drafts stay creatable and old problems do not block
    When create_element creates a draft Requirement with only id, name and status
    Then it is written
    Given a PlanningItem whose parent is already a Requirement
    When update_element renames it
    Then it is written

  Scenario: the web write routes share the gate
    When POST /api/elements creates a PlanningItem whose parent is a PartDef, a TestCase that verifies a PartDef, or a PlanningItem with a dangling unwaived evidence ref
    Then each is refused with E711, E104 or E716 in newErrors and no file is created
```
