---
type: TestCase
id: TC-TRS-PLANITEM-005
name: "acceptance: on a PlanningItem is validated (E734, E735, W335, W092, I914) and an item without it is unaffected"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/planning_acceptance.rs
verifies:
  - REQ-TRS-PLANITEM-015
testFunctions:
  - the_worked_example_validates_clean
  - malformed_acceptance_is_e734_and_a_duplicate_id_e735
  - acceptance_on_another_type_is_w335_and_ignored
  - citations_in_criterion_text_are_checked_like_the_body
  - a_prose_acceptance_section_or_task_list_without_the_field_is_hint_i914
  - an_item_without_acceptance_is_unaffected
  - the_field_is_discoverable
tags:
  - planning
---

```gherkin
Feature: PlanningItem acceptance criteria (TC-TRS-PLANITEM-005)

  Scenario: the worked example
    Given the acceptance fixture, the ADR-SYS-PLANITEM-003 example
    When validate --hints is run
    Then none of E734 E735 E736 E737 W335 I914 W047 is raised and it exits 0

  Scenario: malformed criteria
    Given a criterion list with a duplicate id, an id that is not A<n>, an entry without text and a string entry
    Then E735 is raised once and E734 three times, and a scalar acceptance: is E734 "must be a list"

  Scenario: the field on another type
    Given acceptance: on a Requirement
    Then W335 names the element and W047 is not raised

  Scenario: citations in a criterion's text
    Given a criterion text citing REQ-ACC-001#route
    Then no W092 is raised
    And citing REQ-ACC-001#nope and PI-ACC-002#A9 raises W092 for each, listing A1, A2, A3

  Scenario: a prose acceptance section
    Given a PlanningItem with an "Acceptance criteria" or "Definition of done" heading, or a task list, and no acceptance:
    Then validate --hints raises I914, and not once the field is declared

  Scenario: no acceptance anywhere
    Given the fixture with every acceptance: and criterion: removed
    Then none of the new codes is raised and done reports the acceptance check as skip

  Scenario: discoverability
    Then template PlanningItem shows acceptance: and criterion:, help PlanningItem, help --search acceptance, help tasks, help done, set, steps and check-ref describe it, and explain answers each new code
```
