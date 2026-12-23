---
type: TestCase
id: TC-TRS-CFGVAL-016
name: "A decision of a staged base is closed for an unstaged child, declared or not"
status: active
testLevel: L2
sourceFile: repo:crates/syscribe/tests/config_overrides.rs
testFunctions:
  - an_unstaged_child_of_a_staged_base_cannot_reopen_a_decision
  - overrides_does_not_reopen_a_staged_decision
  - a_staged_child_of_an_unstaged_base_gets_w234
verifies:
  - REQ-TRS-CFGVAL-015
  - REQ-TRS-BT-014
tags:
  - variability
  - configuration
  - binding-time
---

Run with `cargo test -p syscribe --test config_overrides`. Fixture:
`crates/syscribe/tests/fixtures/config_overrides/staged` — the `TC-TRS-BT-014` `featclosed` and
`rebind` shapes with the child's `bindingStage:` removed (GH #626).

```gherkin
Feature: Staged decisions stay closed (TC-TRS-CFGVAL-016)

  Background:
    Given CONF-OVS-BASE binds at compile, selects Motor and binds Motor.kv to 1000

  Scenario: an unstaged child
    Given CONF-OVS-FEAT has no bindingStage and sets Motor to false
    And CONF-OVS-REBIND has no bindingStage and binds Motor.kv to 1100
    When validate runs
    Then each has one E754 and CONF-OVS-SAME, binding 1000.0, has none

  Scenario: a declared override
    Given CONF-OVS-DECL binds Motor.kv to 1100 and lists it in overrides
    When validate runs
    Then CONF-OVS-DECL has one E754 and no W234 or W235

  Scenario: a staged child of an unstaged base
    Given CONF-OVS-SU binds at load and rebinds Motor.kv of the unstaged CONF-OVS-UBASE
    When validate runs
    Then CONF-OVS-SU has one W234 and no E754
```
