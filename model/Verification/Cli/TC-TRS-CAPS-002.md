---
type: TestCase
id: TC-TRS-CAPS-002
name: "capabilities lists the model-format registry in JSON, text and the LSP handshake, under a published schema"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/capabilities_registry.rs
verifies:
  - REQ-TRS-CAPS-002
testFunctions:
  - capabilities_json_lists_every_model_format_capability
  - the_text_form_lists_the_model_format_section
  - the_capabilities_document_matches_its_published_schema
  - the_lsp_initialize_result_carries_the_model_format_registry
tags:
  - cli
  - contract
---

```gherkin
Feature: Model-format capabilities (TC-TRS-CAPS-002)

  Scenario: The JSON document lists the registry
    When syscribe capabilities --json runs without a model
    Then modelFormat has an entry for every addition since v0.66.0 and the former W329 table
    And each entry has a since version, a non-empty covers list and a ref

  Scenario: The text form
    When syscribe capabilities runs
    Then it prints a "## Model format" section naming each capability

  Scenario: The published schema
    When syscribe schema capabilities runs
    Then the capabilities document validates against it

  Scenario: LSP parity
    When a client initializes the language server
    Then the experimental syscribe document carries the same modelFormat and build
```
