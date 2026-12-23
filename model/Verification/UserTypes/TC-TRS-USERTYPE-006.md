---
type: TestCase
id: TC-TRS-USERTYPE-006
name: "E005 lists the declared types and types, help, search, tasks and agent instructions describe them"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-006
---

Verifies discovery: `E005` lists the declared types; `types [--json]`, `help <Type>`, `help --search`,
`help tasks`, `--agent-instructions -m <root>` (a "Project element types" section) and the MCP
`element_types`/`describe_type` tools describe them (MCP part in
`crates/syscribe/tests/mcp_user_types.rs`).

```gherkin
Feature: Discovery

  Scenario: A mistyped type
    Given a model declaring Habit, Person and Possession
    When an element has type Habbit
    Then E005 lists Habit, Person and Possession
```
