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
  - flows_in_an_anonymous_interface_usage_are_read_onto_its_connections_entry
  - anonymous_interface_usage_flows_round_trip_through_export
  - a_native_connection_entry_with_flows_exports_as_an_anonymous_interface
  - anonymous_interface_flows_that_cannot_be_held_are_still_counted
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

  Scenario: Flows in an anonymous interface usage are read onto its connections entry
    Given part def Sys { interface : CmdIf connect a.p to b.q { flow of Cmd from p.cmd to q.cmd; message ping from p.cmd to q.cmd; } interface connect b.q to a.p { flow of Cmd from q.cmd to p.cmd; } }
    And part sys2 : Sys { interface : CmdIf connect c.p to d.q { succession flow from p.cmd to q.cmd; } }
    When the submodel is ingested
    Then P::Sys has two connections entries, the first holding two flowConnections and the second one
    And P::Sys has no flowConnections of its own
    And sys2's connections entry holds a flowConnections entry of kind succession
    And W543 reports no flow

  Scenario: Anonymous interface usage flows round-trip through export
    Given the submodel above
    When it is exported to SysML v2 and read back
    Then the export writes interface : CmdIf connect a.p to b.q { ... } with the flows in its body
    And the read-back connections entries equal the ingested ones
    And nothing is dropped and W543 reports no flow

  Scenario: A native connections entry with flows exports as an anonymous interface
    Given part def Top with connections: [{typedBy: Sys::CmdIf, from: a.p, to: b.p, flowConnections: [{from: p.cmd, to: q.cmd, kind: streaming, item: Sys::Cmd}]}]
    When it is exported to SysML v2 and read back
    Then the export writes interface : Sys::CmdIf connect a.p to b.p { flow of Sys::Cmd from p.cmd to q.cmd; }
    And the read-back entry holds the same flowConnections

  Scenario: Anonymous interface flows that cannot be held are still counted
    Given part def Sys { interface : I connect a.p to b.p { flow f : FD; } }
    And a package-level interface : I connect x.p to y.p { flow of Cmd from p.cmd to q.cmd; }
    When the submodel is ingested
    Then Sys's connections entry has no flowConnections
    And W543 reports flow x1 and flow (anonymous interface) x1
```
