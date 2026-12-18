---
type: TestCase
id: TC-TRS-LSP-047
name: "Workspace symbols carry the package as containerName, a kind per type and the id in an id-identified element's name"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_trace_navigation.rs
verifies:
  - REQ-TRS-LSP-047
tags:
  - lsp
  - editor
---

```gherkin
Feature: Workspace symbols

  Scenario: workspace symbols carry the package and a kind per type
    When workspace/symbol is asked for REQ-TR-003, TraceUnit, TC-TR-001, Sat and Machine
    Then REQ-TR-003 is named "REQ-TR-003 Leaf derived from REQ-TR-002", of kind Interface, in Requirements
    And TraceUnit keeps its name, of kind Class, in Parts
    And TC-TR-001 is a Method, the feature Sat a Boolean in Features::Link, and the StateDef Machine an Enum

  Scenario: initialize advertises the navigation capabilities
    When the client initializes
    Then typeHierarchyProvider, callHierarchyProvider, documentSymbolProvider and foldingRangeProvider are true
    And documentLinkProvider is advertised
```
