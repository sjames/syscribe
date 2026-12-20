---
type: Requirement
id: REQ-TRS-VARVAL-003
name: "Two applicable entries with the same name are a finding"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

Within one `features:` list, two entries with the same `name:` that are both active in a product
shall be reported (`ADR-SYS-VARVAL-001` rule 3).

1. {#group} **Group.** Entries of one list (each nesting level on its own) with the same `name:` form
   an alternative group. A same-name feature inherited through `supertype:`/`typedBy:`/`subsets:`
   is a redefinition (`ADR-SYS-FMT-001`), never part of the group.
2. {#clash} **`E252`.** When at least one entry of the group carries `appliesWhen:` and a stored
   Configuration makes two entries of it active, `validate` (and `validate --config` for that
   Configuration) reports `E252` on the owner's file, naming the Configuration, the attribute
   path and both conditions. Undecided entries of a staged Configuration are not a clash.
3. {#duplicate} **`W252`.** A group with no gated entry is a plain duplicate, reported as `W252`.
4. {#deep} **`W253`.** `feature-check --deep` reports, per group, a valid product (from the SAT engine,
   with a witness selection) in which two entries are active, or in which the owner is active and
   no entry is.
