---
type: TestCase
id: TC-ACC-001
name: Hold time gap
status: draft
testLevel: L3
verifies:
  - REQ-ACC-001
---

```gherkin
Feature: Hold time gap
  Scenario: Hold time gap
    Given ACC is active behind a lead vehicle at 100 km/h
    Then the time gap settles at 1.8 s
```
