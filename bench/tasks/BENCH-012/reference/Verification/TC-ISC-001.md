---
type: TestCase
id: TC-ISC-001
name: All-red timing
status: draft
testLevel: L2
verifies:
  - REQ-ISC-002
---

```gherkin
Feature: All-red timing
  Scenario: All-red timing
    Given the controller in MainGreen
    When a pedestrian call is made
    Then all heads show red for 2 s before SideGreen
```
