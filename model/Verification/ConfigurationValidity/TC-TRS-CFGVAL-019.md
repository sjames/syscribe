---
type: TestCase
id: TC-TRS-CFGVAL-019
name: "bind --override writes an overriding value and declares it in one write"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_overrides.rs
testFunctions:
  - bind_override_writes_the_value_and_declares_it
  - bind_without_override_lists_the_new_w234_and_names_the_flag
  - bind_override_of_a_value_that_overrides_nothing_is_refused
  - bind_override_keeps_an_existing_declaration_single
  - bind_override_cannot_reopen_a_staged_decision
verifies:
  - REQ-TRS-CFGVAL-014
tags:
  - variability
  - configuration
---

Run with `cargo test -p syscribe --test config_overrides`. Fixture: a private copy of
`crates/syscribe/tests/fixtures/config_overrides/model` per test (GH #626).

```gherkin
Feature: bind --override (TC-TRS-CFGVAL-019)

  Scenario: a declared override
    When bind CONF-OV-SAME Features::Wdt.timeoutMs 300 --override runs
    Then it exits 0 and the file binds 300 and lists Features::Wdt.timeoutMs in overrides:
    And validate reports nothing for CONF-OV-SAME
    And bind CONF-OV-NEW FEAT-OV-LOG false --override --json reports override from CONF-OV-BASE, was true, declared
    And no new warning

  Scenario: an undeclared override
    When bind CONF-OV-SAME Features::Wdt.timeoutMs 300 runs
    Then it exits 0, lists a new warning W234 and names --override
    And the file has no overrides:

  Scenario: nothing to override
    When bind CONF-OV-NEW Features::Wdt.timeoutMs 100 --override runs, or bind CONF-OV-NEW Features::Nav true --override
    Then it exits 1, says the value overrides nothing and leaves the file unchanged

  Scenario: an existing declaration
    When bind CONF-OV-DECL Features::Wdt.timeoutMs 300 --override runs
    Then overrides: keeps its one entry for the key

  Scenario: a staged ancestor's decision
    When bind CONF-OVS-SAME Features::Motor.kv 1100 --override --json runs on the staged fixture
    Then it exits 1, reports override from CONF-OVS-BASE with closed true and a new E754
    And the file is unchanged
```
