---
type: TestCase
id: TC-TRS-LSP-025
name: "The configuration is selected at initialize and live, an unknown one is reported, and none selected changes nothing"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/lsp_configuration.rs
verifies:
  - REQ-TRS-LSP-025
tags:
  - lsp
  - variability
---

The setting's parsing is also unit-tested in `crates/syscribe/src/lsp/variant.rs`.

```gherkin
Feature: Selecting a configuration

  Scenario: changing the setting republishes diagnostics without a restart
    Given the gated-off satellite requirement and an active requirement are open, no configuration selected
    When didChangeConfiguration sets syscribe.configuration to CONF-FX-001
    Then the satellite requirement's diagnostics are the inactive hint
    And the other open document is republished
    When didChangeConfiguration sets configuration to ""
    Then the satellite requirement's whole-model W005 is back

  Scenario: an unknown configuration is reported and the whole model is shown
    Given initializationOptions select CONF-FX-NOPE
    Then a window/showMessage warning names CONF-FX-NOPE
    And the satellite requirement shows its whole-model W005

  Scenario: no configuration selected gives the output of today
    Given every document of the fixture model
    When each is opened, hovered on its first lines and asked for its code lenses
    Then the answers with no setting, with an empty setting, and with a setting selected then cleared are identical
    And the diagnostics are the findings of validate, with no tag and no data
```
