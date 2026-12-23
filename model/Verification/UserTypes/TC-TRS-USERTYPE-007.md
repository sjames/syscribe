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
the guarded write and its refusal of a new `E004`/`E770`/`E771` on a declared type
(`crates/syscribe/tests/mcp_user_types.rs`) and the web detail panel and tree
(`crates/syscribe-server/tests/user_types_detail.rs`).

```gherkin
Feature: Authoring and reading

  Scenario: set checks a field before writing
    Given HAB-001 with cadence daily
    When set HAB-001 custom.cadence=hourly is run
    Then the command exits 1 naming E770 and the file is unchanged

  Scenario: The guarded write refuses a new E004 or E770 on a declared type
    Given the life model
    When MCP create_element creates a Possession without a name
    Then the write is refused with E004 and no file is written
    When MCP update_element sets custom_fields.cadence to hourly on HAB-001
    Then the write is refused with E770 and HAB-001 is unchanged

  Scenario: A built-in element's E004 and a pre-existing E770 do not refuse a write
    Given the life model and HAB-002 with cadence hourly on disk
    When MCP create_element creates a Requirement without a name
    Then the write commits and reports E004 with gating false
    When MCP update_element sets status paused on HAB-001
    Then the write commits
```
