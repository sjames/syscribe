---
type: TestCase
id: TC-TRS-BT-049
name: "E766 on the earliest staged Configuration that leaves a consumed item undecided past the consumer's stage, and build-config follows the stage"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/realisation_stage.rs
verifies:
  - REQ-TRS-BT-048
tags:
  - variability
  - binding-time
---

```gherkin
Feature: The per-Configuration check of a realisation, and build-config

  Scenario: a build variable open at the build stage
    Given the staged UAV model with buildVar: MOTOR_KV on motorKV (compile..load)
    Then validate reports E766 on CONF-UAV-BUILD-001 and on no other Configuration
    And build-config --config CONF-UAV-BUILD-001 exits 1 and writes no variable
    When CONF-UAV-BUILD-001 binds motorKV
    Then there is no E766

  Scenario: the outputs ADR-SYS-BT-003 measured
    Given buildVar: MAX_CURRENT_A on maxCurrentA (load..runtime) and buildExports: ENABLE_TELEM on Telemetry (load..runtime)
    Then build-config of the build and deploy Configurations exits 1 and writes neither ENABLE_TELEM=0, MAX_CURRENT_A=40 nor MOTOR_KV=1000

  Scenario: a gated design element
    Given a PartDef with realisedAt: load gated by Telemetry, which CONF-UAV-DEPLOY-001 selects
    Then there is no E766
    When it is gated by a feature no Configuration decides by load
    Then validate reports E766 on CONF-UAV-DEPLOY-001 only

  Scenario: a Configuration earlier than the build stage
    Given [variability] build_stage = "load" and buildExports: ENABLE_TELEM on Telemetry
    Then build-config of the compile Configuration does not write ENABLE_TELEM and names it on stderr
    And --allow-open writes it marked open
    And build-config of the load Configuration writes ENABLE_TELEM=1

  Scenario: the examples
    Then examples/staged-configuration, examples/generators/aconfig and examples/ple-fixture report no E766
    And build-config of examples/staged-configuration writes MOTOR_KV only from the deployment Configuration on
```
