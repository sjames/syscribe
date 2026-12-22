---
type: TestCase
id: TC-TRS-MCP-055
name: "tools/list schemas are compacted: no $schema, null type member, width-only format or boolean schema"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/src/mcp/toolset.rs
verifies:
  - REQ-TRS-MCP-052
tags:
  - mcp
  - token-budget
---

Unit tests in `crates/syscribe/src/mcp/toolset.rs` (`mcp::toolset::tests`), built in process through
the same `listed_tools` path `tools/list` uses (GH #621, ADR-SYS-MCP-003 measure 1).

```gherkin
Feature: Lossless schema compaction

  Scenario: the compaction pass drops what carries no information
    Given a schema with $schema, a ["integer","null"] type, a uint32 format, a null default, a boolean property schema, an anyOf with a null branch and boolean schemas in $defs
    When it is compacted
    Then $schema, the null type member, the width-only format and the null default are gone
    And minimum, maximum, a boolean default, an enum and a date-time format are kept
    And a true schema becomes {} and a false schema becomes {"not": {}}, in $defs too
    And the anyOf with one non-null branch becomes that branch

  Scenario: no advertised schema breaks the rule
    Given every tool of the server under the all profile
    When the tool list is built as tools/list builds it
    Then no schema at any depth, $defs included, has $schema, a null type member, a width-only format or a boolean schema
```
