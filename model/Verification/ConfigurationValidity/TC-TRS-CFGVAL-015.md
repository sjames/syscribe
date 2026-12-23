---
type: TestCase
id: TC-TRS-CFGVAL-015
name: "An overrides list declares overrides; a stale entry is W235 and a malformed one E245"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_overrides.rs
testFunctions:
  - a_stale_overrides_entry_is_w235
  - a_malformed_overrides_is_e245
  - overrides_is_not_inherited
  - set_overrides_add_declares_an_override
verifies:
  - REQ-TRS-CFGVAL-014
tags:
  - variability
  - configuration
  - validation
---

Run with `cargo test -p syscribe --test config_overrides`. Fixture:
`crates/syscribe/tests/fixtures/config_overrides/model` (GH #626).

```gherkin
Feature: The overrides list (TC-TRS-CFGVAL-015)

  Scenario: stale entries
    Given CONF-OV-STALE lists Log, which it does not set, timeoutMs, which it binds to the base's 100, and Nav, which no ancestor names
    And CONF-OV-ROOT has no derivedFrom and lists Log
    When validate runs
    Then CONF-OV-STALE has three W235 and CONF-OV-ROOT one W235 naming derivedFrom

  Scenario: malformed lists
    Given CONF-OV-BAD writes overrides as a string and sets Log to false
    And CONF-OV-BADENTRY lists Features::Nope and Features::Log.nope
    When validate runs
    Then CONF-OV-BAD has one E245 and one W234
    And CONF-OV-BADENTRY has two E245 naming both entries

  Scenario: not inherited
    Given CONF-OV-HEIR derives from CONF-OV-MID, which lists timeoutMs
    When validate runs
    Then CONF-OV-HEIR has no finding

  Scenario: declaring with set
    Given a copy of the fixture
    When set CONF-OV-PARAM overrides.add Features::Wdt.timeoutMs runs
    Then it exits 0, the file lists the key under overrides and CONF-OV-PARAM has no finding
```
