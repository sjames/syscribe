---
type: TestCase
id: TC-ISC-002
name: Preemption at 500 m
status: draft
testLevel: L3
verifies:
  - REQ-ISC-003
---

```gherkin
Feature: Preemption at 500 m
  Scenario: Preemption at 500 m
    Given an emitter approaching on the main road
    Then preemption starts 500 m from the stop line
```
