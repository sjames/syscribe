---
type: TestCase
id: TC-TRS-LSP-027
name: "An element gated off by appliesWhen shows the inactive hint and none of its findings"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_configuration.rs
verifies:
  - REQ-TRS-LSP-027
tags:
  - lsp
  - variability
---

The classification is also unit-tested in `crates/syscribe/src/lsp/variant.rs`.

```gherkin
Feature: The inactive hint

  Scenario: a gated-off element
    Given CONF-FX-001 (the LoRa variant) is selected at initialize
    When the requirement gated by appliesWhen: Features::Link::Sat is opened
    Then its only diagnostic says "not active in CONF-FX-001: `appliesWhen: Features::Link::Sat`"
    And it is informational, tagged Unnecessary, from syscribe, over the whole document
    And the whole-model W005 of that requirement is not published
    And an active requirement's diagnostics carry no tag
```
