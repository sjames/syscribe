---
type: TestCase
id: TC-TRS-FMT-001
name: "A valued feature with no type is typed by its value"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/feature_keys.rs
tags:
  - format
verifies:
  - REQ-TRS-FMT-001
---

```gherkin
Feature: Inferred value types

  Scenario: A number with a unit is Real
    Given a features: entry "cycleTime" with "value: 90" and "unit: s" and no type
    Then its inferred type is ScalarValues::Real

  Scenario: A bare literal is typed by the literal
    Given untyped entries with values 3, 2.5 and true
    Then their inferred types are ScalarValues::Integer, ScalarValues::Real and ScalarValues::Boolean

  Scenario: A string value and a stated type are not inferred
    Given an entry with value "a * 2", one with typedBy ISQ::MassValue, and one of type Port
    Then none of them has an inferred type
```
