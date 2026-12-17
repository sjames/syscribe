---
type: TestCase
id: TC-TRS-IDRESERVE-001
name: "next-id --reserve hands out each id once, across processes and worktrees, and releases it"
status: active
testLevel: L2
verifies:
  - REQ-TRS-IDRESERVE-001
sourceFile: repo:crates/syscribe/tests/next_id_reserve.rs
testFunctions:
  - concurrent_reservations_never_return_the_same_id
  - a_reserved_id_is_not_offered_again
  - a_reservation_ends_when_its_element_exists
  - release_frees_a_reservation
  - a_reservation_expires_after_the_ttl
  - a_malformed_ttl_is_a_config_warning_and_the_default_applies
  - worktrees_of_one_clone_share_the_reservations
  - two_model_roots_in_one_repository_keep_their_own_reservations
  - outside_git_the_store_is_under_the_model
  - a_plain_next_id_creates_no_store
  - usage_errors_exit_one
  - mcp_next_id_reserves
tags:
  - cli
  - mcp
---

```gherkin
Feature: Reserved ids (TC-TRS-IDRESERVE-001)

  Scenario: concurrent reservations never collide
    Given a model in a git repository with REQ-AA-001 and REQ-AA-002
    When eight processes run next-id REQ-AA --reserve --count 2 at once
    Then the sixteen ids returned are REQ-AA-003 to REQ-AA-018, each once
    And a plain next-id REQ-AA returns REQ-AA-019

  Scenario: a reserved id is skipped and listed
    When next-id REQ-AA --reserve --by agent-1 returns REQ-AA-003
    Then next-id REQ-AA returns REQ-AA-004
    And next-id --list-reserved --json lists REQ-AA-003 with its owner, RFC 3339 time and expiry
    And the store is .git/syscribe/reserved-ids.json, keyed by the model root's path, and the work tree is unchanged

  Scenario: a reservation ends
    When an element with the reserved id is written, the next next-id run drops it
    When next-id --release REQ-AA-003 runs, REQ-AA-003 is offered again
    When [ids] reservation_ttl = "1s" has passed, validate reports I012 and next-id offers the id again
    And a malformed reservation_ttl is W046 and the 24 h default applies

  Scenario: the store is shared and scoped
    Given a git worktree of the repository
    Then a reservation made in either is skipped in the other
    And two model roots in one repository number their own ids
    And outside git the store is <model>/.syscribe/reserved-ids.json

  Scenario: MCP next_id reserves
    When next_id is called with reserve true, count 2 and by agent-9
    Then it returns ids REQ-AA-003 and REQ-AA-004 and a later next_id returns REQ-AA-005
```
