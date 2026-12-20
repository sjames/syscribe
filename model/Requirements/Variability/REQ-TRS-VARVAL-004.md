---
type: Requirement
id: REQ-TRS-VARVAL-004
name: "A features entry value may be bound to a feature parameter"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

The `value:` and `default:` of a `features:` entry, an `Attribute`'s `value:` and an
`AttributeDef`'s `default:` shall accept a whole-value feature-parameter placeholder
(`"{{Features::F.p}}"`) that takes, in each product, the parameter's value there
(`ADR-SYS-VARVAL-001` rule 4).

1. {#syntax} **Syntax.** A quoted string that is exactly one placeholder, by qualified name or
   `FEAT-*` id, with no `|unit` and nothing around it. Any other text is a string value, as today.
2. {#projection} **Projection.** Under a selection that matches a stored Configuration the value is
   the binding, else the fixed value, else the derived value, else the default, typed as a number,
   boolean or string; an unresolved one stays as written.
3. {#findings} **Findings.** `E240`–`E243`, `W245` and `W246` apply as for a body placeholder, with
   the entry's effective condition for `E242`. A value outside the parameter's `range:` or
   `enumValues:` is `E247`. When both declare a unit, an entry `unit:` different from the
   parameter's `unit:` (`SI::` ignored) is `E254`; an entry without `unit:` takes the parameter's,
   and when the parameter declares no unit the entry's `unit:` is accepted and gives the value its
   meaning.
4. {#consumers} **Consumers.** `feature <F>`, `refs <F>`, `links` and the generator request's
   `consumedBy` list the owner as a consumer of the parameter.
