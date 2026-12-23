---
type: TestCase
id: TC-TRS-CFGVAL-017
name: "An inherited binding follows the effective selection; an own binding of a deselected feature stays E203"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_overrides.rs
testFunctions:
  - an_inherited_binding_follows_the_effective_selection
  - an_own_binding_of_a_deselected_feature_stays_e203
  - contradicting_an_implied_entry_stays_e244_or_e216
verifies:
  - REQ-TRS-CFGVAL-016
tags:
  - variability
  - configuration
  - validation
---

Run with `cargo test -p syscribe --test config_overrides`. Fixture:
`crates/syscribe/tests/fixtures/config_overrides/model` (GH #626).

```gherkin
Feature: Bindings follow the effective selection (TC-TRS-CFGVAL-017)

  Background:
    Given CONF-OV-BASE selects Nav::Map and binds Nav::Gps.rate, Gps being mandatory under Nav

  Scenario: an orphaned inherited binding
    Given CONF-OV-ORPHAN sets Nav::Map to false and declares it
    When validate runs
    Then CONF-OV-ORPHAN has no finding
    And neither configure --json nor show lists Features::Nav::Gps.rate

  Scenario: an own binding
    Given CONF-OV-ORPHANOWN sets Nav::Map to false and binds Nav::Gps.rate itself, to the base's value
    When validate runs
    Then CONF-OV-ORPHANOWN has one E203

  Scenario: an implied entry is not overridable
    Given CONF-OV-NAVOFF sets Nav to false and CONF-OV-GPSOFF sets Nav::Gps to false
    When validate runs
    Then CONF-OV-NAVOFF has one E244 and CONF-OV-GPSOFF one E216, and neither a W234
```
