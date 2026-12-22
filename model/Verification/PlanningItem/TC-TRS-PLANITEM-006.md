---
type: TestCase
id: TC-TRS-PLANITEM-006
name: "criterion: on an evidence entry names a defined criterion (E736); a criterion is met by resolving or waived evidence, and by a ref to a PlanningItem only once it is done"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_acceptance.rs
verifies:
  - REQ-TRS-PLANITEM-016
testFunctions:
  - a_criterion_naming_an_undefined_id_is_e736_listing_the_defined_ids
  - waived_entries_meet_a_criterion_and_unresolved_ones_do_not
  - a_ref_to_a_planning_item_counts_only_once_that_item_is_done
  - evidence_without_a_criterion_is_allowed_and_silent
tags:
  - planning
---

```gherkin
Feature: evidence attributed to criteria (TC-TRS-PLANITEM-006)

  Scenario: an undefined, malformed or orphan criterion
    Given an entry naming [A2, A7] on an item that defines A1, A2, A3
    Then one E736 names A7 and lists A1, A2, A3
    And `criterion: two` is E736, and a criterion on an item with no acceptance: is E736 saying so

  Scenario: waived and unresolved entries
    Then show marks A3 waived with its rationale
    And when A2's only entry names a missing path, E717 flags the entry and E737 says A2's evidence does not resolve

  Scenario: a step named as evidence
    Given the composite PI-ACC-001 whose A1 is met by ref PI-ACC-002
    When PI-ACC-001 is done and PI-ACC-002 is done
    Then no E737 is raised
    And when PI-ACC-002 is in_progress, E737 on PI-ACC-001 says PI-ACC-002 is in_progress

  Scenario: unattributed evidence
    Then an evidence entry with no criterion: raises nothing
```
