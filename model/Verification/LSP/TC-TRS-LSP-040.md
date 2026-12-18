---
type: TestCase
id: TC-TRS-LSP-040
name: "VS Code shows the selected configuration in the status bar and validates all configurations"
status: active
testLevel: L2
sourceFile: repo:editors/vscode/src/test/unit/configuration.test.ts
verifies:
  - REQ-TRS-LSP-040
tags:
  - vscode
  - variability
---

```gherkin
Feature: VS Code shows the selected configuration in the status bar and validates all configurations

  Scenario: the status bar, picker and summary render the configuration rows
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-040 is exercised
    Then the result is as the requirement states and no file of the model is written
```
