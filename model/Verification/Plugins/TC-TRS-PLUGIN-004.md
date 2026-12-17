---
type: TestCase
id: TC-TRS-PLUGIN-004
name: "the reference AIDL stub generator writes stubs that import back to the same interfaces"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generators.rs
verifies:
  - REQ-TRS-PLUGIN-004
tags:
  - plugins
  - generators
  - interfaces
---

Skipped when `python3` is not on PATH.

```gherkin
Feature: the reference AIDL stub generator

  Scenario: the worked example generates
    Given examples/generators/aidl-stub/model
    When generate aidl-stub is run
    Then one .aidl file per InterfaceDef, ItemDef and EnumerationDef is written, each starting with the GENERATED header

  Scenario: the stale check fails on an operation change
    Given the stubs were generated
    When an operation's parameter is renamed in the model
    Then generate --check exits 2 naming the InterfaceDef

  Scenario: round trip through the AIDL import plugin
    Given the generated stubs under a foreignFormat: aidl package
    When the AIDL import plugin reads them
    Then each interface has the same operations, parameters, directions and types as the model
```
