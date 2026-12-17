---
type: TestCase
id: TC-TRS-SEQ-004
name: "Sequence fragments: opt, alt with else operands, break, par and decision alternatives"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/vis_derive_sequence.rs
verifies:
  - REQ-TRS-SEQ-004
tags:
  - diagram
  - sequence
---

```gherkin
Feature: Sequence fragments

  Scenario: opt and alt
    Then an if without else is opt, and an if with else is alt with an [else] operand whose divider lies between the branches

  Scenario: break and nesting
    Then an if whose then branch ends in a terminate is break, and an if inside a loop is nested in it

  Scenario: par
    Then a fork with two branches is a par fragment with one operand per branch, steps outside it stay outside

  Scenario: decision
    Then a decision with guarded successions is alt labelled by the guards

  Scenario: text writers
    Then PlantUML and Mermaid emit the fragments, dividers and ends in row order

  Scenario: static SVG
    Then the SVG draws the operand divider and the fragment keywords

  Scenario: unchanged output
    Then a subject with sends, an accept, a loop and a synchronous call has the IR recorded before this change
```
