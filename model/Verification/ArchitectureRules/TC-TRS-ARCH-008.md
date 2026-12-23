---
type: TestCase
id: TC-TRS-ARCH-008
name: "rule waivers"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe-model/tests/arch_rules_2.rs
verifies:
  - REQ-TRS-ARCH-008
tags:
  - architecture-rules
---

```gherkin
Feature: rule waivers

  Scenario: current
    Then a waiver suppresses the finding

  Scenario: expired or unused
    Then under validate --as-of a date on or after expires the finding returns and W664 names the waiver
    And plain validate applies the waiver whatever the day

  Scenario: malformed
    Then a missing rationale is E662
```
