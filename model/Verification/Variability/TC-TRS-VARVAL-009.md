---
type: TestCase
id: TC-TRS-VARVAL-009
name: "validate checks a bound value against its data type in every stored Configuration"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/variant_bound_value_types.rs
verifies:
  - REQ-TRS-VARVAL-009
tags:
  - variability
---

```gherkin
Feature: Bound values checked per stored Configuration

  Scenario: plain validate names the Configuration whose value is out of range
    Given the GH #625 radio model, where CONF-DEMO-001 binds the channel to 11 and CONF-DEMO-002 to 150, outside the range [1, 100] of Types::Channel
    When validate runs without --config
    Then one E682 on MainRadio names {{Features::Radio.channel}}, 150 and CONF-DEMO-002, and not CONF-DEMO-001

  Scenario: the lens names its Configuration once
    When validate runs with --config CONF-DEMO-002, and with --all-configs
    Then exactly one E682 on MainRadio names CONF-DEMO-002, and validate --config CONF-DEMO-001 reports none

  Scenario: Configurations that check nothing
    Given a staged Configuration at whose stage the channel is still open, and a Configuration that does not select Radio
    Then neither is named by an E682

  Scenario: pattern and enumeration types
    Given entries typed by a pattern type and an enumeration bound to parameters
    Then a value that does not match the pattern is E682 and a value that is not a literal is E684, each naming its Configuration
```
