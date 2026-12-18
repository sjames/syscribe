---
type: Requirement
id: REQ-TRS-SYSMLV2-115
name: "An executable machine's or action's variables and a machine's initial effect export and read back"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - behavior
  - export
---

`export-sysml` shall write the `variables:` and `initialEffect:` of a `StateDef`/`State`, and the
`variables:` of an `ActionDef`/`Action`, so that the 0.62 parser and ingestion read them back to the
same fields, and shall never drop either silently (GitHub #579, #582):

1. **Variables.** Each `variables:` entry `{name, value, typedBy?, unit?}` shall be written, in order,
   as an attribute usage of the state def, or of the action def or action before its steps,
   `attribute <name> [: <typedBy>] = <value> [[<unit>]]`, the
   value in SysML v2 spelling (a unit bracketed, a feature-parameter placeholder as its feature
   reference), with `@SyscribeStep { variable = 'true'; }` in its body. The annotation shall carry `unit`
   when the variable has one, and the authored `value` when the native value would not read back as
   written.
2. **Reading variables.** Ingestion shall read an undirected attribute usage of a state def's, action
   def's or action's own body that carries that annotation as a `variables:` entry, not as a child
   `Attribute`. An attribute usage without it shall keep its earlier reading as the owner's child
   `Attribute` (or, directed in an action body, as one of its `parameters:`).
3. **Initial effect.** SysML v2 gives the initial transition no effect, so `initialEffect:` shall be
   written as `@SyscribeStep { initialEffect = '<the map as JSON>'; }` in the state def's body after the
   initial `then S;`, and ingestion shall read it back as `initialEffect:`.
4. **No silent drop.** A variable or initial effect that would not read back identically shall be
   reported as a dropped field labelled `variables[<name>]` or `initialEffect`, and
   `variables:`/`initialEffect:` on any other element (a case, or `initialEffect:` on an action) as
   the dropped field itself, each a drop comment in the output (`REQ-TRS-SYSMLV2-040`) counted in the
   export summary.

The state machines of `model_gti`, its `Behavior::ReportFault` and the `model/` actions
`WaypointNavAction` and `MissionExecution` shall read back with `variables:` equal to the authored
ones.
