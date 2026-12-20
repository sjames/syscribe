---
type: TestCase
id: TC-TRS-VARVAL-005
name: "show, MCP get_element, export and diff show which value applies in which product"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_readers.rs
verifies:
  - REQ-TRS-VARVAL-005
tags:
  - variability
---

```gherkin
Feature: Readers of values that differ between products

  Scenario: show without a configuration
    When show runs on an element with a gated alternative group and a bound value
    Then its features table has Value and When columns, one row per alternative with its value and condition
    And the bound value is shown with its placeholder and the body keeps the reference as written

  Scenario: show with a configuration
    When show runs with --config
    Then the projected entry, the substituted bound value and the rendered body are shown
    And a config row names the Configuration and contentHash equals the base file's
    And an element gated out of the Configuration, or an unknown Configuration, exits 1

  Scenario: MCP get_element
    When get_element runs with and without config
    Then without config docRendered keeps the variant-dependent references as written
    And with config the frontmatter and docRendered are the projected ones, config is echoed and doc and contentHash are the base file's
    And an unknown Configuration or an inactive element is a tool error

  Scenario: export and the generator request
    Then export without --config keeps every alternative and with --config, as the generator request, holds the projected, substituted entry

  Scenario: diff
    When diff compares two products
    Then an entry in both whose value differs is listed as "~ Arch::Inverter features:maxV: 253 V -> 132 V", a bound one too
    And --json lists it under usages[].changed with each side's value and unit, and nothing for a product against itself
```
