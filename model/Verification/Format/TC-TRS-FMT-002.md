---
type: TestCase
id: TC-TRS-FMT-002
name: "A bare unit near miss is W057; domain units stay permissive; [units] declares project units"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/validator.rs
tags:
  - format
  - units
verifies:
  - REQ-TRS-FMT-002
---

```gherkin
Feature: Bare units are checked for typos

  Scenario: A near miss of a known unit is W057 with a hint
    Given a features: entry with "unit: kgg"
    When the model is validated
    Then W057 names "kgg" and asks "did you mean 'kg'"

  Scenario: Qualified, bare, compound and domain units raise nothing
    Given features: entries with units "SI::kg", "kg", "W/(m*K)" and "USD"
    When the model is validated
    Then no W057 names any of them

  Scenario: An Attribute's own unit is checked
    Given an Attribute element with "unit: mmm"
    When the model is validated
    Then W057 names "mmm"

  Scenario: A project unit silences its near miss
    Given a features: entry with "unit: kWhr"
    And ".syscribe.toml" declares "kWhr" under [units]
    When the model is validated
    Then no W057 names "kWhr"
```
