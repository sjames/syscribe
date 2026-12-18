---
type: TestCase
id: TC-TRS-LSP-051
name: "The hover of a verified requirement shows verified and its test verdicts; an uncovered one shows uncovered"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_explain.rs
verifies:
  - REQ-TRS-LSP-051
tags:
  - lsp
  - traceability
---

```gherkin
Feature: Rich requirement hover

  Scenario: a verified requirement shows its state and its latest verdict
    Given a passing cargo-json result for TC-FX-001's test function ingested with `ingest-results`
    When the user hovers REQ-FX-001 in TC-FX-001's verifies list
    Then the hover quotes "The fixture system shall expose a stable element"
    And it shows reqDomain software, the verification state "verified" and "TC-FX-001" with "pass"

  Scenario: an uncovered requirement shows uncovered
    When the user hovers the id of REQ-FX-003
    Then the hover shows the verification state "uncovered" and no verifying test

  Scenario: a parent shows its roll-up
    When the user hovers the id of REQ-FXPARENT-001
    Then the hover shows the derived child count 1 and the roll-up "none" with the leaves below it

  Scenario: a selected configuration counts the projection
    Given the configuration CONF-FX-001 is selected
    Then the hover of REQ-FX-001 shows the state coverage tree --config CONF-FX-001 prints
