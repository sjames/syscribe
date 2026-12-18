---
type: TestCase
id: TC-TRS-LSP-042
name: "The type hierarchy returns a leaf's parent chain and a parent's derived children, custom links and the selected configuration included"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_trace_navigation.rs
verifies:
  - REQ-TRS-LSP-042
tags:
  - lsp
  - traceability
---

The fixture adds a three-level `derivedFrom:` chain, a child linked through a link type that
`extends: derivedFrom`, and a child gated off by `CONF-FX-001` to a copy of the shared fixture model.

```gherkin
Feature: Type hierarchy over derivedFrom

  Scenario: the type hierarchy of a leaf requirement returns its parent chain
    Given the leaf REQ-TR-003 derived from REQ-TR-002, derived from REQ-TR-001
    When prepareTypeHierarchy is asked at the top of REQ-TR-003's file
    Then the item is REQ-TR-003 with kind Interface and data.qname Requirements::REQ-TR-003
    And supertypes walked upwards give REQ-TR-002, then REQ-TR-001, then nothing

  Scenario: subtypes are the derived children including a custom link extending derivedFrom
    When subtypes of REQ-TR-001 are asked
    Then they are REQ-TR-002, REQ-TR-004 and REQ-TR-005, sorted by id
    And REQ-TR-004's detail says via refinesFrom
    And a link type that extends nothing adds no subtype

  Scenario: prepare on a reference names the referenced element
    When prepareTypeHierarchy is asked on REQ-TR-002 in REQ-TR-003's derivedFrom
    Then the item is REQ-TR-002
    And a file outside the model gives null

  Scenario: a selected configuration hides inactive elements from the type hierarchy
    Given syscribe.configuration is CONF-FX-001
    When subtypes of REQ-TR-001 are asked
    Then REQ-TR-005, gated on Features::Link::Sat, is left out
```
