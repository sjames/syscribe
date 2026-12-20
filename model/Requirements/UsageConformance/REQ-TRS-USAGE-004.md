---
type: Requirement
id: REQ-TRS-USAGE-004
name: "A reference value resolves and conforms to the type of its feature"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - references
---

A `value:` given to a referential or structure-typed feature shall name an element of the
feature's type (`ADR-SYS-USAGE-001` rule 3).

1. {#which} **Which values.** A string `value:` is a reference when the feature is
   `isReference: true`, or when its effective type is an occurrence or structure definition
   (`PartDef`, `ItemDef`, `PortDef`, `OccurrenceDef`, `ConnectionDef`, `InterfaceDef`,
   `ActionDef`, `StateDef` and the like).
2. {#resolve} **Resolution.** A reference that resolves to no element is error `E685`.
3. {#conform} **Conformance.** A reference to an element whose type is neither the feature's
   effective type nor a specialization of it is warning `W684`, which `--deny W684` gates.
4. {#subsets} **Subsetting.** A usage whose own type neither is nor specialises the type of a
   feature it `subsets:` is `W684`.
5. {#inline-ref} **Inline references.** A `features:` entry of `type: Attribute` with
   `isReference: true` may be typed by any definition, as a usage element is
   (`REQ-TRS-SYSMLV2-113`). It raises no `E123`.
