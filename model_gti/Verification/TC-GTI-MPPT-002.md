---
type: TestCase
id: TC-GTI-MPPT-002
name: "Global scan period of the US flagship (600 s)"
status: active
testLevel: L3
subject: Behavior::Machines::MpptTracker
verifies:
  - REQ-GTI-SYS-023
tags: [executable, mppt]
appliesWhen: "Features::Mppt::GlobalScan and Features::Region::US"
---

Pins the scan period of the US product to the value its Configuration binds: `CONF-GTI-US-M3-001` sets `Features::Mppt::GlobalScan.scanPeriodS` to 600 s, and `REQ-GTI-SYS-023` makes that parameter the period. The times are written as numbers on purpose: a scenario that read the parameter would move with it and could not notice a wrong period. TC-GTI-MPPT-001 covers the scan itself for every product; TC-GTI-MPPT-003 pins the India period. Run with `syscribe simulate TC-GTI-MPPT-002 --config CONF-GTI-US-M3-001`.

```gherkin
Feature: The US product scans every 600 s

  Scenario: no scan one second before the period
    When 599 s elapses
    Then MpptTracker is in state Tracking

  Scenario: the scan starts at the period
    When 599 s elapses
    And 1 s elapses
    Then MpptTracker is in state Scanning
    And vRef == 200
```
