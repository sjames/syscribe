---
type: TestCase
id: TC-TRS-VIS-034
name: "A derived Class diagram draws data types with associations, end multiplicities, attribute, literal and operation compartments"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/class_diagram.rs
verifies:
  - REQ-TRS-VIS-034
tags:
  - visualisation
  - class
  - data-types
---

```gherkin
Feature: A derived Class diagram

  Scenario: specialisation
    Given a part definition specialising another on the diagram
    Then an inheritance edge joins them, and an AttributeDef whose supertype is not drawn shows it as ":> Base"

  Scenario: composition, aggregation and association
    Given a composite part usage, a referential part usage and a ConnectionDef between two classes
    Then the first is a composition, the second an aggregation and the third an association

  Scenario: end multiplicities
    Then a composition reads 1 at the owner end and the usage's multiplicity at the part end, and an association each end's multiplicity

  Scenario: attribute line
    Given an attribute typed by an AttributeDef with a unit and a range
    Then its line reads "name: Type [unit] {range}", with a value and a multiplicity where given

  Scenario: enumeration literals
    Then an EnumerationDef lists its literals, with their values where given

  Scenario: operation compartment
    Then a class with operations has a second compartment "name(p: Type): Return {query}"

  Scenario: subjects
    Then a package subject draws its definitions, a definition subject itself and what it composes, and any other subject is W418

  Scenario: export
    Then PlantUML writes class and enum blocks with cardinalities on the edges, and Mermaid a classDiagram with the same cardinalities
```
