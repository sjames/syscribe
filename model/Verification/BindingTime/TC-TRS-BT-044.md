---
type: TestCase
id: TC-TRS-BT-044
name: "show, refs, feature and MCP get_element report the binding an entry derives"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/entry_binding_time.rs
verifies:
  - REQ-TRS-BT-044
tags:
  - variability
  - binding-time
---

```gherkin
Feature: show, refs, feature and MCP get_element report the binding an entry derives

  Scenario: show without a Configuration
    Then a bound value is followed by its parameter's window and a gate feature by its window

  Scenario: show --config marks only what is open
    Then at the compile Configuration currentLimit reads 40 A (default; open, load..runtime) and radio and txPower are (undecided)
    And at the load Configuration currentLimit reads 45 A with no mark
    And at the runtime Configuration telemRate reads 20 Hz (initial; open at runtime)

  Scenario: no windows
    Given the same model with no binding windows and no staged Configurations
    Then show writes no window and show --config no mark

  Scenario: refs
    Then refs Drone.currentLimit names maxCurrentA [load..runtime], with --config the mark

  Scenario: feature
    Then feature Telemetry lists rateHz: Design::Drone.telemRate, and --json keeps parameterConsumers and adds parameterConsumerEntries

  Scenario: MCP
    Then get_element with config carries entryBindings, and without config does not
```
