---
id: TC-TRS-HPLE-010
type: TestCase
testLevel: L2
status: active
name: "Verify drives: gives the driven parameter the driver's value with provenance drives <driver>, exactly as the deprecated bindTo: (now W256) does, with E202 and E229 applied to the edge, E256 for a malformed or unresolved entry (naming parameterBindings: for a lower-tier parameter) and E257 for two drivers, a fixed, derived or self-driven parameter and a cycle; a bindTo: and a drives: stating one edge count once."
sourceFile: repo:crates/syscribe/tests/hple_two_level.rs
testFunctions:
  - drives_gives_the_driven_parameter_the_drivers_value_with_drives_provenance
  - drives_and_bind_to_resolve_the_same_value_and_bind_to_is_w256
  - drives_value_outside_the_driven_range_is_e202
  - drives_window_closing_before_the_driver_opens_is_e229
  - drives_entry_naming_an_undeclared_parameter_is_e256
  - drives_entry_naming_a_lower_tier_parameter_is_e256_naming_parameter_bindings
  - drives_conflicts_are_e257
  - drives_and_bind_to_stating_the_same_edge_count_once
verifies:
  - REQ-TRS-HPLE-008
tags:
  - variability
  - feature-model
---

Drives the real binary on one-catalogue models written to a temporary directory
(`ADR-SYS-HPLE-002` decisions 3 and 4). Run with
`cargo test -p syscribe --test hple_two_level drives`.

```gherkin
Feature: drives: and the deprecated bindTo: (TC-TRS-HPLE-010)

  Scenario: drives: propagates the driver's value
    Given Long.packCapacityKwh declares drives: [Features::Battery::Pack.capacityKwh]
    And CONF-ONE binds Long.packCapacityKwh to 100
    When configure --json and show run on CONF-ONE
    Then Pack.capacityKwh is 100 with source drives Features::Vehicle::Long.packCapacityKwh
    And validate reports no error and no W256

  Scenario: bindTo: gives the same value and is W256
    Given the same model written with bindTo: on Pack.capacityKwh
    Then Pack.capacityKwh is 100 with source bindTo and the same driver
    And one W256 gives the drives: entry to write and the parameter to carry it

  Scenario: E202 applies to a driven value
    Given CONF-ONE binds the driver to 200, outside the driven range 40..120
    When feature-check runs
    Then one E202 is reported

  Scenario: E229 applies to a drives: edge
    Given the driven parameter's window closes at compile and the driver's opens at runtime
    When the model is validated
    Then one E229 is reported

  Scenario: A malformed or unresolved drives: entry is E256
    Given a drives: entry naming an undeclared parameter, a non-string value, or a feature without a parameter
    Then each is one E256

  Scenario: A drives: entry naming a lower-tier parameter is E256 naming parameterBindings:
    Given a vehicle parameter whose drives: names a parameter of the consolidated battery line
    Then one E256 names parameterBindings:

  Scenario: Conflicting drives: edges are E257
    Given a parameter with two drivers, a driven parameter with value:, one with derivedFrom:, a parameter that drives itself, and two parameters that drive each other
    Then each is one E257, and the cycle message names both parameters

  Scenario: bindTo: and drives: stating one edge count once
    Given Pack.capacityKwh has bindTo: Long.packCapacityKwh and Long.packCapacityKwh drives it
    Then one W256 and no E257 is reported, and the driven value is 100
```
