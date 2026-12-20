---
type: TestCase
id: TC-TRS-EVXFER-009
name: "A withheld global verdict is shown with its reason by every reader, explained by results transfer and raised as W620"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-009
tags:
  - results
  - variability
---

```gherkin
Feature: A withheld global verdict is shown with its reason by every reader, explained by results transfer and raised as W620

  Scenario: readers
    Given a global pass withheld from every Configuration
    Then trace, testplan, matrix --json, show and results failures mark it withheld with the differing member

  Scenario: results transfer
    Given global evidence with transfer on
    Then results transfer and MCP results_transfer list it with the source global, counted or withheld with the reason

  Scenario: W620
    Given a non-draft TestCase whose global pass is withheld
    Then W620 is raised once naming the Configurations and the member, never with transfer off or for a draft TestCase

  Scenario: W618 for global records
    Given a counted global record and a direct record of the same key that disagree on an invariant slice
    Then W618 names global and the Configuration
```
