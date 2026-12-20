---
type: Requirement
id: REQ-TRS-USAGE-003
name: "An enumeration-typed value is a literal of the feature's own enumeration"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - data-types
---

A value of a feature whose effective type is an `EnumerationDef` shall be one of that
enumeration's literals (`ADR-SYS-USAGE-001` rule 2, SysML v2 §7.8).

1. {#forms} **Forms.** A literal may be written `Enum::lit` (any name that resolves to the
   enumeration) or bare `lit`.
2. {#other} **Another enumeration.** A literal of a different enumeration is error `E684`. The
   message names both enumerations.
3. {#unknown} **Not a literal.** A bare value that is no literal of the enumeration is `E684`. The
   message lists the literals, closest first.
4. {#e124} **E124 unchanged.** `Enum::lit` naming a literal that `Enum` lacks stays `E124`.
