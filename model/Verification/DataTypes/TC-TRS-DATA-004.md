---
type: TestCase
id: TC-TRS-DATA-004
name: "A literal payload value is checked against its field type's range"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/payload_ranges.rs
verifies:
  - REQ-TRS-DATA-004
tags:
  - data-types
---

```gherkin
Feature: A literal payload value is checked against its field type's range

  Scenario: in range
    Then a send payload value within the range raises nothing

  Scenario: below and above
    Then a value below the range and one above it are each E935 naming the range and its type

  Scenario: units
    Then a value with a unit is converted to the type's unit and the message gives the converted value

  Scenario: inherited range
    Then a range declared on the supertype of the field's AttributeDef applies

  Scenario: not literals
    Then an expression and a placeholder are not checked

  Scenario: scenario payload
    Then a composite scenario's `receives … via … with` value outside the range is E935 with the line
```
