---
type: TestCase
id: TC-NET-001
name: Gateway throughput
status: draft
testLevel: L3
verifies:
  - REQ-NET-001
---

```gherkin
Feature: Gateway throughput
  Scenario: Gateway throughput
    Given a saturated LAN
    When traffic is forwarded for 60 s
    Then the mean throughput is at least 100 Mbit/s
```
