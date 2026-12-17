---
type: TestCase
id: TC-TRS-VIS-033
name: "A derived Component diagram draws provided interfaces as lollipops and required ones as sockets"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/component_diagram.rs
verifies:
  - REQ-TRS-VIS-033
tags:
  - visualisation
  - component
---

```gherkin
Feature: A derived Component diagram

  Scenario: provided and required
    Given a provider of an interface and consumers conjugated by isConjugated, by a ~ type and by a conjugate PortDef
    Then the provider's port is a lollipop and each consumer's port a socket of the same interface

  Scenario: direction does not decide
    Then an unconjugated interface port with direction in is a lollipop, and a conjugated one with direction in a socket

  Scenario: ports without an interface type
    Then they are drawn as plain ports

  Scenario: connection label
    Then the connection joining a lollipop to a socket is labelled with the interface name

  Scenario: unmatched socket
    Then a socket that nothing provides and nothing reaches is W422 on the diagram

  Scenario: subjects
    Then a part subject draws its parts inside a boundary, a package subject draws its PartDefs grouped by package, and any other subject is W418

  Scenario: the IBD is unchanged
    Then the IBD of the same subject has no provided or required ports

  Scenario: export
    Then PlantUML draws a lollipop as () and a socket as -( labelled with the interface, and Mermaid draws a flowchart
```
