---
type: Requirement
id: REQ-TRS-VARVAL-006
name: "A value reference to a variant-dependent attribute follows the product"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

`{{Elem.attr}}` naming an attribute held by an alternative group or bound to a parameter shall read
the value of the product being projected, and shall not read an arbitrary one without a product
(`ADR-SYS-VARVAL-001` rule 6).

1. {#bound} **Bound.** The reference reads as the placeholder the attribute holds: substituted under
   `--config` in prose, machines and steps (replacing the `E331` "is itself a placeholder"), and
   refused in execution without `--config` with the `REQ-TRS-PHOLD-004` #base message.
2. {#gated} **Gated.** Under `--config` the projected entry is read. Without `--config` a body
   reference is left as written and execution is refused, naming every alternative with its
   condition; `validate` checks a machine or step at the first alternative, as it checks a bound
   one at the parameter's default.
3. {#refs} **`refs`.** `refs Elem.attr` lists every alternative with its condition, and the parameter
   a bound one reads.
4. {#copies} **Copies.** `W095` and `W096` compare a literal with the value of every alternative.
