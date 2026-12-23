---
type: TestCase
id: TC-TRS-CFGVAL-018
name: "Provenance reports an override with the ancestor and the value it replaced"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_overrides.rs
testFunctions:
  - provenance_marks_an_override_with_the_ancestor_and_its_value
  - an_own_entry_that_overrides_nothing_stays_own
  - export_html_marks_an_override_and_an_inherited_entry
verifies:
  - REQ-TRS-CFGVAL-017
tags:
  - variability
  - configuration
---

Run with `cargo test -p syscribe --test config_overrides`. Fixture:
`crates/syscribe/tests/fixtures/config_overrides/model` (GH #626).

```gherkin
Feature: Override provenance (TC-TRS-CFGVAL-018)

  Scenario: an override
    When configure CONF-OV-PARAM --json runs
    Then Features::Wdt.timeoutMs has source kind override, from CONF-OV-BASE, was 100
    And configure CONF-OV-FEAT --json reports Features::Log as override from CONF-OV-BASE, was true
    And show CONF-OV-FEAT prints (overrides CONF-OV-BASE: true)
    And show CONF-OV-FEAT --json reports the same source

  Scenario: an own entry
    When configure CONF-OV-NEW --json runs
    Then Features::Nav has source kind own
    And the restated timeoutMs of CONF-OV-SAME has source kind own

  Scenario: the HTML export
    When export-html runs on the fixture
    Then the page of CONF-OV-FEAT shows "overrides CONF-OV-BASE: true" and "inherited from CONF-OV-BASE"
    And the page of CONF-OV-PARAM shows "overrides CONF-OV-BASE: 100"
    And the page of CONF-OV-NEW shows no override
```
