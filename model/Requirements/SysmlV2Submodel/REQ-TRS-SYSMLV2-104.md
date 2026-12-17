---
type: Requirement
id: REQ-TRS-SYSMLV2-104
name: "A SysML v2 perform action keeps its subsetting, typing and multiplicity"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - behavior
---

A `perform action` member of a `part def` or `part` shall keep, in its `performs:` entry, the
subsetting (`perform action drive :> Drive;` gives `subsets: [Drive]`), the typing
(`perform action go : Drive;` gives `typedBy: Drive`) and the multiplicity
(`perform action takePicture[*] :> PictureTaking::takePicture;` gives `multiplicity: "*"`) it
declares, beside `name:` and `redefines:`. The SysML v2 export writes such an entry back as
`perform action <name> [: T] [[m]] [:> S] [:>> R];`. A performed action named only by `subsets:`
counts as used, like one named by `typedBy:` (no `W007` for it).

Found by the benchmark's SysML v2 control arm (GitHub #558, `PI-SYSMLV2-READ-001`).
