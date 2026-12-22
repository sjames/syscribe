---
type: TestCase
id: TC-TRS-PLANITEM-008
name: "set acceptance.add and evidence.add criterion= write checked values; MCP describes the fields and refuses E734–E736"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_acceptance.rs
verifies:
  - REQ-TRS-PLANITEM-018
testFunctions:
  - acceptance_add_appends_the_next_id_and_refuses_bad_input
  - evidence_add_writes_criterion_and_refuses_an_undefined_id
  - evidence_add_merges_criteria_into_an_existing_entry
  - mcp_lists_the_fields_and_refuses_e734_to_e736
tags:
  - planning
  - cli
  - mcp
---

```gherkin
Feature: writing criteria and their evidence (TC-TRS-PLANITEM-008)

  Scenario: acceptance.add
    When set PI-ACC-002 acceptance.add text=… is run, first with --dry-run
    Then the dry run writes nothing and the real run appends {id: A4, text} leaving every other byte unchanged
    And id=A9 is honoured, the next automatic id is A10, and an id in use, a non-A<n> id, an empty or missing text and a Requirement are refused with exit 1 and nothing written

  Scenario: evidence.add with criterion=
    Then criterion=A5 on an item defining only A1 is refused with E736's message, and criterion=A1 writes `criterion: A1`

  Scenario: merging into an existing entry
    Then evidence.add ref=REQ-ACC-001 criterion=A2 adds `criterion: A2` to the existing entry and changes nothing else
    And path=README.md criterion=A1 turns `criterion: A3` into `[A3, A1]` keeping the rationale, --dry-run writes nothing
    And naming ids it has already, or no criterion, is the reported no-op

  Scenario: MCP
    Then describe_type PlanningItem lists acceptance as list<{id: A<n>, text}> and criterion? on evidence
    And update_element introducing E736, E735 or E734 is refused and writes nothing, while a valid criterion is written
```
