---
type: TestCase
id: TC-TRS-CFGVAL-014
name: "An undeclared override of an inherited decision is W234, a restatement or a new key is not"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_overrides.rs
testFunctions:
  - an_undeclared_feature_override_is_w234
  - an_undeclared_parameter_override_is_w234
  - a_declared_override_is_silent
  - restating_an_inherited_value_is_silent
  - setting_a_feature_the_base_only_implied_is_not_an_override
  - a_grandchild_reports_its_nearest_author
  - w234_is_gated_by_deny
verifies:
  - REQ-TRS-CFGVAL-013
tags:
  - variability
  - configuration
  - validation
---

Run with `cargo test -p syscribe --test config_overrides`. Fixture:
`crates/syscribe/tests/fixtures/config_overrides/model` (GH #626).

```gherkin
Feature: Undeclared overrides (TC-TRS-CFGVAL-014)

  Background:
    Given CONF-OV-BASE selects Nav::Map, Log and Wdt and binds Wdt.timeoutMs to 100

  Scenario: a feature override
    Given CONF-OV-FEAT derives from CONF-OV-BASE and sets Log to false with no overrides list
    When validate runs
    Then CONF-OV-FEAT has one W234 naming Features::Log, CONF-OV-BASE, true and overrides:

  Scenario: a parameter override
    Given CONF-OV-PARAM binds Wdt.timeoutMs to 250
    When validate runs
    Then CONF-OV-PARAM has one W234 naming the key, CONF-OV-BASE, 100 and 250

  Scenario: a declared override
    Given CONF-OV-DECL overrides Log and Wdt.timeoutMs and lists both in overrides
    When validate runs
    Then CONF-OV-DECL has no finding

  Scenario: a restatement
    Given CONF-OV-SAME writes FEAT-OV-LOG true and binds timeoutMs to 100.0
    When validate runs
    Then CONF-OV-SAME has no finding

  Scenario: a feature the base only implied
    Given CONF-OV-NEW sets Nav, which the base implies through Nav::Map but does not name
    When validate runs
    Then CONF-OV-NEW has no finding

  Scenario: the nearest author
    Given CONF-OV-MID declares its override of timeoutMs to 250
    And CONF-OV-GRAND derives from CONF-OV-MID and binds timeoutMs to 500
    When validate runs
    Then CONF-OV-GRAND has one W234 naming CONF-OV-MID and 250, not CONF-OV-BASE

  Scenario: the gate
    Given a model with CONF-OV-BASE and CONF-OV-PARAM only
    When validate runs with --deny W234
    Then it exits 2, and 0 without the flag
```
