---
type: TestCase
id: TC-ISC-003
name: Conflict monitor
status: draft
testLevel: L4
verifies:
  - REQ-ISC-001
---

```gherkin
Feature: Conflict monitor
  Scenario: Conflict monitor
    Given the installed intersection
    When 10000 random phase requests are injected
    Then no conflicting greens are ever shown
```
