---
type: TestCase
id: TC-TRS-CFGVAL-020
name: "The generator contract reports an override as source override with the ancestor and its value"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_overrides.rs
testFunctions:
  - the_generator_contract_reports_an_override_with_the_ancestor_and_its_value
  - the_generator_request_schema_lists_the_override_source
verifies:
  - REQ-TRS-CFGVAL-017
tags:
  - variability
  - configuration
  - generator
---

Run with `cargo test -p syscribe --test config_overrides`; the unit test
`resolved_variability::tests::an_override_is_its_own_source_kind_in_the_resolved_contract`
(`crates/syscribe-model/src/resolved_variability.rs`) checks the decision itself (GH #626).

```gherkin
Feature: Overrides in the generator contract (TC-TRS-CFGVAL-020)

  Scenario: a parameter override
    When generate probe --print-request --config CONF-OV-PARAM runs
    Then Features::Wdt.timeoutMs has source override, decidedBy CONF-OV-PARAM and overrides {from: CONF-OV-BASE, was: 100}
    And the restated Features::Wdt has source own and no overrides
    And the inherited Features::Log.level has source inherited and no overrides

  Scenario: a feature override
    When generate probe --print-request --config CONF-OV-FEAT runs
    Then Features::Log has source override, decidedBy CONF-OV-FEAT and overrides {from: CONF-OV-BASE, was: true}

  Scenario: the published schema
    When schema generator-request runs
    Then the source enum lists override and the entries have an overrides property
```
