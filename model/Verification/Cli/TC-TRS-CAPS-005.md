---
type: TestCase
id: TC-TRS-CAPS-005
name: "A front end reads a capability from capabilities, and a model that requires it loads in the CLI, MCP and LSP while one that requires an unknown capability is refused"
status: active
testLevel: L3
sourceFile: repo:crates/syscribe/tests/capabilities_registry.rs
verifies:
  - REQ-TRS-CAPS-001
testFunctions:
  - a_front_end_checks_a_capability_and_a_model_requires_it_end_to_end
tags:
  - cli
  - contract
---

```gherkin
Feature: Capabilities end to end (TC-TRS-CAPS-005)

  Scenario: Discover, require, load
    Given syscribe capabilities --json lists planningPriority under modelFormat
    And a model with a PlanningItem priority and requires = ["planningPriority"]
    When validate, the MCP server and the language server load it
    Then validate exits 0 without W329, MCP and LSP initialize, and capabilities -m reports modelRequires

  Scenario: An unknown capability is refused everywhere
    Given the model requires "planningPriorty"
    When validate, mcp and lsp start on it
    Then each exits 1 naming the capability and suggesting planningPriority
```
