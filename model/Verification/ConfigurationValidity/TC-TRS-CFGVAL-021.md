---
type: TestCase
id: TC-TRS-CFGVAL-021
name: "The configurator and the HTML export mark inherited and overriding Configuration entries"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-server/tests/feature_model_page.rs
testFunctions:
  - stored_configurations_carry_inherited_and_overridden_entries
verifies:
  - REQ-TRS-CFGVAL-017
tags:
  - variability
  - configuration
  - browser
---

Run with `cargo test -p syscribe-server --test feature_model_page`. The configurator's rendering of
the list is checked by the scenario "a loaded configuration lists what it inherits and what it
overrides" of `crates/syscribe-server/frontend/test/feature-core.test.mjs` (`npm test`); the HTML
export is `TC-TRS-CFGVAL-018` (GH #626).

```gherkin
Feature: Overrides in the browser and the HTML export (TC-TRS-CFGVAL-021)

  Scenario: the configurator's data
    Given CONF-FAST-002 derives from CONF-FAST-001, restates Roof and rebinds Roof.tint from 3 to 5
    When GET /api/feature-model/configurations runs
    Then CONF-FAST-002 has derivedFrom CONF-FAST-001
    And Electric has source inherited from CONF-FAST-001, Roof own
    And Roof.tint has source override from CONF-FAST-001, was 3

  Scenario: the configurator's panel
    Given a loaded Configuration with an inherited and an overriding entry
    Then the panel lists "Log = false (overrides CONF-A: true)" and "Map = true (inherited from CONF-A)"
```
