---
type: TestCase
id: TC-PRI-001
name: Watchdog reset test
status: active
testLevel: L3
verifies:
  - REQ-PRI-001
---

```gherkin
Feature: Watchdog
  Scenario: reset
    Given a board
    When the kick is missed
    Then it resets
```
