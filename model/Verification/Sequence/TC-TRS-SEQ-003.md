---
type: TestCase
id: TC-TRS-SEQ-003
name: "Operation calls draw async arrows, returns for out parameters, providers and self-calls"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/vis_derive_sequence.rs
verifies:
  - REQ-TRS-SEQ-003
tags:
  - diagram
  - sequence
---

```gherkin
Feature: Operation calls draw async arrows, returns for out parameters, providers and self-calls

  Scenario: a part subject calls the providing part
    Given a part that performs an action calling an interface operation that exactly one other part provides
    Then the call goes to that part, not to the interface, and its return comes back to the subject

  Scenario: asynchronous call
    Then a call of an isAsync operation is an asyncMessage edge with no return

  Scenario: out parameters
    Then a synchronous operation with an out parameter and no return type has a return labelled with it

  Scenario: self-call
    Then a call of an operation the subject part provides (directly or through its definition) loops on its own lifeline

  Scenario: ambiguous provider
    Then with two providing parts the interface stays the lifeline

  Scenario: writers
    Then PlantUML draws ->> and -->, Mermaid -) and -->>, and the static SVG an open arrowhead

  Scenario: call fields
    Then operation: on a SendAction or PerformAction and to: on a call raise no W938

  Scenario: a signal is asynchronous
    Given a SendAction with a payload and no operation
    Then it is an asyncMessage edge, written ->> in PlantUML and -) in Mermaid
    And a SendAction with neither payload nor operation, a synchronous call and an accept stay message edges
```
