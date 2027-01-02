---
id: TC-TRS-HARNESS-008
type: TestCase
testLevel: L2
status: active
name: "Verify context tells why the requirements of a PlanningItem exist: goals, hazards and threats, decision, within its budget."
verifies:
  - REQ-TRS-HARNESS-008
sourceFile: repo:crates/syscribe/tests/context_why.rs
testFunctions:
  - why_lists_the_goals_their_hazards_and_threats_and_the_decision
  - markdown_has_a_why_section_after_the_requirements
  - an_adr_without_a_decision_heading_gives_its_body_and_nothing_behind_gives_no_section
  - why_keeps_to_its_share_and_the_decision_goes_first
---

Run with `cargo test -p syscribe --test context_why`.

```gherkin
Feature: the reasons behind a PlanningItem's requirements (TC-TRS-HARNESS-008)

  Scenario: The goals, what is behind them and the decision are listed
    Given a PlanningItem achieving two requirements derived from one that names a safety goal with a hazardous event
    And one of the two names a cybersecurity goal with a threat scenario, and both name the same breakdownAdr
    When context runs for it with --json
    Then why lists each goal once with its level, safeState, ftti and text, followed by its hazardous event or threat as one line
    And the safety goal names both requirements and the ancestor that names it
    And the decision is last, once, with only the text under the ADR's Decision heading

  Scenario: The text form has a Why section
    When context runs for it
    Then a Why section follows the requirements, with a heading per goal and decision and one line per hazardous event or threat

  Scenario: No Decision heading, and nothing to say
    Given an ADR with no Decision heading
    Then the decision entry carries the ADR's whole text
    And a PlanningItem whose requirement has no goal and no decision has no why section, nor has a Requirement

  Scenario: The section keeps to its share
    Given a Decision section far longer than the share
    When context runs with --max-bytes 8000
    Then why is at most 15 % of the bound, the goals and what is behind them are whole, and the decision text is cut and counted
    And with --max-bytes 3000 entries are dropped from the end, the decision first, and the notice counts them
```
