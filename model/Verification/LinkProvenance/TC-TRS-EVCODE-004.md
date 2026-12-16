---
type: TestCase
id: TC-TRS-EVCODE-004
name: "Only a person reviews a trace link"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/link_provenance.rs
testFunctions:
  - a_person_accepts_and_the_target_is_baselined
  - an_agent_cannot_review_by_command_or_reviewer_name
  - mcp_refuses_a_review_and_still_moves_a_reviewed_element
  - move_keeps_reviews_and_renames_the_key_of_a_moved_target
tags:
  - traceability
verifies:
  - REQ-TRS-EVCODE-004
---

```gherkin
Feature: Only a person reviews a trace link

  Scenario: A person accepts a link and its target is baselined
    Given an agent link
    When a person runs link-review accept and the requirement then changes
    Then the review is recorded, the link counts, and the change raises W090

  Scenario: An agent cannot review through the CLI
    Given an agent link
    When an agent accepts it, the asserter accepts it, or an agent relabels it manual
    Then each is refused with nothing written, and a hand-written agent review is W331 and does not count

  Scenario: An agent cannot review through MCP
    Given an unreviewed link and a reviewed element
    When an MCP client writes reviewedBy, drops the need for review, or moves the reviewed element
    Then the first two are refused and the move keeps the review

  Scenario: A move keeps the review
    Given a reviewed link
    When an agent moves the source and then the target
    Then the review is kept and the entry is keyed by the new name
```
