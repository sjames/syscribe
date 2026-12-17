---
type: TestCase
id: TC-TRS-CODESYM-002
name: "A change to a baselined code symbol makes the implementedBy link suspect"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/code_symbol_drift.rs
verifies:
  - REQ-TRS-CODESYM-002
tags:
  - traceability
  - suspect-links
---

```gherkin
Feature: code-symbol drift

  Scenario: unbaselined symbol
    Given an implementedBy path#symbol entry with no baseline
    Then validate raises no W090 and suspect list shows it as unbaselined

  Scenario: accept then edit the symbol body
    When suspect accept <elem> <path#symbol> is run and the symbol's body is then edited
    Then validate raises W090 naming the code symbol and suspect list shows it as suspect

  Scenario: an edit elsewhere in the file
    When another function in the file is edited after the baseline
    Then no W090

  Scenario: accept --all re-baselines a suspect symbol
    Then W090 clears

  Scenario: --all-unbaselined never overwrites an existing baseline
    Given one stale symbol baseline and one unbaselined symbol
    When suspect accept --all-unbaselined is run
    Then only the unbaselined symbol gains a baseline and the stale one stays W090
```
