---
type: TestCase
id: TC-TRS-OPS-004
name: "An operation signature counts as a use of the types it names"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/operations_w007.rs
verifies:
  - REQ-TRS-OPS-004
tags:
  - operations
---

```gherkin
Feature: An operation signature counts as a use of the types it names

  Scenario: a parameter type
    Then a definition named only by an operation parameter's typedBy or type is not W007

  Scenario: a return type
    Then a definition named only by an operation's returnType is not W007

  Scenario: an error type
    Then a definition named only by an operation's errors, as one reference or a list, is not W007

  Scenario: every owner
    Then a PortDef, ConnectionDef or PartDef declaring the operation counts the same way

  Scenario: an unused definition
    Then a definition no operation and no other element names is still W007
```
