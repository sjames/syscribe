---
type: TestCase
id: TC-TRS-MCP-058
name: "The tool list stays within its byte budget per profile and per tool, and within the description caps"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/src/mcp/toolset.rs
verifies:
  - REQ-TRS-MCP-055
  - REQ-TRS-MCP-053
tags:
  - mcp
  - token-budget
---

Unit tests in `crates/syscribe/src/mcp/toolset.rs` (`mcp::toolset::tests`), built in process through
the same `listed_tools` path `tools/list` uses (GH #621, ADR-SYS-MCP-003 measure 4).

```gherkin
Feature: Tool-list budget

  Scenario: the budget holds
    Given the tool lists of the all, core and standard profiles with compacted schemas
    Then the compact JSON of the all list is at most 48000 bytes
    And the core list is at most 17000 bytes and 30 tools
    And the standard list is at most 40 tools
    And every tool definition is at most 2600 bytes
    And every tool description is at most 300 characters and every property description at most 100

  Scenario: shared parameters carry one wording
    Given every tool of the server
    Then by, reason, commit, expect_hash and dry_run of a write tool, and config and repos of any tool, carry the shared description

  Scenario: every tool has a help entry and a group
    Given every tool of the server
    Then prompts/help/mcp.md has a help entry for it
    And it is in exactly one group, and the core group has 26 tools

  Scenario: specs parse profiles, groups and tools
    When the specs core, standard, " core , variability,trace_export" and all are parsed
    Then each selects its tools, tool_help and reload included
    And core,evidnce is an error naming evidence and the profiles

  Scenario: read-only removes writes from any profile
    Given the core profile on a read-only server
    Then no write tool is listed and tool_help and reload are
```
