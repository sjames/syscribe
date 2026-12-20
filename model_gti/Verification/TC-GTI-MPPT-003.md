---
type: TestCase
id: TC-GTI-MPPT-003
name: "Global scan period of the India shaded-roof variant (300 s)"
status: active
testLevel: L3
subject: Behavior::Machines::MpptTracker
verifies:
  - REQ-GTI-SYS-023
tags: [executable, mppt]
appliesWhen: "Features::Mppt::GlobalScan and Features::Region::IN"
---

Pins the scan period of the India product to the value its Configuration binds: `CONF-GTI-IN-M3-001` sets `Features::Mppt::GlobalScan.scanPeriodS` to 300 s (a global scan every 5 min), and `REQ-GTI-SYS-023` makes that parameter the period. The times are written as numbers on purpose: a scenario that read the parameter would move with it and could not notice a wrong period. TC-GTI-MPPT-001 covers the scan itself for every product; TC-GTI-MPPT-002 pins the US period. Run with `syscribe simulate TC-GTI-MPPT-003 --config CONF-GTI-IN-M3-001`.

```gherkin
Feature: The India product scans every 300 s

  Scenario: no scan one second before the period
    When 299 s elapses
    Then MpptTracker is in state Tracking

  Scenario: the scan starts at the period
    When 299 s elapses
    And 1 s elapses
    Then MpptTracker is in state Scanning
    And vRef == 200
```
