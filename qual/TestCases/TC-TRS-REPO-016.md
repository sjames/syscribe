---
id: TC-TRS-REPO-016
type: TestCase
testLevel: L3
status: active
name: "Verify the web peer detail panel lists local referrers under linked from"
sourceFile: repo:crates/syscribe-server/tests/peer_view.rs
testFunctions:
  - ui_detail_peer_requirement_lists_local_referrers_under_linked_from
  - ui_detail_local_element_has_no_linked_from_section
verifies:
  - REQ-TRS-REPO-011
---

Rust integration tests against temp copies of `qual/fixtures/TC-TRS-REPO` (GH #548).

```gherkin
Feature: Verify the web peer detail panel lists local referrers under linked from
  Scenario: peer elements are included read-only
    Given the clean hub mounting the sensing peer
    When the tool is asked about a peer element, or with the opt-in repos flag
    Then peer elements appear tagged with repo sensing
    And without the flag or without [repos] the output is unchanged
```
