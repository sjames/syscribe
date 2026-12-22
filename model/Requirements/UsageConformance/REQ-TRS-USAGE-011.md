---
type: Requirement
id: REQ-TRS-USAGE-011
name: "A usage marked complete has as many usages as each mandatory part, item and port it inherits requires"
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

For each composite part, item or port feature with an effective lower bound of at least 1 that a
usage counted complete under `REQ-TRS-USAGE-009` inherits, the effective lower bounds of the usages
that count for the feature (`REQ-TRS-USAGE-012`) shall add up to at least that lower bound
(`ADR-SYS-USAGE-002` rule 2, GitHub #627).

1. {#fixed} **Fixed by the definition.** A feature whose effective multiplicity is `n..n` and whose
   type leaves no mandatory attribute, reference or part count open under these rules is complete
   by inheritance and needs no usage (`ADR-SYS-USAGE-002` question 6).
2. {#redefining} **Redefinition.** A declaration that redefines the feature stands for the whole
   feature and contributes its own effective lower bound; the count is the larger of that bound and
   the sum of the usages that subset the feature.
3. {#finding} **Finding.** A shortfall is listed in the usage's one `W685`, as
   `'<feature>' of '<definition>' (<multiplicity>: <n> usages)`.
4. {#exempt} **Exempt.** A feature with `isDerived: true` and a usage with `isComplete: false`
   raise no finding.
5. {#depth} **Owned usage elements.** A usage element owned by a usage counted complete is counted
   complete unless it states `isComplete: false` (`ADR-SYS-USAGE-002` rule 5): the nearest enclosing
   package or usage that states `isComplete:` decides.
6. {#scope} **Usage elements.** The counts apply to usage elements; the inline part, item and port
   entries of a usage keep the attribute check of `REQ-TRS-USAGE-009` #entries.
