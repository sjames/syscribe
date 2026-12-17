---
id: TC-TRS-SYSMLV2-103
type: TestCase
testLevel: L2
status: active
name: "Verify SysML v2 action parameters, sub-action parameters and flows inside actions and interface defs are ingested."
verifies:
  - REQ-TRS-SYSMLV2-103
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps.rs
testFunctions:
  - action_and_sub_action_parameters_are_read
  - a_sub_action_binding_keeps_its_value
  - sub_action_parameters_export_back
  - flows_in_an_action_def_action_and_interface_def_become_flow_connections
  - a_flow_that_cannot_be_read_is_counted_one_by_one
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps`.

```gherkin
Feature: SysML v2 action parameters and flows (TC-TRS-SYSMLV2-103)

  Background:
    Given action def Run { in attribute level : Cmd; out verdict : Cmd; action a { out x : Cmd; } action b { in x : Cmd; } flow f from a.x to b.x; }
    And action act2 { action a { out x : Cmd; } action b { in x : Cmd; } succession flow g from a.x to b.x; }
    And interface def CmdIf { end p : CmdPort; end q : ~CmdPort; flow of Cmd from p.cmd to q.cmd; }

  Scenario: Action and sub-action parameters are read
    When the submodel is ingested
    Then P::Run has parameters level (in) and verdict (out), both typedBy Cmd
    And its subActions a and b carry the parameter x typedBy Cmd with direction out and in

  Scenario: A sub-action binding keeps its value
    Given action def R { action a : A { in x = 3; } }
    When the submodel is ingested
    Then the subActions entry a of P::R has the parameter x with direction in and value 3

  Scenario: Sub-action parameters export back
    Given an ActionDef whose subActions entry a has the parameter x typedBy Sys::Cmd with direction out
    When the model is exported to SysML v2 and read back
    Then the export contains out x : Sys::Cmd; and the read-back subActions entry a has the same parameter

  Scenario: Flows become flowConnections entries
    When the submodel is ingested
    Then P::Run has the flowConnections entry name f, from a.x, to b.x, kind streaming
    And P::act2 has the flowConnections entry name g, from a.x, to b.x, kind succession and the succession a then b
    And P::CmdIf has the flowConnections entry from p.cmd, to q.cmd, kind streaming, item Cmd
    And W543 is not raised

  Scenario: A flow that cannot be read is counted one by one
    Given action def R { flow f1 : FD; flow f2 : FD; }
    When the submodel is ingested
    Then P::R has no flowConnections and W543 reports flow x2
```
