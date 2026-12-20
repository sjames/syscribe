---
type: TestCase
id: TC-TRS-EVXFER-010
name: "A global ingest into a product line prints a notice that suggests --config, and MCP ingest_results accepts a configuration"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/evidence_transfer.rs
verifies:
  - REQ-TRS-EVXFER-010
tags:
  - results
  - variability
  - mcp
---

```gherkin
Feature: A global ingest into a product line prints a notice that suggests --config, and MCP ingest_results accepts a configuration

  Scenario: the notice
    Given a model with two or more complete Configurations
    When results are ingested without --config
    Then one stderr line gives the number of matched TestCases whose slice varies and suggests --config, and the exit status is 0

  Scenario: no notice
    Given an ingest with --config, or a model with fewer than two complete Configurations
    Then no notice is printed

  Scenario: MCP
    Given MCP ingest_results with config
    Then the evidence is stored for that Configuration, an unknown one is a tool error, and a global ingest returns the notice
```
