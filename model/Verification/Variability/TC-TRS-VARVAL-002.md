---
type: TestCase
id: TC-TRS-VARVAL-002
name: "Two applicable entries with the same name are reported: E252, W252 and W253"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_clashes.rs
verifies:
  - REQ-TRS-VARVAL-003
tags:
  - variability
---

```gherkin
Feature: Alternative groups

  Scenario: ungated duplicate
    Given a part with two ungated entries named comms
    When validate runs
    Then it exits 0 with one W252 naming comms and no E252

  Scenario: two gated entries active in a Configuration
    Given entries x gated by Extra and by US
    When validate runs
    Then one E252 names CONF-USX, x and both conditions
    And validate --config CONF-USX reports it and validate --config CONF-US does not

  Scenario: a gated entry beside an ungated one
    Then E252 names the Configuration in which the gated one is active, and no W252 is raised

  Scenario: not a group
    Given a subtype redefining an inherited entry and the same name in two nested lists
    Then neither E252 nor W252 is raised

  Scenario: deep analysis
    When feature-check --deep runs
    Then W253 reports a product with two active x and a product with none, the exclusive EU/US alternatives raise nothing, and validate never raises W253

  Scenario: explain
    Then explain answers for E252, W252, W253 and E254
```
