---
type: Requirement
id: REQ-TRS-USAGE-010
name: "A usage marked complete names a target for every mandatory reference it inherits"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-002
tags:
  - format
  - references
---

A usage counted complete under `REQ-TRS-USAGE-009` shall name at least as many distinct targets
as the effective lower bound of each referential part, item or port feature it inherits
(`ADR-SYS-USAGE-002` rule 1, GitHub #627).

1. {#referential} **Referential.** A feature is referential when it states `isReference: true` or
   is of a kind that implies it.
2. {#target} **Target.** A target is given by a declaration that redefines the feature, by name or
   by `redefines:`: its `value:`, its `references:` entries, or its `subsets:` entries that name a
   usage outside the owner's own features. A `value:` or `default:` along the redefinition chain,
   and a target inherited through the usage's own `subsets:` or `typedBy:` chain, count as well, as do
   the `value:` and `references:` of a declaration that subsets the feature. A `{{…}}` value counts as
   one target (it is checked per Configuration). Two declarations naming the same element count as
   one target; a value that resolves to nothing is no target (`E685` reports it).
3. {#finding} **Finding.** A shortfall is listed in the usage's one `W685`, as
   `'<feature>' of '<definition>' (reference: <n> of <bound> targets)`.
4. {#exempt} **Exempt.** A feature with `isDerived: true`, a cross feature (one that states
   `crosses:`, whose values come from connections), and a usage with `isComplete: false` raise no
   finding.
