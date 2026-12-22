---
type: TestCase
id: TC-TRS-PLANITEM-007
name: "A done PlanningItem with an unmet criterion raises one E737; done reports an acceptance check; require_before_done refuses on E737"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_acceptance.rs
verifies:
  - REQ-TRS-PLANITEM-017
testFunctions:
  - a_done_item_with_an_unmet_criterion_raises_one_e737_naming_each
  - a_composite_is_held_to_its_own_criteria_and_not_to_its_childrens
  - e719_is_unchanged_when_every_criterion_is_waived
  - done_reports_the_acceptance_check
  - require_before_done_refuses_a_done_that_leaves_e737
  - require_before_done_refuses_a_write_that_unmeets_a_criterion_of_a_done_item
tags:
  - planning
  - validation
---

```gherkin
Feature: a done item meets every criterion (TC-TRS-PLANITEM-007)

  Scenario: unmet criteria
    Given the done leaf PI-ACC-002 with the evidence for A1 and A2 removed
    Then one E737 names A1 and A2 with their text and the evidence.add … criterion= command, and not the waived A3
    And with only A2 unmet the command names criterion=A2

  Scenario: a composite
    Given PI-ACC-001 done while its step PI-ACC-003 has an unmet criterion
    Then no E737 is raised for the step's criterion
    And when PI-ACC-001's own A1 names the todo step, E737 is raised on PI-ACC-001

  Scenario: every criterion waived
    Given a done leaf whose only evidence is a waived entry naming its criterion
    Then E719 is raised and E737 is not

  Scenario: the done check
    Then done PI-ACC-002 --json passes the acceptance check with "all 3 criteria met (A3 waived: …)"
    And done PI-ACC-003 fails it naming A1 with its text, lists "acceptance: A1 …" in missing, the validate check does not name E737, and the text form exits 2

  Scenario: the agent policy
    Given [agents] require_before_done = ["evidence"] and a leaf with resolving evidence but an unmet criterion
    Then an agent's set status=done is refused naming E737 and A1, and nothing is written
    And after evidence.add … criterion=A1 the same set succeeds
    And an MCP update_element that drops the evidence meeting A2 of the done PI-ACC-002 is refused naming E737 and A2
```
