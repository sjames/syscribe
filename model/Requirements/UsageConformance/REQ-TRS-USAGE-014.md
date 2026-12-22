---
type: Requirement
id: REQ-TRS-USAGE-014
name: "Counts of gated usages never report a gap or excess that no product has"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-002
tags:
  - format
  - variability
---

In the base model, the counts of `REQ-TRS-USAGE-010`, `REQ-TRS-USAGE-011` and `REQ-TRS-USAGE-013`
shall treat a usage gated by `appliesWhen:`, directly or through an enclosing entry or element, so
that a finding is raised only when at least one product has it (`ADR-SYS-USAGE-002` rule 6,
GitHub #627).

1. {#lower} **Lower bound.** `W685` counts every usage that is present in at least one product.
2. {#upper} **Upper bound.** `W686` counts only the usages present in every product.
3. {#unknown} **Unknown bound.** When the gated alternatives of the feature disagree on its
   multiplicity, the base model raises no count finding for it.
4. {#projected} **Per product.** `validate --config <C>` and `validate --all-configs` check the
   counts on the projected model, where only the selected usages remain.
