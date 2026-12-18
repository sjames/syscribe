---
id: TC-TRS-HARNESS-007
type: TestCase
testLevel: L2
status: active
name: "Verify context briefs a PlanningItem with requirement text and ancestry, satisfying design and code, and hazards, within per-section budgets."
verifies:
  - REQ-TRS-HARNESS-007
sourceFile: repo:crates/syscribe/tests/context_harness.rs
testFunctions:
  - a_planning_item_brief_carries_requirements_design_and_hazards
  - markdown_shows_the_requirement_text_and_the_hazards
  - each_section_keeps_to_its_budget_and_the_notice_names_what_was_dropped
  - other_elements_are_briefed_as_before
  - the_mcp_tool_returns_the_same_sections
---

```gherkin
Feature: richer PlanningItem context (TC-TRS-HARNESS-007)

  Scenario: The brief carries what an agent needs before starting
    Given a PlanningItem achieving a derived requirement satisfied by a part with implementedBy paths
    When context runs for it
    Then the brief holds the requirement text, its ancestors and breakdownAdr, the part and its paths, and the hazards

  Scenario: A small bound keeps every section within its share
    Given a long requirement text
    When context runs with a small --max-bytes
    Then the requirement text is cut and marked, and the notice names what was dropped
