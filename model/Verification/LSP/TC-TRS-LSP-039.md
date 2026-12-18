---
type: TestCase
id: TC-TRS-LSP-039
name: "Create child requirement is a refactor on any Requirement"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_quickfix.rs
verifies:
  - REQ-TRS-LSP-039
tags:
  - codeaction
  - refactor
---

```gherkin
Feature: Create child requirement is a refactor on any Requirement

  Scenario: create child requirement is a refactor that names what it raises
    Given a copy of the LSP fixture model
    When "Create child requirement" is asked for on an approved leaf requirement with no test case
    Then it is offered and its title ends "the parent will need an integration-level test (W305)"
    And every finding the applied action adds is named in its title
```
