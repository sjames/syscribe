---
type: TestCase
id: TC-TRS-EVXFER-004
name: "results transfer and MCP results_transfer explain each candidate read-only"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-005
tags:
  - results
  - variability
---

```gherkin
Feature: results transfer and MCP results_transfer explain each candidate read-only

  Scenario: explanation
    Given candidates for a Configuration
    Then results transfer lists each with its state, credit, source and build, filtered by --test, and an unknown Configuration or TestCase exits 1

  Scenario: read-only
    When results transfer runs
    Then the sidecar is unchanged

  Scenario: MCP
    When the MCP tool results_transfer is called
    Then it returns the same JSON as the CLI

  Scenario: discoverable
    When searching help or reading help results, help TestCase or template TestCase
    Then transfer and transferable are found
```
