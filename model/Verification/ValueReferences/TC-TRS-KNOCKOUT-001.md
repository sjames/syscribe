---
type: TestCase
id: TC-TRS-KNOCKOUT-001
name: "Subjects and the probe ladder are deterministic and computed in decimal"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/knockout.rs
verifies:
  - REQ-TRS-KNOCKOUT-002
tags:
  - verification
  - value-references
---

```gherkin
Feature: Subjects and the probe ladder are deterministic and computed in decimal

  Scenario: ladder
    Given a numeric value 1.2, an integer 600, a zero, a boolean, an enumeration and a value with a range
    Then the near, far and knockout probes are exactly the documented ladder, in decimal, with rounding, bounds, sign and duplicates as specified

  Scenario: kinds
    Given a string, an expression, an attribute with no value and a derived parameter
    Then each is not-screened with its reason, and a derived parameter is not a subject

  Scenario: population
    Given a whole-model screen
    Then every non-draft holder's value is reported and only cited values and feature parameters are counted

  Scenario: in memory
    Given a screen of a model directory
    Then no file under the model root changes
```
