---
type: Requirement
id: REQ-TRS-USAGE-007
name: "A variation holds only variants, and a choice names one of them"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - format
  - variability
---

Variations shall follow the SysML v2 variation rules, and "exactly one of these" shall be
expressible in one file (`ADR-SYS-USAGE-001` rule 6, SysML v2 §7.6.7, §8.4.2.3).

1. {#members} **Members.** A usage owned by an `isVariation: true` element that is not
   `isVariant: true` is error `E687`.
2. {#specialize} **No variation of a variation.** A variation definition that specialises another
   variation is `E687`.
3. {#choice} **Choice.** A feature that redefines a variation usage shall name one of its variants,
   by `typedBy:`, by `subsets:` or by a `value:` naming it. Any other choice is error `E688`,
   listing the variants. A redefinition that makes no choice is not a finding.
4. {#inline} **Inline variations.** A `features:` entry may carry `isVariation: true`. Its nested
   `features:` entries are then its variants, implicitly `isVariant`.
5. {#implied} **Implied specialization.** A variant typed by a definition unrelated to its
   variation is not a finding. SysML v2 makes each variant specialise its variation implicitly.
