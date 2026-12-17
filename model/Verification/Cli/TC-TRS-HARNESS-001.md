---
id: TC-TRS-HARNESS-001
type: TestCase
testLevel: L2
status: active
name: "Verify guard allows unprotected paths, refuses protected ones in the write guard's words, and reads only the policy."
verifies:
  - REQ-TRS-HARNESS-001
sourceFile: repo:crates/syscribe/tests/guard.rs
testFunctions:
  - guard_allows_unprotected_paths_and_refuses_protected_ones_with_the_write_guard_wording
  - guard_matches_the_model_relative_spelling_too
  - guard_json_and_outside_paths
  - guard_without_an_agents_table_allows_everything
  - guard_usage_errors_exit_1
---

```gherkin
Feature: guard (TC-TRS-HARNESS-001)

  Scenario: The behaviour of REQ-TRS-HARNESS-001 holds
    Given a model built to exercise it
    When the command runs
    Then the result is as the requirement states
```
