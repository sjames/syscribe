---
id: TC-TRS-HARNESS-003
type: TestCase
testLevel: L2
status: active
name: "Verify an expired claim frees the item for next and W311 and is taken over by another claim."
verifies:
  - REQ-TRS-HARNESS-003
sourceFile: repo:crates/syscribe/tests/claim_lease.rs
testFunctions:
  - another_agents_claim_takes_over_an_expired_claim_and_says_so
  - a_dry_run_takeover_says_what_it_would_do_and_writes_nothing
  - a_live_claim_still_refuses_another_agent_and_says_when_it_expires
  - the_same_claimant_refreshes_whether_or_not_the_claim_expired
  - a_tiny_ttl_expires_a_fresh_claim
  - next_offers_an_item_whose_claim_expired_and_marks_it
  - an_expired_claim_is_not_active_work_for_w311
  - show_and_list_json_mark_an_expired_claim
  - a_malformed_claim_ttl_is_a_w762_and_the_default_applies
---

```gherkin
Feature: claim_lease (TC-TRS-HARNESS-003)

  Scenario: The behaviour of REQ-TRS-HARNESS-003 holds
    Given a model built to exercise it
    When the command runs
    Then the result is as the requirement states
```
