---
type: TestCase
id: TC-TRS-MCP-056
name: "tool_help lists every tool with its group and returns one tool's help entry and schema"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/mcp_tool_profiles.rs
verifies:
  - REQ-TRS-MCP-053
tags:
  - mcp
  - token-budget
---

Spawns `syscribe mcp` over stdio (GH #621, ADR-SYS-MCP-003 measure 2).

```gherkin
Feature: tool_help

  Scenario: the index lists every tool of the server
    Given a server started with --tools core --read-only
    When tool_help is called with no tool
    Then every tool of the server is listed, also those outside the profile
    And knockout has the group evidence and advertised false with a summary of at most 300 characters
    And validate is advertised and create_element is not, because the server is read-only
    And the profile is core

  Scenario: one tool's help and schema
    Given a server with every tool
    When tool_help is called with tool scaffold
    Then the result names the group variability, carries the help entry describing configuration and parameter and the input schema with kind
    And the schema has no $schema member
    When tool_help is called with tool scafold
    Then it is a tool error naming scaffold as the closest tool

  Scenario: tool_help is read-only and always advertised
    Given a server started with --tools planning --read-only
    When tools/list is read
    Then tool_help is listed with readOnlyHint true
```
