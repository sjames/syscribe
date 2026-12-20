---
type: Requirement
id: REQ-TRS-USAGE-002
name: "A value is checked against the effective type of its feature, inherited through redefinition"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - data-types
---

Every check of a value against its type shall use the feature's effective type
(`ADR-SYS-USAGE-001` rule 1).

1. {#own} **Own type.** The effective type is the feature's own `typedBy:` (or legacy `type:`
   naming a definition). It is resolved like `E111`, relative to the owner's package and walking
   outward, so `typedBy: Sub::Small` inside `Ecu` applies `Ecu::Sub::Small`.
2. {#inherited} **Inherited type.** With no own type, the effective type is that of the feature
   the declaration redefines, explicitly or by name. Failing that, it is that of the feature the
   declaration subsets. The lookup applies transitively.
3. {#where} **Where.** The check covers `features:` entries at every nesting depth, usage elements
   whose own `redefines:`/`subsets:` names an inherited feature, and `Attribute.value`.
4. {#range} **Range and pattern.** A value outside the effective type's range or not matching its
   pattern is `E682`. A list value is checked member by member, and the message names the
   offending member.
5. {#unresolved} **Unresolved.** When the type or the redefined feature does not resolve, the value
   is not checked. `E111`, `E113` or `E512` reports the reference.
