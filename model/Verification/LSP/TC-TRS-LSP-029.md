---
type: TestCase
id: TC-TRS-LSP-029
name: "syscribe.validateAllConfigurations returns the rows of validate --all-configs, unsaved buffers included"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_configuration.rs
verifies:
  - REQ-TRS-LSP-029
tags:
  - lsp
  - variability
---

```gherkin
Feature: The whole-product gate

  Scenario: the command summarises every configuration
    Given the fixture model
    Then initialize advertises syscribe.validateAllConfigurations
    When the command is executed
    Then its configurations equal the output of validate --all-configs --json
    And its result is pass and its summary "1 configuration(s): 1 pass, 0 gate, 0 error"

  Scenario: unsaved buffers count
    When an open requirement's id is made malformed in its buffer, unsaved
    And the command is executed
    Then its result is error
    And no file of the model has changed
```
