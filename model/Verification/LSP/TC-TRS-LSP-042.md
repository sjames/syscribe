---
type: TestCase
id: TC-TRS-LSP-042
name: "The type hierarchy returns a leaf's parent chain, a parent's derived children and a definition's supertype chain, custom links and the selected configuration included"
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
`extends: derivedFrom`, and a child gated off by `CONF-FX-001` to a copy of the shared fixture model,
and a `supertype:` tree of `PartDef`s (`Vehicle` <- `Car`/`Truck`, `Car` <- `SportsCar` and the gated
`SatCar`, `SportsCar` also <- `Racer`) and of `PortDef`s.

```gherkin
Feature: Type hierarchy over derivedFrom and supertype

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

  Scenario: the type hierarchy of a definition follows its supertype chain
    Given SportsCar with supertype [Car, Types::Racer], Car with supertype Types::Vehicle
    When supertypes of SportsCar are asked
    Then they are Car and Racer, as written, the relative Car resolved from SportsCar's package
    And supertypes walked upwards give Vehicle, then nothing
    And subtypes of Vehicle are Car and Truck, and of Car SatCar and SportsCar
    And a PortDef's supertype and the shared fixture's Derived -> Base are followed too
    And prepared on Types::Vehicle in Car's supertype, the item is Vehicle
    And a requirement's supertypes are still its derivedFrom parents

  Scenario: a selected configuration hides inactive subtypes of a definition
    Given syscribe.configuration is CONF-FX-001
    When subtypes of Car are asked
    Then SatCar, gated on Features::Link::Sat, is left out
```
