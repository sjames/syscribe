---
type: TestCase
id: TC-TRS-USAGE-002
name: "An enumeration-typed value that is no literal of the feature's enumeration is E684"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/usage_conformance.rs
verifies:
  - REQ-TRS-USAGE-003
tags:
  - data-types
---

```gherkin
Feature: Enumeration values

  Scenario: another enumeration's literal
    Given a usage of PduDef that redefines crc (Crc16Mode) with Types::Crc8Mode::CRC_8_TABLE
    When validate runs
    Then E684 names both enumerations

  Scenario: a bare unknown name
    Then CRC_16_RUNTIM is E684 listing the literals, CRC_16_RUNTIME first

  Scenario: valid forms and E124
    Then a bare literal, Types::Crc16Mode::lit and Crc16Mode::lit are quiet
    And Types::Crc16Mode::CRC_16_NOPE stays E124 and is not E684

  Scenario: usage elements and lists
    Then an Attribute element redefining crc and a list member are each E684
```
