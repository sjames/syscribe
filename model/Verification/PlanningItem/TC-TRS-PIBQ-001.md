---
type: TestCase
id: TC-TRS-PIBQ-001
name: "blockedBy may cite a question and waits for its answer"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/next_done.rs
verifies:
  - REQ-TRS-PLANITEM-007
tags:
  - planning
---

`blocked_by_a_question_waits_for_its_answer` in `crates/syscribe/tests/next_done.rs` and
`blocked_by_may_cite_a_question` in `crates/syscribe/tests/mcp_write_gate.rs`, and
`question_blockers_and_evidence_refs_are_references` in `crates/syscribe-model/src/mutate/guard.rs`
(GH #595).

```gherkin
Feature: A blockedBy entry citing a question

  Scenario: an open question holds the item back
    Given a goal PlanningItem with an open question Q1 and a todo step whose blockedBy cites PI-BQ-001#Q1
    When the model is validated
    Then the citation resolves and no W308 is raised for the step
    And next skips the step as blocked by PI-BQ-001#Q1 (open question)
    And steps shows the citation with its status open

  Scenario: a question the item does not have is unresolved
    Given a step whose blockedBy cites PI-BQ-001#Q7
    When the model is validated
    Then E720 says the item has no question Q7

  Scenario: an answered or deferred question no longer blocks
    When the question is answered
    Then next offers the step and validate raises no W308 for it
    When the question is deferred
    Then next offers the step and validate raises no W308 for it

  Scenario: the commit gate accepts a cited question
    When create_element creates an item whose blockedBy cites an existing question
    Then it is written
    When create_element cites a question the item does not have
    Then it is refused with a gating EREF for blockedBy
    And deleting the item that owns the question is blocked by its inbound references
```
