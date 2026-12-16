---
type: TestCase
id: TC-ACC-002
name: Detect at 200 m
status: draft
testLevel: L2
verifies:
  - REQ-ACC-002
---

```gherkin
Feature: Detect at 200 m
  Scenario: Detect at 200 m
    Given a target vehicle 200 m ahead
    Then the radar reports its distance
```
