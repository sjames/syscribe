---
type: TestCase
id: TC-TRS-OVERLAY-016
name: "MCP and LSP writes refuse base files and redirect local fields to the overlay"
status: active
testLevel: L3
sourceFile: repo:crates/syscribe/tests/overlay_mcp_lsp.rs
tags:
  - overlay
  - import
verifies:
  - REQ-TRS-OVERLAY-008
---

```gherkin
Feature: Read-only base files on MCP and LSP

  Scenario: MCP update_element writes the overlay
    When MCP update_element sets appliesWhen on REQ-IMP-001 with commit
    Then the overlay is created and the base is byte-identical

  Scenario: MCP delete, move and create into an imported package are refused
    When MCP delete_element and move_element target REQ-IMP-001 and create_element targets package Imported
    Then each returns a refusal and no file changes

  Scenario: LSP code actions never edit a base file
    Given the LSP has a base file open with a finding that has a quick fix
    When code actions are requested on the base file
    Then no action contains an edit to the base file

  Scenario: LSP publishes diagnostics on overlay files
    Given an overlay file that raises E572
    When the LSP opens it
    Then E572 is published as a diagnostic on that file
```
