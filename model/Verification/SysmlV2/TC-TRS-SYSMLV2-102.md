---
id: TC-TRS-SYSMLV2-102
type: TestCase
testLevel: L2
status: active
name: "Verify a directed SysML v2 feature is ingested with its direction, with or without a kind keyword."
verifies:
  - REQ-TRS-SYSMLV2-102
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps.rs
testFunctions:
  - keyword_less_directed_feature_in_a_port_def_is_read_with_its_direction
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps`.

```gherkin
Feature: SysML v2 directed features (TC-TRS-SYSMLV2-102)

  Scenario: Directed features in a port def keep their direction
    Given port def CmdPort { out cmd : Cmd; in attribute ack : Cmd; inout state[0..1] : Cmd; }
    When the submodel is ingested
    Then P::CmdPort::cmd is an Attribute with typedBy Cmd and direction out
    And P::CmdPort::ack has typedBy Cmd and direction in
    And P::CmdPort::state has direction inout and multiplicity 0..1
    And W543 is not raised
```
