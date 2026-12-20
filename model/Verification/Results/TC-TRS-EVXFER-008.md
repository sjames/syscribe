---
type: TestCase
id: TC-TRS-EVXFER-008
name: "With transfer on, a global pass counts for a Configuration only when the TestCase's slice is the same in every product"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-008
tags:
  - results
  - variability
---

```gherkin
Feature: With transfer on, a global pass counts for a Configuration only when the TestCase's slice is the same in every product

  Scenario: invariant global evidence counts unmarked
    Given transfer on and a global pass of a TestCase whose slice is the same in every complete Configuration
    Then every Configuration reads pass, unmarked

  Scenario: a varying slice withholds the global pass
    Given transfer on and a global pass of a TestCase whose slice differs between complete Configurations
    Then every Configuration reads unknown and the pass is withheld naming the differing member

  Scenario: failures still count
    Given a global fail of a TestCase whose slice varies
    Then every Configuration reads fail

  Scenario: every global section
    Given a global function-level pass, session-log pass or record pass on a varying slice
    Then each is withheld, and a function named by an invariant TestCase still counts for it

  Scenario: transfer off
    Given transfer off and a global pass on a varying slice
    Then every Configuration reads pass as before

  Scenario: precedence
    Given a withheld global pass and a slice-identical pass of another Configuration
    Then the transfer is used

  Scenario: staged Configurations
    Given a staged Configuration with open features and an invariant global pass
    Then the staged Configuration takes it
```
