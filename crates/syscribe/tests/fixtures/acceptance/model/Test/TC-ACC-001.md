---
type: TestCase
id: TC-ACC-001
name: Routing test one
status: draft
testLevel: L1
verifies:
  - REQ-ACC-001
---

```gherkin
Feature: Routing
  Scenario: forward
    Given a PDU
    When it is routed
    Then it arrives
```
