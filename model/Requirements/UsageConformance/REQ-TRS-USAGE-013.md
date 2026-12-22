---
type: Requirement
id: REQ-TRS-USAGE-013
name: "More usages or targets than a feature's upper bound are reported"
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

When the effective lower bounds of the usages that count for a feature (`REQ-TRS-USAGE-012`) add up
to more than its finite upper bound, the validator shall report warning `W686` on the owning usage,
whether or not the usage is marked complete (`ADR-SYS-USAGE-002` rule 4, GitHub #627).

1. {#references} **References.** For a referential feature, the distinct targets named by its
   declarations are counted instead.
2. {#message} **Message.** The message lists each counted usage with its multiplicity, names those
   that state no `multiplicity:` and so take the feature's own, and suggests `multiplicity: "1"`
   for them.
3. {#overlap} **No duplicate.** A count already reported as `W068` (a redefinition widening its
   multiplicity) or `E686` (values in one `value:`) is not reported again as `W686`.
4. {#gate} **Gate.** `W686` is a warning that `--deny W686` turns into a failing exit status.
5. {#bound} **Bound.** The upper bound is that of the feature, or of a declaration redefining it in
   the usage when there is one.
