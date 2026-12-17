---
id: TC-TRS-SYSMLV2-105
type: TestCase
testLevel: L2
status: active
name: "Verify SysML v2 succession flows and interface flows round-trip and interface usage flows are ingested."
verifies:
  - REQ-TRS-SYSMLV2-105
sourceFile: repo:crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs
testFunctions:
  - a_succession_flow_round_trips_through_export
  - an_explicit_succession_beside_a_succession_flow_is_kept
  - a_succession_flow_of_a_part_def_round_trips_through_export
  - interface_def_flow_connections_round_trip_through_export
  - flows_inside_an_interface_usage_become_its_flow_connections
  - an_interface_usage_flow_without_endpoints_is_still_counted
  - interface_usage_flows_round_trip_through_export
  - flows_in_an_anonymous_interface_usage_are_counted
tags:
  - sysmlv2
---

Hosted integration tests in `crates/syscribe-model/tests/sysmlv2_read_gaps_568.rs`; run with `cargo test -p syscribe-model --test sysmlv2_read_gaps_568`.

```gherkin
Feature: SysML v2 succession flows and interface flows (TC-TRS-SYSMLV2-105)

  Scenario: A succession flow round-trips through export
    Given action def Run { action a { out x : Cmd; } action b { in x : Cmd; } succession flow g from a.x to b.x; message m from a.x to b.x; }
    When the submodel is ingested, exported to SysML v2 and read back
    Then the export contains succession flow g from a.x to b.x; and drops nothing
    And the read-back P::Run has the same flowConnections and the single succession a then b

  Scenario: An explicit succession beside a succession flow is kept
    Given an action body with succession flow g from a.x to b.x; and first a then b;
    When it is ingested, exported and read back
    Then both successions are read back

  Scenario: A succession flow of a part def round-trips through export
    Given a PartDef whose flowConnections entry is name s, from a.x, to b.y, kind succession
    When the model is exported to SysML v2 and read back
    Then the export contains succession flow s from a.x to b.y; and the read-back entry has kind succession

  Scenario: Interface def flows round-trip through export
    Given an InterfaceDef with ends p and q and flowConnections of kind streaming (item Sys::Cmd) and succession
    When the model is exported to SysML v2 and read back
    Then the export contains flow of Sys::Cmd from p.cmd to q.cmd; and succession flow s from p.cmd to q.cmd;
    And the read-back interface def has the same flowConnections

  Scenario: Flows inside an interface usage are read
    Given part def Sys { interface link : CmdIf connect a.p to b.q { flow of Cmd from p.cmd to q.cmd; message ping from p.cmd to q.cmd; } }
    When the submodel is ingested
    Then P::Sys::link has the flowConnections from p.cmd to q.cmd kind streaming item Cmd, and ping kind message
    And W543 is not raised

  Scenario: An interface usage flow without endpoints is still counted
    Given interface link : I connect a.p to b.p { flow f : FD; }
    When the submodel is ingested
    Then link has no flowConnections and W543 reports flow x1

  Scenario: Interface usage flows round-trip through export
    Given the interface usage above
    When it is exported to SysML v2 and read back
    Then the read-back interface has the same two flowConnections

  Scenario: Flows in an anonymous interface usage are counted
    Given part def Sys { interface : CmdIf connect a.p to b.q { flow of Cmd from p.cmd to q.cmd; message ping from p.cmd to q.cmd; } interface connect b.q to a.p { flow of Cmd from q.cmd to p.cmd; } }
    When the submodel is ingested
    Then P::Sys has two connections and no flowConnections
    And W543 reports flow (anonymous interface) x3
```
