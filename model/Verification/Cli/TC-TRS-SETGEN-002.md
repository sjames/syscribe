---
id: TC-TRS-SETGEN-002
type: TestCase
testLevel: L3
status: active
name: "Verify set adds to and removes from a TestPlan's lists with a type check"
verifies:
  - REQ-TRS-SETGEN-002
sourceFile: repo:crates/syscribe/tests/set_lists.rs
testFunctions:
  - configurations_test_cases_and_runs_on_take_entries_of_their_type
  - an_entry_of_the_wrong_type_or_on_the_wrong_element_is_refused
  - remove_takes_an_entry_out_and_an_absent_one_is_a_no_op
  - commit_records_the_actor_and_reason
---

```gherkin
Feature: Verify set adds to and removes from a TestPlan's lists with a type check (TC-TRS-SETGEN-002)

  Scenario: Adding a Configuration to a plan
    Given a TestPlan, a Configuration and a Requirement
    When set configurations.add is run with the Configuration and then with the Requirement
    Then the Configuration is listed, the Requirement is refused, and --commit records the actor
```
