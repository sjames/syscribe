---
type: TestCase
id: TC-TRS-PLUGIN-003
name: "generate --check finds hand edits and model changes, and validate reports them when asked"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/generators.rs
verifies:
  - REQ-TRS-PLUGIN-003
tags:
  - plugins
  - generators
---

```gherkin
Feature: generator drift check

  Scenario: clean right after generation
    Given generate was just run
    When generate --check is run
    Then it exits 0 and writes nothing

  Scenario: a model change makes the output stale
    Given generate was run
    When an operation of the source InterfaceDef is changed
    Then generate --check exits 2 naming the element

  Scenario: a hand edit is found
    Given generate was run
    When a generated file is edited by hand
    Then generate --check exits 2 naming the file

  Scenario: validate reports drift only when the entry opts in
    Given validate = true on the generator entry
    When a source changes or a generated file is edited
    Then validate reports W554
    And without validate = true it reports nothing
```
