---
type: TestCase
id: TC-TRS-BT-043
name: "Placeholder checks treat a parameter a later stage can still bind as open, not unbound"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/entry_binding_time.rs
verifies:
  - REQ-TRS-BT-043
tags:
  - variability
  - binding-time
---

```gherkin
Feature: Placeholder checks treat a parameter a later stage can still bind as open, not unbound

  Scenario: open at the stage
    Given an approved Drone whose kv entry is bound to the required compile..load parameter motorKV
    When validate and validate --config run with the compile Configuration leaving motorKV unbound
    Then neither reports E243 nor W245

  Scenario: window closed
    Given motorKV narrowed to a compile-only window
    Then validate reports E243 naming the compile Configuration

  Scenario: undecided feature
    Given telemRate bound to Telemetry.rateHz with no appliesWhen
    Then E242 says Telemetry is undecided in the compile Configuration, names the stage compile and the window load..runtime

  Scenario: W246 is window-aware
    Given the runtime Configuration binds rateHz
    Then validate reports no W246
    And without that binding W246 names the runtime Configuration and not the load Configuration it completes
```
