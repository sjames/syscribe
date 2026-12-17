---
type: TestCase
id: TC-TRS-FMT-003
name: "E127 names the lookup element, its members, and where a package-level connection belongs"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/src/structural_refs.rs
tags:
  - format
  - connections
verifies:
  - REQ-TRS-FMT-003
---

```gherkin
Feature: E127 says where an endpoint was looked up

  Scenario: A wrong first segment lists the members of the lookup element
    Given a part definition Sys with part usages controller and radar
    And a connection from "ctrl.rangeIn" to "radar.rangeIn" in Sys
    When the model is validated
    Then E127 names "P::Sys" as the element looked up in
    And lists its members "controller, radar"

  Scenario: A Connection directly under a package is told where it belongs
    Given a Connection element RangeConnection directly in package P
    And its endpoint "controller::rangeIn"
    When the model is validated
    Then E127 says the connection looks its endpoints up in itself
    And suggests the connections: of the part that owns both ends
```
