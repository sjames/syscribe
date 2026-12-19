---
type: TestCase
id: TC-KO-002
name: "Global scan"
status: active
testLevel: L2
subject: Behavior::MpptTracker
verifies: [REQ-KO-005]
---

```gherkin
Feature: Global scan

  Scenario: no scan before the period
    When 599 s elapses
    Then MpptTracker is in state Tracking

  Scenario: the scan starts at the period
    When 600 s elapses
    Then MpptTracker is in state Scanning
```
