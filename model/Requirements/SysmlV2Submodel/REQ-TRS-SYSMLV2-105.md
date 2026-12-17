---
type: Requirement
id: REQ-TRS-SYSMLV2-105
name: "SysML v2 succession flows and interface flows round-trip, and flows inside an interface usage are ingested"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - flows
---

1. **Interface usage flows.** Every `flow`, `message` and `succession flow` with endpoints inside
   the body of a named `interface` usage (`interface link : CmdIf connect a.p to b.q { flow of Cmd
   from p.cmd to q.cmd; }`) shall be a `flowConnections:` entry of that `Interface`, shaped as for
   an `interface def` (`REQ-TRS-SYSMLV2-103`). One with no endpoints is counted in the file's
   `W543` as `flow`, once per flow.
4. **Anonymous interface usage flows.** A flow inside the body of an anonymous `interface` usage
   (`interface : CmdIf connect a.p to b.q { flow ...; }`, `interface connect a.p to b.q { ... }`)
   has no element to hold it: the usage itself is read only as a `connections:` entry of its owner.
   It shall not be lifted onto the owner's `flowConnections:` (its endpoints are relative to the
   interface's ends, and the flow is a feature of the interface usage, not of the owner); it shall
   be counted in the file's `W543` as `flow (anonymous interface)`, once per flow, as shall the
   other members of that body a named usage counts (`reference usage`, `end feature`, `port`,
   `perform`) (GitHub #569).
2. **Succession flows export.** The SysML v2 export shall write a `flowConnections:` entry with
   `kind: succession` as `succession flow [<name>] from <a.x> to <b.y>;`. In an action body, the
   `successionConnections:` entry `{after: a, before: b}` such a flow implies is written once, by
   the flow, so ingest → export → ingest gives back the same `flowConnections:` and
   `successionConnections:`.
3. **Interface flows export.** The `flowConnections:` of an `InterfaceDef` or `Interface` shall be
   written into its body as `flow`/`message`/`succession flow` statements, and read back
   identically. Neither is reported as a dropped field any more.

Left over after GitHub #555..#558 (GitHub #568).
