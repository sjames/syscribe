---
type: Requirement
id: REQ-TRS-USERTYPE-008
name: "export sysml shall emit each declared type as a SemanticMetadata metadata def on its sysmlKind and each element as a usage carrying that user-defined keyword"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
  - sysmlv2
---

`export sysml` **shall** emit, once per declared type with at least one element, `metadata def
<Name> :> SemanticMetadata` whose `baseType` is bound to the base usage of the type's
`sysmlKind` (default `item`), and **shall** emit each element as `#<Name> <kind> '<id or name>'`
with one attribute per present or defaulted declared field. SysML v2 ingestion of a usage carrying
a keyword equal to a declared type name **shall** produce an element of that type.

**Acceptance criteria:** exporting the ADR's life model produces 3 metadata defs and is read back by
Syscribe's own SysML v2 ingestion with 0 errors; `HAB-001` is exported as `#Habit occurrence 'HAB-001'`
with attributes `cadence`, `target` and `startedOn`; re-ingesting the export yields a `Habit`.
