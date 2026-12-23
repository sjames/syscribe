---
type: TestCase
id: TC-TRS-USERTYPE-007
name: "Declared types are authored and read through template, set, list, show, find, MCP, the web UI and export-html"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/user_types.rs
tags:
  - user-types
verifies:
  - REQ-TRS-USERTYPE-007
---

Verifies the surfaces: `template <Type>`, `set <id> custom.<field>=` (checked before writing),
`list <Type>`, `list --where custom.<field>><value>` compared by value, `show` and `show --json`
(`declaredFields`), value references `{{HAB-001.target}}`, `export-html`, MCP create/update through
the guarded write (`crates/syscribe/tests/mcp_user_types.rs`) and the web detail panel and tree
(`crates/syscribe-server/tests/user_types_detail.rs`).

```gherkin
Feature: Authoring and reading

  Scenario: set checks a field before writing
    Given HAB-001 with cadence daily
    When set HAB-001 custom.cadence=hourly is run
    Then the command exits 1 naming E770 and the file is unchanged
```
