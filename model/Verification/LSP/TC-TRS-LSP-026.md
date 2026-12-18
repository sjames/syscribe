---
type: TestCase
id: TC-TRS-LSP-026
name: "Diagnostics are the findings of validate --config, over the overlay of unsaved buffers"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_configuration.rs
verifies:
  - REQ-TRS-LSP-026
tags:
  - lsp
  - variability
---

```gherkin
Feature: Projected diagnostics

  Scenario: the findings are those of validate --config
    Given CONF-FX-001 is selected
    When an active requirement, a parent requirement, a part and the Configuration are opened
    Then each one's diagnostic codes are the codes validate --config CONF-FX-001 reports for its file

  Scenario: unsaved buffers are projected too
    Given CONF-FX-001 is selected and the satellite requirement is open
    When its buffer gates it on the LoRa feature, unsaved
    Then its diagnostics are findings, not the inactive hint
    When its buffer is restored
    Then the inactive hint is back
    When a new unsaved requirement deriving from the satellite requirement is opened
    Then its diagnostics include W019 naming REQ-FXSAT-001
    When its id is made malformed in the buffer
    Then its diagnostics include E006 and not E106
    And no file of the model has changed
```
