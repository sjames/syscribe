---
type: TestCase
id: TC-ACC-002
name: Routing test two
status: draft
testLevel: L1
verifies:
  - REQ-ACC-001
---

```gherkin
Feature: Routing
  Scenario: drop
    Given a bad PDU
    When it is routed
    Then it is dropped
```
