---
type: TestCase
id: TC-TRS-BT-050
name: "show, feature and the generator request report a realisation's stage and what it consumes"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/realisation_stage.rs
verifies:
  - REQ-TRS-BT-049
tags:
  - variability
  - binding-time
---

```gherkin
Feature: The readers of a realisation

  Scenario: show
    Given a PartDef with realisedAt: compile reading {{Features::Propulsion.motorKV}}
    Then show lists motorKV with its window compile..load
    And show --config CONF-UAV-DEPLOY-001 marks it late

  Scenario: feature
    Then feature Features::Propulsion lists the PartDef with its stage in brackets

  Scenario: generator request
    Then generate --print-request --config CONF-UAV-DEPLOY-001 carries latestAccepted: compile on motorKV
    And the request of examples/generators/aconfig has the contractHash it had before
```
