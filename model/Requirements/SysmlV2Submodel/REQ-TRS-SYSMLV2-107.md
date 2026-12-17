---
type: Requirement
id: REQ-TRS-SYSMLV2-107
name: "A SysML v2 perform or action step inside an action keeps its subsetting and multiplicity"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-007]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - behavior
---

1. **Schema.** A `PerformAction` (or `Action`) `subActions:` entry may carry `subsets:`, a list of
   references to the action it subsets (§8.7.3). `W938` shall not flag it; an entry that does not
   resolve shall be `E115` (a dotted feature chain such as `vehicle.drive` is not checked); an
   action named by a sub-action's `subsets:` counts as used (no `W007` for it).
2. **Ingestion.** `perform action drive :> Drive;` and `action pic :> PictureTaking::takePicture;`
   inside an `action def` or `action` body shall give the `subActions:` entries
   `{name: drive, kind: PerformAction, subsets: [Drive]}` and
   `{name: pic, kind: PerformAction, subsets: [PictureTaking::takePicture]}`, beside `typedBy:`
   when typed.
3. **Export.** The SysML v2 export shall write such an entry as `action <name> [: T] :> S;` and
   read it back identically.
4. **Multiplicity.** `perform action n[m] : T;`, `perform action n[m] :> S;` and `action n[m] : T;`
   inside an `action def` or `action` body shall give the `subActions:` entry `multiplicity: "<m>"`
   (`2`, `0..1`, `1..*`, `*`, the text `REQ-TRS-SYSMLV2-048` gives a usage). The export shall write
   it as `action <name> [: T] [<m>] [:> S];` and read it back identically (GitHub #569).

Left over after GitHub #558 (GitHub #568).
