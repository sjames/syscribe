---
type: TestCase
id: TC-TRS-BT-048
name: "E765 when a consumer's stage is earlier than an item's window, W758 when the window reaches past it"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/realisation_stage.rs
verifies:
  - REQ-TRS-BT-047
tags:
  - variability
  - binding-time
---

```gherkin
Feature: The declaration check of a realisation

  Scenario: build variable on a load-time parameter
    Given examples/single-file-feature-model with Wdt.timeoutMs at bindingTime: load and buildVar: WDT_TIMEOUT_MS
    Then validate reports E765 on Features/_index.md naming buildVar
    And the example as shipped (bindingTime: compile) has no E765

  Scenario: gates
    Given a PartDef with realisedAt: compile and appliesWhen: Features::Telemetry (load..runtime)
    Then validate reports E765 on the PartDef
    When the gate is Features::Telemetry or Features::Propulsion
    Then there is no E765

  Scenario: a window reaching past the stage
    Given a PartDef with realisedAt: compile reading {{Features::Propulsion.motorKV}} (compile..load)
    Then validate reports W758
    And a draft PartDef reports none
```
