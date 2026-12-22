---
type: TestCase
id: TC-TRS-MCP-057
name: "--tools and [mcp] tools limit the advertised tools; an out-of-profile call is refused with how to enable it"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/mcp_tool_profiles.rs
verifies:
  - REQ-TRS-MCP-054
tags:
  - mcp
  - token-budget
---

Spawns `syscribe mcp` over stdio (GH #621, ADR-SYS-MCP-003 measure 3).

```gherkin
Feature: Tool profiles

  Scenario: the default advertises every tool
    Given a server started with no --tools and no [mcp] tools
    When tools/list is read
    Then at least 86 tools are listed, tool_help, reload, knockout, scaffold, next_item and features among them

  Scenario: core advertises the core group plus tool_help and reload
    Given a server started with --tools core
    When tools/list is read
    Then exactly 28 tools are listed, the 26 core tools plus tool_help and reload
    And the initialize instructions name tool_help and --tools and none of next_item, done_check, link_types, question, questions, link_review_list or log

  Scenario: standard and a mixed spec
    Given a server started with --tools standard
    Then 35 tools are listed, next_item and done_check among them and features not
    Given a server started with --tools=core,variability,trace_export
    Then features, scaffold and trace_export are listed and knockout and next_item are not

  Scenario: read-only removes the write tools from a profile
    Given a server started with --tools core --read-only
    Then create_element and apply_changes are not listed and tool_help, reload and validate are

  Scenario: a call outside the profile is refused
    Given a server started with --tools core
    When next_item is called
    Then the result is a tool error naming next_item, the planning group, --tools and [mcp] tools
    And validate still runs

  Scenario: [mcp] tools applies and the flag wins
    Given .syscribe.toml with [mcp] tools = "standard"
    Then a server started without --tools lists 35 tools
    And a server started with --tools all lists every tool

  Scenario: unknown names
    When the server is started with --tools core,evidnce
    Then it exits with code 1 and stderr names evidnce, suggests evidence and lists the profiles
    Given .syscribe.toml with [mcp] tools = "core,bogus"
    Then mcp --print-instructions succeeds and stderr names [mcp] tools and bogus
    And a server lists every tool

  Scenario: --print-instructions follows the profile
    When mcp --print-instructions --tools core is run
    Then it prints the instructions a --tools core server sends in initialize, without next_item
```
