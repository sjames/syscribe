---
type: TestCase
id: TC-TRS-PLANITEM-009
name: "Criteria are cited as PI-X#A1 and displayed with their state by check-ref, show, context, steps and list; next is unchanged"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_acceptance.rs
verifies:
  - REQ-TRS-PLANITEM-019
testFunctions:
  - check_ref_resolves_a_criterion_with_its_state
  - a_criterion_is_not_a_blocked_by_target
  - show_lists_each_criterion_with_its_state_then_the_unattributed_evidence
  - context_states_the_criteria_first
  - steps_shows_acceptance_progress_on_each_node
  - list_json_carries_the_counts
  - next_is_unchanged_by_acceptance
tags:
  - planning
  - cli
---

```gherkin
Feature: reading criteria (TC-TRS-PLANITEM-009)

  Scenario: check-ref
    Then check-ref PI-ACC-002#A3 prints the text and "waived: <rationale>", PI-ACC-002#A1 "met"
    And with PI-ACC-002 in progress, PI-ACC-001#A1 is "unmet" naming it, and PI-ACC-002#A9 exits 1

  Scenario: blockedBy
    Then blockedBy: [PI-ACC-002#A1] is E720

  Scenario: show
    Then show PI-ACC-002 lists A1 (met) with both TestCases, A2 (met), A3 (waived), then "evidence (no criterion)" with ref REQ-ACC-001 only

  Scenario: context
    Then context PI-ACC-001 has an Acceptance section before Requirements (achieves), the JSON form carries acceptance with state and evidence, and the MCP context tool includes it

  Scenario: steps
    Then steps shows "acceptance 3/3" on PI-ACC-002 and "acceptance 0/1" on PI-ACC-003, and --json carries acceptance [{id, text, state, evidence}]

  Scenario: list
    Then list PlanningItem --json carries acceptance {total, met, waived} per declaring item

  Scenario: next
    Then next --json offers the same candidates and skips with and without acceptance:
```
