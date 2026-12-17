---
type: Requirement
id: REQ-TRS-SYSMLV2-102
name: "A directed SysML v2 feature is ingested with its direction, with or without a kind keyword"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - usage
---

A directed feature written without a kind keyword (`out cmd : Cmd;`, `in :>> v = 3;`) in a
`port def`, `port` or `part` body shall be ingested as an owned `Attribute` with `typedBy:`,
`direction:` (`in`, `out` or `inout`) and, when written, `multiplicity:`, `subsets:`,
`redefines:` and `value:`/`unit:`, as a hand-written feature with `direction:` has. A directed
attribute usage written with its keyword (`in attribute ack : Cmd;`) shall keep its `direction:`
too. Only a directed `action` parameter (`in action body { }`), which has no feature form, is
counted in `W543` as `directed parameter`.

Found by the benchmark's SysML v2 control arm (GitHub #556, `PI-SYSMLV2-READ-001`).
