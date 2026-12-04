---
id: TC-TRS-SETGEN-003
type: TestCase
testLevel: L3
status: active
name: "Verify set refuses a second field operation and writes nothing"
verifies:
  - REQ-TRS-SETGEN-003
sourceFile: repo:crates/syscribe/tests/set_one_operation.rs
testFunctions:
  - a_second_operation_after_a_scalar_is_refused_and_nothing_is_written
  - a_second_value_after_a_list_operation_is_refused
  - attribution_flags_and_dry_run_stay_accepted_with_one_operation
  - a_single_operation_still_applies
---

```gherkin
Feature: Verify set refuses a second field operation and writes nothing (TC-TRS-SETGEN-003)

  Scenario: a second operation after status= is refused
    Given a PlanningItem with status todo
    When set PI status=in_progress evidence.add ref=REQ runs
    Then it exits 1 naming evidence.add
    And the file is unchanged

  Scenario: a second value after a list operation is refused
    When set PI achieves.add REQ-A REQ-B runs
    Then it exits 1 naming REQ-B and nothing is written

  Scenario: flags stay accepted
    When set PI status=in_progress --dry-run --by agent-x runs
    Then it exits 0

  Scenario: a single operation still applies
    When set PI status=in_progress runs
    Then the status is in_progress
```
