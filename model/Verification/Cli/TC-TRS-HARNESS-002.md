---
id: TC-TRS-HARNESS-002
type: TestCase
testLevel: L2
status: active
name: "Verify the Claude Code PreToolUse adapter denies protected writes, allows silently and fails closed."
verifies:
  - REQ-TRS-HARNESS-002
sourceFile: repo:crates/syscribe/tests/guard.rs
testFunctions:
  - hook_denies_a_write_edit_or_multiedit_of_a_protected_path
  - hook_allows_an_unprotected_path_silently
  - hook_reads_notebook_path_else_file_path_for_notebook_edit
  - hook_lets_any_other_tool_through_at_once
  - hook_fails_closed_on_garbage_and_on_an_unreadable_configuration
  - hook_normalises_windows_style_and_relative_paths
---

```gherkin
Feature: guard (TC-TRS-HARNESS-002)

  Scenario: The behaviour of REQ-TRS-HARNESS-002 holds
    Given a model built to exercise it
    When the command runs
    Then the result is as the requirement states
```
