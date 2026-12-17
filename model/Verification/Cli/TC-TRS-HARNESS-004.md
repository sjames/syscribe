---
id: TC-TRS-HARNESS-004
type: TestCase
testLevel: L2
status: active
name: "Verify owners maps a file, a crate directory and path#symbol to design elements, requirements and tests, over CLI and MCP."
verifies:
  - REQ-TRS-HARNESS-004
sourceFile: repo:crates/syscribe/tests/owners.rs
testFunctions:
  - a_file_is_owned_by_its_own_entries_and_the_crate_above_it
  - a_symbol_narrows_to_entries_without_one_or_with_the_same_one
  - a_crate_directory_collects_what_names_paths_inside_it_and_its_tests
  - text_output_and_errors
  - the_mcp_tool_returns_the_same_data_and_is_read_only
---

```gherkin
Feature: owners (TC-TRS-HARNESS-004)

  Scenario: The behaviour of REQ-TRS-HARNESS-004 holds
    Given a model built to exercise it
    When the command runs
    Then the result is as the requirement states
```
