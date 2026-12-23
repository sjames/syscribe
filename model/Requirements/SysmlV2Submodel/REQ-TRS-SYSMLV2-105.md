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
4. **Anonymous interface usage flows.** An anonymous `interface` usage in a part body
   (`interface : CmdIf connect a.p to b.q { flow ...; }`, `interface connect a.p to b.q { ... }`)
   is read as a `connections:` entry of its owner. Every `flow`, `message` and `succession flow`
   with endpoints in its body shall be a `flowConnections:` entry of that `connections:` entry,
   shaped as for a named usage (point 1) with the endpoints as written; it shall not be lifted onto
   the owner's `flowConnections:` (its endpoints are relative to the interface's ends) and no name
   shall be invented for the usage. One with no endpoints is counted in the file's `W543` as
   `flow`. With no owning part to hold the entry (a package-level usage) the flows are counted as
   `flow (anonymous interface)`, once per flow. The other members of that body a named usage
   counts (`reference usage`, `end feature`, `port`, `perform`) are counted as before. The SysML v2
   export shall write such an entry back as `interface [: T] connect ... { <flows> }`, so ingest →
   export → ingest gives back the same entry (GitHub #569).
2. **Succession flows export.** The SysML v2 export shall write a `flowConnections:` entry with
   `kind: succession` as `succession flow [<name>] from <a.x> to <b.y>;`. In an action body, the
   `successionConnections:` entry `{after: a, before: b}` such a flow implies is written once, by
   the flow, so ingest → export → ingest gives back the same `flowConnections:` and
   `successionConnections:`.
3. **Interface flows export.** The `flowConnections:` of an `InterfaceDef` or `Interface` shall be
   written into its body as `flow`/`message`/`succession flow` statements, and read back
   identically. Neither is reported as a dropped field any more.

Left over after GitHub #555..#558 (GitHub #568).
