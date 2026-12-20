---
type: Requirement
id: REQ-TRS-VARVAL-008
name: "A parameter binding drifts only the hashes of the product it changes"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

Hashes of an element with gated or bound entries shall change only where the product content
changes (`ADR-SYS-VARVAL-001` rule 8; extends `REQ-TRS-PHOLD-002` to entry values).

1. {#base} **Base.** `suspect::projection_hash` and a full-model baseline seal hash the entries as
   written: a `parameterBindings:` change raises no `W090` and changes no owner's base hash.
2. {#config} **Per product.** A `frozenScope.config` baseline, an evidence-transfer slice
   (`ADR-SYS-EVXFER-001`) and a machine hash read the projected, substituted entries, so a
   binding change of Configuration X drifts X's baselines and slices and no other's.
3. {#edit} **Edits.** Editing one alternative changes the owner's base hash and the hash of the
   products where that alternative is active, and no other product's.
