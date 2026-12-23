---
type: TestCase
id: TC-TRS-RECUR-004
name: "Expiry dates from a date field with expires = true, calibrationDue and ResidualRisk.expires are on the agenda"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/recurrence.rs
tags:
  - recurrence
verifies:
  - REQ-TRS-RECUR-004
---

Verifies that an `expires = true` date field with a `lead` is `expiring` within the lead and `expired` after the date, that an element in a terminal status is left off, that `expires` on a non-date field and an undeclared `doneField` are `W770`, and that a passed `calibrationDue` is `W783` under `--as-of` while the rig's results still count.

```gherkin
Feature: Expiry dates

  Scenario: A passport with a six-month lead
    Given a Paperwork element with expiresOn 2027-03-14 under expires = true, lead = P6M
    When due is run as of 2026-12-23 and 2027-03-15
    Then it is expiring and then expired

  Scenario: A stale calibration status
    Given a TestEnvironment with calibrationStatus valid and calibrationDue 2026-01-01
    When the model is validated as of 2026-06-01
    Then W783 is raised and the rig's results still count
```
