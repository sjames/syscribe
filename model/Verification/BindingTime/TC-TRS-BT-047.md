---
type: TestCase
id: TC-TRS-BT-047
name: "A realisation consumes the features of its gates, the parameters of its placeholders and of consumedBy:, and build variables take the build stage"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/realisation_stage.rs
verifies:
  - REQ-TRS-BT-046
tags:
  - variability
  - binding-time
---

```gherkin
Feature: The consumption edges of a realisation

  Scenario: gate and placeholder
    Given a PartDef with appliesWhen: Features::Telemetry and a body placeholder {{Features::Propulsion.maxCurrentA}}
    Then show --json lists Telemetry as a consumed feature and maxCurrentA as a consumed parameter

  Scenario: consumedBy names a path the element implements
    Given rateHz with consumedBy: src/telemetry.c and a PartDef whose implementedBy: names src/
    Then the PartDef consumes rateHz

  Scenario: placeholder followed through drives
    Given a parameter driven by another
    Then a placeholder reading the driven parameter consumes the driver

  Scenario: build stage
    Given [variability] build_stage = "flash" with flash declared and a buildVar: on motorKV
    Then the FeatureDef's realisation is derived at flash
    When build_stage names no stage
    Then validate reports W757 and the realisation is at compile
```
