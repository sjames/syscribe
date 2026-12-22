---
type: Requirement
id: REQ-TRS-USAGE-012
name: "An owned usage counts for the feature it subsets, redefines or is named after"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-002
tags:
  - format
  - multiplicity
---

The validator shall count a usage for feature `F` of its owner's definition chain only when the
usage subsets, redefines or is named after `F` (`ADR-SYS-USAGE-002` rule 3, GitHub #627).

1. {#forms} **Forms.** A usage counts for `F` when it is an inline `features:` entry or an owned
   usage element that names `F` in `redefines:` or `subsets:` (qualified, or a bare inherited name),
   that has the name of `F`, or that the owner inherits through its own `subsets:` chain.
2. {#contribution} **Contribution.** A counting usage contributes its effective lower bound: its
   own `multiplicity:`, else the SysML v2 §7.6.3 effective multiplicity.
3. {#nested} **Nested subsetting.** A usage that subsets another counting usage of the same owner
   is not counted again.
4. {#typeonly} **Type only.** A usage that states none of the forms (no `subsets:`, no `redefines:`,
   and a name no inherited feature has) counts for no feature. When the
   type of such a usage is or specialises the type of exactly one composite feature of the owner's
   chain, each `W685` or `W686` that names that feature also names the usage and the `subsets:` line
   that would make it count.
