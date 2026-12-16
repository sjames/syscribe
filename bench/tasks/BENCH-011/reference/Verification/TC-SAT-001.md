---
type: TestCase
id: TC-SAT-001
name: Array illumination test
status: draft
testLevel: L2
verifies:
  - REQ-SAT-002
---

```gherkin
Feature: Array illumination test
  Scenario: Array illumination test
    Given the array under a calibrated AM0 solar simulator
    Then it delivers at least 20 W
```
