---
type: TestCase
id: TC-TRS-BIND-001
name: "bind previews, refuses what the model's checks refuse, and edits only the affected lines"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/bind_timeline.rs
verifies:
  - REQ-TRS-BIND-001
tags:
  - cli
---

```gherkin
Feature: staged binding action

  Scenario: a clean binding
    Then it is previewed with the previous value and the diff, written only without --dry-run, and only the changed line differs

  Scenario: refused bindings
    Then a value outside the range, outside the narrowing, at the wrong stage or outside the enumeration is refused with the validator's code, once each, and nothing is written

  Scenario: spelling, unknown targets and the MCP tool
    Then an existing key spelling is kept, an unknown target is refused with a suggestion, and the MCP tool previews by default and refuses a bad value even when asked to write

  Scenario: a selection that adds a configuration-validity error (GH #641)
    Given a Configuration that selects neither AutoClose nor the SafetyEdge it requires
    When AutoClose is bound to true
    Then the file is written with exit 0, E219 is listed in newErrors and in validityErrors, and the text report says the write was not refused and the Configuration is invalid
    And binding SafetyEdge to true resolves E219
    And the help of bind names E216 to E220 and E244 as the errors that do not refuse a write
```
