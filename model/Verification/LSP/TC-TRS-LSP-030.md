---
type: TestCase
id: TC-TRS-LSP-030
name: "Every requirement quick fix is checked in memory before it is offered"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-030
tags:
  - codeaction
  - quickfix
---

```gherkin
Feature: Every requirement quick fix is checked in memory before it is offered

  Scenario: every offered action removes its finding and adds none
    Given a copy of the LSP fixture model
    When the behaviour of REQ-TRS-LSP-030 is exercised
    Then the result is as the requirement states and no file of the model is written

  Scenario: a resolving client gets the candidates at once and each is checked on resolve
    Given a client that lists edit in codeAction resolveSupport and shows disabled actions
    When it asks for the code actions of a requirement
    Then every candidate is listed with no edit and a data.syscribeFix naming it
    And codeAction/resolve returns the checked edit the eager path sends
    And a candidate that fails its check, or that the model no longer offers, is returned with no edit and a disabled reason

  Scenario: a failed resolve without disabled support is explained in a message
    Given a resolving client that does not show disabled actions
    When a candidate that fails its check is resolved
    Then it is returned with no edit and a window/showMessage warning gives the reason

  Scenario: a client without resolve support keeps the eager checked list
    Given a client whose resolveSupport does not list edit
    When it asks for the code actions of a requirement
    Then only candidates that passed the check are listed, each with its edit

  Scenario: an information finding a fix adds does not withhold it
    Given a TestCase whose status is a typo and whose sourceFile does not exist yet
    When it asks for the code actions of that TestCase
    Then "Set status to approved" is offered with its edit
    And applied, it removes the status finding and adds only the information-level I010
```
